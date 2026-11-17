//! Money markets: supply, collateral, borrow, repay, liquidation, bad debt and insurance. Instructions that price
//! collateral take every pool of the market as remaining accounts.

use anchor_lang::prelude::*;

use super::admin::tier_of;
use super::io::{live, now, Remaining};
use crate::fail;
use crate::logic::lending::{self, Receive};
use crate::logic::prices::{price_snapshot, PriceSnapshot};
use crate::state::*;

fn snapshot(config: &Config, market: &Market, rem: &Remaining, now: u64) -> Result<PriceSnapshot> {
    rem.pools.require_all(market)?;
    Ok(price_snapshot(config, market, &rem.pools, now))
}

#[derive(Accounts)]
#[instruction(tier: u8)]
pub struct OpenLoan<'info> {
    #[account(seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(
        init, payer = owner, space = 8 + Loan::INIT_SPACE,
        seeds = [LOAN_SEED, &market.id.to_le_bytes(), &[tier], owner.key().as_ref()], bump,
    )]
    pub loan: Box<Account<'info, Loan>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn open_loan(ctx: Context<OpenLoan>, tier: u8) -> Result<()> {
    tier_of(tier)?;
    ctx.accounts.loan.set_inner(Loan {
        owner: ctx.accounts.owner.key(),
        market_id: ctx.accounts.market.id,
        tier,
        bump: ctx.bumps.loan,
        borrow_shares: 0,
        pieces: Vec::new(),
    });
    Ok(())
}

#[derive(Accounts)]
#[instruction(tier: u8)]
pub struct OpenDeposit<'info> {
    #[account(seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(
        init, payer = owner, space = 8 + Deposit::INIT_SPACE,
        seeds = [DEPOSIT_SEED, &market.id.to_le_bytes(), &[tier], owner.key().as_ref()], bump,
    )]
    pub deposit: Box<Account<'info, Deposit>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn open_deposit(ctx: Context<OpenDeposit>, tier: u8) -> Result<()> {
    tier_of(tier)?;
    ctx.accounts.deposit.set_inner(Deposit {
        owner: ctx.accounts.owner.key(),
        market_id: ctx.accounts.market.id,
        tier,
        bump: ctx.bumps.deposit,
        shares: 0,
        principal: 0,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct SupplyAction<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, has_one = owner, constraint = deposit.market_id == market.id,
        seeds = [DEPOSIT_SEED, &market.id.to_le_bytes(), &[deposit.tier], owner.key().as_ref()], bump = deposit.bump,
    )]
    pub deposit: Box<Account<'info, Deposit>>,
    pub owner: Signer<'info>,
}

pub fn supply(ctx: Context<SupplyAction>, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Lend)?;
    let tier = tier_of(a.deposit.tier)?;
    lending::supply(&mut a.market, tier, &mut a.user, &mut a.deposit, amount, now()?)?;
    Ok(())
}

pub fn withdraw_supply(ctx: Context<SupplyAction>, amount: Option<u128>) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    let tier = tier_of(a.deposit.tier)?;
    lending::withdraw_supply(&mut a.market, tier, &mut a.user, &mut a.deposit, amount, now()?)?;
    Ok(())
}

#[derive(Accounts)]
pub struct Insurance<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    pub owner: Signer<'info>,
}

pub fn fund_insurance(ctx: Context<Insurance>, tier: u8, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    let tier = tier_of(tier)?;
    lending::fund_insurance(&mut a.market, tier, &mut a.user, amount, now()?)?;
    Ok(())
}

/// Config owner: takes insurance out of a frozen tier with no debt.
pub fn withdraw_insurance(ctx: Context<Insurance>, tier: u8, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    if a.owner.key() != a.config.owner {
        fail!(NotOwner, "NotOwner({})", a.owner.key());
    }
    live(&a.config, PauseFlag::Exit)?;
    let tier = tier_of(tier)?;
    lending::withdraw_insurance(&mut a.market, tier, &mut a.user, amount, now()?)?;
    Ok(())
}

#[derive(Accounts)]
pub struct LoanAction<'info> {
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
    pub ledger: Option<Box<Account<'info, Ledger>>>,
    #[account(
        mut, has_one = owner, constraint = loan.market_id == market.id,
        seeds = [LOAN_SEED, &market.id.to_le_bytes(), &[loan.tier], owner.key().as_ref()], bump = loan.bump,
    )]
    pub loan: Box<Account<'info, Loan>>,
    pub owner: Signer<'info>,
}

/// Never paused.
pub fn deposit_collateral(ctx: Context<LoanAction>, piece: CollateralKey, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    let ledger = a.ledger.as_deref_mut().map(|l| &mut **l);
    lending::deposit_collateral(&a.market, &mut a.user, ledger, &mut a.loan, piece, amount)?;
    Ok(())
}

