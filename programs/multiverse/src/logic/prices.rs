//! World prices for lending. Each world's SOL price comes from its world pool: the TWAP over the window, gated by
//! age, depth and a spot band. A market that uses the outside SOL/USD reference also compares the price its pools
//! imply (odds times world TWAPs) with the reference: too far apart pauses borrowing; pools above the reference
//! count at the reference for new loans; a fresh reference far above the pools pauses liquidation.

use multiverse_math::fixed::{mul_div_down, WAD};
use multiverse_math::tick::get_sqrt_ratio_at_tick;
use multiverse_math::{odds, price, pricing};

use crate::error::{Fail, MvError};
use crate::logic::pools::{pool_age, pool_full_window, pool_mean_tick, PoolSet, MAX_SPOT_TWAP_TICKS};
use crate::masks;
use crate::state::{Config, Market, MarketPriceCfg, Pool};

pub const MIN_PRICE_AGE_SEC: u64 = 60;
pub const MIN_DEPTH_FLOOR: u128 = WAD;
pub const MIN_DEPTH_CAP: u128 = 1_000_000_000_000 * WAD;
pub const MIN_DEVIATION: u128 = WAD / 100;
pub const MAX_DEVIATION: u128 = WAD / 2;
pub const MAX_HAIRCUT: u128 = WAD / 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldStatus {
    NoPool,
    Young,
    Shallow,
    OutOfBand,
    Trusted,
}

