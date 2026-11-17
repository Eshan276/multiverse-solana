//! A user's records and real tokens: open the user record and per-market ledgers, deposit wallet tokens into the
//! program's internal balance, withdraw them, and move verse tokens between ledgers.
//!
//! Every other instruction works on internal balances. The app puts `deposit` before and `withdraw` after the
//! instruction in the same transaction, so a trade from the wallet and back is still one signature.

use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

use super::io::{asset_of, live, pull, sweep};
use crate::fail;
use crate::state::*;

#[derive(Accounts)]
pub struct OpenUser<'info> {
    #[account(init, payer = owner, space = 8 + UserAccount::INIT_SPACE, seeds = [USER_SEED, owner.key().as_ref()], bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn open_user(ctx: Context<OpenUser>) -> Result<()> {
    let u = &mut ctx.accounts.user;
    u.owner = ctx.accounts.owner.key();
    u.bump = ctx.bumps.user;
    Ok(())
}

#[derive(Accounts)]
#[instruction(market_id: u64, owner: Pubkey)]
pub struct OpenLedger<'info> {
    #[account(
        init, payer = payer, space = 8 + Ledger::INIT_SPACE,
        seeds = [LEDGER_SEED, &market_id.to_le_bytes(), owner.as_ref()], bump,
    )]
    pub ledger: Box<Account<'info, Ledger>>,
    #[account(seeds = [MARKET_SEED, &market_id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(mut)]
    pub payer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// Anyone may open a ledger for anyone (so a transfer can reach a new holder).
pub fn open_ledger(ctx: Context<OpenLedger>, market_id: u64, owner: Pubkey) -> Result<()> {
    let l = &mut ctx.accounts.ledger;
    l.owner = owner;
    l.market_id = market_id;
    l.bump = ctx.bumps.ledger;
    Ok(())
}

#[derive(Accounts)]
pub struct DepositReal<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(mut, token::authority = owner)]
    pub from: Box<Account<'info, TokenAccount>>,
    #[account(mut)]
    pub vault: Box<Account<'info, TokenAccount>>,
    pub owner: Signer<'info>,
    pub token_program: Program<'info, Token>,
}

/// Moves `raw` wallet tokens into the internal balance.
pub fn deposit(ctx: Context<DepositReal>, raw: u64) -> Result<()> {
    let a = &mut *ctx.accounts;
    if raw == 0 {
        fail!(ZeroAmount);
    }
    let asset = asset_of(&a.config, &a.from.mint, &a.vault.key())?;
    pull(&a.token_program, &a.from, &a.vault, &a.owner, raw)?;
    let amount = a.config.asset(asset).to_internal(raw);
    a.user.real_credit(asset, amount)?;
    Ok(())
}

#[derive(Accounts)]
pub struct WithdrawReal<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(mut, token::authority = owner)]
    pub to: Box<Account<'info, TokenAccount>>,
    #[account(mut)]
    pub vault: Box<Account<'info, TokenAccount>>,
    pub owner: Signer<'info>,
    pub token_program: Program<'info, Token>,
}

/// Pays `amount` (internal units; everything if `None`) of the internal balance to the wallet, in whole raw units;
/// dust below one raw unit stays.
pub fn withdraw(ctx: Context<WithdrawReal>, amount: Option<u128>) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    let asset = asset_of(&a.config, &a.to.mint, &a.vault.key())?;
    sweep(&a.token_program, &a.config, &a.vault, &a.to, &mut a.user, asset, amount)?;
    Ok(())
}

#[derive(Accounts)]
pub struct TransferVerse<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        mut, has_one = owner,
        seeds = [LEDGER_SEED, &from.market_id.to_le_bytes(), owner.key().as_ref()], bump = from.bump,
    )]
    pub from: Box<Account<'info, Ledger>>,
    #[account(
        mut, constraint = to.market_id == from.market_id,
        seeds = [LEDGER_SEED, &to.market_id.to_le_bytes(), to.owner.as_ref()], bump = to.bump,
    )]
    pub to: Box<Account<'info, Ledger>>,
    pub owner: Signer<'info>,
}

/// NEAR's `mt_transfer`: verse tokens from the signer's ledger to another account's ledger in the same market.
pub fn transfer_verse(ctx: Context<TransferVerse>, asset: Asset, mask: u8, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Transfer)?;
    if amount == 0 {
        fail!(ZeroAmount);
    }
    if a.from.key() == a.to.key() {
        fail!(SelfTransfer);
    }
    a.from.debit(asset, mask, amount)?;
    a.to.credit(asset, mask, amount)?;
    Ok(())
}

#[derive(Accounts)]
pub struct CloseLedger<'info> {
    #[account(
        mut, has_one = owner, close = owner,
        seeds = [LEDGER_SEED, &ledger.market_id.to_le_bytes(), owner.key().as_ref()], bump = ledger.bump,
    )]
    pub ledger: Box<Account<'info, Ledger>>,
    #[account(mut)]
    pub owner: Signer<'info>,
}

/// Returns an empty ledger's rent.
pub fn close_ledger(ctx: Context<CloseLedger>) -> Result<()> {
    if !ctx.accounts.ledger.entries.is_empty() {
        fail!(AccountNotEmpty);
    }
    Ok(())
}
