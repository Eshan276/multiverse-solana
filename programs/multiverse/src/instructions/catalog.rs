//! Proposals and pledges: anyone proposes a market (on existing events, or with a new event the owner reviews),
//! anyone pledges SOL or USDC toward its goal, and once the pledges reach it anyone opens the market in a few
//! transactions (`open_market_proposal` / `open_event_proposal`, then `open_pools` per pool). The pledgers then own
//! the market's starting liquidity (the seed vault) and take their unused part back.
//!
//! A proposal holds its bond and opening reserve as lamports. The opener pays the new accounts' rent and the reserve
//! pays it back; what the reserve did not spend goes back to the proposer at the end. Ended proposals settle lazily
//! (`settle_proposal`, anyone).

use anchor_lang::prelude::*;
use anchor_lang::system_program;
use anchor_lang::AccountsClose;

use super::events::new_market;
use super::io::{live, load, now, store, Remaining};
use anchor_lang::AccountDeserialize;
use crate::error::{Fail, MvError};
use crate::fail;
use crate::logic::catalog::{self, to_fail};
use crate::logic::oracle;
use crate::logic::pools::{self, PoolSet};
use crate::state::*;

// ---------------------------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------------------------

/// The events, markets and pools among the remaining accounts (events writable where they change).
struct Loaded<'a, 'info> {
    events: Vec<Event>,
    event_infos: Vec<&'a AccountInfo<'info>>,
    markets: Vec<Market>,
    pools: PoolSet,
}

/// Kept out of line so each account's temporary gets its own stack frame.
#[inline(never)]
fn push_loaded<T: AccountDeserialize + anchor_lang::Discriminator>(into: &mut Vec<T>, ai: &AccountInfo) -> Result<()> {
    into.push(load::<T>(ai)?);
    Ok(())
}

#[inline(never)]
fn load_all<'a, 'info>(rem: &'a [AccountInfo<'info>]) -> Result<Loaded<'a, 'info>> {
    let mut events = Vec::new();
    let mut event_infos = Vec::new();
    let mut markets = Vec::new();
    let mut pools = Vec::new();
    let mut seen: Vec<&Pubkey> = Vec::with_capacity(rem.len());
    for ai in rem {
        if seen.contains(&ai.key) {
            return Err(Fail::with(MvError::WrongAccount, format!("Duplicate({})", ai.key)).into());
        }
        seen.push(ai.key);
        if super::io::is::<Event>(ai) {
            push_loaded(&mut events, ai)?;
            event_infos.push(ai);
        } else if super::io::is::<Market>(ai) {
            push_loaded(&mut markets, ai)?;
        } else if super::io::is::<Pool>(ai) {
            push_loaded(&mut pools, ai)?;
        }
    }
    Ok(Loaded {
        events,
        event_infos,
        markets,
        pools: PoolSet::new(pools),
    })
}

impl Loaded<'_, '_> {
    /// Every event of `ids` must be loaded.
    fn require(&self, ids: &[u64]) -> Result<()> {
        for id in ids {
            if !self.events.iter().any(|e| e.id == *id) {
                fail!(UnknownEvent, "UnknownEvent({id})");
            }
        }
        Ok(())
    }

    fn event_mut(&mut self, id: u64) -> Option<&mut Event> {
        self.events.iter_mut().find(|e| e.id == id)
    }

    fn store_events(&self, ids: &[u64]) -> Result<()> {
        for (e, ai) in self.events.iter().zip(&self.event_infos) {
            if ids.contains(&e.id) {
                store(ai, e)?;
            }
        }
        Ok(())
    }
}

fn check(r: catalog::Check<impl Sized>) -> Result<()> {
    r.map(|_| ()).map_err(|e| to_fail(e).into())
}

fn move_lamports(from: &AccountInfo, to: &AccountInfo, amount: u64) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let left = from
        .lamports()
        .checked_sub(amount)
        .ok_or_else(|| Fail::new(MvError::ArithmeticUnderflow))?;
    **from.try_borrow_mut_lamports()? = left;
    **to.try_borrow_mut_lamports()? = to
        .lamports()
        .checked_add(amount)
        .ok_or_else(|| Fail::new(MvError::ArithmeticOverflow))?;
    Ok(())
}

fn hold_lamports<'info>(system: &Program<'info, System>, from: &Signer<'info>, to: AccountInfo<'info>, amount: u64) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    system_program::transfer(
        CpiContext::new(
            system.key(),
            system_program::Transfer {
                from: from.to_account_info(),
                to,
            },
        ),
        amount,
    )
}

/// Pays the opener back the rent of the accounts it created, from the reserve.
fn reimburse(p: &mut Proposal, proposal: &AccountInfo, payer: &AccountInfo, created: &[&AccountInfo]) -> Result<()> {
    let rent = Rent::get()?;
    let cost: u64 = created.iter().map(|ai| rent.minimum_balance(ai.data_len())).sum();
    let paid = cost.min(p.reserve);
    p.reserve -= paid;
    move_lamports(proposal, payer, paid)
}

