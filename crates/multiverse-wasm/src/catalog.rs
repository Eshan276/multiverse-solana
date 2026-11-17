//! The catalogue's views (NEAR's `catalog/views.rs`): proposals, pledges, opening previews, the seed vault and the
//! checks the propose screens run. The program's `logic::catalog` does the work over the whole snapshot.

use anchor_lang::Space;
use multiverse::logic::catalog::{self as cat, Check, SpotRef};
use multiverse::logic::pools::PoolSet;
use multiverse::masks;
use multiverse::state::*;
use multiverse_math::fixed::{checked_mul_div, Rounding};
use multiverse_math::seed::SeedPlan;
use serde_json::{json, Value};

use crate::views::{Args, Out, View};

fn s(x: u128) -> Value {
    Value::String(x.to_string())
}

fn sv(v: &[u128]) -> Value {
    Value::Array(v.iter().map(|x| s(*x)).collect())
}

pub const PROPOSALS_DEFAULT_LIMIT: u64 = 20;
pub const PROPOSALS_MAX_LIMIT: u64 = 50;
/// Lamports per byte of a rent-exempt account, with the 128-byte overhead (`Rent::default()`).
const RENT_PER_BYTE: u128 = 6_960;
const ACCOUNT_OVERHEAD: u128 = 128;

fn rent(bytes: usize) -> u128 {
    (bytes as u128 + ACCOUNT_OVERHEAD) * RENT_PER_BYTE
}

fn kind_name(k: ProposalKind) -> &'static str {
    match k {
        ProposalKind::NewEvent => "new_event",
        ProposalKind::Market => "market",
    }
}

fn asset_name(a: Asset) -> &'static str {
    match a {
        Asset::Sol => "sol",
        Asset::Usdc => "usdc",
    }
}

/// The asset that would bring the pledges closer to the ideal mix, while the goal is not reached.
fn needs(p: &Proposal, sol: u128, usdc: u128, usable: u128) -> Value {
    if usable >= p.goal {
        return Value::Null;
    }
    let fill = |have: u128, ideal: u128| checked_mul_div(have, WAD, ideal.max(1), Rounding::Down).unwrap_or(u128::MAX);
    let a = if fill(sol, p.ideal_sol) < fill(usdc, p.ideal_usdc) { Asset::Sol } else { Asset::Usdc };
    json!(asset_name(a))
}

pub struct Catalog {
    pub events: Vec<Event>,
    pub markets: Vec<Market>,
    pub pools: PoolSet,
}