/// With debt it is a lending action (priced, pools as remaining accounts), without one an exit.
pub fn withdraw_collateral<'info>(ctx: Context<'info, LoanAction<'info>>, piece: CollateralKey, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    let tier = tier_of(a.loan.tier)?;
    let now = now()?;
    let snap = if a.loan.borrow_shares != 0 {
        live(&a.config, PauseFlag::Lend)?;
        let rem = Remaining::load(ctx.remaining_accounts)?;
        Some(snapshot(&a.config, &a.market, &rem, now)?)
    } else {
        live(&a.config, PauseFlag::Exit)?;
        None
    };
    let ledger = a.ledger.as_deref_mut().map(|l| &mut **l);
    lending::withdraw_collateral(&mut a.market, tier, &mut a.user, ledger, &mut a.loan, piece, amount, snap.as_ref(), now)?;
    Ok(())
}

pub fn borrow<'info>(ctx: Context<'info, LoanAction<'info>>, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Lend)?;
    let tier = tier_of(a.loan.tier)?;
    let now = now()?;
    let rem = Remaining::load(ctx.remaining_accounts)?;
    let snap = snapshot(&a.config, &a.market, &rem, now)?;
    lending::borrow(&mut a.market, tier, &a.config.lending, &mut a.user, &mut a.loan, amount, &snap, now)?;
    Ok(())
}

#[derive(Accounts)]
pub struct Repay<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(mut, seeds = [USER_SEED, payer.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, constraint = loan.market_id == market.id,
        seeds = [LOAN_SEED, &market.id.to_le_bytes(), &[loan.tier], loan.owner.as_ref()], bump = loan.bump,
    )]
    pub loan: Box<Account<'info, Loan>>,
    pub payer: Signer<'info>,
}

/// Repays up to `max_amount` of any account's loan from the payer's internal USDC. Never paused.
pub fn repay(ctx: Context<Repay>, max_amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    let tier = tier_of(a.loan.tier)?;
    lending::repay(&mut a.market, tier, &a.config.lending, &mut a.user, &mut a.loan, max_amount, now()?)?;
    Ok(())
}

#[derive(Accounts)]
pub struct Liquidate<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(
        mut, constraint = loan.market_id == market.id,
        seeds = [LOAN_SEED, &market.id.to_le_bytes(), &[loan.tier], loan.owner.as_ref()], bump = loan.bump,
    )]
    pub loan: Box<Account<'info, Loan>>,
    #[account(mut, seeds = [USER_SEED, liquidator.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, constraint = ledger.owner == liquidator.key() && ledger.market_id == market.id,
        seeds = [LEDGER_SEED, &market.id.to_le_bytes(), liquidator.key().as_ref()], bump = ledger.bump,
    )]
    pub ledger: Box<Account<'info, Ledger>>,
    pub liquidator: Signer<'info>,
}

/// Repays part of an unhealthy loan from the liquidator's internal USDC for the same fraction of every piece
/// plus the bonus; with `Receive::Cash` the pieces are sold for USDC at once (at least `min_out`).
pub fn liquidate<'info>(
    ctx: Context<'info, Liquidate<'info>>,
    repay: Option<u128>,
    budget: u128,
    receive: Receive,
    min_out: Option<u128>,
) -> Result<()> {
    let a = &mut *ctx.accounts;
    let tier = tier_of(a.loan.tier)?;
    let now = now()?;
    let mut rem = Remaining::load(ctx.remaining_accounts)?;
    let snap = snapshot(&a.config, &a.market, &rem, now)?;
    let out = lending::liquidate(
        &a.config,
        &mut a.market,
        tier,
        &mut rem.pools,
        &mut a.user,
        &mut a.ledger,
        &mut a.loan,
        repay,
        budget,
        receive,
        min_out,
        &snap,
        now,
    )?;
    msg!("liquidated {} repaid {} written off {}", a.loan.owner, out.plan.repay, out.written_off);
    rem.store()
}

#[derive(Accounts)]
pub struct WriteOff<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(
        mut, constraint = loan.market_id == market.id,
        seeds = [LOAN_SEED, &market.id.to_le_bytes(), &[loan.tier], loan.owner.as_ref()], bump = loan.bump,
    )]
    pub loan: Box<Account<'info, Loan>>,
    pub caller: Signer<'info>,
}

/// Anyone: writes off a loan whose collateral is worth nothing in every possible world.
pub fn write_off_bad_debt<'info>(ctx: Context<'info, WriteOff<'info>>) -> Result<()> {
    let a = &mut *ctx.accounts;
    let tier = tier_of(a.loan.tier)?;
    let now = now()?;
    let rem = Remaining::load(ctx.remaining_accounts)?;
    let snap = snapshot(&a.config, &a.market, &rem, now)?;
    lending::write_off_bad_debt(&a.config, &mut a.market, tier, &mut a.loan, &snap, now)?;
    Ok(())
}

#[derive(Accounts)]
pub struct Accrue<'info> {
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
}

/// Anyone: writes the interest of every tier up to now.
pub fn accrue(ctx: Context<Accrue>) -> Result<()> {
    let now = now()?;
    for tier in lending::Tier::ALL {
        lending::accrue(&mut ctx.accounts.market, tier, now)?;
    }
    Ok(())
}