/// The index a live proposal holds: its event set's or its question's.
pub fn index_address(p: &Proposal) -> Pubkey {
    let seeds: [&[u8]; 2] = match p.kind {
        ProposalKind::Market => [SET_SEED, &set_seed(&p.events())],
        ProposalKind::NewEvent => [QUESTION_SEED, &question_hash(&p.question)],
    };
    Pubkey::find_program_address(&seeds, &crate::ID).0
}

fn check_index(p: &Proposal, index: &AccountInfo) -> Result<()> {
    if index.key() != index_address(p) {
        fail!(WrongAccount, "WrongAccount({})", index.key());
    }
    Ok(())
}

/// What only a live proposal holds: the index, the events' live lists, the proposer's live count.
fn release(p: &Proposal, index: &mut ProposalIndex, l: &mut Loaded, user: &mut UserAccount) -> Result<()> {
    if index.proposal_id == p.id {
        index.proposal_id = 0;
    }
    if p.kind == ProposalKind::Market {
        let ids = p.events();
        l.require(&ids)?;
        for id in &ids {
            if let Some(e) = l.event_mut(*id) {
                e.live_proposals.retain(|x| *x != p.id);
            }
        }
        l.store_events(&ids)?;
    }
    user.live_proposals = user.live_proposals.saturating_sub(1);
    Ok(())
}

/// The bond to the config account (forfeited) or back to the proposer, and the reserve back to the proposer.
fn pay_back(p: &mut Proposal, proposal: &AccountInfo, proposer: &AccountInfo, config: &AccountInfo, forfeit: bool) -> Result<()> {
    let (bond, reserve) = (p.bond, p.reserve);
    p.bond = 0;
    p.reserve = 0;
    if forfeit {
        move_lamports(proposal, config, bond)?;
        move_lamports(proposal, proposer, reserve)
    } else {
        move_lamports(proposal, proposer, bond + reserve)
    }
}

fn assert_live(config: &Config, p: &Proposal, events: &[Event], now: u64) -> Result<()> {
    let (status, _) = catalog::effective_status(config, p, events, now);
    if !status.is_live() {
        fail!(ProposalClosed, "ProposalClosed({}, {})", p.id, status.name());
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Proposing
// ---------------------------------------------------------------------------------------------------------------

#[derive(Accounts)]
#[instruction(question: String, outcome_names: Vec<String>, rule: String, source: String)]
pub struct ProposeEvent<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init, payer = proposer, space = Proposal::space(&question, &outcome_names, &rule, &source),
        seeds = [PROPOSAL_SEED, &(config.proposal_count + 1).to_le_bytes()], bump,
    )]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(
        init_if_needed, payer = proposer, space = 8 + ProposalIndex::INIT_SPACE,
        seeds = [QUESTION_SEED, &question_hash(&question)], bump,
    )]
    pub index: Box<Account<'info, ProposalIndex>>,
    #[account(mut, seeds = [USER_SEED, proposer.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(mut)]
    pub proposer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// A new binary event and its market, for the owner to review. The proposer pays `bond_new_event` plus the opening
/// reserve of two worlds. Remaining accounts: the anchor markets and their pools (the goal is priced now).
#[allow(clippy::too_many_arguments)]
pub fn propose_event<'info>(
    ctx: Context<'info, ProposeEvent<'info>>,
    question: String,
    outcome_names: Vec<String>,
    rule: String,
    source: String,
    deadline_sec: u64,
    category: u8,
    terms: OpeningTerms,
) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Pledge)?;
    oracle::check_event_text(&question, &outcome_names, &rule, &source)?;
    catalog::check_meta(&source, category)?;
    let now = now()?;
    let params = a.config.market_params.clone();
    check(catalog::check_terms(&terms, &params))?;
    check(catalog::check_deadline(deadline_sec, &params, now))?;
    if a.index.proposal_id != 0 {
        fail!(ProposalExists, "ProposalExists({})", a.index.proposal_id);
    }
    if a.user.live_proposals >= params.max_active_per_account {
        fail!(TooManyActiveProposals, "TooManyActiveProposals({})", params.max_active_per_account);
    }
    let l = load_all(ctx.remaining_accounts)?;
    let priced = catalog::price_new_event(&a.config, &terms, &l.markets, &l.pools, now).map_err(to_fail)?;
    let (bond, reserve) = (params.bond_new_event, params.reserve_for(2));
    hold_lamports(&a.system_program, &a.proposer, a.proposal.to_account_info(), bond + reserve)?;
    let id = a.config.proposal_count + 1;
    a.config.proposal_count = id;
    a.proposal.set_inner(Proposal {
        id,
        bump: ctx.bumps.proposal,
        kind: ProposalKind::NewEvent,
        status: ProposalStatus::Review,
        void_reason: VoidReason::None,
        proposer: a.proposer.key(),
        event_ids: [0; 3],
        world_count: 2,
        category,
        terms,
        goal: priced.goal,
        ideal_sol: priced.ideal_sol,
        ideal_usdc: priced.ideal_usdc,
        s_hint: priced.s_ref,
        beta: u128::from(params.beta_bps) * catalog::BPS_WAD,
        seed_lock_sec: params.seed_lock_sec,
        created_at_sec: now,
        approved_at_sec: 0,
        expires_at_sec: 0,
        open_not_before_sec: 0,
        deadline_sec,
        escrow_sol: 0,
        escrow_usdc: 0,
        pledgers: 0,
        unused_open: 0,
        bond,
        reserve,
        open: OpenRecord::default(),
        pending: Vec::new(),
        question,
        outcome_names,
        rule,
        source,
    });
    a.index.bump = ctx.bumps.index;
    a.index.proposal_id = id;
    a.user.live_proposals += 1;
    Ok(())
}

