//! Pools: world pools (SOL-if-w / USDC-if-w), odds pools (USDC-if-X / USDC-if-Y) and the spot pool (real SOL /
//! real USDC). All are constant-product pools with the semantics of a full-range concentrated-liquidity position.
//! Verse pools charge the dynamic fee of their last 8 swaps and keep a TWAP ring; the spot pool charges 0.30%.
//!
//! Swaps in verse pools stop while the market is halted and in any pool touching a dead verse. Adding, removing and
//! collecting liquidity always work.

use multiverse_math::cpmm::{self, SwapResult};
use multiverse_math::flow::SwapFlow;
use multiverse_math::twap::TwapOracle;

use crate::error::{add, MvError, R};
use crate::fail;
use crate::masks;
use crate::state::{
    AmmState, Asset, Config, Ledger, Market, Pool, PoolKind, PoolToken, PositionState, UserAccount,
};

pub const SPOT_FEE_PIPS: u32 = 3_000;
pub const TWAP_MIN_AGE_SEC: u64 = 60;
/// The current tick must be within this many ticks (a factor of about 1.1) of the mean.
pub const MAX_SPOT_TWAP_TICKS: i32 = 953;

/// The pools an instruction loaded, by id.
#[derive(Clone, Default)]
pub struct PoolSet {
    pub pools: Vec<Pool>,
    pub dirty: Vec<bool>,
}

impl PoolSet {
    pub fn new(pools: Vec<Pool>) -> Self {
        let dirty = vec![false; pools.len()];
        Self { pools, dirty }
    }

    pub fn has(&self, id: u64) -> bool {
        self.pools.iter().any(|p| p.id == id)
    }

    pub fn get(&self, id: u64) -> R<&Pool> {
        match self.pools.iter().find(|p| p.id == id) {
            Some(p) => Ok(p),
            None => fail!(UnknownPool, "UnknownPool({id})"),
        }
    }

    pub fn get_mut(&mut self, id: u64) -> R<&mut Pool> {
        match self.pools.iter().position(|p| p.id == id) {
            Some(i) => {
                self.dirty[i] = true;
                Ok(&mut self.pools[i])
            }
            None => fail!(UnknownPool, "UnknownPool({id})"),
        }
    }

    pub fn find(&self, id: u64) -> Option<&Pool> {
        self.pools.iter().find(|p| p.id == id)
    }

    /// Every pool of the market must be loaded (prices read them all).
    pub fn require_all(&self, market: &Market) -> R<()> {
        for id in &market.pool_ids {
            if !self.has(*id) {
                fail!(UnknownPool, "UnknownPool({id})");
            }
        }
        Ok(())
    }

    /// The world pool of `world`, if the market has one and it is loaded.
    pub fn world(&self, market: &Market, world: u8) -> Option<&Pool> {
        market.world_pool(world).and_then(|id| self.find(id))
    }
}

/// Who pays into and is paid out of a pool: real tokens from `user.real`, verse tokens from the ledger.
pub struct Holder<'a> {
    pub user: &'a mut UserAccount,
    pub ledger: Option<&'a mut Ledger>,
}

impl Holder<'_> {
    pub fn pay_in(&mut self, items: &[(PoolToken, u128)]) -> R<()> {
        for &(token, amount) in items {
            if amount == 0 {
                continue;
            }
            match token {
                PoolToken::Real(asset) => self.user.real_debit(asset, amount)?,
                PoolToken::Verse(key) => self.ledger_mut()?.debit(key.asset, key.mask, amount)?,
            }
        }
        Ok(())
    }

    pub fn pay_out(&mut self, items: &[(PoolToken, u128)]) -> R<()> {
        for &(token, amount) in items {
            if amount == 0 {
                continue;
            }
            match token {
                PoolToken::Real(asset) => self.user.real_credit(asset, amount)?,
                PoolToken::Verse(key) => self.ledger_mut()?.credit(key.asset, key.mask, amount)?,
            }
        }
        Ok(())
    }

    fn ledger_mut(&mut self) -> R<&mut Ledger> {
        self.ledger
            .as_deref_mut()
            .ok_or_else(|| crate::error::Fail::new(MvError::WrongAccount))
    }
}

pub fn twap_spacing(config: &Config) -> u64 {
    (config.params.twap_window_sec / 64).max(1)
}

pub fn pool_age(pool: &Pool, now: u64) -> u64 {
    pool.born_at().map_or(0, |t| now.saturating_sub(t))
}

