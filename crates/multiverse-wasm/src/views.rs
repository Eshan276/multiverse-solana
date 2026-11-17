//! The NEAR view methods over a snapshot. Field names, nesting and string-encoded integers match the NEAR
//! contract's JSON, with wNEAR renamed to SOL (`wnear_price` is `sol_price`, the asset `"wnear"` is `"sol"`), and
//! account ids are base58 public keys. Errors are the NEAR panic messages (`UnknownScenario(9)`).

use anchor_lang::prelude::Pubkey;
use multiverse::logic::core::verse_label as label_of;
use multiverse::logic::lending::{self, LiquidationState, Tier};
use multiverse::logic::orders::is_live_order;
use multiverse::logic::pools::{self, PoolSet};
use multiverse::logic::prices::{self, price_snapshot, PriceSnapshot, WorldStatus};
use multiverse::logic::{oracle, rootlp, router};
use multiverse::masks;
use multiverse::state::*;
use multiverse_math::fixed::{checked_mul_div, Rounding};
use multiverse_math::{irm, odds, price, risk};
use serde_json::{json, Map, Value};

use crate::snapshot::Snapshot;

pub type Out = Result<Value, String>;

pub const CODE_VERSION: &str = "solana-2.0.0";
pub const STATE_VERSION: u32 = 1;

fn s(x: u128) -> Value {
    Value::String(x.to_string())
}

fn so(x: Option<u128>) -> Value {
    x.map_or(Value::Null, s)
}

fn sv(v: &[u128]) -> Value {
    Value::Array(v.iter().map(|x| s(*x)).collect())
}

fn mul(a: u128, b: u128) -> u128 {
    checked_mul_div(a, b, WAD, Rounding::Down).unwrap_or(u128::MAX)
}

pub fn tier_name(t: Tier) -> &'static str {
    t.name()
}

// ---------------------------------------------------------------------------------------------------------------
// Arguments
// ---------------------------------------------------------------------------------------------------------------

pub struct Args<'a>(pub &'a Map<String, Value>);

