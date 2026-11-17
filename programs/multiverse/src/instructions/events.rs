//! Events, markets and their resolution; split, merge and redeem; the SOL/USD reference.

use anchor_lang::prelude::*;

use super::io::{live, load, now, store, Remaining};
use crate::error::{Fail, MvError};
use crate::fail;
use crate::logic::{core, lending, oracle};
use crate::masks;
use crate::state::*;

/// The Pyth receiver program, owner of `PriceUpdateV2` accounts.
pub const PYTH_RECEIVER_ID: Pubkey = Pubkey::from_str_const("rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ");

#[derive(Accounts)]
#[instruction(question: String, outcome_names: Vec<String>, rule: String, deadline_sec: u64, source: String)]
pub struct CreateEvent<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = owner)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init, payer = owner, space = Event::space(&question, &rule, &outcome_names, &source),
        seeds = [EVENT_SEED, &(config.event_count + 1).to_le_bytes()], bump,
    )]
    pub event: Box<Account<'info, Event>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn create_event(
    ctx: Context<CreateEvent>,
    question: String,
    outcome_names: Vec<String>,
    rule: String,
    deadline_sec: u64,
    source: String,
    category: u8,
) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Mint)?;
    oracle::check_event_text(&question, &outcome_names, &rule, &source)?;
    a.config.event_count += 1;
    a.event.set_inner(Event {
        id: a.config.event_count,
        bump: ctx.bumps.event,
        question,
        rule,
        outcome_names,
        deadline_sec,
        proposed_at_sec: 0,
        proposed_outcome: 0,
        proposal_open: false,
        finalized: false,
        outcome: 0,
        proposed_by: ProposedBy::Nobody,
        evidence: String::new(),
        proposal_id: 0,
        proposer: None,
        source,
        category,
        market_ids: Vec::new(),
        live_proposals: Vec::new(),
    });
    Ok(())
}

#[derive(Accounts)]
pub struct CreateMarket<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = owner)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init, payer = owner, space = 8 + Market::INIT_SPACE,
        seeds = [MARKET_SEED, &(config.market_count + 1).to_le_bytes()], bump,
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn new_market(config: &Config, id: u64, bump: u8, events: &[&Event], origin: MarketOrigin, now: u64) -> Result<Market> {
    let outcome_counts = core::check_new_market(events)?;
    let world_count: u8 = outcome_counts.iter().product();
    let tier = |t: lending::Tier| TierBook {
        market: LendMarket::default(),
        state: lending::new_tier_state(config.default_tiers[t.index()].clone()),
        borrowers: 0,
    };
    Ok(Market {
        id,
        bump,
        event_ids: events.iter().map(|e| e.id).collect(),
        outcome_counts,
        world_count,
        possible: masks::root(world_count),
        resolution_count: 0,
        resolved_events: 0,
        halted_events: 0,
        reserves: [0; 2],
        world_supply: [[0; 8]; 2],
        pool_ids: Vec::new(),
        within: [0; 8],
        between: Vec::new(),
        price_cfg: config.default_price,
        tiers: [tier(lending::Tier::Normal), tier(lending::Tier::Safe), tier(lending::Tier::Bold)],
        listed: true,
        origin,
        proposal_id: 0,
        created_at_sec: now,
        root_lp: RootVault::default(),
        seed: None,
        lookup_table: Pubkey::default(),
    })
}

/// Owner: a market on the events passed as remaining accounts (writable, in order).
pub fn create_market<'info>(ctx: Context<'info, CreateMarket<'info>>) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Mint)?;
    let infos = ctx.remaining_accounts;
    let mut events = Vec::with_capacity(infos.len());
    for ai in infos {
        events.push(load::<Event>(ai)?);
    }
    let id = a.config.market_count + 1;
    let refs: Vec<&Event> = events.iter().collect();
    let market = new_market(&a.config, id, ctx.bumps.market, &refs, MarketOrigin::Owner, now()?)?;
    a.config.market_count = id;
    a.market.set_inner(market);
    for (ai, e) in infos.iter().zip(events.iter_mut()) {
        e.market_ids.push(id);
        store(ai, e)?;
    }
    Ok(())
}

#[derive(Accounts)]
pub struct EventAction<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [EVENT_SEED, &event.id.to_le_bytes()], bump = event.bump)]
    pub event: Box<Account<'info, Event>>,
    pub caller: Signer<'info>,
}

fn markets<'a, 'info>(rem: &'a [AccountInfo<'info>]) -> Result<Remaining<'a, 'info>> {
    Remaining::load_with(rem, true)
}