#[derive(Accounts)]
#[instruction(event_ids: Vec<u64>)]
pub struct ProposeMarket<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init, payer = proposer, space = Proposal::space("", &[], "", ""),
        seeds = [PROPOSAL_SEED, &(config.proposal_count + 1).to_le_bytes()], bump,
    )]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(
        init_if_needed, payer = proposer, space = 8 + ProposalIndex::INIT_SPACE,
        seeds = [SET_SEED, &set_seed(&event_ids)], bump,
    )]
    pub index: Box<Account<'info, ProposalIndex>>,
    #[account(mut, seeds = [USER_SEED, proposer.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(mut)]
    pub proposer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// A market on 1 to 3 open events, pledging right away. The proposer pays `bond_market` plus the opening reserve.
/// Remaining accounts: the events (writable), every market of one of them, the anchor and reference markets and
/// their pools.
pub fn propose_market<'info>(ctx: Context<'info, ProposeMarket<'info>>, event_ids: Vec<u64>) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Pledge)?;
    let now = now()?;
    let mut l = load_all(ctx.remaining_accounts)?;
    let plan = catalog::check_market(
        &a.config,
        &event_ids,
        &l.events,
        &l.markets,
        &l.pools,
        Some(a.user.live_proposals),
        now,
    )
    .map_err(to_fail)?;
    if a.index.proposal_id != 0 {
        fail!(ProposalExists, "ProposalExists({})", a.index.proposal_id);
    }
    let params = a.config.market_params.clone();
    let (bond, reserve) = (params.bond_market, params.reserve_for(plan.world_count));
    hold_lamports(&a.system_program, &a.proposer, a.proposal.to_account_info(), bond + reserve)?;
    let id = a.config.proposal_count + 1;
    a.config.proposal_count = id;
    let priced = plan.priced;
    a.proposal.set_inner(Proposal {
        id,
        bump: ctx.bumps.proposal,
        kind: ProposalKind::Market,
        status: ProposalStatus::Pledging,
        void_reason: VoidReason::None,
        proposer: a.proposer.key(),
        event_ids: plan.key,
        world_count: plan.world_count,
        category: 0,
        terms: OpeningTerms::default(),
        goal: priced.goal,
        ideal_sol: priced.ideal_sol,
        ideal_usdc: priced.ideal_usdc,
        s_hint: priced.s_ref,
        beta: u128::from(params.beta_bps) * catalog::BPS_WAD,
        seed_lock_sec: params.seed_lock_sec,
        created_at_sec: now,
        approved_at_sec: now,
        expires_at_sec: plan.expires_at_sec,
        open_not_before_sec: 0,
        deadline_sec: plan.deadline_sec,
        escrow_sol: 0,
        escrow_usdc: 0,
        pledgers: 0,
        unused_open: 0,
        bond,
        reserve,
        open: OpenRecord::default(),
        pending: Vec::new(),
        question: String::new(),
        outcome_names: Vec::new(),
        rule: String::new(),
        source: String::new(),
    });
    a.index.bump = ctx.bumps.index;
    a.index.proposal_id = id;
    a.user.live_proposals += 1;
    let ids: Vec<u64> = plan.key.iter().copied().filter(|x| *x != 0).collect();
    for id_e in &ids {
        if let Some(e) = l.event_mut(*id_e) {
            e.live_proposals.push(id);
        }
    }
    l.store_events(&ids)
}

/// A proposal's end: the proposal, its index, the proposer's record and wallet (bond and reserve go back there).
#[derive(Accounts)]
pub struct ProposalEnd<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(mut)]
    pub index: Box<Account<'info, ProposalIndex>>,
    #[account(mut, seeds = [USER_SEED, proposal.proposer.as_ref()], bump = proposer_user.bump)]
    pub proposer_user: Box<Account<'info, UserAccount>>,
    /// CHECK: the proposer's wallet, checked against the proposal.
    #[account(mut, address = proposal.proposer)]
    pub proposer: UncheckedAccount<'info>,
    pub caller: Signer<'info>,
}

fn end<'info>(
    ctx: Context<'info, ProposalEnd<'info>>,
    status: ProposalStatus,
    reason: VoidReason,
    forfeit: bool,
) -> Result<()> {
    let a = &mut *ctx.accounts;
    check_index(&a.proposal, &a.index.to_account_info())?;
    let mut l = load_all(ctx.remaining_accounts)?;
    let p = &mut a.proposal;
    p.status = status;
    p.void_reason = reason;
    let proposal_info = p.to_account_info();
    pay_back(p, &proposal_info, &a.proposer.to_account_info(), &a.config.to_account_info(), forfeit)?;
    release(p, &mut a.index, &mut l, &mut a.proposer_user)
}