/// The mean tick over the TWAP window (or the whole history while younger), once the pool is `TWAP_MIN_AGE_SEC`
/// old.
#[inline(never)]
pub fn pool_mean_tick(config: &Config, pool: &Pool, now: u64) -> Option<i32> {
    let twap = pool.twap();
    let first = twap.observations().next()?.timestamp;
    let window = config
        .params
        .twap_window_sec
        .min(now.saturating_sub(first));
    if window < TWAP_MIN_AGE_SEC {
        return None;
    }
    twap.mean_tick(now, window)
}

pub fn pool_full_window(config: &Config, pool: &Pool, now: u64) -> bool {
    pool.born_at()
        .is_some_and(|t| now.saturating_sub(t) >= config.params.twap_window_sec)
}

pub fn next_fee(config: &Config, pool: &Pool) -> u32 {
    if pool.is_spot() {
        return SPOT_FEE_PIPS;
    }
    pool.flow()
        .fee(config.params.fee_base_pips, config.params.fee_cap_pips)
}

/// The fee the next swap pays, or why it cannot swap.
pub fn swap_gate(config: &Config, market: Option<&Market>, pool: &Pool) -> R<u32> {
    if !pool.is_spot() {
        let Some(m) = market else {
            fail!(WrongAccount);
        };
        if m.halted() {
            fail!(ScenarioHalted, "ScenarioHalted({})", m.id);
        }
        let (mask0, mask1) = pool.masks();
        for mask in [mask0, mask1] {
            if !m.is_live(mask) {
                fail!(DeadVerse, "DeadVerse({mask})");
            }
        }
    }
    Ok(next_fee(config, pool))
}

fn amm_fail(e: cpmm::CpmmError) -> crate::error::Fail {
    crate::error::Fail::with(MvError::PoolError, format!("{e}"))
}

/// Records a swap that already ran on `pool.amm`: TWAP and flow for verse pools.
fn after_swap(config: &Config, pool: &mut Pool, amm: &cpmm::Pool, swap: &SwapResult, now: u64) {
    pool.amm = AmmState::from_math(amm);
    if !pool.is_spot() {
        if let Some(tick) = amm.tick() {
            let mut twap = pool.twap();
            twap.write_spaced(now, tick, twap_spacing(config));
            pool.set_twap(&twap);
        }
        let mut flow = pool.flow();
        flow.record_swap(swap.zero_for_one, swap.amount_in, swap.amount_out);
        pool.set_flow(&flow);
    }
}

/// One exact-in swap for `holder`, at least `min_out` out. Returns the result and the fee charged.
#[allow(clippy::too_many_arguments)]
pub fn swap_exact_in(
    config: &Config,
    market: Option<&Market>,
    pools: &mut PoolSet,
    holder: &mut Holder,
    pool_id: u64,
    zero_for_one: bool,
    amount_in: u128,
    min_out: u128,
    now: u64,
) -> R<(SwapResult, u32)> {
    if amount_in == 0 {
        fail!(ZeroAmount);
    }
    let fee = swap_gate(config, market, pools.get(pool_id)?)?;
    let pool = pools.get_mut(pool_id)?;
    let mut amm = pool.amm.to_math();
    let swap = amm
        .swap_exact_in(zero_for_one, amount_in, fee)
        .map_err(amm_fail)?;
    if swap.amount_out < min_out {
        fail!(TooLittleReceived, "TooLittleReceived({}, {min_out})", swap.amount_out);
    }
    after_swap(config, pool, &amm, &swap, now);
    let (t0, t1) = pool.tokens();
    let (token_in, token_out) = if zero_for_one { (t0, t1) } else { (t1, t0) };
    holder.pay_in(&[(token_in, swap.amount_in)])?;
    holder.pay_out(&[(token_out, swap.amount_out)])?;
    Ok((swap, fee))
}

/// What an exact-in swap would pay now, or `None` if it cannot run.
pub fn quote_exact_in(
    config: &Config,
    market: Option<&Market>,
    pool: &Pool,
    zero_for_one: bool,
    amount_in: u128,
) -> Option<u128> {
    if amount_in == 0 {
        return None;
    }
    let fee = swap_gate(config, market, pool).ok()?;
    let swap = pool
        .amm
        .to_math()
        .quote_exact_in(zero_for_one, amount_in, fee)
        .ok()?;
    Some(swap.amount_out)
}

