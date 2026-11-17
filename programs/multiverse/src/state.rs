//! Account layouts. Every amount is 18-decimal internal units; prices are WAD; fees are pips; time is seconds.
//!
//! The math crate's stateful types (`cpmm::Pool`, `cpmm::Position`, `SwapFlow`, `TwapOracle`) are stored here as
//! plain mirrors so the IDL describes every byte; `to_math` / `from_math` convert.

use anchor_lang::prelude::*;
use multiverse_math::cpmm::{self, PoolParts, PositionParts};
use multiverse_math::flow::{SwapFlow, WINDOW};
use multiverse_math::twap::{Observation, TwapOracle, CAPACITY};
use multiverse_math::U256;

use crate::masks;

pub const WAD: u128 = 1_000_000_000_000_000_000;

// ---------------------------------------------------------------------------------------------------------------
// Seeds
// ---------------------------------------------------------------------------------------------------------------

pub const CONFIG_SEED: &[u8] = b"config";
pub const VAULT_SEED: &[u8] = b"vault";
pub const EVENT_SEED: &[u8] = b"event";
pub const MARKET_SEED: &[u8] = b"market";
pub const POOL_SEED: &[u8] = b"pool";
pub const POSITION_SEED: &[u8] = b"position";
pub const USER_SEED: &[u8] = b"user";
pub const LEDGER_SEED: &[u8] = b"ledger";
pub const BOOK_SEED: &[u8] = b"book";
pub const LOAN_SEED: &[u8] = b"loan";
pub const DEPOSIT_SEED: &[u8] = b"deposit";
pub const ROOT_SEED: &[u8] = b"root";
pub const PROPOSAL_SEED: &[u8] = b"proposal";
pub const PLEDGE_SEED: &[u8] = b"pledge";
pub const SET_SEED: &[u8] = b"set";
pub const QUESTION_SEED: &[u8] = b"question";

// ---------------------------------------------------------------------------------------------------------------
// Assets
// ---------------------------------------------------------------------------------------------------------------

/// The two real assets. `Sol` is the volatile one (wNEAR on NEAR), `Usdc` the dollar.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, InitSpace)]
pub enum Asset {
    Sol,
    Usdc,
}

impl Asset {
    pub const ALL: [Asset; 2] = [Asset::Sol, Asset::Usdc];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Asset::Sol => "sol",
            Asset::Usdc => "usdc",
        }
    }

    pub fn parse(s: &str) -> Option<Asset> {
        match s {
            "sol" => Some(Asset::Sol),
            "usdc" => Some(Asset::Usdc),
            _ => None,
        }
    }
}

impl core::fmt::Display for Asset {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An SPL mint the program accepts, and the program's token account for it.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct AssetCfg {
    pub mint: Pubkey,
    pub vault: Pubkey,
    #[max_len(10)]
    pub symbol: String,
    pub decimals: u8,
}

impl AssetCfg {
    /// `10^(18 - decimals)`: internal units per raw unit.
    pub fn factor(&self) -> u128 {
        10u128.pow(u32::from(18u8.saturating_sub(self.decimals)))
    }

    /// Raw units to internal units, exact.
    pub fn to_internal(&self, raw: u64) -> u128 {
        u128::from(raw) * self.factor()
    }

    /// Internal units to whole raw units (floor) and the internal dust below one raw unit.
    pub fn to_raw(&self, internal: u128) -> (u128, u128) {
        let f = self.factor();
        (internal / f, internal % f)
    }

    /// Raw units needed to cover `internal` (ceiling).
    pub fn to_raw_ceil(&self, internal: u128) -> u128 {
        internal.div_ceil(self.factor())
    }
}

/// One verse position: pays one unit of `asset` if the world that comes true is in `mask`. Never the root mask.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, InitSpace)]
pub struct VerseKey {
    pub market: u64,
    pub asset: Asset,
    pub mask: u8,
}

impl VerseKey {
    pub fn new(market: u64, asset: Asset, mask: u8) -> Self {
        Self {
            market,
            asset,
            mask,
        }
    }

    /// The token id NEAR used, `"{market}:{asset}:{mask}"`, e.g. `"1:sol:14"`.
    pub fn token_id(&self) -> String {
        format!("{}:{}:{}", self.market, self.asset, self.mask)
    }

    pub fn parse(token_id: &str) -> Option<Self> {
        let mut parts = token_id.split(':');
        let (m, a, k) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        let key = Self::new(m.parse().ok()?, Asset::parse(a)?, k.parse().ok()?);
        (key.token_id() == token_id).then_some(key)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------------------------------------------

/// Protocol parameters. Fees in pips (1e6 = 100%).
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct Params {
    pub dispute_window_sec: u64,
    pub twap_window_sec: u64,
    pub fee_base_pips: u32,
    pub fee_cap_pips: u32,
}

impl Params {
    pub fn new(dispute_window_sec: u64) -> Self {
        Self {
            dispute_window_sec,
            twap_window_sec: 1_800,
            fee_base_pips: 3_000,
            fee_cap_pips: 15_000,
        }
    }
}

/// Pause flags, one bit per group of actions.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum PauseFlag {
    Trade,
    Mint,
    Transfer,
    Lend,
    Liquidate,
    Oracle,
    Pledge,
    Exit,
}

impl PauseFlag {
    pub const ALL: [PauseFlag; 8] = [
        PauseFlag::Trade,
        PauseFlag::Mint,
        PauseFlag::Transfer,
        PauseFlag::Lend,
        PauseFlag::Liquidate,
        PauseFlag::Oracle,
        PauseFlag::Pledge,
        PauseFlag::Exit,
    ];