/// The proposer withdraws a live proposal nobody has pledged to. A market proposal's bond is forfeited; a new
/// event's comes back. The reserve comes back. Remaining accounts: a market proposal's events (writable).
pub fn cancel_proposal<'info>(ctx: Context<'info, ProposalEnd<'info>>) -> Result<()> {
    let a = &ctx.accounts;
    let p = &a.proposal;
    if a.caller.key() != p.proposer {
        fail!(NotProposer, "NotProposer({})", p.id);
    }
    let l = load_all(ctx.remaining_accounts)?;
    assert_live(&a.config, p, &l.events, now()?)?;
    if p.escrow_sol > 0 || p.escrow_usdc > 0 {
        fail!(HasPledges, "HasPledges({})", p.id);
    }
    let forfeit = p.kind == ProposalKind::Market;
    end(ctx, ProposalStatus::Cancelled, VoidReason::None, forfeit)
}

/// Owner: rejects a new event's proposal; the bond is forfeited if asked, the reserve comes back.
pub fn reject_proposal<'info>(ctx: Context<'info, ProposalEnd<'info>>, forfeit_bond: bool) -> Result<()> {
    let a = &ctx.accounts;
    if a.caller.key() != a.config.owner {
        fail!(NotOwner, "NotOwner({})", a.caller.key());
    }
    let p = &a.proposal;
    if p.kind != ProposalKind::NewEvent {
        fail!(WrongTarget, "WrongKind({})", p.id);
    }
    assert_live(&a.config, p, &[], now()?)?;
    end(ctx, ProposalStatus::Rejected, VoidReason::None, forfeit_bond)
}

/// Anyone, never paused: applies an ended proposal's status (expired, void) once, paying the bond and reserve
/// per the outcome. Remaining accounts: a market proposal's events (writable). A no-op while the proposal lives.
pub fn settle_proposal<'info>(ctx: Context<'info, ProposalEnd<'info>>) -> Result<()> {
    let a = &ctx.accounts;
    let l = load_all(ctx.remaining_accounts)?;
    if a.proposal.kind == ProposalKind::Market {
        l.require(&a.proposal.events())?;
    }
    let (status, reason) = catalog::effective_status(&a.config, &a.proposal, &l.events, now()?);
    if !status.is_terminal() || a.proposal.status == status {
        return Ok(());
    }
    let forfeit = catalog::forfeits(&a.config, &a.proposal, status, reason);
    drop(l);
    end(ctx, status, reason, forfeit)
}

#[derive(Accounts)]
pub struct ApproveProposal<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = owner)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    /// CHECK: the proposer's wallet, checked against the proposal; the bond comes back to it.
    #[account(mut, address = proposal.proposer)]
    pub proposer: UncheckedAccount<'info>,
    pub owner: Signer<'info>,
}

/// Owner: approves a new event's proposal (pledging opens; the bond comes back), or re-terms a pledging one.
/// New terms are priced now: remaining accounts are the anchor markets and their pools.
pub fn approve_proposal<'info>(ctx: Context<'info, ApproveProposal<'info>>, terms: Option<OpeningTerms>) -> Result<()> {
    let a = &mut *ctx.accounts;
    let now = now()?;
    let pid = a.proposal.id;
    if a.proposal.kind != ProposalKind::NewEvent {
        fail!(WrongTarget, "WrongKind({pid})");
    }
    let (status, _) = catalog::effective_status(&a.config, &a.proposal, &[], now);
    let re_term = status == ProposalStatus::Pledging && terms.is_some();
    if status != ProposalStatus::Review && !re_term {
        fail!(ProposalClosed, "ProposalClosed({pid}, {})", status.name());
    }
    let params = a.config.market_params.clone();
    let new_terms = terms.unwrap_or(a.proposal.terms);
    check(catalog::check_terms(&new_terms, &params))?;
    check(catalog::check_deadline(a.proposal.deadline_sec, &params, now))?;
    if new_terms != a.proposal.terms {
        let l = load_all(ctx.remaining_accounts)?;
        let priced = catalog::price_new_event(&a.config, &new_terms, &l.markets, &l.pools, now).map_err(to_fail)?;
        let p = &mut a.proposal;
        p.terms = new_terms;
        p.goal = priced.goal;
        p.ideal_sol = priced.ideal_sol;
        p.ideal_usdc = priced.ideal_usdc;
        p.s_hint = priced.s_ref;
        p.open_not_before_sec = now.saturating_add(params.notice_sec);
    }
    let p = &mut a.proposal;
    if status == ProposalStatus::Review {
        p.status = ProposalStatus::Pledging;
        p.approved_at_sec = now;
        p.expires_at_sec = now
            .saturating_add(params.proposal_ttl_sec)
            .min(p.deadline_sec.saturating_sub(params.min_market_life_sec));
    }
    let bond = p.bond;
    p.bond = 0;
    let info = p.to_account_info();
    move_lamports(&info, &a.proposer.to_account_info(), bond)
}

