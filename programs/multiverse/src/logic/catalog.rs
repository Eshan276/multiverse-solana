//! Proposals and pledges (NEAR's catalog): a proposal's status as of now, the prices a new market starts from, the
//! opening plan, and the seed vault's exits. Plain functions over the accounts, shared by the program and the views.
//!
//! On NEAR the opening was one receipt; here it is a crank: `open_*` creates the event (a new event's proposal) and
//! the market and books the whole seeding, then `open_pools` creates one planned pool per call and the last one
//! finishes the opening. Anyone may run it once the pledges reach the goal.

use multiverse_math::fixed::{mul_div_u256, Q96};
use multiverse_math::odds;
use multiverse_math::seed::{self, OpenTotals, PlanError, SeedAsset, SeedInput, SeedPlan};
use multiverse_math::{checked_mul_div, Rounding, U256};

use crate::error::{add, Fail, MvError, R};
use crate::fail;
use crate::logic::pools::{change_held, pool_full_window, pool_mean_tick, PoolSet, MAX_SPOT_TWAP_TICKS};
use crate::logic::prices::{twap_odds, world_quote, WorldStatus};
use crate::masks;
use crate::state::*;

pub const BPS_DENOM: u128 = 10_000;
pub const BPS_WAD: u128 = WAD / 10_000;
/// Categories are 0..16.
pub const CATEGORIES: u8 = 16;
pub const MAX_PROPOSAL_EVENTS: usize = 3;
/// The outside reference counts for an opening only while younger than this.
pub const EXTERNAL_MAX_AGE_SEC: u64 = 3_600;

/// A check's first failure, as NEAR wrote it (`GoalNotReached(9000, 10000)`).
pub type Check<T> = Result<T, String>;

/// The error code of a check's message, from its name.
pub fn code_of(message: &str) -> MvError {
    let name = message.split('(').next().unwrap_or_default();
    match name {
        "Paused" => MvError::Paused,
        "AlreadyOpen" => MvError::AlreadyOpen,
        "ProposalClosed" => MvError::ProposalClosed,
        "NotApproved" => MvError::NotApproved,
        "NoticePeriod" => MvError::NoticePeriod,
        "EventDeciding" => MvError::EventDeciding,
        "EventResolved" => MvError::EventResolved,
        "TooManyScenarios" => MvError::TooManyScenarios,
        "MarketExists" => MvError::MarketExists,
        "MarketsMissing" => MvError::MarketsMissing,
        "UnknownEvent" => MvError::UnknownEvent,
        "BadEventCount" => MvError::BadEventCount,
        "DuplicateEvent" => MvError::DuplicateEvent,
        "NoReferenceMarket" => MvError::NoReferenceMarket,
        "ReferenceUnavailable" => MvError::ReferenceUnavailable,
        "ReferenceDiverges" => MvError::ReferenceDiverges,
        "NoSpotReference" => MvError::PriceUnavailable,
        "AnchorsDisagree" => MvError::AnchorsDisagree,
        "ReferenceMissing" => MvError::ReferenceMissing,
        "ReferenceStale" => MvError::ReferenceStale,
        "ExternalDisagrees" => MvError::ExternalDisagrees,
        "PriceOutOfRange" => MvError::PriceOutOfRange,
        "BadTerms" => MvError::BadTerms,
        "DeadlineTooSoon" => MvError::DeadlineTooSoon,
        "GoalNotReached" => MvError::GoalNotReached,
        "TooThin" => MvError::TooThin,
        "TooManyProposals" => MvError::TooManyProposals,
        "NotBinary" => MvError::NotBinary,
        "TooManyActiveProposals" => MvError::TooManyActiveProposals,
        "ProposalExists" => MvError::ProposalExists,
        _ => MvError::MathError,
    }
}

pub fn to_fail(message: String) -> Fail {
    Fail::with(code_of(&message), message)
}

fn within_bps(a: u128, b: u128, bps: u16) -> bool {
    let limit = checked_mul_div(b, u128::from(bps), BPS_DENOM, Rounding::Down).unwrap_or(u128::MAX);
    a.abs_diff(b) <= limit
}

// ---------------------------------------------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------------------------------------------

/// The status as of `now`, with the void reason. A market proposal's events must be among `events`.
pub fn effective_status(config: &Config, p: &Proposal, events: &[Event], now: u64) -> (ProposalStatus, VoidReason) {
    if !p.status.is_live() {
        return (p.status, p.void_reason);
    }
    let params = &config.market_params;
    if p.status == ProposalStatus::Review && now >= p.created_at_sec.saturating_add(params.review_ttl_sec) {
        return (ProposalStatus::Void, VoidReason::ReviewTimeout);
    }
    if p.kind == ProposalKind::Market {
        for id in p.events() {
            let Some(e) = events.iter().find(|e| e.id == id) else {
                continue;
            };
            if e.finalized {
                return (ProposalStatus::Void, VoidReason::EventResolved);
            }
            if e.market_ids.len() >= MAX_MARKETS_PER_EVENT {
                return (ProposalStatus::Void, VoidReason::EventFull);
            }
        }
    }
    if p.status == ProposalStatus::Pledging && now >= p.expires_at_sec {
        return (ProposalStatus::Expired, VoidReason::None);
    }
    (p.status, VoidReason::None)
}