    pub const fn bit(self) -> u32 {
        1 << (self as u32)
    }

    pub const fn name(self) -> &'static str {
        match self {
            PauseFlag::Trade => "trade",
            PauseFlag::Mint => "mint",
            PauseFlag::Transfer => "transfer",
            PauseFlag::Lend => "lend",
            PauseFlag::Liquidate => "liquidate",
            PauseFlag::Oracle => "oracle",
            PauseFlag::Pledge => "pledge",
            PauseFlag::Exit => "exit",
        }
    }

    pub fn bits_of(flags: &[PauseFlag]) -> u32 {
        flags.iter().fold(0, |bits, f| bits | f.bit())
    }

    pub fn of_bits(bits: u32) -> Vec<PauseFlag> {
        PauseFlag::ALL
            .into_iter()
            .filter(|f| bits & f.bit() != 0)
            .collect()
    }
}

pub const LIQUIDATION_GRACE_SEC: u64 = 1_800;
pub const MAX_LIQUIDATION_GRACE_SEC: u64 = 86_400;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Default, Debug, PartialEq, Eq, InitSpace)]
pub struct PauseState {
    pub flags: u32,
    pub since_sec: u64,
    pub liquidations_resume_at_sec: u64,
}

impl PauseState {
    pub fn is_paused(&self, flag: PauseFlag) -> bool {
        self.flags & flag.bit() != 0
    }
}

/// How a market's world prices may be used. See `prices.rs`.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub struct MarketPriceCfg {
    pub min_age_sec: u64,
    pub min_depth: u128,
    /// Whether the outside SOL/USD reference gates this market.
    pub reference: bool,
    pub max_deviation: u128,
    pub max_haircut: u128,
}

impl MarketPriceCfg {
    pub const DEFAULT: Self = Self {
        min_age_sec: 1_800,
        min_depth: 50_000 * WAD,
        reference: false,
        max_deviation: WAD / 10,
        max_haircut: WAD / 5,
    };
}

/// One lending tier's terms. Ratios WAD, rates per second WAD.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct TierConfig {
    pub lltv: u128,
    pub borrow_ltv: u128,
    pub liquidation_bonus: u128,
    pub reserve_factor: u128,
    pub rate_base: u128,
    pub rate_slope1: u128,
    pub rate_slope2: u128,
    pub rate_kink: u128,
    pub max_utilization: u128,
    /// `u128::MAX` = no cap.
    pub borrow_cap: u128,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct LendingParams {
    pub min_loan: u128,
    pub full_liquidation_hf: u128,
    pub small_loan: u128,
}

impl Default for LendingParams {
    fn default() -> Self {
        Self {
            min_loan: 100 * WAD,
            full_liquidation_hf: 900_000_000_000_000_000,
            small_loan: 200 * WAD,
        }
    }
}

/// Where the outside SOL/USD reference may come from and how old it may be.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct ReferenceConfig {
    pub enabled: bool,
    /// The account `report_reference` accepts, besides nobody.
    pub reporter: Option<Pubkey>,
    /// A Pyth `PriceUpdateV2` account (owned by the Pyth receiver) for SOL/USD; `refresh_reference_pyth` reads it.
    pub pyth_account: Option<Pubkey>,
    /// The Pyth feed id the account must carry.
    pub pyth_feed_id: [u8; 32],
    pub max_spread_bps: u32,
    pub max_result_delay_sec: u64,
    pub borrow_max_age_sec: u64,
    pub liquidation_max_age_sec: u64,
    pub min_price: u128,
    pub max_price: u128,
}

impl ReferenceConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            reporter: None,
            pyth_account: None,
            pyth_feed_id: [0; 32],
            max_spread_bps: 200,
            max_result_delay_sec: 300,
            borrow_max_age_sec: 3_600,
            liquidation_max_age_sec: 300,
            min_price: WAD / 10,
            max_price: 1_000 * WAD,
        }
    }
}

pub const REFERENCE_SOURCE_NONE: u8 = 0;
pub const REFERENCE_SOURCE_REPORTER: u8 = 2;
pub const REFERENCE_SOURCE_PYTH: u8 = 3;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct ReferenceState {
    pub price: u128,
    pub observed_at: u64,
    pub stored_at: u64,
    pub source: u8,
    /// Pyth: the confidence interval as basis points of the price.
    pub spread_bps: u32,
}

