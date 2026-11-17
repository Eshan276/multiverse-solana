//! Setup and the owner's and guardian's controls.

use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::error::{Fail, MvError};
use crate::fail;
use crate::logic::lending::{self, builtin_tier, Tier};
use crate::logic::{oracle, prices};
use crate::state::*;

pub const MAX_PAUSE_REASON_BYTES: usize = 256;

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(init, payer = owner, space = 8 + Config::INIT_SPACE, seeds = [CONFIG_SEED], bump)]
    pub config: Box<Account<'info, Config>>,
    pub sol_mint: Box<Account<'info, Mint>>,
    pub usdc_mint: Box<Account<'info, Mint>>,
    #[account(
        init, payer = owner, seeds = [VAULT_SEED, sol_mint.key().as_ref()], bump,
        token::mint = sol_mint, token::authority = config,
    )]
    pub sol_vault: Box<Account<'info, TokenAccount>>,
    #[account(
        init, payer = owner, seeds = [VAULT_SEED, usdc_mint.key().as_ref()], bump,
        token::mint = usdc_mint, token::authority = config,
    )]
    pub usdc_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn initialize(ctx: Context<Initialize>, dispute_window_sec: u64) -> Result<()> {
    let a = &mut *ctx.accounts;
    if a.sol_mint.decimals > 18 || a.usdc_mint.decimals > 18 || a.sol_mint.key() == a.usdc_mint.key() {
        fail!(WrongMint);
    }
    let asset = |mint: &Account<Mint>, vault: &Account<TokenAccount>, symbol: &str| AssetCfg {
        mint: mint.key(),
        vault: vault.key(),
        symbol: symbol.to_string(),
        decimals: mint.decimals,
    };
    let config = Config {
        bump: ctx.bumps.config,
        owner: a.owner.key(),
        pending_owner: None,
        guardian: None,
        reporter: None,
        assets: [
            asset(&a.sol_mint, &a.sol_vault, "SOL"),
            asset(&a.usdc_mint, &a.usdc_vault, "USDC"),
        ],
        params: Params::new(dispute_window_sec),
        pause: PauseState::default(),
        lending: LendingParams::default(),
        default_tiers: [builtin_tier(Tier::Normal), builtin_tier(Tier::Safe), builtin_tier(Tier::Bold)],
        default_price: MarketPriceCfg::DEFAULT,
        reference_config: ReferenceConfig::disabled(),
        reference: ReferenceState::default(),
        market_params: MarketParams::testnet_defaults(),
        event_count: 0,
        market_count: 0,
        pool_count: 0,
        proposal_count: 0,
        spot_pool: 0,
        demo_record: String::new(),
    };
    a.config.set_inner(config);
    Ok(())
}

#[derive(Accounts)]
pub struct OwnerOnly<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = owner)]
    pub config: Box<Account<'info, Config>>,
    pub owner: Signer<'info>,
}

#[derive(Accounts)]
pub struct OwnerMarket<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = owner)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    pub owner: Signer<'info>,
}

#[derive(Accounts)]
pub struct AcceptOwner<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    pub new_owner: Signer<'info>,
}

#[derive(Accounts)]
pub struct Pause<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    pub caller: Signer<'info>,
}

pub fn propose_owner(ctx: Context<OwnerOnly>, new_owner: Option<Pubkey>) -> Result<()> {
    ctx.accounts.config.pending_owner = new_owner;
    Ok(())
}

pub fn accept_owner(ctx: Context<AcceptOwner>) -> Result<()> {
    let c = &mut ctx.accounts.config;
    match c.pending_owner {
        None => fail!(NoPendingOwner),
        Some(p) if p != ctx.accounts.new_owner.key() => {
            fail!(NotPendingOwner, "NotPendingOwner({})", ctx.accounts.new_owner.key())
        }
        Some(p) => {
            c.owner = p;
            c.pending_owner = None;
        }
    }
    Ok(())
}

pub fn set_guardian(ctx: Context<OwnerOnly>, guardian: Option<Pubkey>) -> Result<()> {
    ctx.accounts.config.guardian = guardian;
    Ok(())
}

pub fn set_reporter(ctx: Context<OwnerOnly>, reporter: Option<Pubkey>) -> Result<()> {
    ctx.accounts.config.reporter = reporter;
    Ok(())
}

pub fn set_params(ctx: Context<OwnerOnly>, params: Params) -> Result<()> {
    if params.twap_window_sec < 64 || params.fee_base_pips > params.fee_cap_pips || params.fee_cap_pips > 100_000 {
        fail!(BadLimit, "BadParams");
    }
    ctx.accounts.config.params = params;
    Ok(())
}

pub fn set_dispute_window(ctx: Context<OwnerOnly>, dispute_window_sec: u64) -> Result<()> {
    ctx.accounts.config.params.dispute_window_sec = dispute_window_sec;
    Ok(())
}

pub fn set_lending_params(ctx: Context<OwnerOnly>, params: LendingParams) -> Result<()> {
    lending::validate_lending(&params)?;
    ctx.accounts.config.lending = params;
    Ok(())
}

