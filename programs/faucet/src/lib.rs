//! The test-token faucet, NEAR's `mock-ft` `mint`: anyone may mint up to `max_mint_per_call` of a faucet mint to
//! any token account. The mint's authority is the faucet PDA, so nobody else can mint it.

#![allow(unexpected_cfgs)]

use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, MintTo, Token, TokenAccount};

declare_id!("BX1EA7asuKwxMVHCjuMN67Hc6q52dSD5yQpzioh7jMEF");

pub const FAUCET_SEED: &[u8] = b"faucet";

#[program]
pub mod faucet {
    use super::*;

    /// Registers a mint whose authority is already this faucet's PDA.
    pub fn init_faucet(ctx: Context<InitFaucet>, symbol: String, max_mint_per_call: u64) -> Result<()> {
        require!(max_mint_per_call > 0, FaucetError::ZeroCap);
        require!(symbol.len() <= 10, FaucetError::SymbolTooLong);
        ctx.accounts.faucet.set_inner(Faucet {
            mint: ctx.accounts.mint.key(),
            owner: ctx.accounts.owner.key(),
            max_mint_per_call,
            symbol,
            bump: ctx.bumps.faucet,
        });
        Ok(())
    }

    /// Open: mints `amount` raw units to `to`.
    pub fn mint(ctx: Context<MintTokens>, amount: u64) -> Result<()> {
        let f = &ctx.accounts.faucet;
        require!(amount > 0, FaucetError::ZeroAmount);
        require!(amount <= f.max_mint_per_call, FaucetError::AboveCap);
        let mint = f.mint;
        let seeds: &[&[u8]] = &[FAUCET_SEED, mint.as_ref(), &[f.bump]];
        token::mint_to(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.key(),
                MintTo {
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.to.to_account_info(),
                    authority: ctx.accounts.faucet.to_account_info(),
                },
                &[seeds],
            ),
            amount,
        )
    }

    pub fn set_max_mint_per_call(ctx: Context<SetCap>, max_mint_per_call: u64) -> Result<()> {
        require!(max_mint_per_call > 0, FaucetError::ZeroCap);
        ctx.accounts.faucet.max_mint_per_call = max_mint_per_call;
        Ok(())
    }
}

#[account]
#[derive(InitSpace)]
pub struct Faucet {
    pub mint: Pubkey,
    pub owner: Pubkey,
    pub max_mint_per_call: u64,
    #[max_len(10)]
    pub symbol: String,
    pub bump: u8,
}

#[derive(Accounts)]
pub struct InitFaucet<'info> {
    #[account(init, payer = owner, space = 8 + Faucet::INIT_SPACE, seeds = [FAUCET_SEED, mint.key().as_ref()], bump)]
    pub faucet: Account<'info, Faucet>,
    #[account(constraint = mint.mint_authority == Some(faucet.key()).into() @ FaucetError::WrongAuthority)]
    pub mint: Account<'info, Mint>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct MintTokens<'info> {
    #[account(seeds = [FAUCET_SEED, mint.key().as_ref()], bump = faucet.bump, has_one = mint)]
    pub faucet: Account<'info, Faucet>,
    #[account(mut)]
    pub mint: Account<'info, Mint>,
    #[account(mut, token::mint = mint)]
    pub to: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct SetCap<'info> {
    #[account(mut, seeds = [FAUCET_SEED, faucet.mint.as_ref()], bump = faucet.bump, has_one = owner)]
    pub faucet: Account<'info, Faucet>,
    pub owner: Signer<'info>,
}

#[error_code]
pub enum FaucetError {
    #[msg("amount must be positive")]
    ZeroAmount,
    #[msg("amount is above the per-call cap")]
    AboveCap,
    #[msg("max_mint_per_call must be positive")]
    ZeroCap,
    #[msg("the mint's authority must be the faucet PDA")]
    WrongAuthority,
    #[msg("symbol is at most 10 bytes")]
    SymbolTooLong,
}