/// The catalogue's parameters (proposals and pledges). See `catalog/`.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct MarketParams {
    /// Lamports.
    pub bond_new_event: u64,
    pub bond_market: u64,
    pub reserve_base: u64,
    pub reserve_per_world: u64,
    pub proposal_ttl_sec: u64,
    pub review_ttl_sec: u64,
    pub min_pledge_window_sec: u64,
    pub min_market_life_sec: u64,
    pub notice_sec: u64,
    pub seed_lock_sec: u64,
    pub evict_min_age_sec: u64,
    pub spam_floor_bps: u16,
    pub goal_depth_usdc: u128,
    pub min_open_depth_usdc: u128,
    pub min_goal_usdc: u128,
    pub goal_round_usdc: u128,
    pub beta_bps: u16,
    pub odds_clamp_bps: u16,
    pub mult_a_bps: [u16; 2],
    pub mult_b_bps: [u16; 2],
    /// The anchor markets (0 = none) whose prices a new market starts from.
    pub anchors: [u64; 3],
    pub max_anchor_divergence_bps: u16,
    pub max_reference_divergence_bps: u16,
    pub min_reference_depth_usdc: u128,
    pub min_reference_odds_depth_usdc: u128,
    pub require_external: bool,
    pub max_external_divergence_bps: u16,
    pub min_pledge_usdc: u128,
    pub min_pledge_sol: u128,
    pub max_pledges_per_account: u8,
    pub max_active_per_account: u8,
    pub max_live_per_event: u8,
    pub seed_depth_floor: bool,
}

impl MarketParams {
    /// NEAR's testnet defaults, bonds and reserves in lamports.
    pub fn testnet_defaults() -> Self {
        Self {
            bond_new_event: 200_000_000,
            bond_market: 50_000_000,
            reserve_base: 30_000_000,
            reserve_per_world: 45_000_000,
            proposal_ttl_sec: 1_209_600,
            review_ttl_sec: 1_209_600,
            min_pledge_window_sec: 86_400,
            min_market_life_sec: 259_200,
            notice_sec: 3_600,
            seed_lock_sec: 604_800,
            evict_min_age_sec: 259_200,
            spam_floor_bps: 1_000,
            goal_depth_usdc: 15_000 * WAD,
            min_open_depth_usdc: 10_000 * WAD,
            min_goal_usdc: 10_000 * WAD,
            goal_round_usdc: 1_000 * WAD,
            beta_bps: 2_500,
            odds_clamp_bps: 100,
            mult_a_bps: [5_000, 20_000],
            mult_b_bps: [2_000, 50_000],
            anchors: [0, 0, 0],
            max_anchor_divergence_bps: 300,
            max_reference_divergence_bps: 1_000,
            min_reference_depth_usdc: 10_000 * WAD,
            min_reference_odds_depth_usdc: 1_000 * WAD,
            require_external: false,
            max_external_divergence_bps: 1_000,
            min_pledge_usdc: 10 * WAD,
            min_pledge_sol: 3 * WAD,
            max_pledges_per_account: 32,
            max_active_per_account: 4,
            max_live_per_event: MAX_LIVE_PROPOSALS_PER_EVENT as u8,
            seed_depth_floor: true,
        }
    }
}

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub bump: u8,
    pub owner: Pubkey,
    pub pending_owner: Option<Pubkey>,
    pub guardian: Option<Pubkey>,
    /// The only account `report_outcome` accepts.
    pub reporter: Option<Pubkey>,
    /// Index = `Asset::index()`.
    pub assets: [AssetCfg; 2],
    pub params: Params,
    pub pause: PauseState,
    pub lending: LendingParams,
    /// Index = `Tier::code()`: Normal, Safe, Bold.
    pub default_tiers: [TierConfig; 3],
    pub default_price: MarketPriceCfg,
    pub reference_config: ReferenceConfig,
    pub reference: ReferenceState,
    pub market_params: MarketParams,
    pub event_count: u64,
    pub market_count: u64,
    pub pool_count: u64,
    pub proposal_count: u64,
    /// 0 = none.
    pub spot_pool: u64,
    /// The owner-set demo record (JSON), shown by the app.
    #[max_len(1024)]
    pub demo_record: String,
}

impl Config {
    pub fn asset(&self, asset: Asset) -> &AssetCfg {
        &self.assets[asset.index()]
    }