pub fn set_default_tier(ctx: Context<OwnerOnly>, tier: u8, config: TierConfig) -> Result<()> {
    let tier = tier_of(tier)?;
    lending::validate_tier(&config)?;
    ctx.accounts.config.default_tiers[tier.index()] = config;
    Ok(())
}

pub fn set_default_price_config(ctx: Context<OwnerOnly>, cfg: MarketPriceCfg) -> Result<()> {
    let window = ctx.accounts.config.params.twap_window_sec;
    if let Some(field) = prices::invalid_field(&cfg, window) {
        fail!(BadPriceConfig, "BadPriceConfig({field})");
    }
    ctx.accounts.config.default_price = cfg;
    Ok(())
}

pub fn set_reference_config(ctx: Context<OwnerOnly>, config: ReferenceConfig) -> Result<()> {
    oracle::check_reference_config(&config)?;
    ctx.accounts.config.reference_config = config;
    Ok(())
}

pub fn set_market_params(ctx: Context<OwnerOnly>, params: MarketParams) -> Result<()> {
    ctx.accounts.config.market_params = params;
    Ok(())
}

pub fn set_demo_record(ctx: Context<OwnerOnly>, record: String) -> Result<()> {
    if record.len() > 1024 {
        fail!(TextTooLong, "TextTooLong(demo_record)");
    }
    ctx.accounts.config.demo_record = record;
    Ok(())
}

pub fn pause(ctx: Context<Pause>, flags: u32, reason: String) -> Result<()> {
    let caller = ctx.accounts.caller.key();
    let c = &mut ctx.accounts.config;
    let by_owner = caller == c.owner;
    if !by_owner && c.guardian != Some(caller) {
        fail!(NotGuardian, "NotGuardian({caller})");
    }
    let flags = PauseFlag::bits_of(&PauseFlag::of_bits(flags));
    if flags == 0 {
        fail!(EmptyPauseFlags);
    }
    if !by_owner && flags & PauseFlag::Exit.bit() != 0 {
        fail!(GuardianCannotPauseExit);
    }
    if reason.len() > MAX_PAUSE_REASON_BYTES {
        fail!(TextTooLong, "TextTooLong(reason)");
    }
    c.pause.flags |= flags;
    c.pause.since_sec = super::io::now()?;
    msg!("paused {:?} by {}: {}", PauseFlag::of_bits(flags).iter().map(|f| f.name()).collect::<Vec<_>>(), caller, reason);
    Ok(())
}

pub fn unpause(ctx: Context<OwnerOnly>, flags: u32, liquidation_grace_sec: Option<u64>) -> Result<()> {
    let c = &mut ctx.accounts.config;
    let flags = PauseFlag::bits_of(&PauseFlag::of_bits(flags));
    if flags == 0 {
        fail!(EmptyPauseFlags);
    }
    c.pause.flags &= !flags;
    if flags & PauseFlag::Liquidate.bit() != 0 {
        let grace = liquidation_grace_sec
            .unwrap_or(LIQUIDATION_GRACE_SEC)
            .min(MAX_LIQUIDATION_GRACE_SEC);
        c.pause.liquidations_resume_at_sec = super::io::now()?.saturating_add(grace);
    }
    Ok(())
}

pub fn set_tier_config(ctx: Context<OwnerMarket>, tier: u8, config: TierConfig) -> Result<()> {
    let tier = tier_of(tier)?;
    lending::validate_tier(&config)?;
    let now = super::io::now()?;
    let m = &mut ctx.accounts.market;
    lending::accrue(m, tier, now)?;
    let t = &mut m.tiers[tier.index()];
    if config.lltv < t.state.config.lltv && t.market.total_borrow_shares > 0 {
        fail!(LltvDecreaseWithDebt, "LltvDecreaseWithDebt({}, {})", t.state.config.lltv, config.lltv);
    }
    t.state.config = config;
    Ok(())
}

pub fn set_tier_frozen(ctx: Context<OwnerMarket>, tier: u8, frozen: bool) -> Result<()> {
    let tier = tier_of(tier)?;
    ctx.accounts.market.tiers[tier.index()].state.frozen = frozen;
    Ok(())
}

pub fn set_market_price_config(ctx: Context<OwnerMarket>, cfg: MarketPriceCfg) -> Result<()> {
    let window = ctx.accounts.config.params.twap_window_sec;
    if let Some(field) = prices::invalid_field(&cfg, window) {
        fail!(BadPriceConfig, "BadPriceConfig({field})");
    }
    let m = &mut ctx.accounts.market;
    if lending::has_debt(m) && !prices::allows_with_debt(&m.price_cfg, &cfg) {
        fail!(PriceConfigLocked, "PriceConfigLocked({})", m.id);
    }
    m.price_cfg = cfg;
    Ok(())
}

pub fn set_listed(ctx: Context<OwnerMarket>, listed: bool) -> Result<()> {
    ctx.accounts.market.listed = listed;
    Ok(())
}

pub fn set_lookup_table(ctx: Context<OwnerMarket>, table: Pubkey) -> Result<()> {
    ctx.accounts.market.lookup_table = table;
    Ok(())
}

pub fn tier_of(code: u8) -> Result<Tier> {
    Tier::from_code(code).ok_or_else(|| Fail::with(MvError::InvalidTierConfig, format!("UnknownTier({code})")).into())
}