#[derive(Accounts)]
pub struct TopUpProposal<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(mut)]
    pub payer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// Anyone adds lamports to a live proposal's opening reserve.
pub fn top_up_proposal(ctx: Context<TopUpProposal>, lamports: u64) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Pledge)?;
    if !a.proposal.status.is_live() {
        fail!(ProposalClosed, "ProposalClosed({}, {})", a.proposal.id, a.proposal.status.name());
    }
    if lamports == 0 {
        fail!(ZeroAmount);
    }
    hold_lamports(&a.system_program, &a.payer, a.proposal.to_account_info(), lamports)?;
    a.proposal.reserve += lamports;
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Pledges
// ---------------------------------------------------------------------------------------------------------------

#[derive(Accounts)]
pub struct PledgeIn<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(
        init_if_needed, payer = owner, space = 8 + Pledge::INIT_SPACE,
        seeds = [PLEDGE_SEED, &proposal.id.to_le_bytes(), owner.key().as_ref()], bump,
    )]
    pub pledge: Box<Account<'info, Pledge>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// Escrows `amount` of `asset` from the internal balance toward a live proposal's goal. Remaining accounts: a market
/// proposal's events.
pub fn pledge<'info>(ctx: Context<'info, PledgeIn<'info>>, asset: Asset, amount: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Pledge)?;
    if amount == 0 {
        fail!(ZeroAmount);
    }
    let l = load_all(ctx.remaining_accounts)?;
    if a.proposal.kind == ProposalKind::Market {
        l.require(&a.proposal.events())?;
    }
    assert_live(&a.config, &a.proposal, &l.events, now()?)?;
    let params = &a.config.market_params;
    if a.pledge.owner == Pubkey::default() {
        let min = match asset {
            Asset::Sol => params.min_pledge_sol,
            Asset::Usdc => params.min_pledge_usdc,
        };
        if amount < min {
            fail!(PledgeTooSmall, "PledgeTooSmall({amount}, {min})");
        }
        if a.user.pledges >= params.max_pledges_per_account {
            fail!(TooManyPledges, "TooManyPledges({})", params.max_pledges_per_account);
        }
        a.user.pledges += 1;
        a.proposal.pledgers += 1;
        a.pledge.set_inner(Pledge {
            proposal_id: a.proposal.id,
            owner: a.owner.key(),
            bump: ctx.bumps.pledge,
            sol: 0,
            usdc: 0,
            withdrawn_shares: 0,
            unused_paid: false,
        });
    }
    a.user.real_debit(asset, amount)?;
    catalog::add_pledge(&mut a.proposal, &mut a.pledge, asset, amount)?;
    Ok(())
}

#[derive(Accounts)]
pub struct PledgeOut<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(
        mut, has_one = owner, constraint = pledge.proposal_id == proposal.id,
        seeds = [PLEDGE_SEED, &proposal.id.to_le_bytes(), owner.key().as_ref()], bump = pledge.bump,
    )]
    pub pledge: Box<Account<'info, Pledge>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(mut)]
    pub owner: Signer<'info>,
}

fn drop_pledge<'info>(a: &mut PledgeOut<'info>) -> Result<()> {
    a.proposal.pledgers = a.proposal.pledgers.saturating_sub(1);
    a.user.pledges = a.user.pledges.saturating_sub(1);
    a.pledge.close(a.owner.to_account_info())
}

/// Takes back `sol` and `usdc` (None = all of that asset) into the internal balance while the proposal has not
/// opened; once it ended without opening, the whole pledge comes back. Remaining accounts: a market proposal's
/// events.
pub fn withdraw_pledge<'info>(ctx: Context<'info, PledgeOut<'info>>, sol: Option<u128>, usdc: Option<u128>) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    let p = &a.proposal;
    if matches!(p.status, ProposalStatus::Opened | ProposalStatus::Opening) {
        fail!(AlreadyOpen, "AlreadyOpen({}, {})", p.id, p.open.market_id);
    }
    let l = load_all(ctx.remaining_accounts)?;
    if p.kind == ProposalKind::Market {
        l.require(&p.events())?;
    }
    let (status, _) = catalog::effective_status(&a.config, p, &l.events, now()?);
    let pledge = &a.pledge;
    let (take_sol, take_usdc) = if status.is_terminal() {
        (pledge.sol, pledge.usdc)
    } else {
        let take_sol = sol.unwrap_or(pledge.sol);
        let take_usdc = usdc.unwrap_or(pledge.usdc);
        if take_sol == 0 && take_usdc == 0 {
            fail!(ZeroAmount);
        }
        let params = &a.config.market_params;
        let legs = [
            ("sol", pledge.sol, take_sol, params.min_pledge_sol),
            ("usdc", pledge.usdc, take_usdc, params.min_pledge_usdc),
        ];
        for (asset, have, want, _) in legs {
            if want > have {
                fail!(InsufficientPledge, "InsufficientPledge({asset}, {have}, {want})");
            }
        }
        for (_, have, want, min) in legs {
            let rest = have - want;
            if rest > 0 && rest < min {
                fail!(PledgeTooSmall, "PledgeTooSmall({rest}, {min})");
            }
        }
        (take_sol, take_usdc)
    };
    a.pledge.sol -= take_sol;
    a.pledge.usdc -= take_usdc;
    a.proposal.escrow_sol = a.proposal.escrow_sol.saturating_sub(take_sol);
    a.proposal.escrow_usdc = a.proposal.escrow_usdc.saturating_sub(take_usdc);
    a.user.real_credit(Asset::Sol, take_sol)?;
    a.user.real_credit(Asset::Usdc, take_usdc)?;
    if a.pledge.sol == 0 && a.pledge.usdc == 0 {
        drop_pledge(a)?;
    }
    Ok(())
}