/// A swap on a copy of `pool` (TWAP and flow written as the real swap would), for quotes that need the pool
/// after the swap.
pub fn simulate_swap(
    config: &Config,
    market: Option<&Market>,
    pool: &Pool,
    zero_for_one: bool,
    amount_in: u128,
    now: u64,
) -> R<(Pool, u128)> {
    let fee = swap_gate(config, market, pool)?;
    let mut copy = pool.clone();
    let mut amm = copy.amm.to_math();
    let swap = amm
        .swap_exact_in(zero_for_one, amount_in, fee)
        .map_err(amm_fail)?;
    after_swap(config, &mut copy, &amm, &swap, now);
    Ok((copy, swap.amount_out))
}

/// The kind of pool `a` and `b` (verse keys of `market`) make, or `UnsupportedPair`. Masks must be live and the
/// pool must not exist yet.
pub fn admit_pair(market: &Market, kind: PoolKind) -> R<PoolKind> {
    let root = market.root();
    let (m0, m1) = match kind {
        PoolKind::Within { world } => {
            if world >= market.world_count {
                fail!(InvalidWorld, "InvalidWorld({world})");
            }
            (1u8 << world, 1u8 << world)
        }
        PoolKind::Between { mask0, mask1 } => {
            if mask0 & mask1 != 0 || mask0 >= mask1 {
                fail!(UnsupportedPair, "UnsupportedPair({mask0}, {mask1})");
            }
            (mask0, mask1)
        }
        PoolKind::Spot => fail!(UnsupportedPair),
    };
    for mask in [m0, m1] {
        if mask == 0 || mask == root || mask & !root != 0 {
            fail!(NotVerseToken, "NotVerseToken({mask})");
        }
        if !market.is_live(mask) {
            fail!(DeadVerse, "DeadVerse({mask})");
        }
    }
    let existing = match kind {
        PoolKind::Within { world } => market.world_pool(world),
        PoolKind::Between { mask0, mask1 } => market.between_pool(mask0, mask1),
        PoolKind::Spot => None,
    };
    if let Some(id) = existing {
        fail!(AlreadyInitialized, "AlreadyInitialized({id})");
    }
    Ok(kind)
}

/// A new pool's state from its first liquidity, and that liquidity's position.
pub fn new_pool_state(
    pool: &mut Pool,
    amount0: u128,
    amount1: u128,
    now: u64,
) -> R<(PositionState, u128)> {
    if amount0 == 0 || amount1 == 0 {
        fail!(ZeroAmount);
    }
    let mut amm = cpmm::Pool::new();
    let mut position = cpmm::Position::new();
    let liquidity = amm
        .mint_initial(&mut position, amount0, amount1)
        .map_err(amm_fail)?;
    pool.amm = AmmState::from_math(&amm);
    pool.set_flow(&SwapFlow::new());
    let twap = match (pool.kind, amm.tick()) {
        (PoolKind::Spot, _) | (_, None) => TwapOracle::default(),
        (_, Some(tick)) => TwapOracle::new(now, tick),
    };
    pool.set_twap(&twap);
    Ok((PositionState::from_math(&position), liquidity))
}

/// Registers a new verse pool in its market.
pub fn register_pool(market: &mut Market, pool: &Pool) -> R<()> {
    if market.pool_ids.len() >= crate::state::MAX_POOLS_PER_MARKET {
        fail!(TooManyIds);
    }
    match pool.kind {
        PoolKind::Within { world } => market.within[usize::from(world)] = pool.id,
        PoolKind::Between { mask0, mask1 } => market.between.push(crate::state::BetweenPool {
            mask0,
            mask1,
            pool_id: pool.id,
        }),
        PoolKind::Spot => {}
    }
    market.pool_ids.push(pool.id);
    Ok(())
}

/// Result of a liquidity change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiquidityResult {
    pub liquidity: u128,
    pub amount0: u128,
    pub amount1: u128,
    pub fees0: u128,
    pub fees1: u128,
}