/// Whether an ended proposal's bond is forfeited (expired or evicted under the spam floor).
pub fn forfeits(config: &Config, p: &Proposal, status: ProposalStatus, reason: VoidReason) -> bool {
    match (status, reason) {
        (ProposalStatus::Expired, _) | (ProposalStatus::Void, VoidReason::Evicted) => {
            p.under_floor(config.market_params.spam_floor_bps)
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Prices
// ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefPrices {
    pub q: Vec<u128>,
    pub p: Vec<u128>,
    pub implied: u128,
    pub possible: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpotRef {
    pub s_ref: u128,
    pub anchors: Vec<(u64, u128)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceView {
    pub event_id: u64,
    pub market_id: u64,
    pub odds0: u128,
    pub ratio: [u128; 2],
    pub implied: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub q: Vec<u128>,
    pub p: Vec<u128>,
    pub references: Vec<ReferenceView>,
}

/// A listed market's odds, world prices and implied SOL price from full-window, deep, in-band pools.
pub fn reference_prices(config: &Config, market: &Market, pools: &PoolSet, now: u64) -> Result<RefPrices, &'static str> {
    let params = &config.market_params;
    if market.halted() {
        return Err("halted");
    }
    if masks::is_single_world(market.possible) {
        return Err("resolved");
    }
    let (world_count, possible) = (market.world_count, market.possible);
    let cfg = MarketPriceCfg {
        min_age_sec: config.params.twap_window_sec,
        min_depth: params.min_reference_depth_usdc,
        reference: false,
        max_deviation: WAD / 10,
        max_haircut: 0,
    };
    let mut p = vec![0u128; usize::from(world_count)];
    for w in 0..world_count {
        if !masks::contains(possible, w) {
            continue;
        }
        let quote = world_quote(config, market, pools, w, &cfg, now);
        match quote.status {
            WorldStatus::NoPool => return Err("no_pool"),
            WorldStatus::Young => return Err("young"),
            _ if !quote.full_window || quote.twap == 0 => return Err("young"),
            WorldStatus::Shallow => return Err("shallow"),
            _ if quote.depth < cfg.min_depth => return Err("shallow"),
            WorldStatus::OutOfBand => return Err("out_of_band"),
            WorldStatus::Trusted => {}
        }
        p[usize::from(w)] = quote.twap;
    }
    for &(x, y) in odds::pairs(world_count) {
        if x & possible == 0 || y & possible == 0 {
            continue;
        }
        let pool = market
            .between_pool(x, y)
            .and_then(|id| pools.find(id))
            .ok_or("odds_unknown")?;
        if !pool_full_window(config, pool, now) {
            return Err("young");
        }
        let mean = pool_mean_tick(config, pool, now).ok_or("young")?;
        let latest = pool.latest_tick().unwrap_or(mean);
        if (i64::from(latest) - i64::from(mean)).abs() > i64::from(MAX_SPOT_TWAP_TICKS) {
            return Err("out_of_band");
        }
        let (r0, r1) = pool.amm.to_math().reserves();
        if r0.min(r1) < params.min_reference_odds_depth_usdc {
            return Err("thin_odds");
        }
    }
    let odds_cfg = MarketPriceCfg { min_depth: 0, ..cfg };
    let q = twap_odds(config, market, pools, &odds_cfg, now).ok_or("odds_unknown")?;
    let implied = odds::implied_spot(&q, possible, |w| p.get(usize::from(w)).copied()).ok_or("odds_unknown")?;
    Ok(RefPrices { q, p, implied, possible })
}

/// The SOL price a new market starts from: the median of the anchors' implied prices (anchor markets must be
/// among `markets`, with their pools in `pools`).
pub fn spot_reference(config: &Config, markets: &[Market], pools: &PoolSet, now: u64) -> Check<SpotRef> {
    let params = &config.market_params;
    let mut anchors: Vec<(u64, u128)> = params
        .anchors
        .iter()
        .filter(|id| **id != 0)
        .filter_map(|id| markets.iter().find(|m| m.id == *id && m.listed))
        .filter_map(|m| reference_prices(config, m, pools, now).ok().map(|r| (m.id, r.implied)))
        .collect();
    if anchors.is_empty() {
        return Err("NoSpotReference".to_string());
    }
    anchors.sort_by_key(|(_, implied)| *implied);
    let n = anchors.len();
    let s_ref = if n % 2 == 1 {
        anchors[n / 2].1
    } else {
        (anchors[n / 2 - 1].1 + anchors[n / 2].1) / 2
    };
    let (low, high) = (anchors[0].1, anchors[n - 1].1);
    if !within_bps(high, low, params.max_anchor_divergence_bps) {
        let (id, implied) = if s_ref - low >= high - s_ref { anchors[0] } else { anchors[n - 1] };
        return Err(format!("AnchorsDisagree({id}, {implied}, {s_ref})"));
    }
    if params.require_external {
        let state = config.reference;
        if state.price == 0 {
            return Err("ReferenceMissing".to_string());
        }
        let age = now.saturating_sub(state.observed_at);
        if age > EXTERNAL_MAX_AGE_SEC {
            return Err(format!("ReferenceStale({age}, {EXTERNAL_MAX_AGE_SEC})"));
        }
        if !within_bps(s_ref, state.price, params.max_external_divergence_bps) {
            return Err(format!("ExternalDisagrees({}, {s_ref})", state.price));
        }
    }
    Ok(SpotRef { s_ref, anchors })
}

/// The market an event is priced from: the first market ever made on it, while listed.
pub fn reference_market_id(event: &Event) -> Option<u64> {
    event.market_ids.first().copied()
}

/// A new event's terms: the odds of outcome 0 within the clamp, both raw and normalised multipliers within
/// `mult_a_bps`. Returns the shape `(q, m)`.
pub fn check_terms(terms: &OpeningTerms, params: &MarketParams) -> Check<(Vec<u128>, Vec<u128>)> {
    let clamp = params.odds_clamp_bps;
    if terms.odds0_bps < clamp || terms.odds0_bps > 10_000u16.saturating_sub(clamp) {
        return Err("BadTerms(odds0)".to_string());
    }
    let [low, high] = params.mult_a_bps;
    let bad_mult = || "BadTerms(mult)".to_string();
    if terms.mult_bps.iter().any(|m| *m < low || *m > high) {
        return Err(bad_mult());
    }
    let (q, m) = seed::kind_a_shape(terms.odds0_bps, terms.mult_bps).ok_or_else(bad_mult)?;
    let (low, high) = (u128::from(low) * BPS_WAD, u128::from(high) * BPS_WAD);
    if m.iter().any(|x| *x < low || *x > high) {
        return Err(bad_mult());
    }
    Ok((q, m))
}

pub fn kind_a_shape(terms: &OpeningTerms, s_ref: u128, params: &MarketParams) -> Check<Shape> {
    let (q, m) = check_terms(terms, params)?;
    let (p, _) = seed::shape_prices(&q, &m, s_ref).map_err(|e| format!("PlanFailed({e})"))?;
    Ok(Shape {
        q,
        p,
        references: Vec::new(),
    })
}

/// A combination's shape from each event's reference market (all among `markets`).
pub fn kind_b_shape(
    config: &Config,
    ids: &[u64],
    events: &[Event],
    markets: &[Market],
    pools: &PoolSet,
    s_ref: u128,
    now: u64,
) -> Check<Shape> {
    let params = &config.market_params;
    let mut marginals = Vec::with_capacity(ids.len());
    let mut references = Vec::with_capacity(ids.len());
    for &e in ids {
        let event = events.iter().find(|x| x.id == e).ok_or_else(|| format!("UnknownEvent({e})"))?;
        let market = reference_market_id(event)
            .and_then(|id| markets.iter().find(|m| m.id == id))
            .filter(|m| m.listed)
            .ok_or_else(|| format!("NoReferenceMarket({e})"))?;
        let r = reference_prices(config, market, pools, now)
            .map_err(|reason| format!("ReferenceUnavailable({}, {reason})", market.id))?;
        if !within_bps(r.implied, s_ref, params.max_reference_divergence_bps) {
            return Err(format!("ReferenceDiverges({}, {}, {s_ref})", market.id, r.implied));
        }
        let k = market.event_index(e).unwrap_or_default() as u8;
        let m = seed::marginal(&r.q, &r.p, r.possible, k)
            .ok_or_else(|| format!("ReferenceUnavailable({}, odds_unknown)", market.id))?;
        references.push(ReferenceView {
            event_id: e,
            market_id: market.id,
            odds0: m.odds0,
            ratio: m.ratio,
            implied: r.implied,
        });
        marginals.push(m);
    }
    let clamp = u128::from(params.odds_clamp_bps) * BPS_WAD;
    let (q, m) = seed::kind_b_shape(&marginals, clamp).ok_or_else(|| "PlanFailed(shape)".to_string())?;
    let (p, total) = seed::shape_prices(&q, &m, s_ref).map_err(|e| format!("PlanFailed({e})"))?;
    let [low, high] = params.mult_b_bps.map(|b| u128::from(b) * BPS_WAD);
    for (w, mw) in m.iter().enumerate() {
        let ratio = checked_mul_div(*mw, WAD, total, Rounding::Down).unwrap_or(u128::MAX);
        if ratio < low || ratio > high {
            return Err(format!("PriceOutOfRange({w})"));
        }
    }
    Ok(Shape { q, p, references })
}

/// The goal and the ideal mix `(goal, SOL, USDC)` of a shape at `s_ref`.
pub fn goal_of(shape: &Shape, s_ref: u128, params: &MarketParams) -> Check<(u128, u128, u128)> {
    let input = SeedInput {
        world_count: shape.q.len() as u8,
        q: &shape.q,
        p: &shape.p,
        s: s_ref,
        beta: u128::from(params.beta_bps) * BPS_WAD,
        pledged_wnear: 0,
        pledged_usdc: 0,
    };
    seed::goal_for(&input, params.goal_depth_usdc, params.goal_round_usdc, params.min_goal_usdc)
        .map_err(|e| format!("PlanFailed({e})"))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Priced {
    pub s_ref: u128,
    pub goal: u128,
    pub ideal_sol: u128,
    pub ideal_usdc: u128,
}

fn priced(shape: &Shape, s_ref: u128, params: &MarketParams) -> Check<Priced> {
    let (goal, ideal_sol, ideal_usdc) = goal_of(shape, s_ref, params)?;
    Ok(Priced {
        s_ref,
        goal,
        ideal_sol,
        ideal_usdc,
    })
}

/// The shape a proposal opens with at the current prices.
pub fn proposal_shape(
    config: &Config,
    p: &Proposal,
    events: &[Event],
    markets: &[Market],
    pools: &PoolSet,
    s_ref: u128,
    now: u64,
) -> Check<Shape> {
    match p.kind {
        ProposalKind::Market => kind_b_shape(config, &p.events(), events, markets, pools, s_ref, now),
        ProposalKind::NewEvent => kind_a_shape(&p.terms, s_ref, &config.market_params),
    }
}

/// A new event's prices, goal and ideal mix at the current `S_ref`.
pub fn price_new_event(config: &Config, terms: &OpeningTerms, markets: &[Market], pools: &PoolSet, now: u64) -> Check<Priced> {
    let s_ref = spot_reference(config, markets, pools, now)?.s_ref;
    let shape = kind_a_shape(terms, s_ref, &config.market_params)?;
    priced(&shape, s_ref, &config.market_params)
}

// ---------------------------------------------------------------------------------------------------------------
// Proposing
// ---------------------------------------------------------------------------------------------------------------

/// `DeadlineTooSoon(0, deadline)` unless a new event's deadline leaves the pledge window and the market's life.
pub fn check_deadline(deadline_sec: u64, params: &MarketParams, now: u64) -> Check<()> {
    let earliest = now
        .saturating_add(params.min_pledge_window_sec)
        .saturating_add(params.min_market_life_sec);
    if deadline_sec < earliest {
        return Err(format!("DeadlineTooSoon(0, {deadline_sec})"));
    }
    Ok(())
}

pub fn check_meta(source: &str, category: u8) -> R<()> {
    if source.is_empty() {
        fail!(EmptyText);
    }
    if source.len() > MAX_SOURCE_BYTES {
        fail!(TextTooLong, "TextTooLong(source)");
    }
    if category >= CATEGORIES {
        fail!(BadCategory, "BadCategory({category})");
    }
    Ok(())
}

/// Whether a listed market already exists on the set `ids`: every market of one of the events must be among
/// `markets` to tell (`MarketsMissing` otherwise).
pub fn check_no_market(ids: &[u64], events: &[Event], markets: &[Market]) -> Check<()> {
    let key = event_set_key(ids);
    let covered = ids.iter().find_map(|id| {
        let e = events.iter().find(|e| e.id == *id)?;
        e.market_ids
            .iter()
            .all(|m| markets.iter().any(|x| x.id == *m))
            .then_some(e)
    });
    let Some(e) = covered else {
        return Err(format!("MarketsMissing({})", ids.first().copied().unwrap_or_default()));
    };
    for id in &e.market_ids {
        if let Some(m) = markets.iter().find(|m| m.id == *id) {
            if m.listed && event_set_key(&m.event_ids) == key {
                return Err(format!("MarketExists({id})"));
            }
        }
    }
    Ok(())
}

pub struct MarketPlan {
    pub key: [u64; 3],
    pub world_count: u8,
    pub deadline_sec: u64,
    pub expires_at_sec: u64,
    pub priced: Priced,
}

/// Every check of `propose_market` but the live-proposal index and the deposit, in NEAR's order.
pub fn check_market(
    config: &Config,
    event_ids: &[u64],
    events: &[Event],
    markets: &[Market],
    pools: &PoolSet,
    proposer_live: Option<u8>,
    now: u64,
) -> Check<MarketPlan> {
    let params = &config.market_params;
    let n = event_ids.len();
    if n == 0 || n > MAX_PROPOSAL_EVENTS {
        return Err(format!("BadEventCount({n})"));
    }
    let mut ids = event_ids.to_vec();
    ids.sort_unstable();
    if let Some(w) = ids.windows(2).find(|w| w[0] == w[1]) {
        return Err(format!("DuplicateEvent({})", w[0]));
    }
    for &id in &ids {
        let e = events.iter().find(|e| e.id == id).ok_or_else(|| format!("UnknownEvent({id})"))?;
        if e.finalized {
            return Err(format!("EventResolved({id})"));
        }
        if e.proposal_open {
            return Err(format!("EventDeciding({id})"));
        }
        if e.outcome_count() != 2 {
            return Err(format!("NotBinary({id})"));
        }
        if e.market_ids.len() >= MAX_MARKETS_PER_EVENT {
            return Err(format!("TooManyScenarios({id})"));
        }
        let listed = reference_market_id(e).and_then(|m| markets.iter().find(|x| x.id == m)).is_some_and(|m| m.listed);
        if !listed {
            return Err(format!("NoReferenceMarket({id})"));
        }
    }
    check_no_market(&ids, events, markets)?;
    for &id in &ids {
        let e = events.iter().find(|e| e.id == id).ok_or_else(|| format!("UnknownEvent({id})"))?;
        if e.live_proposals.len() >= usize::from(params.max_live_per_event).min(MAX_LIVE_PROPOSALS_PER_EVENT) {
            return Err(format!("TooManyProposals({id})"));
        }
    }
    let mut expires_at_sec = now.saturating_add(params.proposal_ttl_sec);
    let mut deadline: Option<(u64, u64)> = None;
    for &id in &ids {
        let d = events.iter().find(|e| e.id == id).map_or(0, |e| e.deadline_sec);
        if d > 0 && deadline.is_none_or(|(_, best)| d < best) {
            deadline = Some((id, d));
        }
    }
    if let Some((e, d)) = deadline {
        expires_at_sec = expires_at_sec.min(d.saturating_sub(params.min_market_life_sec));
        if expires_at_sec.saturating_sub(now) < params.min_pledge_window_sec || expires_at_sec <= now {
            return Err(format!("DeadlineTooSoon({e}, {d})"));
        }
    }
    if let Some(live) = proposer_live {
        if live >= params.max_active_per_account {
            return Err(format!("TooManyActiveProposals({})", params.max_active_per_account));
        }
    }
    let s_ref = spot_reference(config, markets, pools, now)?.s_ref;
    let shape = kind_b_shape(config, &ids, events, markets, pools, s_ref, now)?;
    Ok(MarketPlan {
        key: event_set_key(&ids),
        world_count: 1 << ids.len(),
        deadline_sec: deadline.map_or(0, |(_, d)| d),
        expires_at_sec,
        priced: priced(&shape, s_ref, params)?,
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Opening
// ---------------------------------------------------------------------------------------------------------------

pub struct OpenPlan {
    pub s_ref: u128,
    pub shape: Shape,
    pub plan: SeedPlan,
}

pub fn plan_of(p: &Proposal, s: u128, q: &[u128], prices: &[u128], sol: u128, usdc: u128) -> Result<SeedPlan, PlanError> {
    seed::seed_plan(&SeedInput {
        world_count: p.world_count,
        q,
        p: prices,
        s,
        beta: p.beta,
        pledged_wnear: sol,
        pledged_usdc: usdc,
    })
}

/// The cheap part of `open_check`: pause, status, review, notice period, deciding events.
pub fn open_precheck(config: &Config, p: &Proposal, events: &[Event], now: u64) -> Check<()> {
    if config.pause.is_paused(PauseFlag::Mint) {
        return Err("Paused(mint)".to_string());
    }
    if matches!(p.status, ProposalStatus::Opened | ProposalStatus::Opening) {
        return Err(format!("AlreadyOpen({}, {})", p.id, p.open.market_id));
    }
    let (status, _) = effective_status(config, p, events, now);
    if status.is_terminal() {
        return Err(format!("ProposalClosed({}, {})", p.id, status.name()));
    }
    if status == ProposalStatus::Review {
        return Err(format!("NotApproved({})", p.id));
    }
    if now < p.open_not_before_sec {
        return Err(format!("NoticePeriod({}, {})", p.id, p.open_not_before_sec));
    }
    for id in p.events() {
        let e = events.iter().find(|e| e.id == id).ok_or_else(|| format!("UnknownEvent({id})"))?;
        if e.proposal_open {
            return Err(format!("EventDeciding({id})"));
        }
        if e.market_ids.len() >= MAX_MARKETS_PER_EVENT {
            return Err(format!("TooManyScenarios({id})"));
        }
    }
    Ok(())
}

/// Whether the proposal can open now, and how (SPEC-C 3.7.5, without NEAR's storage terms: the opener pays the new
/// accounts' rent and the proposal's reserve pays it back).
pub fn open_check(
    config: &Config,
    p: &Proposal,
    events: &[Event],
    markets: &[Market],
    pools: &PoolSet,
    now: u64,
) -> Check<OpenPlan> {
    open_precheck(config, p, events, now)?;
    if p.kind == ProposalKind::Market {
        check_no_market(&p.events(), events, markets)?;
    }
    let s_ref = spot_reference(config, markets, pools, now)?.s_ref;
    let shape = proposal_shape(config, p, events, markets, pools, s_ref, now)?;
    let plan = match plan_of(p, s_ref, &shape.q, &shape.p, p.escrow_sol, p.escrow_usdc) {
        Ok(plan) => plan,
        Err(PlanError::ZeroBase) => return Err(format!("GoalNotReached(0, {})", p.goal)),
        Err(e) => return Err(format!("PlanFailed({e})")),
    };
    if plan.usable_value < p.goal {
        return Err(format!("GoalNotReached({}, {})", plan.usable_value, p.goal));
    }
    let min = config.market_params.min_open_depth_usdc;
    if let Some((w, (_, usdc))) = plan.world.iter().enumerate().min_by_key(|(_, (_, usdc))| *usdc) {
        if *usdc < min {
            return Err(format!("TooThin({w}, {usdc}, {min})"));
        }
    }
    Ok(OpenPlan { s_ref, shape, plan })
}

fn seed_asset(a: SeedAsset) -> Asset {
    match a {
        SeedAsset::Wnear => Asset::Sol,
        SeedAsset::Usdc => Asset::Usdc,
    }
}

/// What an opening mints into custody (every world covered by exactly the used SOL and USDC), the idle tokens the
/// seed vault keeps, and the pools to create (world pools in world order, then odds pools).
/// Custody items, idle tokens and pools of an opening.
pub type Custody = (Vec<(Asset, u8, u128)>, Vec<IdleToken>, Vec<PoolPlan>);

pub fn custody_of(world_count: u8, plan: &SeedPlan) -> Custody {
    let mut items: Vec<(Asset, u8, u128)> = Vec::new();
    let mut put = |asset: Asset, mask: u8, amount: u128| match items.iter_mut().find(|(a, m, _)| *a == asset && *m == mask) {
        Some((_, _, total)) => *total += amount,
        None => items.push((asset, mask, amount)),
    };
    for w in 0..world_count {
        put(Asset::Sol, 1 << w, plan.used_wnear);
    }
    for (w, (_, usdc)) in plan.world.iter().enumerate() {
        put(Asset::Usdc, 1 << w, *usdc);
    }
    for (x, y, ax, ay) in &plan.odds_pools {
        put(Asset::Usdc, *x, *ax);
        put(Asset::Usdc, *y, *ay);
    }
    let mut idle = Vec::new();
    for (asset, mask, amount) in &plan.idle {
        let asset = seed_asset(*asset);
        if asset == Asset::Usdc {
            put(asset, *mask, *amount);
        }
        idle.push(IdleToken {
            asset,
            mask: *mask,
            amount: *amount,
        });
    }
    let mut pools: Vec<PoolPlan> = plan
        .world
        .iter()
        .enumerate()
        .map(|(w, (sol, usdc))| PoolPlan {
            kind: PoolKind::Within { world: w as u8 },
            amount0: *sol,
            amount1: *usdc,
        })
        .collect();
    pools.extend(plan.odds_pools.iter().map(|(x, y, ax, ay)| PoolPlan {
        kind: PoolKind::Between { mask0: *x, mask1: *y },
        amount0: *ax,
        amount1: *ay,
    }));
    (items, idle, pools)
}

pub fn totals_of(p: &Proposal) -> OpenTotals {
    OpenTotals {
        pledged_wnear: p.open.pledged_sol,
        pledged_usdc: p.open.pledged_usdc,
        used_wnear: p.open.used_sol,
        used_usdc: p.open.used_usdc,
        s: p.open.s_ref,
    }
}

/// `min(escrow / ideal)` over both assets, in WAD.
pub fn fill_rank(p: &Proposal) -> u128 {
    if p.ideal_usdc == 0 || p.ideal_sol == 0 {
        return 0;
    }
    let ratio = |have: u128, ideal: u128| checked_mul_div(have, WAD, ideal, Rounding::Down).unwrap_or(u128::MAX);
    ratio(p.escrow_usdc, p.ideal_usdc).min(ratio(p.escrow_sol, p.ideal_sol))
}

// ---------------------------------------------------------------------------------------------------------------
// Pledges after the opening
// ---------------------------------------------------------------------------------------------------------------

/// The pledger's unused part, once: `(sol, usdc)` out of the escrow. When the last pledger has taken theirs, the
/// rounding dust is left to the program (`swept`).
pub fn claim_unused(p: &mut Proposal, pledge: &mut Pledge) -> (u128, u128) {
    if pledge.unused_paid {
        return (0, 0);
    }
    let (sol, usdc) = totals_of(p).unused(pledge.sol, pledge.usdc);
    let sol = sol.min(p.escrow_sol);
    let usdc = usdc.min(p.escrow_usdc);
    pledge.unused_paid = true;
    p.escrow_sol -= sol;
    p.escrow_usdc -= usdc;
    p.unused_open = p.unused_open.saturating_sub(1);
    if p.unused_open == 0 {
        p.escrow_sol = 0;
        p.escrow_usdc = 0;
    }
    (sol, usdc)
}

/// The shares a pledge still holds in the seed vault.
pub fn shares_left(p: &Proposal, pledge: &Pledge) -> u128 {
    totals_of(p)
        .shares(pledge.sol, pledge.usdc)
        .saturating_sub(pledge.withdrawn_shares)
}

/// Whether nothing is left of the pledge.
pub fn pledge_done(p: &Proposal, pledge: &Pledge) -> bool {
    pledge.unused_paid && shares_left(p, pledge) == 0
}

/// Smallest liquidity whose depth at `tick` reaches `min_depth`.
fn min_liquidity(min_depth: u128, tick: i32) -> u128 {
    let sqrt = multiverse_math::tick::get_sqrt_ratio_at_tick(tick);
    let l = mul_div_u256(U256::from(min_depth), Q96, sqrt, Rounding::Up);
    if l > U256::from(u128::MAX) {
        u128::MAX
    } else {
        l.low_u128()
    }
}

/// While the market has debt, a withdrawal may not take a world pool below the minimum depth: the most shares that
/// keeps every live world pool deep enough, with the world that binds.
pub fn depth_floor(config: &Config, market: &Market, pools: &PoolSet, have: u128, now: u64) -> Option<(u8, u128)> {
    let has_debt = market.tiers.iter().any(|t| t.market.total_borrow_assets > 0);
    let vault = market.seed.as_ref()?;
    if !config.market_params.seed_depth_floor || !has_debt {
        return None;
    }
    let min_depth = market.price_cfg.min_depth;
    let mut bound: Option<(u8, u128)> = None;
    for w in 0..market.world_count {
        if !masks::contains(market.possible, w) {
            continue;
        }
        let Some(pool) = market.world_pool(w).and_then(|id| pools.find(id)) else {
            continue;
        };
        let liquidity = pool.seed_position.liquidity;
        if liquidity == 0 {
            continue;
        }
        let tick = pool_mean_tick(config, pool, now)
            .or_else(|| pool.amm.to_math().tick())
            .unwrap_or(0);
        let removable = pool.amm.liquidity.saturating_sub(min_liquidity(min_depth, tick));
        let max = checked_mul_div(removable, vault.supply, liquidity, Rounding::Down)
            .unwrap_or(u128::MAX)
            .min(have);
        if bound.is_none_or(|(_, b)| max < b) {
            bound = Some((w, max));
        }
    }
    bound
}

/// One seed withdrawal: per world what the account gets before the merge (dead worlds 0), the merged real amounts
/// and the single-world tokens left after the merge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeedExit {
    pub per_world: [Vec<u128>; 2],
    pub merged: [u128; 2],
    pub tokens: Vec<(Asset, u8, u128)>,
}

fn add_to(list: &mut Vec<(Asset, u8, u128)>, asset: Asset, mask: u8, amount: u128) {
    if amount == 0 {
        return;
    }
    match list.iter_mut().find(|(a, m, _)| *a == asset && *m == mask) {
        Some((_, _, total)) => *total = total.saturating_add(amount),
        None => list.push((asset, mask, amount)),
    }
}

fn add_idle(idle: &mut Vec<IdleToken>, asset: Asset, mask: u8, amount: u128) {
    if amount == 0 {
        return;
    }
    match idle.iter_mut().find(|t| t.asset == asset && t.mask == mask) {
        Some(t) => t.amount = t.amount.saturating_add(amount),
        None => idle.push(IdleToken { asset, mask, amount }),
    }
}

fn pool_masks(pool: &Pool) -> [(Asset, u8); 2] {
    match pool.kind {
        PoolKind::Within { world } => [(Asset::Sol, 1 << world), (Asset::Usdc, 1 << world)],
        PoolKind::Between { mask0, mask1 } => [(Asset::Usdc, mask0), (Asset::Usdc, mask1)],
        PoolKind::Spot => [(Asset::Sol, 0), (Asset::Usdc, 0)],
    }
}

fn settle_holdings(world_count: u8, possible: u8, holdings: &[(Asset, u8, u128)]) -> SeedExit {
    let n = usize::from(world_count);
    let mut exit = SeedExit {
        per_world: [vec![0; n], vec![0; n]],
        ..SeedExit::default()
    };
    for &(asset, mask, amount) in holdings {
        let i = asset.index();
        for w in 0..world_count {
            if masks::contains(mask, w) && masks::contains(possible, w) {
                exit.per_world[i][usize::from(w)] = exit.per_world[i][usize::from(w)].saturating_add(amount);
            }
        }
    }
    for asset in Asset::ALL {
        let i = asset.index();
        let merged = (0..world_count)
            .filter(|w| masks::contains(possible, *w))
            .map(|w| exit.per_world[i][usize::from(w)])
            .min()
            .unwrap_or(0);
        exit.merged[i] = merged;
        for w in 0..world_count {
            let left = exit.per_world[i][usize::from(w)].saturating_sub(merged);
            if masks::contains(possible, w) && left > 0 {
                exit.tokens.push((asset, 1 << w, left));
            }
        }
    }
    exit
}

/// What withdrawing `shares` of the seed vault comes to, without changing anything.
pub fn seed_exit_preview(market: &Market, pools: &PoolSet, shares: u128) -> SeedExit {
    let (world_count, possible) = (market.world_count, market.possible);
    let Some(vault) = market.seed.as_ref() else {
        return settle_holdings(world_count, possible, &[]);
    };
    let supply = vault.supply.max(1);
    let mut holdings: Vec<(Asset, u8, u128)> = Vec::new();
    let mut idle: Vec<(Asset, u8, u128)> = vault.idle.iter().map(|t| (t.asset, t.mask, t.amount)).collect();
    for id in &market.pool_ids {
        let Some(pool) = pools.find(*id) else {
            continue;
        };
        let tokens = pool_masks(pool);
        if tokens.iter().all(|(_, m)| m & possible == 0) {
            continue;
        }
        let position = pool.seed_position;
        let liquidity = checked_mul_div(shares, position.liquidity, supply, Rounding::Down).unwrap_or(0);
        let amm = pool.amm.to_math();
        let principal = if liquidity == 0 {
            (0, 0)
        } else {
            amm.amounts_for_liquidity(liquidity, Rounding::Down).unwrap_or((0, 0))
        };
        let fees = position.to_math().pending_fees(&amm);
        for ((asset, mask), (amount, fee)) in tokens.into_iter().zip([(principal.0, fees.0), (principal.1, fees.1)]) {
            add_to(&mut idle, asset, mask, fee);
            if mask & possible != 0 {
                add_to(&mut holdings, asset, mask, amount);
            }
        }
    }
    for (asset, mask, amount) in idle {
        if mask & possible == 0 {
            continue;
        }
        add_to(&mut holdings, asset, mask, checked_mul_div(shares, amount, supply, Rounding::Down).unwrap_or(0));
    }
    settle_holdings(world_count, possible, &holdings)
}

/// Withdraws `shares` of the seed vault: a slice of every live position (fees booked into idle first) and of every
/// live idle token, the per-world minimums checked before the merge, multi-world tokens flattened into their live
/// singles, what every live world has in common merged into `user.real`, the rest credited to `ledger`.
#[allow(clippy::too_many_arguments)]
pub fn seed_withdraw(
    market: &mut Market,
    pools: &mut PoolSet,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    shares: u128,
    min_sol_out: &[u128],
    min_usdc_out: &[u128],
) -> R<(u128, u128)> {
    let (world_count, possible) = (market.world_count, market.possible);
    let n = usize::from(world_count);
    if min_sol_out.len() != n || min_usdc_out.len() != n {
        fail!(LengthMismatch);
    }
    let Some(mut vault) = market.seed.clone() else {
        fail!(NotSeeded, "NotSeeded({})", market.id);
    };
    let supply = vault.supply;
    if supply == 0 || shares > supply {
        fail!(InsufficientBalance, "InsufficientBalance({}, {supply}, {shares})", user.owner);
    }
    let mut holdings: Vec<(Asset, u8, u128)> = Vec::new();
    let mut parked: Vec<(Asset, u8, u128)> = Vec::new();
    for id in market.pool_ids.clone() {
        let pool = pools.get_mut(id)?;
        let tokens = pool_masks(pool);
        if tokens.iter().all(|(_, m)| m & possible == 0) {
            continue;
        }
        let mut position = pool.seed_position;
        let liquidity = checked_mul_div(shares, position.liquidity, supply, Rounding::Down).unwrap_or(0);
        if liquidity == 0 && position.liquidity == 0 && position.tokens_owed0 == 0 && position.tokens_owed1 == 0 {
            continue;
        }
        let r = change_held(pool, &mut position, liquidity, false)?;
        pool.seed_position = position;
        for ((asset, mask), (principal, fee)) in tokens.into_iter().zip([(r.amount0, r.fees0), (r.amount1, r.fees1)]) {
            add_idle(&mut vault.idle, asset, mask, fee);
            if mask & possible == 0 {
                add_to(&mut parked, asset, mask, principal);
            } else {
                add_to(&mut holdings, asset, mask, principal);
            }
        }
    }
    for token in vault.idle.iter_mut() {
        if token.mask & possible == 0 {
            continue;
        }
        let take = checked_mul_div(shares, token.amount, supply, Rounding::Down).unwrap_or(0);
        token.amount -= take;
        add_to(&mut holdings, token.asset, token.mask, take);
    }
    for (asset, mask, amount) in parked {
        add_idle(&mut vault.idle, asset, mask, amount);
    }
    vault.idle.retain(|t| t.amount > 0);
    if vault.idle.len() > MAX_SEED_IDLE {
        fail!(TooManyIds);
    }
    let exit = settle_holdings(world_count, possible, &holdings);
    for w in 0..world_count {
        if !masks::contains(possible, w) {
            continue;
        }
        for (asset, mins) in [(Asset::Sol, min_sol_out), (Asset::Usdc, min_usdc_out)] {
            let amount = exit.per_world[asset.index()][usize::from(w)];
            let min = mins[usize::from(w)];
            if amount < min {
                let token = VerseKey::new(market.id, asset, 1 << w).token_id();
                fail!(InsufficientOutput, "InsufficientOutput({w}, {token}, {amount}, {min})");
            }
        }
    }
    // flatten live multi-world tokens into their live singles (supply per world unchanged)
    for &(asset, mask, amount) in &holdings {
        if masks::is_single_world(mask) {
            continue;
        }
        market.sub_supply(asset, mask, amount)?;
        for w in 0..world_count {
            if masks::contains(mask, w) && masks::contains(possible, w) {
                market.add_supply(asset, 1 << w, amount)?;
            }
        }
    }
    // merge what every live world has in common into real, release the rest to the ledger
    for asset in Asset::ALL {
        let merged = exit.merged[asset.index()];
        if merged == 0 {
            continue;
        }
        for w in 0..world_count {
            if masks::contains(possible, w) {
                market.sub_supply(asset, 1 << w, merged)?;
            }
        }
        market.reserve_sub(asset, merged)?;
        user.real_credit(asset, merged)?;
    }
    for &(asset, mask, amount) in &exit.tokens {
        ledger.credit(asset, mask, amount)?;
    }
    vault.supply = supply - shares;
    market.seed = Some(vault);
    Ok((exit.merged[0], exit.merged[1]))
}

/// Books an opening's custody into a new market: reserves and supply for every planned token.
pub fn book_custody(market: &mut Market, items: &[(Asset, u8, u128)], used_sol: u128, used_usdc: u128) -> R<()> {
    market.reserve_add(Asset::Sol, used_sol)?;
    market.reserve_add(Asset::Usdc, used_usdc)?;
    for &(asset, mask, amount) in items {
        if amount > 0 {
            market.add_supply(asset, mask, amount)?;
        }
    }
    Ok(())
}

/// Adds `amount` of `asset` to a pledge and the escrow.
pub fn add_pledge(p: &mut Proposal, pledge: &mut Pledge, asset: Asset, amount: u128) -> R<()> {
    match asset {
        Asset::Sol => {
            pledge.sol = add(pledge.sol, amount)?;
            p.escrow_sol = add(p.escrow_sol, amount)?;
        }
        Asset::Usdc => {
            pledge.usdc = add(pledge.usdc, amount)?;
            p.escrow_usdc = add(p.escrow_usdc, amount)?;
        }
    }
    Ok(())
}