/// After the opening: the pledge's unused part back into the internal balance (once).
pub fn claim_unused(ctx: Context<PledgeOut>) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    if a.proposal.status != ProposalStatus::Opened {
        fail!(NotOpen, "NotOpen({})", a.proposal.id);
    }
    let (sol, usdc) = catalog::claim_unused(&mut a.proposal, &mut a.pledge);
    a.user.real_credit(Asset::Sol, sol)?;
    a.user.real_credit(Asset::Usdc, usdc)?;
    if catalog::pledge_done(&a.proposal, &a.pledge) {
        drop_pledge(a)?;
    }
    Ok(())
}

#[derive(Accounts)]
pub struct SeedWithdraw<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(
        mut, has_one = owner, constraint = pledge.proposal_id == proposal.id,
        seeds = [PLEDGE_SEED, &proposal.id.to_le_bytes(), owner.key().as_ref()], bump = pledge.bump,
    )]
    pub pledge: Box<Account<'info, Pledge>>,
    #[account(
        mut, constraint = market.id == proposal.open.market_id,
        seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump,
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, has_one = owner, constraint = ledger.market_id == market.id,
        seeds = [LEDGER_SEED, &market.id.to_le_bytes(), owner.key().as_ref()], bump = ledger.bump,
    )]
    pub ledger: Box<Account<'info, Ledger>>,
    #[account(mut)]
    pub owner: Signer<'info>,
}