impl WorldStatus {
    pub fn name(self) -> &'static str {
        match self {
            WorldStatus::NoPool => "no_pool",
            WorldStatus::Young => "young",
            WorldStatus::Shallow => "shallow",
            WorldStatus::OutOfBand => "out_of_band",
            WorldStatus::Trusted => "trusted",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldQuote {
    pub status: WorldStatus,
    pub twap: u128,
    pub spot: u128,
    pub mean_tick: Option<i32>,
    pub spot_tick: Option<i32>,
    pub depth: u128,
    pub age_sec: u64,
    pub full_window: bool,
}

impl WorldQuote {
    pub fn no_pool() -> Self {
        Self {
            status: WorldStatus::NoPool,
            twap: 0,
            spot: 0,
            mean_tick: None,
            spot_tick: None,
            depth: 0,
            age_sec: 0,
            full_window: false,
        }
    }

    /// Liquidation keeps a price while the spot is out of band once the pool has a full window behind it.
    pub fn liquidation_priced(&self) -> bool {
        self.status == WorldStatus::Trusted
            || (self.status == WorldStatus::OutOfBand && self.full_window)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceMode {
    Borrow,
    Liquidate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefCheck {
    Off,
    Missing,
    Unknown,
    Checked {
        reference: u128,
        implied: u128,
        ratio: u128,
        age_sec: u64,
        borrow_max_age_sec: u64,
        liquidation_max_age_sec: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldPrices {
    pub prices: Vec<u128>,
    pub priced: u8,
    pub trusted: u8,
    pub max_price: u128,
    pub factor: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PriceBlock {
    ReferenceMissing,
    ImpliedSpotUnknown { market: u64 },
    ReferenceStale { age_sec: u64, max_age_sec: u64 },
    ReferenceDeviation { implied: u128, reference: u128 },
    ReferenceGuard { implied: u128, reference: u128 },
}

impl PriceBlock {
    pub fn fail(&self) -> Fail {
        match self {
            PriceBlock::ReferenceMissing => Fail::new(MvError::ReferenceMissing),
            PriceBlock::ImpliedSpotUnknown { market } => Fail::with(
                MvError::ImpliedSpotUnknown,
                format!("ImpliedSpotUnknown({market})"),
            ),
            PriceBlock::ReferenceStale {
                age_sec,
                max_age_sec,
            } => Fail::with(
                MvError::ReferenceStale,
                format!("ReferenceStale({age_sec}, {max_age_sec})"),
            ),
            PriceBlock::ReferenceDeviation { implied, reference } => Fail::with(
                MvError::ReferenceDeviation,
                format!("ReferenceDeviation({implied}, {reference})"),
            ),
            PriceBlock::ReferenceGuard { implied, reference } => Fail::with(
                MvError::ReferenceGuard,
                format!("ReferenceGuard({implied}, {reference})"),
            ),
        }
    }

    pub fn error(&self) -> String {
        self.fail().message()
    }
}

/// Everything lending needs to know about a market's prices at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceSnapshot {
    pub market_id: u64,
    pub possible: u8,
    pub cfg: MarketPriceCfg,
    pub quotes: Vec<WorldQuote>,
    pub check: RefCheck,
}

impl PriceSnapshot {
    /// `(f_b, f_l)`: the borrow factor (never above the liquidation factor) and the liquidation factor.
    pub fn factors(&self) -> (u128, u128) {
        match self.check {
            RefCheck::Checked {
                ratio,
                age_sec,
                borrow_max_age_sec,
                liquidation_max_age_sec,
                ..
            } => {
                let f_l = if age_sec <= liquidation_max_age_sec {
                    pricing::liquidation_factor(ratio, self.cfg.max_haircut)
                } else {
                    WAD
                };
                let f_b = if age_sec <= borrow_max_age_sec {
                    pricing::borrow_factor(ratio)
                } else {
                    WAD
                };
                (f_b.min(f_l), f_l)
            }
            _ => (WAD, WAD),
        }
    }

    pub fn prices(&self, mode: PriceMode) -> WorldPrices {
        let (f_b, f_l) = self.factors();
        let factor = match mode {
            PriceMode::Borrow => f_b,
            PriceMode::Liquidate => f_l,
        };
        let mut prices = vec![0u128; self.quotes.len()];
        let (mut priced, mut trusted, mut max_price) = (0u8, 0u8, 0u128);
        for (i, q) in self.quotes.iter().enumerate() {
            let w = i as u8;
            if !masks::contains(self.possible, w) {
                continue;
            }
            if q.status == WorldStatus::Trusted {
                trusted |= 1 << w;
            }
            let price = match mode {
                PriceMode::Borrow if q.status == WorldStatus::Trusted => {
                    pricing::borrow_price(q.spot, q.twap, f_b)
                }
                PriceMode::Liquidate if q.liquidation_priced() => {
                    pricing::liquidation_price(q.twap, f_l)
                }
                _ => continue,
            };
            prices[i] = price;
            priced |= 1 << w;
            max_price = max_price.max(price);
        }
        WorldPrices {
            prices,
            priced,
            trusted,
            max_price,
            factor,
        }
    }

    pub fn borrow_block(&self) -> Option<PriceBlock> {
        match self.check {
            RefCheck::Off => None,
            RefCheck::Missing => Some(PriceBlock::ReferenceMissing),
            RefCheck::Unknown => Some(PriceBlock::ImpliedSpotUnknown {
                market: self.market_id,
            }),
            RefCheck::Checked {
                reference,
                implied,
                ratio,
                age_sec,
                borrow_max_age_sec,
                ..
            } => {
                if age_sec > borrow_max_age_sec {
                    Some(PriceBlock::ReferenceStale {
                        age_sec,
                        max_age_sec: borrow_max_age_sec,
                    })
                } else if pricing::deviates(ratio, self.cfg.max_deviation) {
                    Some(PriceBlock::ReferenceDeviation { implied, reference })
                } else {
                    None
                }
            }
        }
    }

    pub fn liquidation_guard(&self) -> Option<PriceBlock> {
        match self.check {
            RefCheck::Checked {
                reference,
                implied,
                ratio,
                age_sec,
                liquidation_max_age_sec,
                ..
            } if age_sec <= liquidation_max_age_sec
                && pricing::guard(ratio, self.cfg.max_deviation) =>
            {
                Some(PriceBlock::ReferenceGuard { implied, reference })
            }
            _ => None,
        }
    }

    pub fn statuses(&self) -> Vec<WorldStatus> {
        self.quotes.iter().map(|q| q.status).collect()
    }
}

/// `BadPriceConfig(field)` if a field is out of its range.
pub fn invalid_field(cfg: &MarketPriceCfg, twap_window_sec: u64) -> Option<&'static str> {
    if cfg.min_age_sec < MIN_PRICE_AGE_SEC || cfg.min_age_sec > twap_window_sec {
        Some("min_age_sec")
    } else if cfg.min_depth < MIN_DEPTH_FLOOR || cfg.min_depth > MIN_DEPTH_CAP {
        Some("min_depth")
    } else if cfg.max_deviation < MIN_DEVIATION || cfg.max_deviation > MAX_DEVIATION {
        Some("max_deviation")
    } else if cfg.max_haircut > MAX_HAIRCUT {
        Some("max_haircut")
    } else {
        None
    }
}

/// With debt outstanding a market's price config may only get stricter.
pub fn allows_with_debt(old: &MarketPriceCfg, new: &MarketPriceCfg) -> bool {
    (new.reference == old.reference || !new.reference)
        && new.max_haircut <= old.max_haircut
        && new.min_age_sec >= old.min_age_sec
        && new.min_depth >= old.min_depth
}

#[inline(never)]
pub fn world_quote_of(config: &Config, pool: &Pool, cfg: &MarketPriceCfg, now: u64) -> WorldQuote {
    let age_sec = pool_age(pool, now);
    let mean_tick = pool_mean_tick(config, pool, now);
    let spot_tick = pool.latest_tick();
    let twap = mean_tick.and_then(|t| price::wnear_price_at_tick(t, true));
    let amm = pool.amm.to_math();
    let depth = mean_tick.map_or(0, |t| pricing::depth_at_tick(amm.liquidity(), t));
    let status = match (mean_tick, twap, spot_tick) {
        (Some(mean), Some(_), Some(spot)) if age_sec >= cfg.min_age_sec => {
            if depth < cfg.min_depth {
                WorldStatus::Shallow
            } else if (i64::from(spot) - i64::from(mean)).abs() > i64::from(MAX_SPOT_TWAP_TICKS) {
                WorldStatus::OutOfBand
            } else {
                WorldStatus::Trusted
            }
        }
        _ => WorldStatus::Young,
    };
    WorldQuote {
        status,
        twap: twap.unwrap_or(0),
        spot: amm.price_wad().unwrap_or(0),
        mean_tick,
        spot_tick,
        depth,
        age_sec,
        full_window: pool_full_window(config, pool, now),
    }
}

pub fn world_quote(
    config: &Config,
    market: &Market,
    pools: &PoolSet,
    w: u8,
    cfg: &MarketPriceCfg,
    now: u64,
) -> WorldQuote {
    match pools.world(market, w) {
        Some(pool) => world_quote_of(config, pool, cfg, now),
        None => WorldQuote::no_pool(),
    }
}

/// The odds of every world from the odds pools' TWAPs; `None` while any split lacks a full-window, deep pool.
pub fn twap_odds(
    config: &Config,
    market: &Market,
    pools: &PoolSet,
    cfg: &MarketPriceCfg,
    now: u64,
) -> Option<Vec<u128>> {
    odds::odds(market.world_count, market.possible, |x, y| split_share(config, market, pools, cfg, x, y, now))
}

#[inline(never)]
fn split_share(
    config: &Config,
    market: &Market,
    pools: &PoolSet,
    cfg: &MarketPriceCfg,
    x: u8,
    y: u8,
    now: u64,
) -> Option<u128> {
    let pool = pools.find(market.between_pool(x, y)?)?;
    if !pool_full_window(config, pool, now) || pool.amm.liquidity < cfg.min_depth {
        return None;
    }
    let mean = pool_mean_tick(config, pool, now)?;
    Some(share_at_tick(mean))
}

#[inline(never)]
fn share_at_tick(tick: i32) -> u128 {
    odds::share_of_token0(get_sqrt_ratio_at_tick(tick))
}

/// Sum over possible worlds of odds times world TWAP; `None` unless every possible world has a liquidation
/// price and the odds are known.
pub fn implied_twap_spot(
    config: &Config,
    market: &Market,
    pools: &PoolSet,
    cfg: &MarketPriceCfg,
    quotes: &[WorldQuote],
    now: u64,
) -> Option<u128> {
    let possible = market.possible;
    let all_priced = quotes
        .iter()
        .enumerate()
        .all(|(i, q)| !masks::contains(possible, i as u8) || q.liquidation_priced());
    if !all_priced {
        return None;
    }
    let q = twap_odds(config, market, pools, cfg, now)?;
    let mut implied = 0u128;
    for (i, quote) in quotes.iter().enumerate() {
        if !masks::contains(possible, i as u8) {
            continue;
        }
        let part = mul_div_down(*q.get(i)?, quote.twap, WAD);
        implied = implied.checked_add(part)?;
    }
    (implied > 0).then_some(implied)
}

fn reference_check(
    config: &Config,
    market: &Market,
    pools: &PoolSet,
    cfg: &MarketPriceCfg,
    quotes: &[WorldQuote],
    now: u64,
) -> RefCheck {
    if !cfg.reference {
        return RefCheck::Off;
    }
    let rc = &config.reference_config;
    if !rc.enabled {
        return RefCheck::Off;
    }
    let state = config.reference;
    if state.price == 0 {
        return RefCheck::Missing;
    }
    let Some(implied) = implied_twap_spot(config, market, pools, cfg, quotes, now) else {
        return RefCheck::Unknown;
    };
    let Some(ratio) = pricing::ratio(state.price, implied) else {
        return RefCheck::Unknown;
    };
    RefCheck::Checked {
        reference: state.price,
        implied,
        ratio,
        age_sec: now.saturating_sub(state.observed_at),
        borrow_max_age_sec: rc.borrow_max_age_sec,
        liquidation_max_age_sec: rc.liquidation_max_age_sec,
    }
}

pub fn price_snapshot(config: &Config, market: &Market, pools: &PoolSet, now: u64) -> PriceSnapshot {
    let cfg = market.price_cfg;
    let quotes: Vec<WorldQuote> = (0..market.world_count)
        .map(|w| world_quote(config, market, pools, w, &cfg, now))
        .collect();
    let check = reference_check(config, market, pools, &cfg, &quotes, now);
    PriceSnapshot {
        market_id: market.id,
        possible: market.possible,
        cfg,
        quotes,
        check,
    }
}