/// The reporter proposes an outcome; the event's markets (remaining accounts, writable) halt.
pub fn report_outcome<'info>(ctx: Context<'info, EventAction<'info>>, outcome: u8, evidence: String) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Oracle)?;
    let caller = a.caller.key();
    if a.config.reporter != Some(caller) {
        fail!(NotReporter, "NotReporter({caller})");
    }
    let mut r = markets(ctx.remaining_accounts)?;
    oracle::report(&a.config, &mut a.event, &mut r.markets, outcome, evidence, now()?)?;
    r.store()
}

/// The owner cancels the open proposal within the dispute window; the markets resume.
pub fn dispute<'info>(ctx: Context<'info, EventAction<'info>>) -> Result<()> {
    let a = &mut *ctx.accounts;
    if a.caller.key() != a.config.owner {
        fail!(NotOwner, "NotOwner({})", a.caller.key());
    }
    let mut r = markets(ctx.remaining_accounts)?;
    oracle::dispute(&a.config, &mut a.event, &mut r.markets, now()?)?;
    r.store()
}

/// Anyone, once the dispute window is over: the outcome becomes final and every market drops the other worlds.
pub fn finalize<'info>(ctx: Context<'info, EventAction<'info>>) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Oracle)?;
    let mut r = markets(ctx.remaining_accounts)?;
    oracle::finalize(&a.config, &mut a.event, &mut r.markets, now()?)?;
    r.store()
}

pub fn admin_resolve<'info>(ctx: Context<'info, EventAction<'info>>, outcome: u8) -> Result<()> {
    let a = &mut *ctx.accounts;
    if a.caller.key() != a.config.owner {
        fail!(NotOwner, "NotOwner({})", a.caller.key());
    }
    let mut r = markets(ctx.remaining_accounts)?;
    oracle::admin_resolve(&a.config, &mut a.event, &mut r.markets, outcome, now()?)?;
    r.store()
}

#[derive(Accounts)]
pub struct Reference<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    pub caller: Signer<'info>,
}

pub fn report_reference(ctx: Context<Reference>, price: u128, observed_at: u64) -> Result<()> {
    let c = &mut ctx.accounts.config;
    live(c, PauseFlag::Oracle)?;
    let caller = ctx.accounts.caller.key();
    if c.reference_config.reporter != Some(caller) {
        fail!(NotReferenceReporter, "NotReferenceReporter({caller})");
    }
    oracle::store_reference(c, price, observed_at, REFERENCE_SOURCE_REPORTER, 0, now()?)?;
    Ok(())
}

#[derive(Accounts)]
pub struct RefreshPyth<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    /// CHECK: owner and address are checked against the reference config; the data is parsed by hand.
    pub price_update: UncheckedAccount<'info>,
}

/// Anyone: copies the configured Pyth SOL/USD update into the reference if it is fresh and tight enough.
pub fn refresh_reference_pyth(ctx: Context<RefreshPyth>) -> Result<()> {
    let c = &mut ctx.accounts.config;
    live(c, PauseFlag::Oracle)?;
    let ai = &ctx.accounts.price_update;
    if ai.owner != &PYTH_RECEIVER_ID || c.reference_config.pyth_account != Some(ai.key()) {
        return Err(Fail::with(MvError::BadPythAccount, format!("BadPythAccount({})", ai.key())).into());
    }
    let (price, observed_at, spread) = {
        let data = ai.try_borrow_data()?;
        oracle::parse_pyth(&data, &c.reference_config.pyth_feed_id)?
    };
    oracle::store_reference(c, price, observed_at, REFERENCE_SOURCE_PYTH, spread, now()?)?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Split, merge, redeem
// ---------------------------------------------------------------------------------------------------------------

#[derive(Accounts)]
pub struct Verse<'info> {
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
    pub owner: Signer<'info>,
}

pub fn split(ctx: Context<Verse>, asset: Asset, from_mask: u8, to_masks: Vec<u8>, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Mint)?;
    core::split(&mut a.market, &mut a.user, &mut a.ledger, asset, from_mask, &to_masks, amount)?;
    Ok(())
}

pub fn merge(ctx: Context<Verse>, asset: Asset, from_masks: Vec<u8>, to_mask: u8, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    core::merge(&mut a.market, &mut a.user, &mut a.ledger, asset, &from_masks, to_mask, amount)?;
    Ok(())
}

pub fn redeem(ctx: Context<Verse>, asset: Asset, mask: u8, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    core::redeem(&mut a.market, &mut a.user, &mut a.ledger, asset, mask, amount)?;
    Ok(())
}
