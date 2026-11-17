//! The router (conditional trades, sell-and-borrow, close after resolution) and the Root LP.

use anchor_lang::prelude::*;

use super::admin::tier_of;
use super::io::{live, now, Remaining};
use crate::fail;
use crate::logic::prices::price_snapshot;
use crate::logic::router::{self, PlanFill, Trade};
use crate::logic::{lending, rootlp};
use crate::state::*;

#[derive(Accounts)]
pub struct RouterAction<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, has_one = owner, constraint = ledger.market_id == market.id,
        seeds = [LEDGER_SEED, &market.id.to_le_bytes(), owner.key().as_ref()], bump = ledger.bump,
    )]
    pub ledger: Box<Account<'info, Ledger>>,
    #[account(
        mut, has_one = owner, constraint = loan.market_id == market.id,
        seeds = [LOAN_SEED, &market.id.to_le_bytes(), &[loan.tier], owner.key().as_ref()], bump = loan.bump,
    )]
    pub loan: Option<Box<Account<'info, Loan>>>,
    pub owner: Signer<'info>,
}

/// A conditional sell (`buy = false`: real SOL into USDC in the worlds of `mask`) or buy (real USDC into SOL).
/// Remaining accounts: the world pools used and the books of the planned fills.
#[allow(clippy::too_many_arguments)]
pub fn conditional_trade<'info>(
    ctx: Context<'info, RouterAction<'info>>,
    buy: bool,
    amount: u128,
    mask: u8,
    plans: Vec<Vec<PlanFill>>,
    min_out: Vec<u128>,
    to_lending: bool,
    borrow: u128,
) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Trade)?;
    if to_lending || borrow > 0 {
        live(&a.config, PauseFlag::Lend)?;
    }
    if (to_lending || borrow > 0) && a.loan.is_none() {
        fail!(WrongAccount);
    }
    let now = now()?;
    let mut rem = Remaining::load(ctx.remaining_accounts)?;
    let t = Trade {
        amount,
        mask,
        buy,
        to_lending,
    };
    let loan = a.loan.as_deref_mut().map(|l| &mut **l);
    let out = router::trade(
        &a.config,
        &mut a.market,
        &mut rem.pools,
        &mut rem.books,
        &mut a.user,
        &mut a.ledger,
        loan,
        t,
        &plans,
        &min_out,
        now,
    )?;
    msg!("out {:?}", out);
    if borrow > 0 {
        rem.pools.require_all(&a.market)?;
        let snap = price_snapshot(&a.config, &a.market, &rem.pools, now);
        let loan = a.loan.as_deref_mut().map(|l| &mut **l).ok_or(crate::error::MvError::WrongAccount)?;
        let tier = tier_of(loan.tier)?;
        lending::borrow(&mut a.market, tier, &a.config.lending, &mut a.user, loan, borrow, &snap, now)?;
    }
    rem.store()
}

/// Repays the loan (if any debt, within `budget`), takes the collateral back and redeems what has collapsed.
pub fn close_after_resolution(ctx: Context<RouterAction>, budget: Option<u128>) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    let Some(loan) = a.loan.as_deref_mut() else {
        fail!(WrongAccount);
    };
    let tier = tier_of(loan.tier)?;
    let (repaid, pieces) = router::close_after_resolution(
        &mut a.market,
        tier,
        &a.config.lending,
        &mut a.user,
        &mut a.ledger,
        loan,
        budget,
        now()?,
    )?;
    msg!("closed: repaid {} pieces {}", repaid, pieces);
    Ok(())
}

#[derive(Accounts)]
pub struct OpenRootShare<'info> {
    #[account(seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(
        init, payer = owner, space = 8 + RootShare::INIT_SPACE,
        seeds = [ROOT_SEED, &market.id.to_le_bytes(), owner.key().as_ref()], bump,
    )]
    pub share: Box<Account<'info, RootShare>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn open_root_share(ctx: Context<OpenRootShare>) -> Result<()> {
    ctx.accounts.share.set_inner(RootShare {
        owner: ctx.accounts.owner.key(),
        market_id: ctx.accounts.market.id,
        bump: ctx.bumps.share,
        shares: 0,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct RootLp<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, has_one = owner, constraint = ledger.market_id == market.id,
        seeds = [LEDGER_SEED, &market.id.to_le_bytes(), owner.key().as_ref()], bump = ledger.bump,
    )]
    pub ledger: Box<Account<'info, Ledger>>,
    #[account(
        mut, has_one = owner, constraint = share.market_id == market.id,
        seeds = [ROOT_SEED, &market.id.to_le_bytes(), owner.key().as_ref()], bump = share.bump,
    )]
    pub share: Box<Account<'info, RootShare>>,
    pub owner: Signer<'info>,
}

/// Remaining accounts: the market's world pools (writable).
pub fn root_deposit<'info>(ctx: Context<'info, RootLp<'info>>, sol: u128, usdc: u128, min_shares: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Mint)?;
    let mut rem = Remaining::load(ctx.remaining_accounts)?;
    let (shares, sol_back, usdc_back) =
        rootlp::deposit(&mut a.market, &mut rem.pools, &mut a.user, &mut a.ledger, &mut a.share, sol, usdc, min_shares)?;
    msg!("root lp deposit: {} shares, refund {} / {}", shares, sol_back, usdc_back);
    rem.store()
}

pub fn root_withdraw<'info>(
    ctx: Context<'info, RootLp<'info>>,
    shares: u128,
    min_sol_out: Vec<u128>,
    min_usdc_out: Vec<u128>,
) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    let mut rem = Remaining::load(ctx.remaining_accounts)?;
    rootlp::withdraw(
        &mut a.market,
        &mut rem.pools,
        &mut a.user,
        &mut a.ledger,
        &mut a.share,
        shares,
        &min_sol_out,
        &min_usdc_out,
    )?;
    rem.store()
}