impl View<'_> {
    fn catalog(&self) -> Catalog {
        Catalog {
            events: self.snap.events.values().cloned().collect(),
            markets: self.snap.markets.values().cloned().collect(),
            pools: PoolSet::new(self.snap.pools.values().cloned().collect()),
        }
    }

    fn proposal(&self, id: u64) -> Result<&Proposal, String> {
        self.snap.proposals.get(&id).ok_or_else(|| format!("UnknownProposal({id})"))
    }

    fn effective(&self, c: &Catalog, p: &Proposal) -> (ProposalStatus, VoidReason) {
        cat::effective_status(self.config, p, &c.events, self.now)
    }

    fn is_live(&self, c: &Catalog, p: &Proposal) -> bool {
        self.effective(c, p).0.is_live()
    }

    fn spot(&self, c: &Catalog) -> Check<SpotRef> {
        cat::spot_reference(self.config, &c.markets, &c.pools, self.now)
    }

    /// `(S_ref, odds, prices)` a live proposal would open at now.
    fn preview_shape(&self, c: &Catalog, p: &Proposal) -> Option<(u128, Vec<u128>, Vec<u128>)> {
        let s_ref = self.spot(c).ok()?.s_ref;
        let shape = cat::proposal_shape(self.config, p, &c.events, &c.markets, &c.pools, s_ref, self.now).ok()?;
        Some((s_ref, shape.q, shape.p))
    }

    fn open_check(&self, c: &Catalog, p: &Proposal) -> Check<cat::OpenPlan> {
        if p.status == ProposalStatus::Opening {
            // the crank is under way: the plan is fixed, only `open_pools` is left
            return Err(format!("AlreadyOpen({}, {})", p.id, p.open.market_id));
        }
        cat::open_check(self.config, p, &c.events, &c.markets, &c.pools, self.now)
    }

    fn cheap_blocker(&self, c: &Catalog, p: &Proposal) -> Option<String> {
        if self.config.pause.is_paused(PauseFlag::Mint) {
            return Some("Paused(mint)".to_string());
        }
        if p.status == ProposalStatus::Review {
            return Some(format!("NotApproved({})", p.id));
        }
        if self.now < p.open_not_before_sec {
            return Some(format!("NoticePeriod({}, {})", p.id, p.open_not_before_sec));
        }
        p.events()
            .into_iter()
            .find(|e| c.events.iter().any(|x| x.id == *e && x.proposal_open))
            .map(|e| format!("EventDeciding({e})"))
    }

    fn new_event_json(&self, p: &Proposal, full: bool) -> Value {
        if p.kind != ProposalKind::NewEvent {
            return Value::Null;
        }
        let terms = json!({ "odds0_bps": p.terms.odds0_bps, "mult_bps": p.terms.mult_bps });
        let mut v = json!({
            "question": p.question,
            "outcome_names": p.outcome_names,
            "deadline_sec": p.deadline_sec,
            "category": p.category,
            "terms": terms,
        });
        if full {
            v["rule"] = json!(p.rule);
            v["source"] = json!(p.source);
        }
        v
    }

    /// A list row (NEAR's `ProposalSummary`).
    fn summary(&self, c: &Catalog, p: &Proposal, full: bool) -> Value {
        let (status, reason) = self.effective(c, p);
        let opened = (p.status == ProposalStatus::Opened).then(|| {
            let unlock = self
                .snap
                .markets
                .get(&p.open.market_id)
                .and_then(|m| m.seed.as_ref())
                .map_or(0, |v| v.unlock_at_sec);
            json!({
                "scenario_id": p.open.market_id,
                "opened_at_sec": p.open.opened_at_sec,
                "s_ref": s(p.open.s_ref),
                "shares": s(p.open.shares),
                "unlock_at_sec": unlock,
            })
        });
        let (pledged_sol, pledged_usdc) = if matches!(p.status, ProposalStatus::Opened | ProposalStatus::Opening) {
            (p.open.pledged_sol, p.open.pledged_usdc)
        } else {
            (p.escrow_sol, p.escrow_usdc)
        };
        let value = if matches!(p.status, ProposalStatus::Opened | ProposalStatus::Opening) {
            p.goal.max(1)
        } else {
            p.pledged_value()
        };
        let progress = checked_mul_div(value, 10_000, p.goal.max(1), Rounding::Down).unwrap_or(u128::MAX);
        let blocker = if status.is_live() { self.cheap_blocker(c, p) } else { None };
        let status_name = match status {
            ProposalStatus::Opening => "pledging",
            other => other.name(),
        };
        json!({
            "proposal_id": p.id,
            "kind": kind_name(p.kind),
            "proposer": p.proposer.to_string(),
            "status": status_name,
            "void_reason": (status == ProposalStatus::Void).then(|| reason.name()),
            "blocker": blocker,
            "event_ids": p.events(),
            "world_count": p.world_count,
            "new_event": self.new_event_json(p, full),
            "category": p.category,
            "deadline_sec": p.deadline_sec,
            "created_at_sec": p.created_at_sec,
            "approved_at_sec": p.approved_at_sec,
            "expires_at_sec": p.expires_at_sec,
            "open_not_before_sec": p.open_not_before_sec,
            "goal": s(p.goal),
            "ideal_sol": s(p.ideal_sol),
            "ideal_usdc": s(p.ideal_usdc),
            "s_hint": s(p.s_hint),
            "pledged_sol": s(pledged_sol),
            "pledged_usdc": s(pledged_usdc),
            "pledgers": p.pledgers,
            "progress_bps": u32::try_from(progress).unwrap_or(u32::MAX),
            "bond": s(u128::from(p.bond)),
            "reserve": s(u128::from(p.reserve)),
            "seed_lock_sec": p.seed_lock_sec,
            "opened": opened,
        })
    }

    pub fn get_proposal(&self, a: &Args) -> Out {
        let Some(p) = self.snap.proposals.get(&a.u64("proposal_id")?) else {
            return Ok(Value::Null);
        };
        let c = self.catalog();
        let (status, _) = self.effective(&c, p);
        let live = status.is_live() || status == ProposalStatus::Opening;
        let blocker = if live && status != ProposalStatus::Opening { self.open_check(&c, p).err() } else { None };
        let status_name = match status {
            ProposalStatus::Opening => "ready",
            ProposalStatus::Pledging => match &blocker {
                None => "ready",
                Some(b) if b.starts_with("GoalNotReached") => "pledging",
                Some(_) => "waiting",
            },
            other => other.name(),
        };
        let mut v = self.summary(&c, p, true);
        v["status"] = json!(status_name);
        v["blocker"] = json!(blocker);
        v["preview"] = if live { self.opening_preview_of(&c, p) } else { Value::Null };
        Ok(v)
    }

    pub fn list_proposals(&self, a: &Args) -> Out {
        let limit = a.opt_u64("limit")?.unwrap_or(PROPOSALS_DEFAULT_LIMIT).clamp(1, PROPOSALS_MAX_LIMIT) as usize;
        let filter = a.opt_str("filter").unwrap_or("all");
        if !["live", "review", "pledging", "opened", "closed", "all"].contains(&filter) {
            return Err(format!("BadFilter({filter})"));
        }
        let count = self.config.proposal_count;
        let mut id = a.opt_u64("from_id")?.unwrap_or(count).min(count);
        let c = self.catalog();
        let mut scanned = 0;
        let mut out = Vec::new();
        while id > 0 && scanned < 4 * limit && out.len() < limit {
            scanned += 1;
            if let Some(p) = self.snap.proposals.get(&id) {
                let (status, _) = self.effective(&c, p);
                let keep = match filter {
                    "live" => status.is_live() || status == ProposalStatus::Opening,
                    "review" => status == ProposalStatus::Review,
                    "pledging" => matches!(status, ProposalStatus::Pledging | ProposalStatus::Opening),
                    "opened" => status == ProposalStatus::Opened,
                    "closed" => status.is_terminal(),
                    _ => true,
                };
                if keep {
                    out.push(self.summary(&c, p, false));
                }
            }
            id -= 1;
        }
        Ok(json!({ "proposals": out, "next_from": (id > 0).then_some(id) }))
    }

    /// Live proposals using any of `events`, newest first.
    pub fn live_summaries(&self, events: &[u64], max: usize) -> Vec<Value> {
        let c = self.catalog();
        self.snap
            .proposals
            .values()
            .rev()
            .filter(|p| p.kind == ProposalKind::Market && p.events().iter().any(|e| events.contains(e)))
            .filter(|p| self.is_live(&c, p))
            .take(max)
            .map(|p| self.summary(&c, p, false))
            .collect()
    }

    pub fn proposals_of_event(&self, a: &Args) -> Out {
        Ok(Value::Array(self.live_summaries(&[a.u64("event_id")?], usize::MAX)))
    }

    fn pledge_json(&self, c: &Catalog, p: &Proposal, pledge: &Pledge) -> Value {
        let opened = p.status == ProposalStatus::Opened;
        let totals = cat::totals_of(p);
        let shares = totals.shares(pledge.sol, pledge.usdc);
        let (unused_sol, unused_usdc) = if opened && !pledge.unused_paid {
            totals.unused(pledge.sol, pledge.usdc)
        } else {
            (0, 0)
        };
        let market = opened.then(|| self.snap.markets.get(&p.open.market_id)).flatten();
        let have = shares.saturating_sub(pledge.withdrawn_shares);
        let max_withdrawable = match market {
            Some(m) => {
                let pools = self.pools_of(m);
                cat::depth_floor(self.config, m, &pools, have, self.now).map_or(have, |(_, max)| max)
            }
            None => 0,
        };
        let state = if opened {
            "seed"
        } else if self.effective(c, p).0.is_terminal() {
            "refundable"
        } else {
            "pledged"
        };
        json!({
            "proposal_id": p.id,
            "account_id": pledge.owner.to_string(),
            "sol": s(pledge.sol),
            "usdc": s(pledge.usdc),
            "state": state,
            "shares": opened.then(|| s(shares)),
            "withdrawn_shares": s(pledge.withdrawn_shares),
            "unused_sol": s(unused_sol),
            "unused_usdc": s(unused_usdc),
            "unused_paid": pledge.unused_paid,
            "unlock_at_sec": market.and_then(|m| m.seed.as_ref()).map_or(0, |v| v.unlock_at_sec),
            "max_withdrawable_shares": s(max_withdrawable),
        })
    }

    pub fn pledge_of(&self, a: &Args) -> Out {
        let (id, owner) = (a.u64("proposal_id")?, a.account("account_id")?);
        let (Some(pledge), Some(p)) = (self.snap.pledges.get(&(id, owner)), self.snap.proposals.get(&id)) else {
            return Ok(Value::Null);
        };
        Ok(self.pledge_json(&self.catalog(), p, pledge))
    }

    pub fn pledges_of(&self, a: &Args) -> Out {
        let owner = a.account("account_id")?;
        let c = self.catalog();
        Ok(Value::Array(
            self.snap
                .pledges
                .values()
                .filter(|x| x.owner == owner)
                .filter_map(|x| self.snap.proposals.get(&x.proposal_id).map(|p| self.pledge_json(&c, p, x)))
                .collect(),
        ))
    }

    pub fn pledge_preview(&self, a: &Args) -> Out {
        let p = self.proposal(a.u64("proposal_id")?)?;
        let asset = a.asset("asset")?;
        let amount = a.u128("amount")?;
        let c = self.catalog();
        let shape = self.preview_shape(&c, p);
        let plan = |sol: u128, usdc: u128| -> Option<SeedPlan> {
            let (s_ref, q, pr) = shape.as_ref()?;
            cat::plan_of(p, *s_ref, q, pr, sol, usdc).ok()
        };
        let (mut sol, mut usdc) = (p.escrow_sol, p.escrow_usdc);
        let before = plan(sol, usdc);
        match asset {
            Asset::Sol => sol = sol.saturating_add(amount),
            Asset::Usdc => usdc = usdc.saturating_add(amount),
        }
        let after = plan(sol, usdc);
        let usable = |x: &Option<SeedPlan>| x.as_ref().map_or(0, |x| x.usable_value);
        let used = |x: &Option<SeedPlan>| {
            x.as_ref().map_or(0, |x| match asset {
                Asset::Sol => x.used_wnear,
                Asset::Usdc => x.used_usdc,
            })
        };
        let usable_after = usable(&after);
        Ok(json!({
            "usable_before": s(usable(&before)),
            "usable_after": s(usable_after),
            "deployed_part": s(used(&after).saturating_sub(used(&before)).min(amount)),
            "goal_reached_after": usable_after >= p.goal && usable_after > 0,
            "needs": needs(p, sol, usdc, usable_after),
        }))
    }

    /// Rent of what opening `p` creates, in lamports.
    fn open_rent(p: &Proposal) -> u128 {
        let pools = 2 * usize::from(p.world_count).max(1) - 1;
        let event = match p.kind {
            ProposalKind::NewEvent => rent(Event::space(&p.question, &p.rule, &p.outcome_names, &p.source)),
            ProposalKind::Market => 0,
        };
        rent(8 + Market::INIT_SPACE) + pools as u128 * rent(8 + Pool::INIT_SPACE) + event
    }

    fn opening_preview_of(&self, c: &Catalog, p: &Proposal) -> Value {
        let n = usize::from(p.world_count);
        let blocker = if p.status == ProposalStatus::Opening { None } else { self.open_check(c, p).err() };
        let spot = self.spot(c).ok();
        let shape = spot
            .as_ref()
            .and_then(|sp| cat::proposal_shape(self.config, p, &c.events, &c.markets, &c.pools, sp.s_ref, self.now).ok());
        let plan = match (&spot, &shape) {
            (Some(sp), Some(sh)) => cat::plan_of(p, sp.s_ref, &sh.q, &sh.p, p.escrow_sol, p.escrow_usdc).ok(),
            _ => None,
        };
        let token = |asset: Asset, mask: u8| VerseKey::new(p.open.market_id, asset, mask).token_id();
        let usable = plan.as_ref().map_or(0, |x| x.usable_value);
        let (used_sol, used_usdc) = plan.as_ref().map_or((0, 0), |x| (x.used_wnear, x.used_usdc));
        json!({
            "can_open": blocker.is_none(),
            "blocker": blocker,
            "s_ref": spot.as_ref().map(|sp| s(sp.s_ref)),
            "anchors": spot.as_ref().map_or_else(Vec::new, |sp| sp
                .anchors
                .iter()
                .map(|(id, implied)| json!({ "scenario_id": id, "implied": s(*implied) }))
                .collect()),
            "references": shape.as_ref().map_or_else(Vec::new, |sh| sh
                .references
                .iter()
                .map(|r| json!({
                    "event_id": r.event_id,
                    "scenario_id": r.market_id,
                    "odds0": s(r.odds0),
                    "ratio0": s(r.ratio[0]),
                    "ratio1": s(r.ratio[1]),
                    "implied": s(r.implied),
                }))
                .collect()),
            "odds": shape.as_ref().map_or_else(|| sv(&vec![0; n]), |sh| sv(&sh.q)),
            "prices": shape.as_ref().map_or_else(|| sv(&vec![0; n]), |sh| sv(&sh.p)),
            "usable_value": s(usable),
            "used_sol": s(used_sol),
            "used_usdc": s(used_usdc),
            "unused_sol": s(p.escrow_sol.saturating_sub(used_sol)),
            "unused_usdc": s(p.escrow_usdc.saturating_sub(used_usdc)),
            "world_pools": plan.as_ref().map_or_else(Vec::new, |x| x
                .world
                .iter()
                .enumerate()
                .map(|(w, (a, u))| json!({ "world": w, "sol": s(*a), "usdc": s(*u) }))
                .collect()),
            "odds_pools": plan.as_ref().map_or_else(Vec::new, |x| x
                .odds_pools
                .iter()
                .map(|(m0, m1, a0, a1)| json!({ "mask0": m0, "mask1": m1, "amount0": s(*a0), "amount1": s(*a1) }))
                .collect()),
            "idle": plan.as_ref().map_or_else(Vec::new, |x| x
                .idle
                .iter()
                .map(|(asset, mask, amount)| {
                    let asset = match asset {
                        multiverse_math::seed::SeedAsset::Wnear => Asset::Sol,
                        multiverse_math::seed::SeedAsset::Usdc => Asset::Usdc,
                    };
                    json!({ "token_id": token(asset, *mask), "amount": s(*amount) })
                })
                .collect()),
            "idle_value": s(plan.as_ref().map_or(0, |x| x.idle_value)),
            "thinnest_world_usdc": s(plan.as_ref().and_then(|x| x.world.iter().map(|(_, u)| *u).min()).unwrap_or(0)),
            "needs": needs(p, p.escrow_sol, p.escrow_usdc, usable),
            "storage_estimate": s(Self::open_rent(p)),
            "reserve_available": s(u128::from(p.reserve)),
        })
    }

    pub fn opening_preview(&self, a: &Args) -> Out {
        let p = self.proposal(a.u64("proposal_id")?)?;
        Ok(self.opening_preview_of(&self.catalog(), p))
    }

    pub fn seed_vault(&self, a: &Args) -> Out {
        let Some(m) = self.snap.markets.get(&a.u64("scenario_id")?) else {
            return Ok(Value::Null);
        };
        let Some(vault) = m.seed.as_ref() else {
            return Ok(Value::Null);
        };
        let positions: Vec<Value> = m
            .pool_ids
            .iter()
            .filter_map(|id| self.snap.pools.get(id))
            .map(|pool| {
                let pos = pool.seed_position;
                let amm = pool.amm.to_math();
                let (a0, a1) = if pos.liquidity == 0 {
                    (0, 0)
                } else {
                    amm.amounts_for_liquidity(pos.liquidity, Rounding::Down).unwrap_or((0, 0))
                };
                let fees = pos.to_math().pending_fees(&amm);
                json!({
                    "pool_id": pool.id,
                    "liquidity": s(pos.liquidity),
                    "amount0": s(a0),
                    "amount1": s(a1),
                    "fees0": s(fees.0),
                    "fees1": s(fees.1),
                })
            })
            .collect();
        Ok(json!({
            "proposal_id": vault.proposal_id,
            "supply": s(vault.supply),
            "unlock_at_sec": vault.unlock_at_sec,
            "positions": positions,
            "idle": vault
                .idle
                .iter()
                .map(|t| json!({ "token_id": VerseKey::new(m.id, t.asset, t.mask).token_id(), "amount": s(t.amount) }))
                .collect::<Vec<_>>(),
        }))
    }

    pub fn preview_seed_withdraw(&self, a: &Args) -> Out {
        let id = a.u64("proposal_id")?;
        let owner = a.account("account_id")?;
        let p = self.proposal(id)?;
        if p.status != ProposalStatus::Opened {
            return Err(format!("NotOpen({id})"));
        }
        let pledge = self.snap.pledges.get(&(id, owner)).ok_or_else(|| format!("NoPledge({id}, {owner})"))?;
        let m = self.market(p.open.market_id)?;
        let vault = m.seed.as_ref().ok_or_else(|| format!("NotOpen({id})"))?;
        let pools = self.pools_of(m);
        let have = cat::shares_left(p, pledge);
        let max_shares = cat::depth_floor(self.config, m, &pools, have, self.now).map_or(have, |(_, max)| max);
        let shares = a.opt_u128("shares")?.unwrap_or(have);
        let exit = cat::seed_exit_preview(m, &pools, shares);
        let locked = self.now < vault.unlock_at_sec && !masks::is_single_world(m.possible);
        Ok(json!({
            "sol_out": s(exit.merged[0]),
            "usdc_out": s(exit.merged[1]),
            "tokens": exit
                .tokens
                .iter()
                .map(|(asset, mask, amount)| json!({ "token_id": VerseKey::new(m.id, *asset, *mask).token_id(), "amount": s(*amount) }))
                .collect::<Vec<_>>(),
            "max_shares": s(max_shares),
            "locked_until_sec": if locked { vault.unlock_at_sec } else { 0 },
            "per_world": { "sol": sv(&exit.per_world[0]), "usdc": sv(&exit.per_world[1]) },
        }))
    }

    /// The proposal holding an event set (live or ended but not settled yet).
    fn set_holder(&self, key: [u64; 3]) -> Option<&Proposal> {
        self.snap
            .proposals
            .values()
            .find(|p| p.kind == ProposalKind::Market && p.status.is_live() && p.event_ids == key)
    }

    fn question_holder(&self, question: &str) -> Option<&Proposal> {
        let hash = question_hash(question);
        self.snap
            .proposals
            .values()
            .find(|p| p.kind == ProposalKind::NewEvent && p.status.is_live() && question_hash(&p.question) == hash)
    }

    fn listed_market(&self, key: [u64; 3]) -> Option<u64> {
        self.snap
            .markets
            .values()
            .find(|m| m.listed && event_set_key(&m.event_ids) == key)
            .map(|m| m.id)
    }

    pub fn market_check(&self, a: &Args) -> Out {
        let ids = a.u64s("event_ids")?;
        let params = &self.config.market_params;
        let key = event_set_key(&ids);
        let mut canonical = ids.clone();
        canonical.sort_unstable();
        let world_count: u8 = if ids.is_empty() || ids.len() > cat::MAX_PROPOSAL_EVENTS { 0 } else { 1 << ids.len() };
        let c = self.catalog();
        let holder = self.set_holder(key);
        let live_proposal = holder.filter(|p| self.is_live(&c, p)).map(|p| p.id);
        let mut blocker = None;
        let (mut goal, mut ideal_sol, mut ideal_usdc, mut expires) = (0, 0, 0, 0);
        match cat::check_market(self.config, &ids, &c.events, &c.markets, &c.pools, None, self.now) {
            Ok(plan) => {
                goal = plan.priced.goal;
                ideal_sol = plan.priced.ideal_sol;
                ideal_usdc = plan.priced.ideal_usdc;
                expires = plan.expires_at_sec;
                if let Some(pid) = live_proposal {
                    blocker = Some(format!("ProposalExists({pid})"));
                }
            }
            Err(e) => blocker = Some(e),
        }
        Ok(json!({
            "canonical": canonical,
            "world_count": world_count,
            "blocker": blocker,
            "listed_market": self.listed_market(key),
            "live_proposal": live_proposal,
            "goal": s(goal),
            "ideal_sol": s(ideal_sol),
            "ideal_usdc": s(ideal_usdc),
            "bond": s(u128::from(params.bond_market)),
            "reserve": s(u128::from(params.reserve_for(world_count))),
            "expires_at_sec": expires,
        }))
    }

    pub fn event_check(&self, a: &Args) -> Out {
        let question = a.opt_str("question").unwrap_or_default().to_string();
        let terms_v = a.0.get("terms").cloned().unwrap_or(Value::Null);
        let mult = terms_v.get("mult_bps").and_then(Value::as_array);
        let bps = |v: Option<&Value>| v.and_then(Value::as_u64).unwrap_or(0) as u16;
        let terms = OpeningTerms {
            odds0_bps: bps(terms_v.get("odds0_bps")),
            mult_bps: [bps(mult.and_then(|m| m.first())), bps(mult.and_then(|m| m.get(1)))],
        };
        let deadline = a.opt_u64("deadline_sec")?.unwrap_or(0);
        let params = &self.config.market_params;
        let c = self.catalog();
        let live_proposal = self.question_holder(&question).filter(|p| self.is_live(&c, p)).map(|p| p.id);
        let spot = self.spot(&c);
        let shape = spot.as_ref().ok().and_then(|sp| {
            let shape = cat::kind_a_shape(&terms, sp.s_ref, params).ok()?;
            let goal = cat::goal_of(&shape, sp.s_ref, params).ok();
            Some((shape, goal))
        });
        let blocker = cat::check_terms(&terms, params)
            .map(|_| ())
            .and_then(|_| cat::check_deadline(deadline, params, self.now))
            .and_then(|_| live_proposal.map_or(Ok(()), |pid| Err(format!("ProposalExists({pid})"))))
            .and_then(|_| spot.as_ref().map(|_| ()).map_err(Clone::clone))
            .err();
        let pair = |v: Option<&Vec<u128>>| -> Value {
            let v = v.cloned().unwrap_or_default();
            json!([s(v.first().copied().unwrap_or(0)), s(v.get(1).copied().unwrap_or(0))])
        };
        let (goal, ideal_sol, ideal_usdc) = shape.as_ref().and_then(|(_, g)| *g).unwrap_or((0, 0, 0));
        Ok(json!({
            "blocker": blocker,
            "live_proposal": live_proposal,
            "goal": s(goal),
            "ideal_sol": s(ideal_sol),
            "ideal_usdc": s(ideal_usdc),
            "s_ref": spot.as_ref().ok().map(|sp| s(sp.s_ref)),
            "odds": pair(shape.as_ref().map(|(sh, _)| &sh.q)),
            "prices": pair(shape.as_ref().map(|(sh, _)| &sh.p)),
            "bond": s(u128::from(params.bond_new_event)),
            "reserve": s(u128::from(params.reserve_for(2))),
        }))
    }

    pub fn market_of_events(&self, a: &Args) -> Out {
        let ids = a.u64s("event_ids")?;
        let key = event_set_key(&ids);
        let c = self.catalog();
        Ok(json!({
            "canonical": key.iter().copied().filter(|x| *x != 0).collect::<Vec<_>>(),
            "listed_market": self.listed_market(key),
            "live_proposal": self.set_holder(key).filter(|p| self.is_live(&c, p)).map(|p| p.id),
        }))
    }

    pub fn reference_market_of(&self, a: &Args) -> Out {
        Ok(json!(self.snap.events.get(&a.u64("event_id")?).and_then(cat::reference_market_id)))
    }

    fn proposal_ref(p: &Proposal) -> Value {
        json!({
            "proposal_id": p.id,
            "proposer": p.proposer.to_string(),
            "kind": kind_name(p.kind),
            "event_ids": p.events(),
            "question": p.question,
        })
    }

    /// For the app's transactions: ended proposals still holding something an action needs (an event set, a
    /// question, a slot on an event, the proposer's live count), to `settle_proposal` first.
    pub fn settle_first(&self, a: &Args) -> Out {
        let c = self.catalog();
        let account = a.opt_account("account_id")?;
        let events = a.opt_u64s("event_ids")?.unwrap_or_default();
        let question = a.opt_str("question");
        let key = (!events.is_empty()).then(|| event_set_key(&events));
        let hash = question.map(question_hash);
        let out: Vec<Value> = self
            .snap
            .proposals
            .values()
            .filter(|p| p.status.is_live() && self.effective(&c, p).0.is_terminal())
            .filter(|p| {
                account == Some(p.proposer)
                    || (p.kind == ProposalKind::Market && p.events().iter().any(|e| events.contains(e)))
                    || key == Some(p.event_ids)
                    || (p.kind == ProposalKind::NewEvent && hash == Some(question_hash(&p.question)))
            })
            .map(Self::proposal_ref)
            .collect();
        Ok(Value::Array(out))
    }

    /// The pricing accounts an opening or a proposal reads: the anchor markets, the reference market of each event,
    /// every market of the event with the fewest (to prove no market exists on the set), as market ids.
    pub fn pricing_markets(&self, a: &Args) -> Out {
        let events = a.opt_u64s("event_ids")?.unwrap_or_default();
        let mut ids: Vec<u64> = self.config.market_params.anchors.iter().copied().filter(|x| *x != 0).collect();
        let mut fewest: Option<&Event> = None;
        for e in &events {
            let Some(ev) = self.snap.events.get(e) else { continue };
            if let Some(m) = cat::reference_market_id(ev) {
                ids.push(m);
            }
            if fewest.is_none_or(|f| ev.market_ids.len() < f.market_ids.len()) {
                fewest = Some(ev);
            }
        }
        if let Some(ev) = fewest {
            ids.extend(ev.market_ids.iter().copied());
        }
        ids.sort_unstable();
        ids.dedup();
        let with_pools: Vec<Value> = ids
            .iter()
            .filter_map(|id| self.snap.markets.get(id))
            .map(|m| json!({ "scenario_id": m.id, "pool_ids": m.pool_ids }))
            .collect();
        Ok(Value::Array(with_pools))
    }

    /// The proposal's crank state: the next ids an opening step creates.
    pub fn open_steps(&self, a: &Args) -> Out {
        let p = self.proposal(a.u64("proposal_id")?)?;
        Ok(json!({
            "proposal_id": p.id,
            "status": p.status.name(),
            "kind": kind_name(p.kind),
            "proposer": p.proposer.to_string(),
            "event_ids": p.events(),
            "question": p.question,
            "market_id": p.open.market_id,
            "next_event_id": self.config.event_count + 1,
            "next_market_id": self.config.market_count + 1,
            "next_pool_id": self.config.pool_count + 1,
            "pending_pools": p.pending.len(),
            "pools_to_create": if p.status == ProposalStatus::Opening { p.pending.len() } else { 2 * usize::from(p.world_count) - 1 },
        }))
    }
}

/// Live proposals of the market's events, for `related_markets`.
pub fn related_proposals(v: &View, events: &[u64]) -> Value {
    Value::Array(v.live_summaries(events, 48))
}