/// Withdraws `shares` (None = all) of the pledge's seed claim once the lock ends (or one world is left): real SOL
/// and USDC where every live world agrees, world tokens for the rest. The unused part, when still due, comes with
/// it. Remaining accounts: the market's pools (writable).
pub fn seed_withdraw<'info>(
    ctx: Context<'info, SeedWithdraw<'info>>,
    shares: Option<u128>,
    min_sol_out: Vec<u128>,
    min_usdc_out: Vec<u128>,
) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    let now = now()?;
    let pid = a.proposal.id;
    if a.proposal.status != ProposalStatus::Opened {
        fail!(NotOpen, "NotOpen({pid})");
    }
    let unlock = a.market.seed.as_ref().map_or(0, |v| v.unlock_at_sec);
    if now < unlock && !crate::masks::is_single_world(a.market.possible) {
        fail!(SeedLocked, "SeedLocked({pid}, {unlock})");
    }
    let have = catalog::shares_left(&a.proposal, &a.pledge);
    let shares = shares.unwrap_or(have);
    if shares == 0 {
        fail!(ZeroAmount);
    }
    if shares > have {
        fail!(InsufficientBalance, "InsufficientBalance({}, {have}, {shares})", a.owner.key());
    }
    let mut rem = Remaining::load(ctx.remaining_accounts)?;
    rem.pools.require_all(&a.market)?;
    if let Some((w, max)) = catalog::depth_floor(&a.config, &a.market, &rem.pools, have, now) {
        if shares > max {
            fail!(SeedDepthFloor, "SeedDepthFloor({w}, {max})");
        }
    }
    let (sol, usdc) = catalog::claim_unused(&mut a.proposal, &mut a.pledge);
    a.user.real_credit(Asset::Sol, sol)?;
    a.user.real_credit(Asset::Usdc, usdc)?;
    let (sol_out, usdc_out) = catalog::seed_withdraw(
        &mut a.market,
        &mut rem.pools,
        &mut a.user,
        &mut a.ledger,
        shares,
        &min_sol_out,
        &min_usdc_out,
    )?;
    a.pledge.withdrawn_shares += shares;
    rem.store()?;
    msg!("SeedWithdrawn({}, {}, {}, {})", pid, shares, sol_out, usdc_out);
    if catalog::pledge_done(&a.proposal, &a.pledge) {
        a.proposal.pledgers = a.proposal.pledgers.saturating_sub(1);
        a.user.pledges = a.user.pledges.saturating_sub(1);
        a.pledge.close(a.owner.to_account_info())?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Opening
// ---------------------------------------------------------------------------------------------------------------

/// Books the opening into the new market: custody, the seed vault, the proposal's record and pending pools.
#[inline(never)]
fn init_market(
    acc: &mut Account<Market>,
    config: &Config,
    id: u64,
    bump: u8,
    events: &[&Event],
    now: u64,
) -> Result<()> {
    acc.set_inner(new_market(config, id, bump, events, MarketOrigin::Pledged, now)?);
    Ok(())
}

#[inline(never)]
fn plan_open(
    config: &Config,
    p: &Proposal,
    events: &[Event],
    markets: &[Market],
    pools: &PoolSet,
    now: u64,
) -> Result<Box<catalog::OpenPlan>> {
    Ok(Box::new(catalog::open_check(config, p, events, markets, pools, now).map_err(to_fail)?))
}

#[inline(never)]
fn begin_open(config: &mut Config, p: &mut Proposal, market: &mut Market, plan: &catalog::OpenPlan, now: u64) -> Result<()> {
    let (items, idle, pools) = catalog::custody_of(p.world_count, &plan.plan);
    let (used_sol, used_usdc) = (plan.plan.used_wnear, plan.plan.used_usdc);
    catalog::book_custody(market, &items, used_sol, used_usdc)?;
    let totals = multiverse_math::seed::OpenTotals {
        pledged_wnear: p.escrow_sol,
        pledged_usdc: p.escrow_usdc,
        used_wnear: used_sol,
        used_usdc,
        s: plan.s_ref,
    };
    let shares = totals.total_shares();
    market.proposal_id = p.id;
    market.listed = false;
    market.seed = Some(SeedVault {
        proposal_id: p.id,
        supply: shares,
        unlock_at_sec: now.saturating_add(p.seed_lock_sec),
        idle,
    });
    config.market_count = market.id;
    p.open = OpenRecord {
        market_id: market.id,
        opened_at_sec: now,
        s_ref: plan.s_ref,
        pledged_sol: p.escrow_sol,
        pledged_usdc: p.escrow_usdc,
        used_sol,
        used_usdc,
        shares,
    };
    p.escrow_sol -= used_sol;
    p.escrow_usdc -= used_usdc;
    p.status = ProposalStatus::Opening;
    p.pending = pools;
    Ok(())
}

#[derive(Accounts)]
pub struct OpenMarketProposal<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(
        init, payer = payer, space = 8 + Market::INIT_SPACE,
        seeds = [MARKET_SEED, &(config.market_count + 1).to_le_bytes()], bump,
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(mut)]
    pub index: Box<Account<'info, ProposalIndex>>,
    #[account(mut)]
    pub payer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// Anyone: opens a market proposal whose pledges reached the goal: the market and its seeding. Then `open_pools`
/// until every pool exists. Remaining accounts: the events (writable), every market of one of them, the anchor
/// and reference markets and their pools.
pub fn open_market_proposal<'info>(ctx: Context<'info, OpenMarketProposal<'info>>) -> Result<()> {
    let a = &mut *ctx.accounts;
    if a.proposal.kind != ProposalKind::Market {
        fail!(WrongTarget, "WrongKind({})", a.proposal.id);
    }
    check_index(&a.proposal, &a.index.to_account_info())?;
    let now = now()?;
    let mut l = load_all(ctx.remaining_accounts)?;
    let ids = a.proposal.events();
    l.require(&ids)?;
    let plan = plan_open(&a.config, &a.proposal, &l.events, &l.markets, &l.pools, now)?;
    let id = a.config.market_count + 1;
    let refs: Vec<&Event> = ids.iter().filter_map(|i| l.events.iter().find(|e| e.id == *i)).collect();
    init_market(&mut a.market, &a.config, id, ctx.bumps.market, &refs, now)?;
    begin_open(&mut a.config, &mut a.proposal, &mut a.market, &plan, now)?;
    let pid = a.proposal.id;
    for e in &ids {
        if let Some(ev) = l.event_mut(*e) {
            ev.market_ids.push(id);
            ev.live_proposals.retain(|x| *x != pid);
        }
    }
    l.store_events(&ids)?;
    if a.index.proposal_id == pid {
        a.index.proposal_id = 0;
    }
    let info = a.proposal.to_account_info();
    reimburse(&mut a.proposal, &info, &a.payer.to_account_info(), &[&a.market.to_account_info()])
}

/// The new event of an opening, from the proposal's texts.
#[inline(never)]
fn init_event(acc: &mut Account<Event>, p: &Proposal, id: u64, bump: u8) {
    acc.set_inner(Event {
        id,
        bump,
        question: p.question.clone(),
        rule: p.rule.clone(),
        outcome_names: p.outcome_names.clone(),
        deadline_sec: p.deadline_sec,
        proposed_at_sec: 0,
        proposed_outcome: 0,
        proposal_open: false,
        finalized: false,
        outcome: 0,
        proposed_by: ProposedBy::Nobody,
        evidence: String::new(),
        proposal_id: p.id,
        proposer: Some(p.proposer),
        source: p.source.clone(),
        category: p.category,
        market_ids: Vec::new(),
        live_proposals: Vec::new(),
    });
}