impl Args<'_> {
    fn get(&self, k: &str) -> Option<&Value> {
        self.0.get(k).filter(|v| !v.is_null())
    }

    pub fn u64(&self, k: &str) -> Result<u64, String> {
        self.opt_u64(k)?.ok_or_else(|| format!("MissingArgument({k})"))
    }

    pub fn opt_u64(&self, k: &str) -> Result<Option<u64>, String> {
        match self.get(k) {
            None => Ok(None),
            Some(Value::Number(n)) => n.as_u64().map(Some).ok_or_else(|| format!("BadArgument({k})")),
            Some(Value::String(t)) => t.parse().map(Some).map_err(|_| format!("BadArgument({k})")),
            _ => Err(format!("BadArgument({k})")),
        }
    }

    pub fn u128(&self, k: &str) -> Result<u128, String> {
        self.opt_u128(k)?.ok_or_else(|| format!("MissingArgument({k})"))
    }

    pub fn opt_u128(&self, k: &str) -> Result<Option<u128>, String> {
        match self.get(k) {
            None => Ok(None),
            Some(Value::String(t)) => t.parse().map(Some).map_err(|_| format!("BadArgument({k})")),
            Some(Value::Number(n)) => n.as_u64().map(|x| Some(u128::from(x))).ok_or_else(|| format!("BadArgument({k})")),
            _ => Err(format!("BadArgument({k})")),
        }
    }

    pub fn u8(&self, k: &str) -> Result<u8, String> {
        u8::try_from(self.u64(k)?).map_err(|_| format!("BadArgument({k})"))
    }

    pub fn opt_bool(&self, k: &str) -> Option<bool> {
        self.get(k).and_then(Value::as_bool)
    }

    pub fn opt_str(&self, k: &str) -> Option<&str> {
        self.get(k).and_then(Value::as_str)
    }

    pub fn account(&self, k: &str) -> Result<Pubkey, String> {
        self.opt_account(k)?.ok_or_else(|| format!("MissingArgument({k})"))
    }

    pub fn opt_account(&self, k: &str) -> Result<Option<Pubkey>, String> {
        match self.opt_str(k) {
            None => Ok(None),
            Some(t) => t.parse::<Pubkey>().map(Some).map_err(|_| format!("BadAccountId({t})")),
        }
    }

    pub fn tier(&self) -> Result<Tier, String> {
        match self.opt_str("tier") {
            None => Ok(Tier::Normal),
            Some("normal") => Ok(Tier::Normal),
            Some("safe") => Ok(Tier::Safe),
            Some("bold") => Ok(Tier::Bold),
            Some(t) => Err(format!("UnknownTier({t})")),
        }
    }

    pub fn asset(&self, k: &str) -> Result<Asset, String> {
        let t = self.opt_str(k).ok_or_else(|| format!("MissingArgument({k})"))?;
        Asset::parse(t).ok_or_else(|| format!("WrongAsset({t})"))
    }

    pub fn opt_u64s(&self, k: &str) -> Result<Option<Vec<u64>>, String> {
        match self.get(k) {
            None => Ok(None),
            Some(_) => self.u64s(k).map(Some),
        }
    }

    pub fn u64s(&self, k: &str) -> Result<Vec<u64>, String> {
        match self.get(k) {
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| match v {
                    Value::Number(n) => n.as_u64().ok_or_else(|| format!("BadArgument({k})")),
                    Value::String(t) => t.parse().map_err(|_| format!("BadArgument({k})")),
                    _ => Err(format!("BadArgument({k})")),
                })
                .collect(),
            _ => Err(format!("MissingArgument({k})")),
        }
    }

    pub fn strings(&self, k: &str) -> Result<Vec<String>, String> {
        match self.get(k) {
            Some(Value::Array(a)) => Ok(a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()),
            _ => Err(format!("MissingArgument({k})")),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The view context
// ---------------------------------------------------------------------------------------------------------------

pub struct View<'a> {
    pub snap: &'a Snapshot,
    pub config: &'a Config,
    pub now: u64,
}

pub struct MarketCtx {
    pub market: Market,
    pub pools: PoolSet,
    pub snap: PriceSnapshot,
}

impl<'a> View<'a> {
    pub fn new(snap: &'a Snapshot) -> Result<Self, String> {
        let config = snap.config.as_ref().ok_or("NotInitialized")?;
        Ok(Self {
            snap,
            config,
            now: snap.now,
        })
    }

    pub fn market(&self, id: u64) -> Result<&'a Market, String> {
        self.snap.markets.get(&id).ok_or_else(|| format!("UnknownScenario({id})"))
    }

    pub fn event(&self, id: u64) -> Result<&'a Event, String> {
        self.snap.events.get(&id).ok_or_else(|| format!("UnknownEvent({id})"))
    }

    pub fn pools_of(&self, m: &Market) -> PoolSet {
        PoolSet::new(m.pool_ids.iter().filter_map(|id| self.snap.pools.get(id).cloned()).collect())
    }

    /// The market with interest projected to now, its pools and its price snapshot.
    pub fn ctx(&self, id: u64) -> Result<MarketCtx, String> {
        let m = self.market(id)?;
        let pools = self.pools_of(m);
        let snap = price_snapshot(self.config, m, &pools, self.now);
        Ok(MarketCtx {
            market: lending::projected(m, self.now),
            pools,
            snap,
        })
    }

    fn events_of_market(&self, m: &Market) -> Vec<&'a Event> {
        m.event_ids.iter().filter_map(|e| self.snap.events.get(e)).collect()
    }

    pub fn label(&self, m: &Market, mask: u8) -> String {
        label_of(m, &self.events_of_market(m), mask)
    }

    fn symbol(&self, asset: Asset) -> &str {
        &self.config.asset(asset).symbol
    }

    pub fn verse_name(&self, m: &Market, asset: Asset, mask: u8) -> String {
        format!("{}-if-{}", self.symbol(asset), self.label(m, mask))
    }

    fn world_spot_price(&self, m: &Market, w: u8) -> Option<u128> {
        let id = m.world_pool(w)?;
        self.snap.pools.get(&id)?.amm.to_math().price_wad()
    }

    pub fn odds_of(&self, m: &Market) -> (Vec<u128>, bool) {
        let q = odds::odds(m.world_count, m.possible, |x, y| {
            let p = self.snap.pools.get(&m.between_pool(x, y)?)?;
            odds::share_x(p.amm.reserve0, p.amm.reserve1)
        });
        match q {
            Some(q) => (q, true),
            None => (vec![0; usize::from(m.world_count)], false),
        }
    }

    fn implied_spot_of(&self, m: &Market) -> u128 {
        let (q, known) = self.odds_of(m);
        if !known {
            return 0;
        }
        odds::implied_spot(&q, m.possible, |w| self.world_spot_price(m, w)).unwrap_or(0)
    }

    fn spot_price_wad(&self) -> u128 {
        self.snap
            .pools
            .get(&self.config.spot_pool)
            .and_then(|p| p.amm.to_math().price_wad())
            .unwrap_or(0)
    }

    fn demo(&self) -> Option<Value> {
        serde_json::from_str(&self.config.demo_record).ok()
    }

    fn proposed_by(e: &Event) -> Value {
        match e.proposed_by {
            ProposedBy::Nobody => Value::Null,
            ProposedBy::Admin => json!("admin"),
            ProposedBy::Reporter => json!("reporter"),
        }
    }

    pub fn event_view(&self, e: &Event) -> Value {
        json!({
            "id": e.id,
            "question": e.question,
            "rule": e.rule,
            "outcome_names": e.outcome_names,
            "deadline_sec": e.deadline_sec,
            "proposed_at_sec": e.proposed_at_sec,
            "proposed_outcome": e.proposed_outcome,
            "proposal_open": e.proposal_open,
            "finalized": e.finalized,
            "outcome": e.outcome,
            "finalizable_at_sec": oracle::finalizable_at(self.config, e),
            "proposed_by": Self::proposed_by(e),
            "market_ids": e.market_ids,
        })
    }

    fn events_json(&self, m: &Market) -> Value {
        Value::Array(self.events_of_market(m).into_iter().map(|e| self.event_view(e)).collect())
    }

    fn past_fed_event(&self) -> Value {
        let id = match self.demo().as_ref().and_then(|d| d.get("past_fed_event").cloned()) {
            Some(Value::Number(n)) => n.as_u64(),
            Some(Value::String(t)) if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) => t.parse().ok(),
            _ => None,
        };
        id.and_then(|id| self.snap.events.get(&id))
            .map_or(Value::Null, |e| self.event_view(e))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Orders
    // -----------------------------------------------------------------------------------------------------------

    pub fn order_view(o: &Order, market: u64, mask: u8) -> Value {
        json!({
            "id": o.id.to_string(),
            "maker": o.maker.to_string(),
            "scenario_id": market,
            "mask": mask,
            "side": o.side.name(),
            "price": s(o.price),
            "amount": s(o.amount),
            "remaining": s(o.remaining),
            "escrow": s(o.escrow),
            "expiry_sec": o.expiry_sec,
            "epoch": o.epoch,
        })
    }

    /// `(bids, asks)` live on single-world verse `w`, best first, at most `limit` each.
    pub fn world_book(&self, m: &Market, w: u8, limit: usize) -> (Vec<Value>, Vec<Value>) {
        if w >= m.world_count || !masks::contains(m.possible, w) {
            return (vec![], vec![]);
        }
        let mask = 1u8 << w;
        let Some(book) = self.snap.books.get(&(m.id, mask)) else {
            return (vec![], vec![]);
        };
        let mut bids: Vec<&Order> = Vec::new();
        let mut asks: Vec<&Order> = Vec::new();
        for o in book.orders.iter().filter(|o| is_live_order(m, mask, o, self.now)) {
            match o.side {
                Side::Bid => bids.push(o),
                Side::Ask => asks.push(o),
            }
        }
        bids.sort_by(|a, b| b.price.cmp(&a.price).then(a.id.cmp(&b.id)));
        asks.sort_by(|a, b| a.price.cmp(&b.price).then(a.id.cmp(&b.id)));
        let views = |v: Vec<&Order>| v.into_iter().take(limit).map(|o| Self::order_view(o, m.id, mask)).collect();
        (views(bids), views(asks))
    }

    pub fn orders_by_maker(&self, maker: &Pubkey, market: u64) -> Vec<Value> {
        let mut out: Vec<(u64, Value)> = self
            .snap
            .books
            .range((market, 0)..=(market, u8::MAX))
            .flat_map(|((_, mask), b)| {
                b.orders
                    .iter()
                    .filter(|o| &o.maker == maker && o.is_open())
                    .map(move |o| (o.id, Self::order_view(o, market, *mask)))
            })
            .collect();
        out.sort_by_key(|(id, _)| *id);
        out.into_iter().map(|(_, v)| v).collect()
    }

    fn snapshot_orders(&self, m: &Market, viewer: Option<&Pubkey>) -> Vec<Value> {
        let per_side = 25usize.min(100 / usize::from(m.world_count.max(1)));
        let mut orders = Vec::new();
        for w in 0..m.world_count {
            let (b, a) = self.world_book(m, w, per_side);
            orders.extend(b);
            orders.extend(a);
        }
        if let Some(v) = viewer {
            for o in self.orders_by_maker(v, m.id) {
                if !orders.iter().any(|seen| seen["id"] == o["id"]) {
                    orders.push(o);
                }
            }
        }
        orders
    }

    /// NEAR kept the last world prices after each swap; here they are rebuilt from the world pools' TWAP rings:
    /// at every observation time, each world's price at its latest tick by then.
    fn impact(&self, m: &Market) -> Vec<Value> {
        let rings: Vec<Vec<ObservationState>> = (0..m.world_count)
            .map(|w| {
                m.world_pool(w)
                    .and_then(|id| self.snap.pools.get(&id))
                    .map(|p| p.twap().observations().map(|o| ObservationState { timestamp: o.timestamp, tick_cumulative: o.tick_cumulative, tick: o.tick }).collect())
                    .unwrap_or_default()
            })
            .collect();
        let mut times: Vec<u64> = rings.iter().flatten().map(|o| o.timestamp).collect();
        times.sort_unstable();
        times.dedup();
        let start = times.len().saturating_sub(64);
        times[start..]
            .iter()
            .map(|t| {
                let prices: Vec<u128> = rings
                    .iter()
                    .map(|r| {
                        r.iter()
                            .rev()
                            .find(|o| o.timestamp <= *t)
                            .and_then(|o| price::wnear_price_at_tick(o.tick, true))
                            .unwrap_or(0)
                    })
                    .collect();
                json!({ "at_sec": t, "prices": sv(&prices) })
            })
            .collect()
    }

    // -----------------------------------------------------------------------------------------------------------
    // Scenario and account snapshots
    // -----------------------------------------------------------------------------------------------------------

    fn pieces_all_tiers(&self, m: &Market, a: &Pubkey) -> Vec<CollateralPiece> {
        Tier::ALL
            .into_iter()
            .filter_map(|t| self.snap.loans.get(&(m.id, t.code(), *a)))
            .flat_map(|l| l.pieces.iter().copied())
            .collect()
    }

    pub fn scenario_snapshot(&self, m: &Market, account: Option<&Pubkey>) -> Value {
        let (q, odds_known) = self.odds_of(m);
        let pieces = account.map(|a| self.pieces_all_tiers(m, a)).unwrap_or_default();
        let worlds: Vec<Value> = (0..m.world_count)
            .map(|w| {
                let mask = 1u8 << w;
                let i = usize::from(w);
                let price = self.world_spot_price(m, w);
                let held = |asset| account.map_or(0, |a| self.snap.verse_balance(m.id, a, asset, mask));
                let posted = |asset: Asset| -> u128 {
                    pieces
                        .iter()
                        .filter(|p| matches!(p.key, CollateralKey::Verse { asset: x, mask: k } if x == asset && masks::contains(k, w)))
                        .map(|p| p.amount)
                        .sum()
                };
                let possible = masks::contains(m.possible, w);
                let backed = !possible
                    || (m.world_supply[0][i] == m.reserves[0] && m.world_supply[1][i] == m.reserves[1]);
                json!({
                    "index": w,
                    "mask": mask,
                    "label": self.label(m, mask),
                    "possible": possible,
                    "pool_initialized": price.is_some(),
                    "sol_price": s(price.unwrap_or(0)),
                    "backed": backed,
                    "sol_token_id": VerseKey::new(m.id, Asset::Sol, mask).token_id(),
                    "usdc_token_id": VerseKey::new(m.id, Asset::Usdc, mask).token_id(),
                    "user_sol": s(held(Asset::Sol)),
                    "user_usdc": s(held(Asset::Usdc)),
                    "collateral_sol": s(posted(Asset::Sol)),
                    "collateral_usdc": s(posted(Asset::Usdc)),
                    "odds": s(q[i]),
                    "pool_id": m.world_pool(w),
                })
            })
            .collect();
        json!({
            "scenario_id": m.id,
            "world_count": m.world_count,
            "possible": m.possible,
            "resolution_count": m.resolution_count,
            "halted": m.halted(),
            "event_ids": m.event_ids,
            "spot_price": s(self.spot_price_wad()),
            "worlds": worlds,
            "odds_known": odds_known,
            "implied_spot": s(self.implied_spot_of(m)),
        })
    }

    pub fn tier_config_view(c: &TierConfig) -> Value {
        json!({
            "lltv": s(c.lltv),
            "borrow_ltv": s(c.borrow_ltv),
            "liquidation_bonus": s(c.liquidation_bonus),
            "reserve_factor": s(c.reserve_factor),
            "rate_base": s(c.rate_base),
            "rate_slope1": s(c.rate_slope1),
            "rate_slope2": s(c.rate_slope2),
            "rate_kink": s(c.rate_kink),
            "max_utilization": s(c.max_utilization),
            "borrow_cap": if c.borrow_cap == u128::MAX { Value::Null } else { s(c.borrow_cap) },
        })
    }

    pub fn market_view(m: &Market, tier: Tier) -> Value {
        let t = &m.tiers[tier.index()];
        let (lm, st) = (&t.market, &t.state);
        let c = &st.config;
        let utilization = irm::utilization(lm.total_borrow_assets, lm.total_supply_assets);
        let rate = lending::curve(c).rate(utilization);
        json!({
            "total_supply": s(lm.total_supply_assets),
            "total_borrow": s(lm.total_borrow_assets),
            "total_supply_shares": s(lm.total_supply_shares),
            "total_borrow_shares": s(lm.total_borrow_shares),
            "utilization": s(utilization),
            "supply_rate_per_sec": s(irm::supply_rate(rate, lm.total_supply_assets, lm.total_borrow_assets, c.reserve_factor)),
            "borrow_rate_per_sec": s(rate),
            "last_update_sec": lm.last_update,
            "tier": tier.name(),
            "insurance": s(st.insurance),
            "liquid": s(lm.liquid()),
            "bad_debt_covered": s(st.bad_debt_covered),
            "bad_debt_socialized": s(st.bad_debt_socialized),
            "borrowers": t.borrowers,
            "frozen": st.frozen,
            "config": Self::tier_config_view(c),
        })
    }

    fn empty_loan(owner: Pubkey, market: u64, tier: Tier) -> Loan {
        Loan {
            owner,
            market_id: market,
            tier: tier.code(),
            bump: 0,
            borrow_shares: 0,
            pieces: Vec::new(),
        }
    }

    pub fn account_view(&self, ctx: &MarketCtx, tier: Tier, account: Option<&Pubkey>) -> Result<Value, String> {
        let m = &ctx.market;
        let (worlds, possible, root, sid) = (m.world_count, m.possible, m.root(), m.id);
        let t = &m.tiers[tier.index()];
        let c = &t.state.config;
        let market = Self::market_view(m, tier);
        let borrow_block = ctx.snap.borrow_block().map(|b| b.error());
        let statuses: Vec<WorldStatus> = ctx.snap.statuses();
        let liq_px = ctx.snap.prices(prices::PriceMode::Liquidate);
        let mut v = json!({
            "debt": "0",
            "health_factor": null,
            "worst_world": risk::worst_world(&vec![0; usize::from(worlds)], possible).map(|(w, _)| w),
            "collateral_values": vec!["0"; usize::from(worlds)],
            "world_price_ok": statuses.iter().map(|s| *s == WorldStatus::Trusted).collect::<Vec<_>>(),
            "collateral": [],
            "supplied": "0",
            "supply_principal": "0",
            "market_supply": market["total_supply"],
            "market_borrow": market["total_borrow"],
            "utilization": market["utilization"],
            "borrow_rate_per_sec": market["borrow_rate_per_sec"],
            "supply_rate_per_sec": market["supply_rate_per_sec"],
            "lltv": s(c.lltv),
            "liquidation": "none",
            "unpriced_world": null,
            "tier": tier.name(),
            "borrow_ltv": s(c.borrow_ltv),
            "borrow_health_factor": null,
            "borrow_limit": "0",
            "max_borrow": "0",
            "liquidation_bonus": s(c.liquidation_bonus),
            "insurance": s(t.state.insurance),
            "min_loan": s(self.config.lending.min_loan),
            "frozen": t.state.frozen,
            "max_repay": "0",
            "write_off_ready": false,
            "world_status": statuses.iter().map(|s| s.name()).collect::<Vec<_>>(),
            "borrow_block": borrow_block,
            "liquidation_factor": s(liq_px.factor),
        });
        let Some(account) = account else {
            return Ok(v);
        };
        let loan = self
            .snap
            .loans
            .get(&(sid, tier.code(), *account))
            .cloned()
            .unwrap_or_else(|| Self::empty_loan(*account, sid, tier));
        let a = lending::assess(self.config, m, tier, &loan, &ctx.snap, self.now).map_err(|e| e.message())?;
        v["debt"] = s(a.debt);
        v["health_factor"] = so(a.liq_health.hf);
        v["worst_world"] = json!(risk::worst_world(&a.liq.values, a.liq.possible).map(|(w, _)| w));
        v["collateral_values"] = sv(&a.liq.values);
        v["collateral"] = Value::Array(
            loan.pieces
                .iter()
                .map(|p| {
                    let asset = p.key.asset();
                    let is_real = matches!(p.key, CollateralKey::Real(_));
                    let mask = p.key.mask(root);
                    json!({
                        "token_id": p.key.piece_id(sid),
                        "label": if is_real { self.symbol(asset).to_string() } else { self.verse_name(m, asset, mask) },
                        "asset": asset.as_str(),
                        "mask": mask,
                        "is_real": is_real,
                        "amount": s(p.amount),
                    })
                })
                .collect(),
        );
        let lm = &t.market;
        let dep = self.snap.deposits.get(&(sid, tier.code(), *account));
        v["supplied"] = s(multiverse_math::shares::to_assets_down(
            dep.map_or(0, |d| d.shares),
            lm.total_supply_assets,
            lm.total_supply_shares,
        ));
        v["supply_principal"] = s(dep.map_or(0, |d| d.principal));
        v["liquidation"] = json!(a.status.name());
        v["unpriced_world"] = json!(a.unpriced_world);
        v["borrow_health_factor"] = so(a.borrow_health.hf);
        let limit = risk::borrow_capacity(a.borrow_health.lowest, c.borrow_ltv);
        v["borrow_limit"] = s(limit);
        if !t.state.frozen && !m.halted() && borrow_block.is_none() {
            let util_room = multiverse_math::mul_div_down(c.max_utilization, lm.total_supply_assets, WAD)
                .saturating_sub(lm.total_borrow_assets);
            let cap_room = c.borrow_cap.saturating_sub(lm.total_borrow_assets);
            let max = limit.saturating_sub(a.debt).min(lm.liquid()).min(util_room).min(cap_room);
            v["max_borrow"] = s(max);
        }
        v["max_repay"] = s(a.max_repay);
        v["write_off_ready"] = json!(a.write_off_ready);
        Ok(v)
    }

    fn root_lp_snapshot(&self, ctx: &MarketCtx, account: Option<&Pubkey>) -> Result<Value, String> {
        let m = &ctx.market;
        if !rootlp::pooled(m, &ctx.pools) {
            return Ok(Value::Null);
        }
        let supply = m.root_lp.supply;
        let yours = account
            .and_then(|a| self.snap.root_shares.get(&(m.id, *a)))
            .map_or(0, |r| r.shares);
        let preview = if yours > 0 {
            let (sol, usdc) = rootlp::preview_withdraw(m, &ctx.pools, yours).map_err(|e| e.message())?;
            json!({ "sol": sv(&sol), "usdc": sv(&usdc) })
        } else {
            Value::Null
        };
        let holdings: Vec<Value> = rootlp::live_worlds(m, &ctx.pools)
            .map_err(|e| e.message())?
            .iter()
            .map(|x| {
                json!({
                    "world": x.world,
                    "sol_idle": s(x.sol_idle),
                    "usdc_idle": s(x.usdc_idle),
                    "sol_fees": s(x.sol_fees),
                    "usdc_fees": s(x.usdc_fees),
                })
            })
            .collect();
        Ok(json!({
            "share_supply": s(supply),
            "your_shares": s(yours),
            "share_decimals": rootlp::SHARE_DECIMALS,
            "preview_withdraw": preview,
            "holdings": holdings,
        }))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Screen views
    // -----------------------------------------------------------------------------------------------------------

    pub fn trade_view(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        let acc = a.opt_account("account_id")?;
        Ok(json!({
            "scenario": self.scenario_snapshot(m, acc.as_ref()),
            "events": self.events_json(m),
            "orders": self.snapshot_orders(m, acc.as_ref()),
            "impact": self.impact(m),
            "now_sec": self.now,
        }))
    }

    pub fn borrow_view(&self, a: &Args) -> Out {
        let sid = a.u64("scenario_id")?;
        let m = self.market(sid)?;
        let acc = a.opt_account("account_id")?;
        let ctx = self.ctx(sid)?;
        Ok(json!({
            "scenario": self.scenario_snapshot(m, acc.as_ref()),
            "account": self.account_view(&ctx, a.tier()?, acc.as_ref())?,
            "now_sec": self.now,
        }))
    }

    pub fn lend_view(&self, a: &Args) -> Out {
        let sid = a.u64("scenario_id")?;
        let m = self.market(sid)?;
        let acc = a.opt_account("account_id")?;
        let ctx = self.ctx(sid)?;
        let worlds: Vec<Value> = (0..m.world_count)
            .map(|w| json!({ "index": w, "mask": 1u8 << w, "label": self.label(m, 1 << w), "possible": masks::contains(m.possible, w) }))
            .collect();
        Ok(json!({
            "account": self.account_view(&ctx, a.tier()?, acc.as_ref())?,
            "root_lp": self.root_lp_snapshot(&ctx, acc.as_ref())?,
            "worlds": worlds,
        }))
    }

    pub fn resolve_view(&self, a: &Args) -> Out {
        let sid = a.u64("scenario_id")?;
        let m = self.market(sid)?;
        let acc = a.opt_account("account_id")?;
        let ctx = self.ctx(sid)?;
        Ok(json!({
            "scenario": self.scenario_snapshot(m, acc.as_ref()),
            "events": self.events_json(m),
            "past_fed_event": self.past_fed_event(),
            "account": self.account_view(&ctx, a.tier()?, acc.as_ref())?,
            "now_sec": self.now,
        }))
    }

    pub fn admin_view(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        Ok(json!({
            "scenario": self.scenario_snapshot(m, None),
            "events": self.events_json(m),
            "past_fed_event": self.past_fed_event(),
            "owner_id": self.config.owner.to_string(),
            "now_sec": self.now,
        }))
    }

    pub fn lending_tiers(&self, a: &Args) -> Out {
        let sid = a.u64("scenario_id")?;
        let acc = a.opt_account("account_id")?;
        let ctx = self.ctx(sid)?;
        let mut out = Vec::new();
        for tier in Tier::ALL {
            out.push(json!({
                "tier": tier.name(),
                "market": Self::market_view(&ctx.market, tier),
                "account": match acc { Some(ref a) => self.account_view(&ctx, tier, Some(a))?, None => Value::Null },
            }));
        }
        Ok(Value::Array(out))
    }

    pub fn world_supply(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        let n = usize::from(m.world_count);
        Ok(json!({
            "scenario_id": m.id,
            "possible": m.possible,
            "sol_reserves": s(m.reserves[0]),
            "usdc_reserves": s(m.reserves[1]),
            "sol": sv(&m.world_supply[0][..n]),
            "usdc": sv(&m.world_supply[1][..n]),
        }))
    }

    /// Markets where the account holds verse tokens, collateral, supply, Root LP shares or open orders.
    pub fn markets_of(&self, a: &Args) -> Out {
        let acc = a.account("account_id")?;
        let mut ids: Vec<u64> = Vec::new();
        let mut add = |id: u64| {
            if !ids.contains(&id) {
                ids.push(id);
            }
        };
        for ((mid, owner), l) in &self.snap.ledgers {
            if *owner == acc && !l.entries.is_empty() {
                add(*mid);
            }
        }
        for ((mid, _, owner), l) in &self.snap.loans {
            if *owner == acc && (!l.pieces.is_empty() || l.borrow_shares > 0) {
                add(*mid);
            }
        }
        for ((mid, _, owner), d) in &self.snap.deposits {
            if *owner == acc && d.shares > 0 {
                add(*mid);
            }
        }
        for ((mid, owner), r) in &self.snap.root_shares {
            if *owner == acc && r.shares > 0 {
                add(*mid);
            }
        }
        for ((mid, _), b) in &self.snap.books {
            if b.orders.iter().any(|o| o.maker == acc) {
                add(*mid);
            }
        }
        ids.sort_unstable();
        Ok(json!(ids))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Catalogue: market cards
    // -----------------------------------------------------------------------------------------------------------

    fn card_status(m: &Market) -> &'static str {
        if m.halted() {
            "deciding"
        } else if m.resolution_count > 0 && usize::from(m.resolution_count) < m.event_ids.len() {
            "partly_resolved"
        } else if masks::is_single_world(m.possible) {
            "resolved"
        } else {
            "open"
        }
    }

    pub fn market_card(&self, sid: u64) -> Option<Value> {
        let m = self.snap.markets.get(&sid)?;
        let n = usize::from(m.world_count);
        let (q, odds_known) = self.odds_of(m);
        let mut world_prices = vec![0u128; n];
        let mut pool_value = 0u128;
        let mut min_world_depth: Option<u128> = None;
        for w in 0..m.world_count {
            let Some(pool) = m.world_pool(w).and_then(|id| self.snap.pools.get(&id)) else {
                if masks::contains(m.possible, w) {
                    min_world_depth = Some(0);
                }
                continue;
            };
            let (r0, r1) = (pool.amm.reserve0, pool.amm.reserve1);
            let price = pool.amm.to_math().price_wad().unwrap_or(0);
            world_prices[usize::from(w)] = price;
            pool_value = pool_value.saturating_add(mul(q[usize::from(w)], r1.saturating_add(mul(r0, price))));
            if masks::contains(m.possible, w) {
                min_world_depth = Some(min_world_depth.map_or(r1, |d| d.min(r1)));
            }
        }
        for &(x, y) in odds::pairs(m.world_count) {
            let Some(pool) = m.between_pool(x, y).and_then(|id| self.snap.pools.get(&id)) else {
                continue;
            };
            let q_of = |mask: u8| -> u128 {
                (0..m.world_count).filter(|w| masks::contains(mask, *w)).map(|w| q[usize::from(w)]).sum()
            };
            pool_value = pool_value
                .saturating_add(mul(pool.amm.reserve0, q_of(x)))
                .saturating_add(mul(pool.amm.reserve1, q_of(y)));
        }
        let implied_spot = if odds_known { self.implied_spot_of(m) } else { 0 };
        let pools = self.pools_of(m);
        let cfg = m.price_cfg;
        let trusted = (0..m.world_count)
            .filter(|w| masks::contains(m.possible, *w))
            .all(|w| prices::world_quote(self.config, m, &pools, w, &cfg, self.now).status == WorldStatus::Trusted);
        let lendable = trusted && (!cfg.reference || prices::twap_odds(self.config, m, &pools, &cfg, self.now).is_some());
        let deadline_sec = m
            .event_ids
            .iter()
            .filter_map(|e| self.snap.events.get(e))
            .filter(|e| !e.finalized && e.deadline_sec > 0)
            .map(|e| e.deadline_sec)
            .min()
            .unwrap_or(0);
        let seed = m.seed.as_ref().map_or(Value::Null, |v| {
            json!({ "proposal_id": v.proposal_id, "supply": s(v.supply), "unlock_at_sec": v.unlock_at_sec })
        });
        Some(json!({
            "scenario_id": sid,
            "listed": m.listed,
            "origin": match m.origin { MarketOrigin::Owner => "owner", MarketOrigin::Pledged => "pledged" },
            "proposal_id": (m.proposal_id != 0).then_some(m.proposal_id),
            "event_ids": m.event_ids,
            "world_count": m.world_count,
            "possible": m.possible,
            "status": Self::card_status(m),
            "categories": m.event_ids.iter().map(|e| self.snap.events.get(e).map_or(0, |x| x.category)).collect::<Vec<_>>(),
            "deadline_sec": deadline_sec,
            "created_at_sec": m.created_at_sec,
            "odds": sv(&q),
            "odds_known": odds_known,
            "world_prices": sv(&world_prices),
            "implied_spot": s(implied_spot),
            "pool_value": s(pool_value),
            "min_world_depth": s(min_world_depth.unwrap_or(0)),
            "pool_count": m.pool_ids.len() as u32,
            "lendable": lendable,
            "seed": seed,
        }))
    }

    pub fn list_markets(&self, a: &Args) -> Out {
        let limit = a.opt_u64("limit")?.unwrap_or(12).clamp(1, 30) as usize;
        let listed_only = a.opt_bool("listed_only").unwrap_or(true);
        let count = self.config.market_count;
        let mut id = a.opt_u64("from_id")?.unwrap_or(1).max(1);
        let end = id.saturating_add(128);
        let mut markets = Vec::new();
        while id <= count && id < end && markets.len() < limit {
            if let Some(m) = self.snap.markets.get(&id) {
                if !listed_only || m.listed {
                    if let Some(card) = self.market_card(id) {
                        markets.push(card);
                    }
                }
            }
            id += 1;
        }
        Ok(json!({ "markets": markets, "next_from": (id <= count).then_some(id) }))
    }

    pub fn market_cards(&self, a: &Args) -> Out {
        let ids = a.u64s("scenario_ids")?;
        if ids.len() > 12 {
            return Err(format!("TooManyIds({}, 12)", ids.len()));
        }
        Ok(Value::Array(ids.iter().filter_map(|id| self.market_card(*id)).collect()))
    }

    pub fn related_markets(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        let mut markets: Vec<Value> = Vec::new();
        let mut seen: Vec<u64> = Vec::new();
        for e in &m.event_ids {
            let Some(ev) = self.snap.events.get(e) else { continue };
            for other in &ev.market_ids {
                if *other == m.id || seen.len() >= 48 || seen.contains(other) {
                    continue;
                }
                let Some(o) = self.snap.markets.get(other) else { continue };
                if !o.listed {
                    continue;
                }
                seen.push(*other);
                markets.push(json!({
                    "scenario_id": other,
                    "event_ids": o.event_ids,
                    "world_count": o.world_count,
                    "status": Self::card_status(o),
                    "listed": true,
                }));
            }
        }
        Ok(json!({ "markets": markets, "proposals": crate::catalog::related_proposals(self, &m.event_ids) }))
    }

    pub fn event_meta(&self, a: &Args) -> Out {
        let e = match self.snap.events.get(&a.u64("event_id")?) {
            Some(e) => e,
            None => return Ok(Value::Null),
        };
        Ok(json!({
            "event_id": e.id,
            "proposal_id": e.proposal_id,
            "proposer": e.proposer.map(|p| p.to_string()),
            "source": e.source,
            "category": e.category,
        }))
    }

    pub fn get_events(&self, a: &Args) -> Out {
        let ids = a.u64s("event_ids")?;
        if ids.len() > 24 {
            return Err(format!("TooManyIds({}, 24)", ids.len()));
        }
        ids.iter().map(|id| self.event(*id).map(|e| self.event_view(e))).collect::<Result<Vec<_>, _>>().map(Value::Array)
    }

    // -----------------------------------------------------------------------------------------------------------
    // Pools
    // -----------------------------------------------------------------------------------------------------------

    fn token_id(&self, t: PoolToken) -> String {
        match t {
            PoolToken::Verse(k) => k.token_id(),
            PoolToken::Real(a) => self.config.asset(a).mint.to_string(),
        }
    }

    pub fn pool_view(&self, p: &Pool) -> Value {
        let (t0, t1) = p.tokens();
        let (mask0, mask1) = p.masks();
        let (world, sol_r, usdc_r) = match p.kind {
            PoolKind::Within { world } => (Some(world), so(Some(p.amm.reserve0)), so(Some(p.amm.reserve1))),
            PoolKind::Spot => (None, so(Some(p.amm.reserve0)), so(Some(p.amm.reserve1))),
            PoolKind::Between { .. } => (None, Value::Null, Value::Null),
        };
        let twap_price = if p.is_spot() {
            None
        } else {
            pools::pool_mean_tick(self.config, p, self.now).and_then(price::from_tick)
        };
        let status = match p.kind {
            PoolKind::Within { .. } => self
                .snap
                .markets
                .get(&p.market_id)
                .map(|m| prices::world_quote_of(self.config, p, &m.price_cfg, self.now).status),
            _ => None,
        };
        let twap_ok = match p.kind {
            PoolKind::Within { .. } => status == Some(WorldStatus::Trusted),
            PoolKind::Between { .. } => twap_price.is_some(),
            PoolKind::Spot => false,
        };
        json!({
            "id": p.id,
            "kind": p.kind.name(),
            "scenario_id": (!p.is_spot()).then_some(p.market_id),
            "world": world,
            "mask0": mask0,
            "mask1": mask1,
            "token0": self.token_id(t0),
            "token1": self.token_id(t1),
            "reserve0": s(p.amm.reserve0),
            "reserve1": s(p.amm.reserve1),
            "sol_reserve": sol_r,
            "usdc_reserve": usdc_r,
            "liquidity": s(p.amm.liquidity),
            "fees0": s(p.amm.fees0),
            "fees1": s(p.amm.fees1),
            "fee_pips": pools::next_fee(self.config, p),
            "swap_count": p.flow().count(),
            "price": s(p.amm.to_math().price_wad().unwrap_or(0)),
            "twap_price": so(twap_price),
            "twap_ok": twap_ok,
            "price_status": status.map(|s| s.name()),
        })
    }

    pub fn get_pool(&self, a: &Args) -> Out {
        Ok(self.snap.pools.get(&a.u64("pool_id")?).map_or(Value::Null, |p| self.pool_view(p)))
    }

    pub fn get_spot_pool(&self) -> Out {
        Ok(self.snap.pools.get(&self.config.spot_pool).map_or(Value::Null, |p| self.pool_view(p)))
    }

    pub fn pools_of_market(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        Ok(Value::Array(m.pool_ids.iter().filter_map(|id| self.snap.pools.get(id)).map(|p| self.pool_view(p)).collect()))
    }

    pub fn position_of(&self, a: &Args) -> Out {
        let pid = a.u64("pool_id")?;
        let acc = a.account("account_id")?;
        let (Some(pos), Some(pool)) = (self.snap.positions.get(&(pid, acc)), self.snap.pools.get(&pid)) else {
            return Ok(Value::Null);
        };
        let amm = pool.amm.to_math();
        let liq = pos.position.liquidity;
        let (a0, a1) = if liq == 0 { (0, 0) } else { amm.amounts_for_liquidity(liq, Rounding::Down).unwrap_or((0, 0)) };
        let (f0, f1) = pos.position.to_math().pending_fees(&amm);
        Ok(json!({ "liquidity": s(liq), "amount0": s(a0), "amount1": s(a1), "fees0": s(f0), "fees1": s(f1) }))
    }

    fn quote_world_sale(&self, m: &Market, w: u8, amount: u128) -> u128 {
        m.world_pool(w)
            .and_then(|id| self.snap.pools.get(&id))
            .and_then(|p| pools::quote_exact_in(self.config, Some(m), p, true, amount))
            .unwrap_or(0)
    }

    pub fn quote_sell(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        let amount = a.u128("sol_amount")?;
        let mask = a.u8("sell_mask")?;
        Ok(Value::Array(
            (0..m.world_count)
                .map(|w| if mask & (1 << w) == 0 { s(0) } else { s(self.quote_world_sale(m, w, amount)) })
                .collect(),
        ))
    }

    pub fn quote_sell_parts(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        let parts = match a.0.get("parts") {
            Some(Value::Array(p)) => p.clone(),
            _ => return Err("MissingArgument(parts)".into()),
        };
        let mut out = Vec::new();
        for p in parts {
            let obj = p.as_object().ok_or("BadArgument(parts)")?;
            let pa = Args(obj);
            let w = pa.u8("world")?;
            let amount = pa.u128("sol_amount")?;
            out.push(if w >= m.world_count { s(0) } else { s(self.quote_world_sale(m, w, amount)) });
        }
        Ok(Value::Array(out))
    }

    pub fn odds_view(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        let (q, known) = self.odds_of(m);
        Ok(json!({ "q": sv(&q), "known": known }))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Prices and reference
    // -----------------------------------------------------------------------------------------------------------

    fn reference_source(code: u8) -> &'static str {
        match code {
            REFERENCE_SOURCE_REPORTER => "reporter",
            REFERENCE_SOURCE_PYTH => "pyth",
            _ => "none",
        }
    }

    pub fn price_cfg_view(c: &MarketPriceCfg) -> Value {
        json!({
            "min_age_sec": c.min_age_sec,
            "min_depth": s(c.min_depth),
            "reference": c.reference,
            "max_deviation": s(c.max_deviation),
            "max_haircut": s(c.max_haircut),
        })
    }

    pub fn price_check(&self, a: &Args) -> Out {
        let sid = a.u64("scenario_id")?;
        let m = self.market(sid)?;
        let pools = self.pools_of(m);
        let snap = price_snapshot(self.config, m, &pools, self.now);
        let st = self.config.reference;
        let state = (st.price > 0).then_some(st);
        let implied = prices::implied_twap_spot(self.config, m, &pools, &snap.cfg, &snap.quotes, self.now);
        let ratio = match (&state, implied) {
            (Some(s), Some(i)) => multiverse_math::pricing::ratio(s.price, i),
            _ => None,
        };
        let (f_b, f_l) = snap.factors();
        Ok(json!({
            "scenario_id": sid,
            "config": Self::price_cfg_view(&snap.cfg),
            "reference": state.map(|s| json!({
                "price": s.price.to_string(),
                "observed_at": s.observed_at,
                "age_sec": self.now.saturating_sub(s.observed_at),
                "source": Self::reference_source(s.source),
                "sources_used": 0,
                "spread_bps": s.spread_bps,
            })),
            "implied_twap_spot": so(implied),
            "ratio": so(ratio),
            "borrow_block": snap.borrow_block().map(|b| b.error()),
            "borrow_factor": s(f_b),
            "liquidation_factor": s(f_l),
            "liquidation_guard": snap.liquidation_guard().is_some(),
        }))
    }

    pub fn get_reference(&self) -> Out {
        let st = self.config.reference;
        if st.source == REFERENCE_SOURCE_NONE && st.price == 0 {
            return Ok(Value::Null);
        }
        Ok(json!({
            "price": s(st.price),
            "observed_at": st.observed_at,
            "stored_at": st.stored_at,
            "age_sec": self.now.saturating_sub(st.observed_at),
            "source": Self::reference_source(st.source),
            "sources_used": 0,
            "spread_bps": st.spread_bps,
            "request": 0,
            "pending": false,
        }))
    }

    pub fn get_reference_config(&self) -> Out {
        let c = &self.config.reference_config;
        if !c.enabled && c.reporter.is_none() && c.pyth_account.is_none() {
            return Ok(Value::Null);
        }
        Ok(json!({
            "enabled": c.enabled,
            "guest": null,
            "reporter_id": c.reporter.map(|p| p.to_string()),
            "pyth_account": c.pyth_account.map(|p| p.to_string()),
            "min_sources": 1,
            "max_spread_bps": c.max_spread_bps,
            "max_result_delay_sec": c.max_result_delay_sec,
            "borrow_max_age_sec": c.borrow_max_age_sec,
            "liquidation_max_age_sec": c.liquidation_max_age_sec,
            "min_price": s(c.min_price),
            "max_price": s(c.max_price),
        }))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Config, pause, version
    // -----------------------------------------------------------------------------------------------------------

    fn paused(&self) -> Vec<&'static str> {
        PauseFlag::of_bits(self.config.pause.flags).iter().map(|f| f.name()).collect()
    }

    fn asset_view(&self, a: Asset) -> Value {
        let c = self.config.asset(a);
        json!({ "token_id": c.mint.to_string(), "mint": c.mint.to_string(), "vault": c.vault.to_string(), "symbol": c.symbol, "decimals": c.decimals })
    }

    pub fn get_app_config(&self) -> Out {
        let c = self.config;
        let normal = &c.default_tiers[Tier::Normal.index()];
        Ok(json!({
            "owner_id": c.owner.to_string(),
            "reporter_id": c.reporter.map(|p| p.to_string()),
            "sol": self.asset_view(Asset::Sol),
            "usdc": self.asset_view(Asset::Usdc),
            "lltv": s(normal.lltv),
            "liquidation_bonus": s(normal.liquidation_bonus),
            "borrow_rate_per_sec": s(normal.rate_base),
            "dispute_window_sec": c.params.dispute_window_sec,
            "twap_window_sec": c.params.twap_window_sec,
            "twap_min_age_sec": pools::TWAP_MIN_AGE_SEC,
            "min_pool_depth": s(c.default_price.min_depth),
            "fee_base_pips": c.params.fee_base_pips,
            "fee_cap_pips": c.params.fee_cap_pips,
            "order_book": true,
            "root_lp": true,
            "spot_pool_id": (c.spot_pool != 0).then_some(c.spot_pool),
            "event_count": c.event_count,
            "scenario_count": c.market_count,
            "demo": self.demo(),
            "code_version": CODE_VERSION,
            "state_version": STATE_VERSION,
            "paused": self.paused(),
            "guardian_id": c.guardian.map(|p| p.to_string()),
            "pending_owner_id": c.pending_owner.map(|p| p.to_string()),
            "max_worlds": masks::MAX_WORLDS,
            "max_events": masks::MAX_EVENTS as u8,
            "max_trade_fills": router::MAX_TRADE_FILLS as u32,
            "max_trade_fills_8w": router::MAX_TRADE_FILLS_8W as u32,
            "reference_configured": c.reference_config.enabled,
            "proposal_count": c.proposal_count,
            "lending": {
                "min_loan": s(c.lending.min_loan),
                "full_liquidation_hf": s(c.lending.full_liquidation_hf),
                "small_loan": s(c.lending.small_loan),
                "close_factor": s(risk::CLOSE_FACTOR),
                "max_collateral_pieces": MAX_COLLATERAL_PIECES as u32,
                "defaults": Tier::ALL.iter().map(|t| json!({ "tier": t.name(), "config": Self::tier_config_view(&c.default_tiers[t.index()]) })).collect::<Vec<_>>(),
            },
        }))
    }

    pub fn pause_state(&self) -> Out {
        let c = self.config;
        Ok(json!({
            "paused": self.paused(),
            "since_sec": c.pause.since_sec,
            "liquidations_resume_at_sec": c.pause.liquidations_resume_at_sec,
            "guardian_id": c.guardian.map(|p| p.to_string()),
            "pending_owner_id": c.pending_owner.map(|p| p.to_string()),
        }))
    }

    pub fn contract_version(&self) -> Out {
        Ok(json!({
            "code_version": CODE_VERSION,
            "state_version": STATE_VERSION,
            "recorded_code_version": CODE_VERSION,
            "upgraded_at_sec": 0,
            "upgraded_from": "",
            "event_version": "1.0.0",
            "legacy_scenario_count": 0,
        }))
    }

    pub fn market_params(&self) -> Out {
        let p = &self.config.market_params;
        let reserve = |worlds: u64| u128::from(p.reserve_base) + u128::from(p.reserve_per_world) * u128::from(worlds);
        Ok(json!({
            "reserve_w2": s(reserve(2)),
            "reserve_w4": s(reserve(4)),
            "reserve_w8": s(reserve(8)),
            "storage_fund": "0",
            "params": {
                "bond_new_event": s(u128::from(p.bond_new_event)),
                "bond_market": s(u128::from(p.bond_market)),
                "reserve_base": s(u128::from(p.reserve_base)),
                "reserve_per_world": s(u128::from(p.reserve_per_world)),
                "proposal_ttl_sec": p.proposal_ttl_sec,
                "review_ttl_sec": p.review_ttl_sec,
                "min_pledge_window_sec": p.min_pledge_window_sec,
                "min_market_life_sec": p.min_market_life_sec,
                "notice_sec": p.notice_sec,
                "seed_lock_sec": p.seed_lock_sec,
                "evict_min_age_sec": p.evict_min_age_sec,
                "spam_floor_bps": p.spam_floor_bps,
                "goal_depth_usdc": s(p.goal_depth_usdc),
                "min_open_depth_usdc": s(p.min_open_depth_usdc),
                "min_goal_usdc": s(p.min_goal_usdc),
                "goal_round_usdc": s(p.goal_round_usdc),
                "beta_bps": p.beta_bps,
                "odds_clamp_bps": p.odds_clamp_bps,
                "mult_a_bps": p.mult_a_bps,
                "mult_b_bps": p.mult_b_bps,
                "anchors": p.anchors,
                "max_anchor_divergence_bps": p.max_anchor_divergence_bps,
                "max_reference_divergence_bps": p.max_reference_divergence_bps,
                "min_reference_depth_usdc": s(p.min_reference_depth_usdc),
                "min_reference_odds_depth_usdc": s(p.min_reference_odds_depth_usdc),
                "require_external": p.require_external,
                "max_external_divergence_bps": p.max_external_divergence_bps,
                "min_pledge_usdc": s(p.min_pledge_usdc),
                "min_pledge_sol": s(p.min_pledge_sol),
                "max_pledges_per_account": p.max_pledges_per_account,
                "max_active_per_account": p.max_active_per_account,
                "max_live_per_event": p.max_live_per_event,
                "seed_depth_floor": p.seed_depth_floor,
            },
        }))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Lending lists and balances
    // -----------------------------------------------------------------------------------------------------------

    pub fn borrowers(&self, a: &Args) -> Out {
        let sid = a.u64("scenario_id")?;
        let tier = a.tier()?;
        let ctx = self.ctx(sid)?;
        let mut all: Vec<&Loan> = self
            .snap
            .loans
            .iter()
            .filter(|((m, t, _), l)| *m == sid && *t == tier.code() && l.borrow_shares > 0)
            .map(|(_, l)| l)
            .collect();
        all.sort_by_key(|l| l.owner);
        let total = all.len() as u32;
        let from = a.opt_u64("from_index")?.unwrap_or(0) as u32;
        let limit = a.opt_u64("limit")?.unwrap_or(50).min(100) as u32;
        let end = from.saturating_add(limit).min(total);
        let max_hf = a.opt_u128("max_health_factor")?;
        let mut rows = Vec::new();
        for index in from..end {
            let loan = all[index as usize];
            let x = lending::assess(self.config, &ctx.market, tier, loan, &ctx.snap, self.now).map_err(|e| e.message())?;
            let hf = x.liq_health.hf;
            if let Some(max) = max_hf {
                if hf.is_none_or(|h| h >= max) {
                    continue;
                }
            }
            rows.push(json!({
                "index": index,
                "account_id": loan.owner.to_string(),
                "debt": s(x.debt),
                "health_factor": so(hf),
                "worst_world": hf.map(|_| x.liq_health.worst),
                "c_min": s(x.liq_health.lowest),
                "liquidation": x.status.name(),
                "unpriced_world": x.unpriced_world,
                "max_repay": s(x.max_repay),
                "full_seize_repay": s(x.fsr),
                "write_off_ready": x.write_off_ready,
            }));
        }
        Ok(json!({
            "scenario_id": sid,
            "tier": tier.name(),
            "total": total,
            "from_index": from,
            "next_index": (end < total).then_some(end),
            "now_sec": self.now,
            "rows": rows,
        }))
    }

    /// What `liquidate` would do now: NEAR's quote, with errors in `error` rather than thrown.
    pub fn liquidation_quote(&self, a: &Args) -> Out {
        let sid = a.u64("scenario_id")?;
        let acc = a.account("account_id")?;
        let tier = a.tier()?;
        let repay = match a.0.get("repay_amount") {
            None | Some(Value::Null) => None,
            Some(Value::String(t)) if t == "max" => None,
            _ => Some(a.u128("repay_amount")?),
        };
        let receive = match a.opt_str("receive") {
            Some("cash") => lending::Receive::Cash,
            _ => lending::Receive::Tokens,
        };
        let mut q = json!({
            "error": null, "liquidation": "none", "debt": "0", "health_factor": null, "cap": "0",
            "full_seize_repay": "0", "repay": "0", "target": "0", "seize_all": false, "written_off": "0",
            "price_factor": s(WAD), "pieces": [], "cash": null,
        });
        if repay == Some(0) {
            q["error"] = json!("ZeroAmount");
            return Ok(q);
        }
        if !self.snap.markets.contains_key(&sid) {
            q["error"] = json!(format!("UnknownScenario({sid})"));
            return Ok(q);
        }
        let ctx = self.ctx(sid)?;
        let m = &ctx.market;
        let loan = self
            .snap
            .loans
            .get(&(sid, tier.code(), acc))
            .cloned()
            .unwrap_or_else(|| Self::empty_loan(acc, sid, tier));
        let x = lending::assess(self.config, m, tier, &loan, &ctx.snap, self.now).map_err(|e| e.message())?;
        q["liquidation"] = json!(x.status.name());
        q["debt"] = s(x.debt);
        q["health_factor"] = so(x.liq_health.hf);
        q["cap"] = s(x.cap);
        q["full_seize_repay"] = s(x.fsr);
        q["price_factor"] = s(ctx.snap.prices(prices::PriceMode::Liquidate).factor);
        q["pieces"] = Value::Array(
            loan.pieces
                .iter()
                .map(|p| json!({ "piece": p.key.piece_id(sid), "held": s(p.amount), "seized": "0" }))
                .collect(),
        );
        if let Err(e) = lending::liquidation_gate(self.config, receive, self.now) {
            q["error"] = json!(e.message());
            return Ok(q);
        }
        if m.halted() {
            q["error"] = json!(format!("ScenarioHalted({sid})"));
            return Ok(q);
        }
        let t = &m.tiers[tier.index()];
        let plan = match lending::plan_liquidation(m, tier, &self.config.lending, &loan, repay, u128::MAX, &t.market, &t.state, &ctx.snap) {
            Ok(p) => p,
            Err(e) => {
                q["error"] = json!(e.message());
                return Ok(q);
            }
        };
        q["repay"] = s(plan.repay);
        q["target"] = s(plan.target);
        q["seize_all"] = json!(plan.seize_all);
        q["written_off"] = s(plan.written_off);
        for (piece, seized) in q["pieces"].as_array_mut().into_iter().flatten().zip(&plan.seized) {
            piece["seized"] = s(*seized);
        }
        if receive == lending::Receive::Cash {
            let keys: Vec<CollateralKey> = plan.pieces.iter().map(|p| p.key).collect();
            match lending::quote_cash_out(self.config, m, &ctx.pools, &keys, &plan.seized, self.now) {
                Ok((out, unpriced)) => {
                    if let Some(w) = unpriced {
                        q["error"] = json!(format!("CashOutUnpricesWorld({w})"));
                    }
                    q["cash"] = json!({
                        "sold": sv(&out.sold),
                        "received": sv(&out.received),
                        "merged": s(out.merged),
                        "real_usdc": s(out.real_usdc),
                        "redeemed": s(out.redeemed),
                        "cash": s(out.cash),
                        "left_usdc": sv(&out.left_usdc),
                        "dead": out.dead,
                        "guard_ok": out.guard_ok,
                    });
                }
                Err(e) => q["error"] = json!(e.message()),
            }
        }
        Ok(q)
    }

    pub fn debt_of(&self, a: &Args) -> Out {
        let sid = a.u64("scenario_id")?;
        let acc = a.account("account_id")?;
        let tier = a.tier()?;
        let m = lending::projected(self.market(sid)?, self.now);
        let debt = self
            .snap
            .loans
            .get(&(sid, tier.code(), acc))
            .map_or(0, |l| lending::debt_of(&m.tiers[tier.index()].market, l));
        Ok(s(debt))
    }

    pub fn real_balance_of(&self, a: &Args) -> Out {
        Ok(s(self.snap.real_balance(&a.account("account_id")?, a.asset("asset")?)))
    }

    pub fn mt_batch_balance_of(&self, a: &Args) -> Out {
        let acc = a.account("account_id")?;
        Ok(Value::Array(
            a.strings("token_ids")?
                .iter()
                .map(|id| s(VerseKey::parse(id).map_or(0, |k| self.snap.verse_balance(k.market, &acc, k.asset, k.mask))))
                .collect(),
        ))
    }

    pub fn mt_tokens_for_owner(&self, a: &Args) -> Out {
        let acc = a.account("account_id")?;
        let skip = a.opt_u128("from_index")?.unwrap_or(0) as usize;
        let take = a.opt_u64("limit")?.map_or(usize::MAX, |l| l as usize);
        // what the ledgers hold, and what filled orders owe but have not settled
        let mut held: std::collections::BTreeSet<(u64, usize, u8)> = std::collections::BTreeSet::new();
        for ((m, o), l) in &self.snap.ledgers {
            if *o == acc {
                held.extend(l.entries.iter().filter(|e| e.amount > 0).map(|e| (*m, e.asset.index(), e.mask)));
            }
        }
        for &(m, mask) in self.snap.books.keys() {
            let (sol, usdc) = self.snap.owed(m, mask, &acc);
            if sol > 0 {
                held.insert((m, Asset::Sol.index(), mask));
            }
            if usdc > 0 {
                held.insert((m, Asset::Usdc.index(), mask));
            }
        }
        let tokens: Vec<Value> = held
            .into_iter()
            .skip(skip)
            .take(take)
            .map(|(m, asset, mask)| {
                let id = VerseKey::new(m, if asset == 0 { Asset::Sol } else { Asset::Usdc }, mask).token_id();
                json!({ "token_id": id, "owner_id": null, "base_metadata_id": id })
            })
            .collect();
        Ok(Value::Array(tokens))
    }

    /// The books where filled orders owe the account something (`settle_orders` collects it), in one market or all.
    pub fn owed_orders(&self, a: &Args) -> Out {
        let acc = a.account("account_id")?;
        let only = a.opt_u64("scenario_id")?;
        let rows: Vec<Value> = self
            .snap
            .books
            .keys()
            .filter(|(m, _)| only.is_none_or(|o| o == *m))
            .filter_map(|&(m, mask)| {
                let (sol, usdc) = self.snap.owed(m, mask, &acc);
                (sol > 0 || usdc > 0).then(|| json!({ "scenario_id": m, "mask": mask, "sol": s(sol), "usdc": s(usdc) }))
            })
            .collect();
        Ok(Value::Array(rows))
    }

    /// The user record stands in for NEP-145 registration. Rent is paid per account on Solana, so a registered
    /// account never needs a storage top-up: the balance reads as ample (1e24, NEAR's one token).
    pub fn storage_balance_of(&self, a: &Args) -> Out {
        let acc = a.account("account_id")?;
        const AMPLE: &str = "1000000000000000000000000";
        Ok(if self.snap.users.contains_key(&acc) { json!({ "total": AMPLE, "available": AMPLE }) } else { Value::Null })
    }

    pub fn get_scenario(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        Ok(json!({
            "scenario_id": m.id,
            "event_ids": m.event_ids,
            "outcome_counts": m.outcome_counts,
            "world_count": m.world_count,
            "root": m.root(),
            "possible": m.possible,
            "resolution_count": m.resolution_count,
            "resolved_events": m.resolved_events,
            "halted": m.halted(),
            "pool_ids": m.pool_ids,
        }))
    }

    pub fn verse_label(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        let mask = a.u8("mask")?;
        masks::check_mask(mask, m.root()).map_err(|e| e.message())?;
        Ok(json!(self.label(m, mask)))
    }

    pub fn preview_lp_deposit(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        let pools = self.pools_of(m);
        let (shares, sol, usdc) = rootlp::preview_deposit(m, &pools, a.u128("sol_amount")?, a.u128("usdc_amount")?).map_err(|e| e.message())?;
        Ok(json!({ "shares": s(shares), "sol_kept": sv(&sol), "usdc_kept": sv(&usdc) }))
    }

    pub fn root_lp_preview_withdraw(&self, a: &Args) -> Out {
        let m = self.market(a.u64("scenario_id")?)?;
        if m.root_lp.supply == 0 {
            return Err(format!("NoDeposits({})", m.id));
        }
        let pools = self.pools_of(m);
        let (sol, usdc) = rootlp::preview_withdraw(m, &pools, a.u128("shares")?).map_err(|e| e.message())?;
        Ok(json!({ "sol": sv(&sol), "usdc": sv(&usdc) }))
    }

    pub fn liquidation_status(&self, m: &Market, tier: Tier, loan: &Loan, snap: &PriceSnapshot) -> LiquidationState {
        lending::assess(self.config, m, tier, loan, snap, self.now).map_or(LiquidationState::None, |a| a.status)
    }
}

/// Dispatches a NEAR view method by name.
pub fn call(snap: &Snapshot, method: &str, args: &Map<String, Value>) -> Out {
    let v = View::new(snap)?;
    let a = Args(args);
    match method {
        "trade_view" => v.trade_view(&a),
        "borrow_view" => v.borrow_view(&a),
        "lend_view" => v.lend_view(&a),
        "resolve_view" => v.resolve_view(&a),
        "admin_view" => v.admin_view(&a),
        "lending_tiers" => v.lending_tiers(&a),
        "world_supply" => v.world_supply(&a),
        "markets_of" => v.markets_of(&a),
        "list_markets" => v.list_markets(&a),
        "market_cards" => v.market_cards(&a),
        "get_market" => Ok(v.market_card(a.u64("scenario_id")?).unwrap_or(Value::Null)),
        "related_markets" => v.related_markets(&a),
        "event_meta" => v.event_meta(&a),
        "get_events" => v.get_events(&a),
        "get_event" => v.event(a.u64("event_id")?).map(|e| v.event_view(e)),
        "event_count" => Ok(json!(v.config.event_count)),
        "get_pool" => v.get_pool(&a),
        "get_spot_pool" => v.get_spot_pool(),
        "pools_of" => v.pools_of_market(&a),
        "position_of" => v.position_of(&a),
        "quote_sell" => v.quote_sell(&a),
        "quote_sell_parts" => v.quote_sell_parts(&a),
        "odds" => v.odds_view(&a),
        "price_check" => v.price_check(&a),
        "get_market_price_config" => Ok(View::price_cfg_view(&v.market(a.u64("scenario_id")?)?.price_cfg)),
        "get_default_price_config" => Ok(View::price_cfg_view(&v.config.default_price)),
        "get_reference" => v.get_reference(),
        "get_reference_config" => v.get_reference_config(),
        "get_app_config" => v.get_app_config(),
        "pause_state" => v.pause_state(),
        "contract_version" => v.contract_version(),
        "market_params" => v.market_params(),
        "borrowers" => v.borrowers(&a),
        "debt_of" => v.debt_of(&a),
        "liquidation_quote" => v.liquidation_quote(&a),
        "real_balance_of" => v.real_balance_of(&a),
        "mt_batch_balance_of" => v.mt_batch_balance_of(&a),
        "mt_tokens_for_owner" => v.mt_tokens_for_owner(&a),
        "owed_orders" => v.owed_orders(&a),
        "storage_balance_of" => v.storage_balance_of(&a),
        "storage_balance_bounds" => Ok(json!({ "min": "0", "max": null })),
        "get_scenario" => v.get_scenario(&a),
        "scenario_count" => Ok(json!(v.config.market_count)),
        "is_halted" => Ok(json!(v.market(a.u64("scenario_id")?)?.halted())),
        "verse_label" => v.verse_label(&a),
        "orders_by_maker" => Ok(Value::Array(v.orders_by_maker(&a.account("account_id")?, a.u64("scenario_id")?))),
        "orders_for_world" => {
            let m = v.market(a.u64("scenario_id")?)?;
            let limit = a.opt_u64("limit")?.unwrap_or(50).min(100) as usize;
            let (bids, asks) = v.world_book(m, a.u8("world")?, limit);
            Ok(json!({ "bids": bids, "asks": asks }))
        }
        "preview_lp_deposit" => v.preview_lp_deposit(&a),
        "root_lp_preview_withdraw" => v.root_lp_preview_withdraw(&a),
        "owner_id" => Ok(json!(v.config.owner.to_string())),
        "reporter_id" => Ok(json!(v.config.reporter.map(|p| p.to_string()))),
        "dispute_window_sec" => Ok(json!(v.config.params.dispute_window_sec)),
        // The catalogue's proposals are not ported yet; these answer as an empty catalogue.
        "list_proposals" => v.list_proposals(&a),
        "proposal_count" => Ok(json!(v.config.proposal_count)),
        "get_proposal" => v.get_proposal(&a),
        "pledge_of" => v.pledge_of(&a),
        "pledges_of" => v.pledges_of(&a),
        "pledge_preview" => v.pledge_preview(&a),
        "opening_preview" => v.opening_preview(&a),
        "seed_vault" => v.seed_vault(&a),
        "preview_seed_withdraw" => v.preview_seed_withdraw(&a),
        "proposals_of_event" => v.proposals_of_event(&a),
        "market_check" => v.market_check(&a),
        "event_check" => v.event_check(&a),
        "market_of_events" => v.market_of_events(&a),
        "reference_market_of" => v.reference_market_of(&a),
        "settle_first" => v.settle_first(&a),
        "pricing_markets" => v.pricing_markets(&a),
        "open_steps" => v.open_steps(&a),
        // OutLayer is not part of the Solana port.
        "get_outlayer_config" | "get_outlayer_dates" => Ok(Value::Null),
        _ => Err(format!("MethodNotFound({method})")),
    }
}