    pub fn asset_by_mint(&self, mint: &Pubkey) -> Option<Asset> {
        Asset::ALL.into_iter().find(|a| &self.asset(*a).mint == mint)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Events (the oracle's yes/no questions)
// ---------------------------------------------------------------------------------------------------------------

pub const MAX_EVIDENCE_BYTES: usize = 512;
pub const MAX_QUESTION_BYTES: usize = 280;
pub const MAX_RULE_BYTES: usize = 1024;
pub const MAX_OUTCOME_NAME_BYTES: usize = 32;
pub const MAX_SOURCE_BYTES: usize = 256;
/// Finalizing an event resolves every market using it; the fan-out is bounded by what one transaction carries.
pub const MAX_MARKETS_PER_EVENT: usize = 16;
pub const MAX_LIVE_PROPOSALS_PER_EVENT: usize = 8;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum ProposedBy {
    Nobody,
    Admin,
    Reporter,
}

#[account]
pub struct Event {
    pub id: u64,
    pub bump: u8,
    pub question: String,
    pub rule: String,
    pub outcome_names: Vec<String>,
    /// Informational only.
    pub deadline_sec: u64,
    /// 0 if nothing was ever proposed; kept after a dispute.
    pub proposed_at_sec: u64,
    pub proposed_outcome: u8,
    pub proposal_open: bool,
    pub finalized: bool,
    pub outcome: u8,
    pub proposed_by: ProposedBy,
    /// The last report's evidence, at most `MAX_EVIDENCE_BYTES`.
    pub evidence: String,
    // meta
    pub proposal_id: u64,
    pub proposer: Option<Pubkey>,
    pub source: String,
    pub category: u8,
    /// Markets using the event, in creation order.
    pub market_ids: Vec<u64>,
    /// Proposals still collecting pledges or waiting for review that use the event.
    pub live_proposals: Vec<u64>,
}

impl Event {
    pub fn space(question: &str, rule: &str, outcomes: &[String], source: &str) -> usize {
        8 + 8
            + 1
            + (4 + question.len())
            + (4 + rule.len())
            + 4
            + outcomes.iter().map(|o| 4 + o.len()).sum::<usize>()
            + 8
            + 8
            + 1
            + 1
            + 1
            + 1
            + 1
            + (4 + MAX_EVIDENCE_BYTES)
            + 8
            + 33
            + (4 + source.len())
            + 1
            + (4 + 8 * MAX_MARKETS_PER_EVENT)
            + (4 + 8 * MAX_LIVE_PROPOSALS_PER_EVENT)
    }

    pub fn outcome_count(&self) -> u8 {
        self.outcome_names.len() as u8
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Markets (NEAR's scenarios, with their lending tiers and vaults)
// ---------------------------------------------------------------------------------------------------------------

/// The lending market of one tier.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct LendMarket {
    pub total_supply_assets: u128,
    pub total_supply_shares: u128,
    pub total_borrow_assets: u128,
    pub total_borrow_shares: u128,
    pub last_update: u64,
}

impl LendMarket {
    pub fn liquid(&self) -> u128 {
        self.total_supply_assets
            .saturating_sub(self.total_borrow_assets)
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct TierState {
    pub config: TierConfig,
    pub frozen: bool,
    pub insurance: u128,
    pub bad_debt_covered: u128,
    pub bad_debt_socialized: u128,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct TierBook {
    pub market: LendMarket,
    pub state: TierState,
    /// Accounts with debt in this tier.
    pub borrowers: u32,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum MarketOrigin {
    Owner,
    Pledged,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub struct BetweenPool {
    pub mask0: u8,
    pub mask1: u8,
    pub pool_id: u64,
}

/// Root LP: one share is a claim on `1 / supply` of every live world's vault position (in the pools) and of
/// these idle tokens.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct RootVault {
    pub supply: u128,
    pub sol_idle: [u128; 8],
    pub usdc_idle: [u128; 8],
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub struct IdleToken {
    pub asset: Asset,
    pub mask: u8,
    pub amount: u128,
}

pub const MAX_SEED_IDLE: usize = 32;

/// The pledgers' vault of a market opened from a proposal: positions in the pools (`Pool::seed_position`) and
/// idle tokens. Shares are the pledges' values; they unlock at `unlock_at_sec`.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct SeedVault {
    pub proposal_id: u64,
    pub supply: u128,
    pub unlock_at_sec: u64,
    #[max_len(MAX_SEED_IDLE)]
    pub idle: Vec<IdleToken>,
}

pub const MAX_POOLS_PER_MARKET: usize = 15;
pub const MAX_BETWEEN_POOLS: usize = 7;

#[account]
#[derive(InitSpace)]
pub struct Market {
    pub id: u64,
    pub bump: u8,
    #[max_len(3)]
    pub event_ids: Vec<u64>,
    #[max_len(3)]
    pub outcome_counts: Vec<u8>,
    pub world_count: u8,
    /// Worlds still possible; loses bits as events resolve, never 0.
    pub possible: u8,
    /// Events resolved so far; the order book's epoch.
    pub resolution_count: u8,
    /// Bit k: event k has resolved in this market.
    pub resolved_events: u8,
    /// Bit k: event k has an open proposal. Any bit halts swaps, fills, borrowing and liquidation.
    pub halted_events: u8,
    /// Real assets backing the market, index = `Asset::index()`.
    pub reserves: [u128; 2],
    /// Supply of every verse token covering world w, per asset.
    pub world_supply: [[u128; 8]; 2],
    #[max_len(MAX_POOLS_PER_MARKET)]
    pub pool_ids: Vec<u64>,
    /// World pool id per world, 0 = none.
    pub within: [u64; 8],
    #[max_len(MAX_BETWEEN_POOLS)]
    pub between: Vec<BetweenPool>,
    pub price_cfg: MarketPriceCfg,
    /// Index = `Tier::code()`.
    pub tiers: [TierBook; 3],
    // listing
    pub listed: bool,
    pub origin: MarketOrigin,
    pub proposal_id: u64,
    pub created_at_sec: u64,
    pub root_lp: RootVault,
    pub seed: Option<SeedVault>,
    /// An address lookup table with the market's accounts, for the app's versioned transactions.
    pub lookup_table: Pubkey,
}

impl Market {
    pub fn root(&self) -> u8 {
        masks::root(self.world_count)
    }

    pub fn stride(&self, k: usize) -> u8 {
        self.outcome_counts[..k].iter().product()
    }

    pub fn worlds_with(&self, k: usize, outcome: u8) -> u8 {
        masks::worlds_with(
            self.world_count,
            self.stride(k),
            self.outcome_counts[k],
            outcome,
        )
    }

    pub fn is_live(&self, mask: u8) -> bool {
        masks::is_live(mask, self.possible)
    }

    pub fn halted(&self) -> bool {
        self.halted_events != 0
    }

    pub fn event_index(&self, event_id: u64) -> Option<usize> {
        self.event_ids.iter().position(|e| *e == event_id)
    }

    pub fn world_pool(&self, world: u8) -> Option<u64> {
        self.within
            .get(usize::from(world))
            .copied()
            .filter(|id| *id != 0)
    }

    pub fn between_pool(&self, mask0: u8, mask1: u8) -> Option<u64> {
        self.between
            .iter()
            .find(|b| b.mask0 == mask0 && b.mask1 == mask1)
            .map(|b| b.pool_id)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Pools
// ---------------------------------------------------------------------------------------------------------------

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum PoolKind {
    /// SOL-if-w against USDC-if-w: SOL's price in world w.
    Within { world: u8 },
    /// USDC-if-mask0 against USDC-if-mask1 (mask0 < mask1): how likely one is against the other.
    Between { mask0: u8, mask1: u8 },
    /// Real SOL against real USDC from internal balances.
    Spot,
}

impl PoolKind {
    pub fn name(self) -> &'static str {
        match self {
            PoolKind::Within { .. } => "within",
            PoolKind::Between { .. } => "between",
            PoolKind::Spot => "spot",
        }
    }
}

/// What one side of a pool is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolToken {
    Verse(VerseKey),
    Real(Asset),
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct AmmState {
    pub reserve0: u128,
    pub reserve1: u128,
    pub liquidity: u128,
    pub fee_growth0_x128: [u64; 4],
    pub fee_growth1_x128: [u64; 4],
    pub fees0: u128,
    pub fees1: u128,
}

impl AmmState {
    pub fn to_math(&self) -> cpmm::Pool {
        cpmm::Pool::from_parts(PoolParts {
            reserve0: self.reserve0,
            reserve1: self.reserve1,
            liquidity: self.liquidity,
            fee_growth0_x128: U256(self.fee_growth0_x128),
            fee_growth1_x128: U256(self.fee_growth1_x128),
            fees0: self.fees0,
            fees1: self.fees1,
        })
    }

    pub fn from_math(p: &cpmm::Pool) -> Self {
        let parts = p.into_parts();
        Self {
            reserve0: parts.reserve0,
            reserve1: parts.reserve1,
            liquidity: parts.liquidity,
            fee_growth0_x128: parts.fee_growth0_x128.0,
            fee_growth1_x128: parts.fee_growth1_x128.0,
            fees0: parts.fees0,
            fees1: parts.fees1,
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct PositionState {
    pub liquidity: u128,
    pub fee_growth0_last_x128: [u64; 4],
    pub fee_growth1_last_x128: [u64; 4],
    pub tokens_owed0: u128,
    pub tokens_owed1: u128,
}

impl PositionState {
    pub fn to_math(&self) -> cpmm::Position {
        cpmm::Position::from_parts(PositionParts {
            liquidity: self.liquidity,
            fee_growth0_last_x128: U256(self.fee_growth0_last_x128),
            fee_growth1_last_x128: U256(self.fee_growth1_last_x128),
            tokens_owed0: self.tokens_owed0,
            tokens_owed1: self.tokens_owed1,
        })
    }

    pub fn from_math(p: &cpmm::Position) -> Self {
        let parts = p.into_parts();
        Self {
            liquidity: parts.liquidity,
            fee_growth0_last_x128: parts.fee_growth0_last_x128.0,
            fee_growth1_last_x128: parts.fee_growth1_last_x128.0,
            tokens_owed0: parts.tokens_owed0,
            tokens_owed1: parts.tokens_owed1,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.to_math().is_empty()
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct ObservationState {
    pub timestamp: u64,
    pub tick_cumulative: i64,
    pub tick: i32,
}

#[account]
#[derive(InitSpace)]
pub struct Pool {
    pub id: u64,
    pub bump: u8,
    /// 0 for the spot pool.
    pub market_id: u64,
    pub kind: PoolKind,
    pub amm: AmmState,
    pub flow_volumes: [i128; WINDOW],
    pub flow_count: u64,
    pub twap_newest: u16,
    #[max_len(CAPACITY)]
    pub twap: Vec<ObservationState>,
    /// The Root LP vault's position in this pool (world pools only).
    pub root_position: PositionState,
    /// The seed vault's position in this pool.
    pub seed_position: PositionState,
}

impl Pool {
    pub fn tokens(&self) -> (PoolToken, PoolToken) {
        let verse = |asset, mask| PoolToken::Verse(VerseKey::new(self.market_id, asset, mask));
        match self.kind {
            PoolKind::Within { world } => (verse(Asset::Sol, 1 << world), verse(Asset::Usdc, 1 << world)),
            PoolKind::Between { mask0, mask1 } => (verse(Asset::Usdc, mask0), verse(Asset::Usdc, mask1)),
            PoolKind::Spot => (PoolToken::Real(Asset::Sol), PoolToken::Real(Asset::Usdc)),
        }
    }

    pub fn masks(&self) -> (u8, u8) {
        match self.kind {
            PoolKind::Within { world } => (1 << world, 1 << world),
            PoolKind::Between { mask0, mask1 } => (mask0, mask1),
            PoolKind::Spot => (0, 0),
        }
    }

    pub fn is_spot(&self) -> bool {
        self.kind == PoolKind::Spot
    }

    pub fn flow(&self) -> SwapFlow {
        SwapFlow::from_parts(self.flow_volumes, self.flow_count)
    }

    pub fn set_flow(&mut self, flow: &SwapFlow) {
        self.flow_volumes = *flow.volumes();
        self.flow_count = flow.count();
    }

    pub fn twap(&self) -> TwapOracle {
        TwapOracle::from_parts(
            self.twap_newest,
            self.twap
                .iter()
                .map(|o| Observation {
                    timestamp: o.timestamp,
                    tick_cumulative: o.tick_cumulative,
                    tick: o.tick,
                })
                .collect(),
        )
    }

    pub fn set_twap(&mut self, oracle: &TwapOracle) {
        self.twap_newest = oracle.newest_index();
        self.twap = oracle
            .raw_observations()
            .iter()
            .map(|o| ObservationState {
                timestamp: o.timestamp,
                tick_cumulative: o.tick_cumulative,
                tick: o.tick,
            })
            .collect();
    }

    /// The first observation's time, if any.
    pub fn born_at(&self) -> Option<u64> {
        self.twap().observations().next().map(|o| o.timestamp)
    }

    pub fn latest_tick(&self) -> Option<i32> {
        self.twap
            .get(usize::from(self.twap_newest))
            .map(|o| o.tick)
    }
}

/// One account's own liquidity in one pool.
#[account]
#[derive(InitSpace)]
pub struct Position {
    pub owner: Pubkey,
    pub pool_id: u64,
    pub bump: u8,
    pub position: PositionState,
}

// ---------------------------------------------------------------------------------------------------------------
// Accounts' holdings
// ---------------------------------------------------------------------------------------------------------------

pub const MAX_OPEN_ORDERS_PER_MAKER: u16 = 64;

/// Per-user record: internal real balances and counters. NEAR's NEP-145 registration.
#[account]
#[derive(InitSpace)]
pub struct UserAccount {
    pub owner: Pubkey,
    pub bump: u8,
    /// Internal real balances (dust below one raw unit, seized real collateral, refunds); `withdraw` pays out.
    pub real: [u128; 2],
    pub open_orders: u16,
    pub live_proposals: u8,
    pub pledges: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub struct VerseEntry {
    pub asset: Asset,
    pub mask: u8,
    pub amount: u128,
}

pub const LEDGER_CAPACITY: usize = 64;

/// One account's verse tokens in one market.
#[account]
#[derive(InitSpace)]
pub struct Ledger {
    pub owner: Pubkey,
    pub market_id: u64,
    pub bump: u8,
    #[max_len(LEDGER_CAPACITY)]
    pub entries: Vec<VerseEntry>,
}

impl Ledger {
    pub fn balance(&self, asset: Asset, mask: u8) -> u128 {
        self.entries
            .iter()
            .find(|e| e.asset == asset && e.mask == mask)
            .map_or(0, |e| e.amount)
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum Side {
    /// Buys SOL-if-mask, escrows USDC-if-mask.
    Bid,
    /// Sells SOL-if-mask, escrows it.
    Ask,
}

impl Side {
    pub fn escrow_asset(self) -> Asset {
        match self {
            Side::Bid => Asset::Usdc,
            Side::Ask => Asset::Sol,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::Bid => "bid",
            Side::Ask => "ask",
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq, InitSpace)]
pub struct Order {
    /// `order_id(market, mask, seq)`.
    pub id: u64,
    pub maker: Pubkey,
    pub side: Side,
    pub expiry_sec: u64,
    pub epoch: u8,
    pub price: u128,
    pub amount: u128,
    pub remaining: u128,
    pub escrow: u128,
    /// What fills (and the refund of a closed bid) owe the maker, collected by `settle_orders`.
    pub owed_sol: u128,
    pub owed_usdc: u128,
}

impl Order {
    pub fn is_open(&self) -> bool {
        self.remaining > 0
    }

    pub fn owes(&self) -> bool {
        self.owed_sol > 0 || self.owed_usdc > 0
    }
}

pub const BOOK_CAPACITY: usize = 60;

/// Order ids encode where the order lives: `market << 40 | mask << 32 | seq`.
pub fn order_id(market: u64, mask: u8, seq: u32) -> u64 {
    (market << 40) | (u64::from(mask) << 32) | u64::from(seq)
}

pub fn order_location(id: u64) -> (u64, u8) {
    (id >> 40, ((id >> 32) & 0xff) as u8)
}

/// The orders on one verse (`market`, `mask`).
#[account]
#[derive(InitSpace)]
pub struct Book {
    pub market_id: u64,
    pub mask: u8,
    pub bump: u8,
    pub next_seq: u32,
    #[max_len(BOOK_CAPACITY)]
    pub orders: Vec<Order>,
}

/// Collateral piece: a real asset (counts in every world) or a live verse token of the market.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum CollateralKey {
    Real(Asset),
    Verse { asset: Asset, mask: u8 },
}

impl CollateralKey {
    pub fn asset(self) -> Asset {
        match self {
            CollateralKey::Real(asset) | CollateralKey::Verse { asset, .. } => asset,
        }
    }

    pub fn mask(self, root: u8) -> u8 {
        match self {
            CollateralKey::Real(_) => root,
            CollateralKey::Verse { mask, .. } => mask,
        }
    }

    /// NEAR's piece id: `"sol"`, `"usdc"` or a token id.
    pub fn piece_id(self, market: u64) -> String {
        match self {
            CollateralKey::Real(asset) => asset.as_str().to_string(),
            CollateralKey::Verse { asset, mask } => VerseKey::new(market, asset, mask).token_id(),
        }
    }

    pub fn parse(market: u64, piece: &str) -> Option<Self> {
        if let Some(asset) = Asset::parse(piece) {
            return Some(CollateralKey::Real(asset));
        }
        let key = VerseKey::parse(piece)?;
        (key.market == market).then_some(CollateralKey::Verse {
            asset: key.asset,
            mask: key.mask,
        })
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub struct CollateralPiece {
    pub key: CollateralKey,
    pub amount: u128,
}

pub const MAX_COLLATERAL_PIECES: usize = 20;

/// One account's loan in one tier of one market.
#[account]
#[derive(InitSpace)]
pub struct Loan {
    pub owner: Pubkey,
    pub market_id: u64,
    pub tier: u8,
    pub bump: u8,
    pub borrow_shares: u128,
    #[max_len(MAX_COLLATERAL_PIECES)]
    pub pieces: Vec<CollateralPiece>,
}

/// One account's supply in one tier of one market.
#[account]
#[derive(InitSpace)]
pub struct Deposit {
    pub owner: Pubkey,
    pub market_id: u64,
    pub tier: u8,
    pub bump: u8,
    pub shares: u128,
    pub principal: u128,
}

/// One account's Root LP shares in one market.
#[account]
#[derive(InitSpace)]
pub struct RootShare {
    pub owner: Pubkey,
    pub market_id: u64,
    pub bump: u8,
    pub shares: u128,
}

// ---------------------------------------------------------------------------------------------------------------
// Proposals and pledges (NEAR's catalog)
// ---------------------------------------------------------------------------------------------------------------

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum ProposalKind {
    /// A new binary event and its own market (Kind A); the owner reviews it first.
    NewEvent,
    /// A market on 1 to 3 existing events (Kind B).
    Market,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum ProposalStatus {
    Review,
    Pledging,
    Opened,
    Rejected,
    Cancelled,
    Expired,
    Void,
    /// The market exists and its pools are being created (`open_pools`); pledges are frozen.
    Opening,
}

impl ProposalStatus {
    /// Rejected, cancelled, expired or void: nothing can revive it.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            ProposalStatus::Rejected | ProposalStatus::Cancelled | ProposalStatus::Expired | ProposalStatus::Void
        )
    }

    pub fn is_live(self) -> bool {
        matches!(self, ProposalStatus::Review | ProposalStatus::Pledging)
    }

    pub fn name(self) -> &'static str {
        match self {
            ProposalStatus::Review => "review",
            ProposalStatus::Pledging => "pledging",
            ProposalStatus::Opened => "opened",
            ProposalStatus::Rejected => "rejected",
            ProposalStatus::Cancelled => "cancelled",
            ProposalStatus::Expired => "expired",
            ProposalStatus::Void => "void",
            ProposalStatus::Opening => "opening",
        }
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub enum VoidReason {
    None,
    ReviewTimeout,
    EventResolved,
    EventFull,
    MarketExists,
    Evicted,
}

impl VoidReason {
    pub fn name(self) -> &'static str {
        match self {
            VoidReason::None => "none",
            VoidReason::ReviewTimeout => "review_timeout",
            VoidReason::EventResolved => "event_resolved",
            VoidReason::EventFull => "event_full",
            VoidReason::MarketExists => "market_exists",
            VoidReason::Evicted => "evicted",
        }
    }
}

/// A new event's opening shape: the odds of outcome 0 and each outcome's SOL price multiplier.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct OpeningTerms {
    pub odds0_bps: u16,
    pub mult_bps: [u16; 2],
}

/// What an opening froze; every pledger's shares and unused part follow from it.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, InitSpace)]
pub struct OpenRecord {
    pub market_id: u64,
    pub opened_at_sec: u64,
    pub s_ref: u128,
    pub pledged_sol: u128,
    pub pledged_usdc: u128,
    pub used_sol: u128,
    pub used_usdc: u128,
    pub shares: u128,
}

/// A pool the opening still has to create (`open_pools`), in creation order.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq, InitSpace)]
pub struct PoolPlan {
    pub kind: PoolKind,
    pub amount0: u128,
    pub amount1: u128,
}

/// A proposed market. Holds the proposer's bond and opening reserve as lamports on top of its rent.
#[account]
pub struct Proposal {
    pub id: u64,
    pub bump: u8,
    pub kind: ProposalKind,
    pub status: ProposalStatus,
    pub void_reason: VoidReason,
    pub proposer: Pubkey,
    /// The market's events, ascending, zero-padded; a new event's id once it opens.
    pub event_ids: [u64; 3],
    pub world_count: u8,
    pub category: u8,
    pub terms: OpeningTerms,
    pub goal: u128,
    pub ideal_sol: u128,
    pub ideal_usdc: u128,
    /// The SOL price the goal was set at.
    pub s_hint: u128,
    pub beta: u128,
    pub seed_lock_sec: u64,
    pub created_at_sec: u64,
    pub approved_at_sec: u64,
    pub expires_at_sec: u64,
    pub open_not_before_sec: u64,
    pub deadline_sec: u64,
    pub escrow_sol: u128,
    pub escrow_usdc: u128,
    pub pledgers: u32,
    /// Pledgers who have not taken their unused part since the opening.
    pub unused_open: u32,
    /// Lamports.
    pub bond: u64,
    pub reserve: u64,
    pub open: OpenRecord,
    pub pending: Vec<PoolPlan>,
    // a new event's texts
    pub question: String,
    pub outcome_names: Vec<String>,
    pub rule: String,
    pub source: String,
}

pub const MAX_PENDING_POOLS: usize = MAX_POOLS_PER_MARKET;

impl Proposal {
    pub fn space(question: &str, outcomes: &[String], rule: &str, source: &str) -> usize {
        8 + 8 + 1 + 1 + 1 + 1 + 32 + 24 + 1 + 1 + OpeningTerms::INIT_SPACE
            + 16 * 5
            + 8 * 6
            + 16 * 2
            + 4 * 2
            + 8 * 2
            + OpenRecord::INIT_SPACE
            + 4 + MAX_PENDING_POOLS * PoolPlan::INIT_SPACE
            + (4 + question.len())
            + 4 + outcomes.iter().map(|o| 4 + o.len()).sum::<usize>()
            + (4 + rule.len())
            + (4 + source.len())
    }

    /// The events, ascending, without the padding.
    pub fn events(&self) -> Vec<u64> {
        self.event_ids.iter().copied().filter(|id| *id != 0).collect()
    }

    /// Escrow valued in USDC at the price the goal was set at.
    pub fn pledged_value(&self) -> u128 {
        let sol = multiverse_math::checked_mul_div(self.escrow_sol, self.s_hint, WAD, multiverse_math::Rounding::Down)
            .unwrap_or(u128::MAX);
        self.escrow_usdc.saturating_add(sol)
    }

    /// Pledged value below `floor_bps` of the goal.
    pub fn under_floor(&self, floor_bps: u16) -> bool {
        let floor = multiverse_math::checked_mul_div(self.goal, u128::from(floor_bps), 10_000, multiverse_math::Rounding::Down)
            .unwrap_or(u128::MAX);
        self.pledged_value() < floor
    }
}

/// The canonical key of an event set: ids ascending, zero-padded.
pub fn event_set_key(ids: &[u64]) -> [u64; 3] {
    let mut sorted = ids.to_vec();
    sorted.sort_unstable();
    let mut key = [0u64; 3];
    for (slot, id) in key.iter_mut().zip(sorted) {
        *slot = id;
    }
    key
}

/// `sha256(lowercase_ascii(trim(question)))`: one live new-event proposal per question.
pub fn question_hash(question: &str) -> [u8; 32] {
    solana_sha256_hasher::hash(question.trim().to_ascii_lowercase().as_bytes()).to_bytes()
}

/// One account's pledge to one proposal.
#[account]
#[derive(InitSpace)]
pub struct Pledge {
    pub proposal_id: u64,
    pub owner: Pubkey,
    pub bump: u8,
    pub sol: u128,
    pub usdc: u128,
    pub withdrawn_shares: u128,
    pub unused_paid: bool,
}

/// The live proposal holding an event set (`["set", e0, e1, e2]`) or a question (`["question", sha256]`); 0 = none.
#[account]
#[derive(InitSpace)]
pub struct ProposalIndex {
    pub bump: u8,
    pub proposal_id: u64,
}

/// The seed of an event set's index: the canonical key's ids as little-endian bytes.
pub fn set_seed(ids: &[u64]) -> [u8; 24] {
    let key = event_set_key(ids);
    let mut out = [0u8; 24];
    for (i, id) in key.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&id.to_le_bytes());
    }
    out
}

impl MarketParams {
    /// Lamports an opening of `world_count` worlds sets aside for the new accounts' rent.
    pub fn reserve_for(&self, world_count: u8) -> u64 {
        self.reserve_base
            .saturating_add(self.reserve_per_world.saturating_mul(u64::from(world_count)))
    }
}