#[derive(Accounts)]
pub struct OpenEventProposal<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(
        init, payer = payer,
        space = Event::space(&proposal.question, &proposal.rule, &proposal.outcome_names, &proposal.source),
        seeds = [EVENT_SEED, &(config.event_count + 1).to_le_bytes()], bump,
    )]
    pub event: Box<Account<'info, Event>>,
    #[account(
        init, payer = payer, space = 8 + Market::INIT_SPACE,
        seeds = [MARKET_SEED, &(config.market_count + 1).to_le_bytes()], bump,
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(mut)]
    pub index: Box<Account<'info, ProposalIndex>>,
    #[account(mut)]
    pub payer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// Anyone: opens an approved new event's proposal whose pledges reached the goal: the event, its market and the
/// seeding. Then `open_pools`. Remaining accounts: the anchor markets and their pools.
pub fn open_event_proposal<'info>(ctx: Context<'info, OpenEventProposal<'info>>) -> Result<()> {
    let a = &mut *ctx.accounts;
    if a.proposal.kind != ProposalKind::NewEvent {
        fail!(WrongTarget, "WrongKind({})", a.proposal.id);
    }
    check_index(&a.proposal, &a.index.to_account_info())?;
    let now = now()?;
    let l = load_all(ctx.remaining_accounts)?;
    let plan = plan_open(&a.config, &a.proposal, &[], &l.markets, &l.pools, now)?;
    let eid = a.config.event_count + 1;
    a.config.event_count = eid;
    init_event(&mut a.event, &a.proposal, eid, ctx.bumps.event);
    let id = a.config.market_count + 1;
    init_market(&mut a.market, &a.config, id, ctx.bumps.market, &[&a.event], now)?;
    begin_open(&mut a.config, &mut a.proposal, &mut a.market, &plan, now)?;
    a.event.market_ids.push(id);
    a.proposal.event_ids = [eid, 0, 0];
    if a.index.proposal_id == a.proposal.id {
        a.index.proposal_id = 0;
    }
    let info = a.proposal.to_account_info();
    reimburse(
        &mut a.proposal,
        &info,
        &a.payer.to_account_info(),
        &[&a.event.to_account_info(), &a.market.to_account_info()],
    )
}

#[derive(Accounts)]
pub struct OpenPools<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PROPOSAL_SEED, &proposal.id.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, Proposal>>,
    #[account(
        mut, constraint = market.id == proposal.open.market_id,
        seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump,
    )]
    pub market: Box<Account<'info, Market>>,
    #[account(
        init, payer = payer, space = 8 + Pool::INIT_SPACE,
        seeds = [POOL_SEED, &(config.pool_count + 1).to_le_bytes()], bump,
    )]
    pub pool: Box<Account<'info, Pool>>,
    #[account(mut, seeds = [USER_SEED, proposal.proposer.as_ref()], bump = proposer_user.bump)]
    pub proposer_user: Box<Account<'info, UserAccount>>,
    /// CHECK: the proposer's wallet, checked against the proposal; what the reserve did not spend comes back to it.
    #[account(mut, address = proposal.proposer)]
    pub proposer: UncheckedAccount<'info>,
    #[account(mut)]
    pub payer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// Anyone: creates the opening's next planned pool, seeded from custody as the seed vault's position. The last one
/// lists the market and finishes the opening: the bond and the unspent reserve go back to the proposer.
pub fn open_pools(ctx: Context<OpenPools>) -> Result<()> {
    let a = &mut *ctx.accounts;
    let pid = a.proposal.id;
    if a.proposal.status != ProposalStatus::Opening || a.proposal.pending.is_empty() {
        fail!(NotOpen, "NotOpening({pid})");
    }
    let plan = a.proposal.pending.remove(0);
    let now = now()?;
    let id = a.config.pool_count + 1;
    let kind = pools::admit_pair(&a.market, plan.kind)?;
    let mut pool = Pool {
        id,
        bump: ctx.bumps.pool,
        market_id: a.market.id,
        kind,
        amm: AmmState::default(),
        flow_volumes: [0; multiverse_math::flow::WINDOW],
        flow_count: 0,
        twap_newest: 0,
        twap: Vec::new(),
        root_position: PositionState::default(),
        seed_position: PositionState::default(),
    };
    let (position, _) = pools::new_pool_state(&mut pool, plan.amount0, plan.amount1, now)?;
    pool.seed_position = position;
    pools::register_pool(&mut a.market, &pool)?;
    a.config.pool_count = id;
    a.pool.set_inner(pool);
    let info = a.proposal.to_account_info();
    reimburse(&mut a.proposal, &info, &a.payer.to_account_info(), &[&a.pool.to_account_info()])?;
    if a.proposal.pending.is_empty() {
        let p = &mut a.proposal;
        p.status = ProposalStatus::Opened;
        p.unused_open = p.pledgers;
        a.market.listed = true;
        let back = p.bond + p.reserve;
        p.bond = 0;
        p.reserve = 0;
        a.proposer_user.live_proposals = a.proposer_user.live_proposals.saturating_sub(1);
        move_lamports(&info, &a.proposer.to_account_info(), back)?;
        msg!("MarketOpened({}, {})", pid, a.market.id);
    }
    Ok(())
}