/// Adds the most liquidity `amount0`/`amount1` buy at the pool's price for `holder`'s position.
pub fn add_liquidity(
    config: &Config,
    pool: &mut Pool,
    position: &mut PositionState,
    holder: &mut Holder,
    amount0: u128,
    amount1: u128,
    min_liquidity: u128,
    now: u64,
) -> R<LiquidityResult> {
    let mut amm = pool.amm.to_math();
    let mut pos = position.to_math();
    let was_empty = amm.is_empty();
    let deposit = amm.deposit(&mut pos, amount0, amount1).map_err(amm_fail)?;
    if deposit.liquidity < min_liquidity {
        fail!(TooLittleLiquidity, "TooLittleLiquidity({}, {min_liquidity})", deposit.liquidity);
    }
    if was_empty && !pool.is_spot() {
        if let Some(tick) = amm.tick() {
            let mut twap = pool.twap();
            if twap.count() == 0 {
                twap.initialize(now, tick);
            } else {
                twap.write_spaced(now, tick, twap_spacing(config));
            }
            pool.set_twap(&twap);
        }
    }
    let fees = amm.collect(&mut pos);
    pool.amm = AmmState::from_math(&amm);
    *position = PositionState::from_math(&pos);
    let (t0, t1) = pool.tokens();
    holder.pay_in(&[(t0, deposit.amount0), (t1, deposit.amount1)])?;
    holder.pay_out(&[(t0, fees.0), (t1, fees.1)])?;
    Ok(LiquidityResult {
        liquidity: deposit.liquidity,
        amount0: deposit.amount0,
        amount1: deposit.amount1,
        fees0: fees.0,
        fees1: fees.1,
    })
}

/// Removes `liquidity` from `holder`'s position, with its fees.
pub fn remove_liquidity(
    pool: &mut Pool,
    position: &mut PositionState,
    holder: &mut Holder,
    liquidity: u128,
    min0: u128,
    min1: u128,
) -> R<LiquidityResult> {
    let mut amm = pool.amm.to_math();
    let mut pos = position.to_math();
    let (amount0, amount1) = if liquidity == 0 {
        (0, 0)
    } else {
        amm.remove_liquidity(&mut pos, liquidity).map_err(amm_fail)?
    };
    if amount0 < min0 {
        fail!(TooLittleReceived, "TooLittleReceived({amount0}, {min0})");
    }
    if amount1 < min1 {
        fail!(TooLittleReceived, "TooLittleReceived({amount1}, {min1})");
    }
    let fees = amm.collect(&mut pos);
    pool.amm = AmmState::from_math(&amm);
    *position = PositionState::from_math(&pos);
    let (t0, t1) = pool.tokens();
    holder.pay_out(&[(t0, add(amount0, fees.0)?), (t1, add(amount1, fees.1)?)])?;
    Ok(LiquidityResult {
        liquidity,
        amount0,
        amount1,
        fees0: fees.0,
        fees1: fees.1,
    })
}

/// A vault's liquidity change in a pool (Root LP, seed vault): the tokens stay in custody, the caller books them.
pub fn change_held(
    pool: &mut Pool,
    position: &mut PositionState,
    liquidity: u128,
    adding: bool,
) -> R<LiquidityResult> {
    let mut amm = pool.amm.to_math();
    let mut pos = position.to_math();
    let (amount0, amount1) = if liquidity == 0 {
        (0, 0)
    } else if adding {
        amm.add_liquidity(&mut pos, liquidity).map_err(amm_fail)?
    } else {
        amm.remove_liquidity(&mut pos, liquidity).map_err(amm_fail)?
    };
    let fees = amm.collect(&mut pos);
    pool.amm = AmmState::from_math(&amm);
    *position = PositionState::from_math(&pos);
    Ok(LiquidityResult {
        liquidity,
        amount0,
        amount1,
        fees0: fees.0,
        fees1: fees.1,
    })
}

/// The world pools' spot prices, for the Impact Meter and views.
pub fn world_spot_prices(market: &Market, pools: &PoolSet) -> Vec<u128> {
    (0..market.world_count)
        .map(|w| {
            pools
                .world(market, w)
                .and_then(|p| p.amm.to_math().price_wad())
                .unwrap_or(0)
        })
        .collect()
}

/// Whether every possible world has a world pool with liquidity.
pub fn all_worlds_pooled(market: &Market, pools: &PoolSet) -> bool {
    (0..market.world_count)
        .filter(|w| masks::contains(market.possible, *w))
        .all(|w| pools.world(market, w).is_some_and(|p| p.amm.liquidity > 0))
}

/// Helper: the SOL side's asset of a pool token pair for display.
pub fn token_asset(token: PoolToken) -> Asset {
    match token {
        PoolToken::Real(a) => a,
        PoolToken::Verse(k) => k.asset,
    }
}
