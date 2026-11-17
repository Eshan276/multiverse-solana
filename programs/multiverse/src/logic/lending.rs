//! Worst-world lending. Each market has three tiers (Safe, Normal, Bold), each its own pool of real USDC. Lenders
//! supply USDC for shares; borrowers post collateral pieces (live verse tokens of the market, or real SOL or USDC)
//! and borrow USDC. Each piece is valued in every possible world; the account's value in world w is the sum, and
//! `C_min` is the lowest. `HF = C_min * LLTV / debt`. Borrowing and withdrawing collateral need HF >= 1 at the
//! borrow line afterwards; resolution only removes worlds, so it can only raise `C_min`.
//!
//! Below HF 1 at the liquidation line anyone can repay up to the close factor and take the same fraction of every
//! piece plus the bonus; cutting every piece by the same fraction keeps the worst world worst.

use anchor_lang::prelude::*;
use multiverse_math::shares::{to_assets_down, to_assets_up, to_shares_down, to_shares_up};
use multiverse_math::{irm, mul_div_down, risk};

use crate::error::{add, sub, Fail, MvError, R};
use crate::fail;
use crate::logic::holdings::{burn, mint};
use crate::logic::pools::{swap_exact_in, Holder, PoolSet};
use crate::logic::prices::{world_quote_of, PriceMode, PriceSnapshot, WorldPrices};
use crate::masks;
use crate::state::{
    Asset, CollateralKey, CollateralPiece, Config, Deposit, LendMarket, LendingParams, Ledger, Loan,
    Market, PauseFlag, TierConfig, TierState, UserAccount, MAX_COLLATERAL_PIECES, WAD,
};

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    #[default]
    Normal,
    Safe,
    Bold,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Safe, Tier::Normal, Tier::Bold];

    pub const fn code(self) -> u8 {
        match self {
            Tier::Normal => 0,
            Tier::Safe => 1,
            Tier::Bold => 2,
        }
    }

    pub fn from_code(code: u8) -> Option<Tier> {
        match code {
            0 => Some(Tier::Normal),
            1 => Some(Tier::Safe),
            2 => Some(Tier::Bold),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Tier::Normal => "normal",
            Tier::Safe => "safe",
            Tier::Bold => "bold",
        }
    }

    pub fn index(self) -> usize {
        usize::from(self.code())
    }
}

impl core::fmt::Display for Tier {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.name())
    }
}

const fn per_sec(apr_bps: u128) -> u128 {
    irm::rate_per_sec(apr_bps)
}

pub const fn pct(bps: u128) -> u128 {
    bps * (WAD / 10_000)
}

/// The compiled defaults of a tier.
pub fn builtin_tier(tier: Tier) -> TierConfig {
    let (lltv, borrow_ltv, bonus, base, slope1, slope2) = match tier {
        Tier::Safe => (6_000, 5_000, 500, 100, 400, 4_500),
        Tier::Normal => (7_000, 6_000, 600, 200, 600, 5_200),
        Tier::Bold => (8_000, 7_000, 800, 300, 900, 6_300),
    };
    TierConfig {
        lltv: pct(lltv),
        borrow_ltv: pct(borrow_ltv),
        liquidation_bonus: pct(bonus),
        reserve_factor: pct(1_000),
        rate_base: per_sec(base),
        rate_slope1: per_sec(slope1),
        rate_slope2: per_sec(slope2),
        rate_kink: pct(8_000),
        max_utilization: pct(9_000),
        borrow_cap: u128::MAX,
    }
}

pub fn new_tier_state(config: TierConfig) -> TierState {
    TierState {
        config,
        frozen: false,
        insurance: 0,
        bad_debt_covered: 0,
        bad_debt_socialized: 0,
    }
}

pub fn curve(c: &TierConfig) -> irm::Curve {
    irm::Curve {
        base: c.rate_base,
        slope1: c.rate_slope1,
        slope2: c.rate_slope2,
        kink: c.rate_kink,
    }
}

pub fn validate_tier(c: &TierConfig) -> R<()> {
    if !(pct(3_000)..=pct(8_500)).contains(&c.lltv) {
        fail!(InvalidTierConfig, "InvalidTierConfig(lltv)");
    }
    if c.borrow_ltv == 0 || c.borrow_ltv > c.lltv {
        fail!(InvalidTierConfig, "InvalidTierConfig(borrow_ltv)");
    }
    let bonus = c.liquidation_bonus;
    if !(pct(100)..=pct(1_500)).contains(&bonus) || mul_div_down(c.lltv, WAD + bonus, WAD) >= pct(9_000) {
        fail!(InvalidLiquidationBonus, "InvalidLiquidationBonus({bonus})");
    }
    if c.reserve_factor > pct(5_000) {
        fail!(InvalidTierConfig, "InvalidTierConfig(reserve_factor)");
    }
    let top = c
        .rate_base
        .checked_add(c.rate_slope1)
        .and_then(|r| r.checked_add(c.rate_slope2));
    if !(pct(5_000)..=pct(9_500)).contains(&c.rate_kink) || top.is_none_or(|r| r > irm::MAX_RATE_PER_SEC) {
        fail!(InvalidTierConfig, "InvalidTierConfig(rate)");
    }
    if !(pct(5_000)..=WAD).contains(&c.max_utilization) {
        fail!(InvalidTierConfig, "InvalidTierConfig(max_utilization)");
    }
    if c.borrow_cap == 0 {
        fail!(InvalidTierConfig, "InvalidTierConfig(borrow_cap)");
    }
    Ok(())
}

pub fn validate_lending(p: &LendingParams) -> R<()> {
    if p.min_loan > 10_000 * WAD {
        fail!(InvalidLendingParams, "InvalidLendingParams(min_loan)");
    }
    let hf = p.full_liquidation_hf;
    if hf != 0 && !(pct(9_000)..=WAD).contains(&hf) {
        fail!(InvalidLendingParams, "InvalidLendingParams(full_liquidation_hf)");
    }
    if p.small_loan < p.min_loan.saturating_mul(2) {
        fail!(InvalidLendingParams, "InvalidLendingParams(small_loan)");
    }
    Ok(())
}

fn liquidation_bonus_ok(lltv: u128, bonus: u128) -> R<()> {
    let lifted = WAD.checked_add(bonus).and_then(|b| {
        multiverse_math::checked_mul_div(lltv, b, WAD, multiverse_math::Rounding::Down)
    });
    if bonus == 0 || lifted.is_none_or(|v| v >= WAD) {
        fail!(InvalidLiquidationBonus, "InvalidLiquidationBonus({bonus})");
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Interest
// ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projection {
    pub market: LendMarket,
    pub insurance: u128,
    pub interest: u128,
    pub cut: u128,
    pub rate: u128,
}

/// The market and insurance after interest up to `now`, without writing.
pub fn project(m: &LendMarket, st: &TierState, now: u64) -> R<Projection> {
    let elapsed = if m.last_update == 0 {
        0
    } else {
        now.saturating_sub(m.last_update)
    };
    let a = irm::accrue(
        m.total_supply_assets,
        m.total_borrow_assets,
        &curve(&st.config),
        st.config.reserve_factor,
        elapsed,
    );
    let mut market = m.clone();
    market.total_borrow_assets = add(market.total_borrow_assets, a.interest)?;
    market.total_supply_assets = add(market.total_supply_assets, a.interest - a.cut)?;
    market.last_update = now;
    Ok(Projection {
        market,
        insurance: add(st.insurance, a.cut)?,
        interest: a.interest,
        cut: a.cut,
        rate: a.rate,
    })
}

/// Writes interest up to `now` into the tier.
pub fn accrue(market: &mut Market, tier: Tier, now: u64) -> R<()> {
    let t = &mut market.tiers[tier.index()];
    let p = project(&t.market, &t.state, now)?;
    t.market = p.market;
    t.state.insurance = p.insurance;
    Ok(())
}

pub fn debt_of(m: &LendMarket, loan: &Loan) -> u128 {
    to_assets_up(loan.borrow_shares, m.total_borrow_assets, m.total_borrow_shares)
}

pub fn has_debt(market: &Market) -> bool {
    market.tiers.iter().any(|t| t.market.total_borrow_shares > 0)
}

// ---------------------------------------------------------------------------------------------------------------
// Valuation
// ---------------------------------------------------------------------------------------------------------------

pub struct Valuation {
    pub values: Vec<u128>,
    pub possible: u8,
    pub max_price: u128,
    pub unpriced: u8,
    pub sol_exposure: u8,
}

impl Valuation {
    pub fn max_value(&self) -> u128 {
        (0..self.values.len())
            .filter(|w| masks::contains(self.possible, *w as u8))
            .map(|w| self.values[w])
            .max()
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Health {
    pub hf: Option<u128>,
    pub worst: u8,
    pub lowest: u128,
}

/// Each piece's value in every possible world: SOL-if-mask at the world's price where it pays, USDC-if-mask in
/// full where it pays, real SOL and USDC in every world.
pub fn value_pieces(market: &Market, px: &WorldPrices, pieces: &[CollateralPiece]) -> R<Valuation> {
    let (worlds, possible, root) = (market.world_count, market.possible, market.root());
    let mut values = vec![0u128; usize::from(worlds)];
    let (mut unpriced, mut sol_exposure) = (0u8, 0u8);
    for p in pieces {
        let mask = p.key.mask(root);
        let usdc = p.key.asset() == Asset::Usdc;
        if !usdc {
            sol_exposure |= mask & possible;
            unpriced |= mask & possible & !px.priced;
        }
        for w in 0..worlds {
            if !masks::contains(possible & mask, w) {
                continue;
            }
            let i = usize::from(w);
            let value = if usdc {
                p.amount
            } else {
                risk::wnear_value(p.amount, px.prices[i])
            };
            values[i] = add(values[i], value)?;
        }
    }
    Ok(Valuation {
        values,
        possible,
        max_price: px.max_price,
        unpriced,
        sol_exposure,
    })
}

pub fn health_of(v: &Valuation, debt: u128, ratio: u128) -> Health {
    let (worst, lowest) = risk::worst_world(&v.values, v.possible).unwrap_or((0, 0));
    Health {
        hf: risk::health_factor(lowest, debt, ratio),
        worst,
        lowest,
    }
}

fn hf_arg(hf: Option<u128>) -> u128 {
    hf.unwrap_or(u128::MAX)
}

/// `Unhealthy` unless the loan clears the borrow line at borrow prices.
pub fn assert_can_borrow(market: &Market, tier: Tier, loan: &Loan, snap: &PriceSnapshot) -> R<()> {
    let t = &market.tiers[tier.index()];
    let debt = debt_of(&t.market, loan);
    let v = value_pieces(market, &snap.prices(PriceMode::Borrow), &loan.pieces)?;
    let h = health_of(&v, debt, t.state.config.borrow_ltv);
    if !risk::is_healthy(h.hf) {
        fail!(Unhealthy, "Unhealthy({}, {})", hf_arg(h.hf), h.worst);
    }
    Ok(())
}

/// The gate before anything that needs the borrow-side checks: not halted, no reference block.
pub fn borrow_side_gate(market: &Market, snap: &PriceSnapshot) -> R<()> {
    if market.halted() {
        fail!(ScenarioHalted, "ScenarioHalted({})", market.id);
    }
    if let Some(block) = snap.borrow_block() {
        return Err(block.fail());
    }
    Ok(())
}

fn set_borrow_shares(market: &mut Market, tier: Tier, loan: &mut Loan, shares: u128) {
    let t = &mut market.tiers[tier.index()];
    if loan.borrow_shares == 0 && shares > 0 {
        t.borrowers += 1;
    } else if loan.borrow_shares > 0 && shares == 0 {
        t.borrowers = t.borrowers.saturating_sub(1);
    }
    loan.borrow_shares = shares;
}

// ---------------------------------------------------------------------------------------------------------------
// Supply side
// ---------------------------------------------------------------------------------------------------------------

/// Supplies `assets` of the account's real USDC to the tier. Returns the shares minted.
pub fn supply(
    market: &mut Market,
    tier: Tier,
    user: &mut UserAccount,
    deposit: &mut Deposit,
    assets: u128,
    now: u64,
) -> R<u128> {
    if assets == 0 {
        fail!(ZeroAmount);
    }
    accrue(market, tier, now)?;
    let id = market.id;
    let t = &mut market.tiers[tier.index()];
    if t.state.frozen {
        fail!(MarketFrozen, "MarketFrozen({id}, {tier})");
    }
    let m = &mut t.market;
    if m.total_supply_assets == 0 && m.total_supply_shares > 0 {
        fail!(MarketWipedOut, "MarketWipedOut({id}, {tier})");
    }
    let shares = to_shares_down(assets, m.total_supply_assets, m.total_supply_shares);
    m.total_supply_assets = add(m.total_supply_assets, assets)?;
    m.total_supply_shares = add(m.total_supply_shares, shares)?;
    deposit.shares = add(deposit.shares, shares)?;
    deposit.principal = add(deposit.principal, assets)?;
    user.real_debit(Asset::Usdc, assets)?;
    Ok(shares)
}

/// Withdraws `amount` (or everything) of the account's supply into `user.real`. Returns the assets.
pub fn withdraw_supply(
    market: &mut Market,
    tier: Tier,
    user: &mut UserAccount,
    deposit: &mut Deposit,
    amount: Option<u128>,
    now: u64,
) -> R<u128> {
    if amount == Some(0) {
        fail!(ZeroAmount);
    }
    accrue(market, tier, now)?;
    let m = &mut market.tiers[tier.index()].market;
    let user_shares = deposit.shares;
    let owned = to_assets_down(user_shares, m.total_supply_assets, m.total_supply_shares);
    let assets = amount.unwrap_or(owned);
    if assets == 0 {
        fail!(ZeroAmount);
    }
    if assets > owned {
        fail!(InsufficientSupply, "InsufficientSupply({assets}, {owned})");
    }
    let liquid = m.liquid();
    if assets > liquid {
        fail!(InsufficientLiquidity, "InsufficientLiquidity({assets}, {liquid})");
    }
    let shares = if amount.is_none() {
        user_shares
    } else {
        to_shares_up(assets, m.total_supply_assets, m.total_supply_shares).min(user_shares)
    };
    m.total_supply_shares = sub(m.total_supply_shares, shares)?;
    m.total_supply_assets = sub(m.total_supply_assets, assets)?;
    let left = user_shares - shares;
    deposit.principal = if left > 0 {
        deposit.principal.saturating_sub(assets)
    } else {
        0
    };
    deposit.shares = left;
    user.real_credit(Asset::Usdc, assets)?;
    Ok(assets)
}

/// Donates real USDC to the tier's insurance fund.
pub fn fund_insurance(market: &mut Market, tier: Tier, user: &mut UserAccount, amount: u128, now: u64) -> R<()> {
    if amount == 0 {
        fail!(ZeroAmount);
    }
    accrue(market, tier, now)?;
    let st = &mut market.tiers[tier.index()].state;
    st.insurance = add(st.insurance, amount)?;
    user.real_debit(Asset::Usdc, amount)
}

/// Owner: takes insurance out of a frozen tier with no debt, into `owner.real`.
pub fn withdraw_insurance(market: &mut Market, tier: Tier, owner: &mut UserAccount, amount: u128, now: u64) -> R<()> {
    accrue(market, tier, now)?;
    let id = market.id;
    let t = &mut market.tiers[tier.index()];
    if !t.state.frozen {
        fail!(MarketNotFrozen, "MarketNotFrozen({id}, {tier})");
    }
    if t.market.total_borrow_shares > 0 {
        fail!(InsuranceLocked, "InsuranceLocked({})", t.market.total_borrow_shares);
    }
    if amount > t.state.insurance {
        fail!(InsufficientInsurance, "InsufficientInsurance({amount}, {})", t.state.insurance);
    }
    let cash = add(t.market.total_supply_assets, t.state.insurance)?.saturating_sub(t.market.total_borrow_assets);
    if amount > cash {
        fail!(InsufficientLiquidity, "InsufficientLiquidity({amount}, {cash})");
    }
    t.state.insurance -= amount;
    owner.real_credit(Asset::Usdc, amount)
}

// ---------------------------------------------------------------------------------------------------------------
// Collateral
// ---------------------------------------------------------------------------------------------------------------

/// Posts a piece: verse tokens from the ledger, real tokens from `user.real`.
pub fn deposit_collateral(
    market: &Market,
    user: &mut UserAccount,
    ledger: Option<&mut Ledger>,
    loan: &mut Loan,
    piece: CollateralKey,
    amount: u128,
) -> R<()> {
    if amount == 0 {
        fail!(ZeroAmount);
    }
    let (root, possible, id) = (market.root(), market.possible, market.id);
    if let CollateralKey::Verse { mask, .. } = piece {
        if mask == 0 || mask == root || !masks::is_subset(mask, root) {
            fail!(NotCollateral, "NotCollateral({})", piece.piece_id(id));
        }
        if !masks::is_live(mask, possible) {
            fail!(DeadVerse, "DeadVerse({mask})");
        }
    }
    match loan.pieces.iter_mut().find(|p| p.key == piece) {
        Some(p) => p.amount = add(p.amount, amount)?,
        None => {
            if loan.pieces.len() >= MAX_COLLATERAL_PIECES {
                fail!(TooManyCollateralTokens);
            }
            loan.pieces.push(CollateralPiece { key: piece, amount });
        }
    }
    match piece {
        CollateralKey::Real(asset) => user.real_debit(asset, amount),
        CollateralKey::Verse { asset, mask } => match ledger {
            Some(l) => l.debit(asset, mask, amount),
            None => Err(Fail::new(MvError::WrongAccount)),
        },
    }
}

fn give_piece(user: &mut UserAccount, ledger: Option<&mut Ledger>, piece: CollateralKey, amount: u128) -> R<()> {
    match piece {
        CollateralKey::Real(asset) => user.real_credit(asset, amount),
        CollateralKey::Verse { asset, mask } => match ledger {
            Some(l) => l.credit(asset, mask, amount),
            None => Err(Fail::new(MvError::WrongAccount)),
        },
    }
}

/// Takes `amount` of a piece back. With debt, the loan must clear the borrow line afterwards.
#[allow(clippy::too_many_arguments)]
pub fn withdraw_collateral(
    market: &mut Market,
    tier: Tier,
    user: &mut UserAccount,
    ledger: Option<&mut Ledger>,
    loan: &mut Loan,
    piece: CollateralKey,
    amount: u128,
    snap: Option<&PriceSnapshot>,
    now: u64,
) -> R<()> {
    if amount == 0 {
        fail!(ZeroAmount);
    }
    let with_debt = loan.borrow_shares != 0;
    if with_debt {
        accrue(market, tier, now)?;
    }
    let index = loan.pieces.iter().position(|p| p.key == piece);
    let held = index.map_or(0, |i| loan.pieces[i].amount);
    if amount > held {
        fail!(InsufficientCollateral, "InsufficientCollateral({amount}, {held})");
    }
    let i = index.unwrap_or_default();
    if held == amount {
        loan.pieces.swap_remove(i);
    } else {
        loan.pieces[i].amount = held - amount;
    }
    if with_debt {
        let Some(snap) = snap else {
            fail!(UnknownPool);
        };
        borrow_side_gate(market, snap)?;
        assert_can_borrow(market, tier, loan, snap)?;
    }
    give_piece(user, ledger, piece, amount)
}

/// Takes every piece back (with debt: the loan must still clear the borrow line, i.e. only with no debt left).
#[allow(clippy::too_many_arguments)]
pub fn withdraw_all_collateral(
    market: &mut Market,
    tier: Tier,
    user: &mut UserAccount,
    mut ledger: Option<&mut Ledger>,
    loan: &mut Loan,
    snap: Option<&PriceSnapshot>,
    now: u64,
) -> R<Vec<CollateralPiece>> {
    let list = core::mem::take(&mut loan.pieces);
    if list.is_empty() {
        return Ok(list);
    }
    if loan.borrow_shares != 0 {
        accrue(market, tier, now)?;
        let Some(snap) = snap else {
            fail!(UnknownPool);
        };
        borrow_side_gate(market, snap)?;
        assert_can_borrow(market, tier, loan, snap)?;
    }
    for p in &list {
        give_piece(user, ledger.as_deref_mut(), p.key, p.amount)?;
    }
    Ok(list)
}

// ---------------------------------------------------------------------------------------------------------------
// Borrow and repay
// ---------------------------------------------------------------------------------------------------------------

/// Borrows `amount` USDC into `user.real` (the instruction pays it out).
pub fn borrow(
    market: &mut Market,
    tier: Tier,
    params: &LendingParams,
    user: &mut UserAccount,
    loan: &mut Loan,
    amount: u128,
    snap: &PriceSnapshot,
    now: u64,
) -> R<u128> {
    if amount == 0 {
        fail!(ZeroAmount);
    }
    let id = market.id;
    if market.halted() {
        fail!(ScenarioHalted, "ScenarioHalted({id})");
    }
    accrue(market, tier, now)?;
    let t = &mut market.tiers[tier.index()];
    if t.state.frozen {
        fail!(MarketFrozen, "MarketFrozen({id}, {tier})");
    }
    if let Some(block) = snap.borrow_block() {
        return Err(block.fail());
    }
    let m = &mut t.market;
    let liquid = m.liquid();
    if amount > liquid {
        fail!(InsufficientLiquidity, "InsufficientLiquidity({amount}, {liquid})");
    }
    let after = add(m.total_borrow_assets, amount)?;
    let c = &t.state.config;
    if after > mul_div_down(c.max_utilization, m.total_supply_assets, WAD) {
        fail!(
            UtilizationCap,
            "UtilizationCap({}, {})",
            irm::utilization(after, m.total_supply_assets),
            c.max_utilization
        );
    }
    if after > c.borrow_cap {
        fail!(BorrowCapExceeded, "BorrowCapExceeded({after}, {})", c.borrow_cap);
    }
    let shares = to_shares_up(amount, m.total_borrow_assets, m.total_borrow_shares);
    m.total_borrow_shares = add(m.total_borrow_shares, shares)?;
    m.total_borrow_assets = after;
    let owed = add(loan.borrow_shares, shares)?;
    let debt_after = to_assets_up(owed, m.total_borrow_assets, m.total_borrow_shares);
    set_borrow_shares(market, tier, loan, owed);
    if debt_after < params.min_loan {
        fail!(BelowMinLoan, "BelowMinLoan({debt_after}, {})", params.min_loan);
    }
    assert_can_borrow(market, tier, loan, snap)?;
    user.real_credit(Asset::Usdc, amount)?;
    Ok(shares)
}

/// Repays up to `max_amount` of the loan from `payer.real`. Returns the assets repaid.
pub fn repay(
    market: &mut Market,
    tier: Tier,
    params: &LendingParams,
    payer: &mut UserAccount,
    loan: &mut Loan,
    max_amount: u128,
    now: u64,
) -> R<u128> {
    accrue(market, tier, now)?;
    let m = &mut market.tiers[tier.index()].market;
    let owed_shares = loan.borrow_shares;
    let owed = to_assets_up(owed_shares, m.total_borrow_assets, m.total_borrow_shares);
    let (assets, shares) = if max_amount >= owed {
        (owed, owed_shares)
    } else {
        let shares = to_shares_down(max_amount, m.total_borrow_assets, m.total_borrow_shares);
        (max_amount, shares)
    };
    if assets == 0 {
        fail!(ZeroAmount);
    }
    let left = owed - assets;
    if left > 0 && left < params.min_loan {
        fail!(DustDebtLeft, "DustDebtLeft({left}, {})", params.min_loan);
    }
    m.total_borrow_shares = sub(m.total_borrow_shares, shares)?;
    m.total_borrow_assets = m.total_borrow_assets.saturating_sub(assets);
    set_borrow_shares(market, tier, loan, owed_shares - shares);
    payer.real_debit(Asset::Usdc, assets)?;
    Ok(assets)
}

// ---------------------------------------------------------------------------------------------------------------
// Liquidation
// ---------------------------------------------------------------------------------------------------------------

/// How a liquidator takes the seized collateral.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Receive {
    #[default]
    Tokens,
    Cash,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub owed_shares: u128,
    pub c_min: u128,
    pub worst: u8,
    pub repay: u128,
    pub target: u128,
    pub seize_all: bool,
    pub pieces: Vec<CollateralPiece>,
    pub seized: Vec<u128>,
    pub shares: u128,
    pub written_off: u128,
    pub factor: u128,
}

/// The liquidation of `loan` repaying `repay` (or the most allowed), within `budget`.
pub fn plan_liquidation(
    market: &Market,
    tier: Tier,
    params: &LendingParams,
    loan: &Loan,
    repay: Option<u128>,
    budget: u128,
    m: &LendMarket,
    st: &TierState,
    snap: &PriceSnapshot,
) -> R<Plan> {
    let c = &st.config;
    let (lltv, bonus) = (c.lltv, c.liquidation_bonus);
    liquidation_bonus_ok(lltv, bonus)?;
    let pieces = loan.pieces.clone();
    let owed_shares = loan.borrow_shares;
    let debt = to_assets_up(owed_shares, m.total_borrow_assets, m.total_borrow_shares);
    let px = snap.prices(PriceMode::Liquidate);
    let v = value_pieces(market, &px, &pieces)?;
    let h = health_of(&v, debt, lltv);
    let hf = match h.hf {
        Some(hf) if hf < WAD => hf,
        other => fail!(NotLiquidatable, "NotLiquidatable({})", hf_arg(other)),
    };
    if v.sol_exposure != 0 {
        if let Some(guard) = snap.liquidation_guard() {
            return Err(guard.fail());
        }
    }
    if v.unpriced != 0 {
        fail!(PriceUnavailable, "PriceUnavailable({})", masks::lowest_world(v.unpriced));
    }
    let cap = risk::liquidation_cap(debt, hf, params.full_liquidation_hf, params.small_loan);
    let fsr = risk::full_seize_repay(h.lowest, bonus);
    let r = match repay {
        Some(x) if x > cap => fail!(AboveCloseFactor, "AboveCloseFactor({x}, {cap})"),
        Some(x) => x,
        None => cap.min(fsr),
    };
    if r == 0 {
        fail!(ZeroAmount);
    }
    if r > budget {
        fail!(InsufficientRepayment, "InsufficientRepayment({budget}, {r})");
    }
    let target = risk::liquidation_target(r, bonus);
    let seize_all = target >= h.lowest;
    if !seize_all {
        let n = u32::try_from(pieces.len()).unwrap_or(u32::MAX);
        if risk::is_too_small(r, target, h.lowest, n, v.max_price) {
            fail!(LiquidationTooSmall, "LiquidationTooSmall({r})");
        }
        let left = debt - r;
        if left > 0 && left < params.min_loan {
            fail!(DustDebtLeft, "DustDebtLeft({left}, {})", params.min_loan);
        }
    }
    let seized = pieces
        .iter()
        .map(|p| risk::seize_amount(p.amount, target, h.lowest))
        .collect();
    let shares = if r >= debt {
        owed_shares
    } else {
        to_shares_down(r, m.total_borrow_assets, m.total_borrow_shares).min(owed_shares)
    };
    let left_shares = owed_shares - shares;
    let written_off = if seize_all && left_shares > 0 {
        let tba = m.total_borrow_assets.saturating_sub(r);
        let tbs = m.total_borrow_shares.saturating_sub(shares);
        to_assets_up(left_shares, tba, tbs).min(tba)
    } else {
        0
    };
    let _ = tier;
    Ok(Plan {
        owed_shares,
        c_min: h.lowest,
        worst: h.worst,
        repay: r,
        target,
        seize_all,
        pieces,
        seized,
        shares,
        written_off,
        factor: px.factor,
    })
}

/// Writes off the loan's remaining debt: the insurance fund covers first, the lenders share the rest.
pub fn write_off(market: &mut Market, tier: Tier, loan: &mut Loan) -> R<(u128, u128, u128)> {
    let t = &mut market.tiers[tier.index()];
    let m = &mut t.market;
    let st = &mut t.state;
    let shares = loan.borrow_shares;
    let bad = to_assets_up(shares, m.total_borrow_assets, m.total_borrow_shares).min(m.total_borrow_assets);
    let (cover, loss) = risk::write_off_split(bad, st.insurance);
    st.insurance -= cover;
    m.total_supply_assets = sub(m.total_supply_assets, loss)?;
    m.total_borrow_assets -= bad;
    m.total_borrow_shares = sub(m.total_borrow_shares, shares)?;
    st.bad_debt_covered = add(st.bad_debt_covered, cover)?;
    st.bad_debt_socialized = add(st.bad_debt_socialized, loss)?;
    if m.total_supply_assets == 0 && m.total_supply_shares > 0 {
        st.frozen = true;
    }
    set_borrow_shares(market, tier, loan, 0);
    Ok((bad, cover, loss))
}

/// The outcome of a liquidation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Liquidation {
    pub plan: Plan,
    pub written_off: u128,
    pub cash: Option<CashOut>,
}

/// Liquidates `loan`: the liquidator repays from its real USDC and takes the seized pieces (verse pieces into its
/// ledger, real ones into `liquidator.real`), or, with `Receive::Cash`, their sale for real USDC.
#[allow(clippy::too_many_arguments)]
pub fn liquidate(
    config: &Config,
    market: &mut Market,
    tier: Tier,
    pools: &mut PoolSet,
    liquidator: &mut UserAccount,
    liquidator_ledger: &mut Ledger,
    loan: &mut Loan,
    repay: Option<u128>,
    budget: u128,
    receive: Receive,
    min_out: Option<u128>,
    snap: &PriceSnapshot,
    now: u64,
) -> R<Liquidation> {
    liquidation_gate(config, receive, now)?;
    match (receive, min_out) {
        (Receive::Cash, None) => fail!(MinOutRequired),
        (Receive::Tokens, Some(_)) => fail!(MinOutWithoutCash),
        _ => {}
    }
    if repay == Some(0) {
        fail!(ZeroAmount);
    }
    if market.halted() {
        fail!(ScenarioHalted, "ScenarioHalted({})", market.id);
    }
    accrue(market, tier, now)?;
    let t = &market.tiers[tier.index()];
    let plan = plan_liquidation(
        market,
        tier,
        &config.lending,
        loan,
        repay,
        budget,
        &t.market,
        &t.state,
        snap,
    )?;
    let left_shares = plan.owed_shares - plan.shares;
    {
        let m = &mut market.tiers[tier.index()].market;
        m.total_borrow_shares = sub(m.total_borrow_shares, plan.shares)?;
        m.total_borrow_assets = m.total_borrow_assets.saturating_sub(plan.repay);
    }
    set_borrow_shares(market, tier, loan, left_shares);
    for (p, amount) in plan.pieces.iter().zip(&plan.seized) {
        if *amount == 0 {
            continue;
        }
        let at = loan
            .pieces
            .iter()
            .position(|x| x.key == p.key)
            .unwrap_or_default();
        if *amount == p.amount {
            loan.pieces.swap_remove(at);
        } else {
            loan.pieces[at].amount = p.amount - amount;
        }
    }
    liquidator.real_debit(Asset::Usdc, plan.repay)?;
    for (p, amount) in plan.pieces.iter().zip(&plan.seized) {
        if *amount == 0 {
            continue;
        }
        give_piece(liquidator, Some(liquidator_ledger), p.key, *amount)?;
    }
    let written_off = if plan.seize_all && left_shares > 0 {
        write_off(market, tier, loan)?.0
    } else {
        0
    };
    let cash = if receive == Receive::Cash {
        let min_out = min_out.unwrap_or_default();
        let keys: Vec<CollateralKey> = plan.pieces.iter().map(|p| p.key).collect();
        Some(cash_out(
            config,
            market,
            pools,
            liquidator,
            liquidator_ledger,
            &keys,
            &plan.seized,
            min_out,
            now,
        )?)
    } else {
        None
    };
    Ok(Liquidation {
        plan,
        written_off,
        cash,
    })
}

/// `Paused(liquidate)`, `LiquidationGrace(t)`, and for cash also `Paused(trade)`.
pub fn liquidation_gate(config: &Config, receive: Receive, now: u64) -> R<()> {
    if config.pause.is_paused(PauseFlag::Liquidate) {
        fail!(Paused, "Paused(liquidate)");
    }
    let resume_at = config.pause.liquidations_resume_at_sec;
    if now < resume_at {
        fail!(LiquidationGrace, "LiquidationGrace({resume_at})");
    }
    if receive == Receive::Cash && config.pause.is_paused(PauseFlag::Trade) {
        fail!(Paused, "Paused(trade)");
    }
    Ok(())
}

pub fn liquidations_paused(config: &Config, now: u64) -> bool {
    config.pause.is_paused(PauseFlag::Liquidate) || now < config.pause.liquidations_resume_at_sec
}

/// Writes off a loan whose collateral is worth nothing in every possible world.
pub fn write_off_bad_debt(
    config: &Config,
    market: &mut Market,
    tier: Tier,
    loan: &mut Loan,
    snap: &PriceSnapshot,
    now: u64,
) -> R<(u128, u128, u128)> {
    if config.pause.is_paused(PauseFlag::Liquidate) {
        fail!(Paused, "Paused(liquidate)");
    }
    accrue(market, tier, now)?;
    if loan.borrow_shares == 0 {
        fail!(NoDebt, "NoDebt({})", loan.owner);
    }
    let v = value_pieces(market, &snap.prices(PriceMode::Liquidate), &loan.pieces)?;
    if v.unpriced != 0 {
        fail!(PriceUnavailable, "PriceUnavailable({})", masks::lowest_world(v.unpriced));
    }
    let worth = v.max_value();
    if worth > 0 {
        fail!(StillCollateralized, "StillCollateralized({worth})");
    }
    write_off(market, tier, loan)
}

// ---------------------------------------------------------------------------------------------------------------
// Cash-out: the seized pieces sold for real USDC in the same transaction
// ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CashOut {
    pub sold: Vec<u128>,
    pub received: Vec<u128>,
    pub merged: u128,
    pub real_usdc: u128,
    pub redeemed: u128,
    pub cash: u128,
    pub left_usdc: Vec<u128>,
    pub dead: Vec<String>,
    pub guard_ok: bool,
}

struct Conversion {
    real_usdc: u128,
    real_sol: u128,
    redeemed: u128,
    singles: [Vec<u128>; 2],
    burns: Vec<(Asset, u8, u128)>,
    mints: Vec<(Asset, u8, u128)>,
    dead: Vec<String>,
}

fn push_summed(items: &mut Vec<(Asset, u8, u128)>, asset: Asset, mask: u8, amount: u128) -> R<()> {
    match items.iter_mut().find(|(a, m, _)| *a == asset && *m == mask) {
        Some((_, _, total)) => *total = add(*total, amount)?,
        None => items.push((asset, mask, amount)),
    }
    Ok(())
}

/// What the seized pieces become in single-world tokens: real SOL splits into every world, a multi-world verse
/// splits into its worlds, collapsed USDC redeems, dead pieces stay as they are.
fn convert(market: &Market, pieces: &[CollateralKey], seized: &[u128]) -> R<Conversion> {
    let (worlds, p) = (market.world_count, market.possible);
    let sid = market.id;
    let n = usize::from(worlds);
    let mut c = Conversion {
        real_usdc: 0,
        real_sol: 0,
        redeemed: 0,
        singles: [vec![0; n], vec![0; n]],
        burns: Vec::new(),
        mints: Vec::new(),
        dead: Vec::new(),
    };
    for (piece, &a) in pieces.iter().zip(seized) {
        if a == 0 {
            continue;
        }
        match *piece {
            CollateralKey::Real(Asset::Usdc) => c.real_usdc = add(c.real_usdc, a)?,
            CollateralKey::Real(Asset::Sol) => {
                c.real_sol = add(c.real_sol, a)?;
                for w in (0..worlds).filter(|w| masks::contains(p, *w)) {
                    let i = usize::from(w);
                    c.singles[0][i] = add(c.singles[0][i], a)?;
                    push_summed(&mut c.mints, Asset::Sol, 1 << w, a)?;
                }
            }
            CollateralKey::Verse { asset, mask } => {
                if mask & p == 0 {
                    c.dead
                        .push(crate::state::VerseKey::new(sid, asset, mask).token_id());
                } else if asset == Asset::Usdc && mask & p == p {
                    c.burns.push((asset, mask, a));
                    c.redeemed = add(c.redeemed, a)?;
                } else if masks::is_single_world(mask) {
                    let i = usize::from(masks::lowest_world(mask));
                    c.singles[asset.index()][i] = add(c.singles[asset.index()][i], a)?;
                } else {
                    c.burns.push((asset, mask, a));
                    for w in (0..worlds).filter(|w| masks::contains(mask & p, *w)) {
                        let i = usize::from(w);
                        c.singles[asset.index()][i] = add(c.singles[asset.index()][i], a)?;
                        push_summed(&mut c.mints, asset, 1 << w, a)?;
                    }
                }
            }
        }
    }
    Ok(c)
}

fn merge_plan(usdc: &[u128], possible: u8) -> (u128, Vec<u128>) {
    let m = (0..usdc.len())
        .filter(|w| masks::contains(possible, *w as u8))
        .map(|w| usdc[w])
        .min()
        .unwrap_or(0);
    let left = (0..usdc.len())
        .map(|w| {
            if masks::contains(possible, w as u8) {
                usdc[w] - m
            } else {
                0
            }
        })
        .collect();
    (m, left)
}

/// Sells what the liquidator just received for real USDC: SOL-if-w into each world pool, then the USDC common to
/// every world merges to real USDC. What is left per world stays in the liquidator's ledger.
#[allow(clippy::too_many_arguments)]
pub fn cash_out(
    config: &Config,
    market: &mut Market,
    pools: &mut PoolSet,
    liquidator: &mut UserAccount,
    ledger: &mut Ledger,
    pieces: &[CollateralKey],
    seized: &[u128],
    min_out: u128,
    now: u64,
) -> R<CashOut> {
    let (worlds, p) = (market.world_count, market.possible);
    let c = convert(market, pieces, seized)?;
    if c.real_usdc > 0 {
        liquidator.real_debit(Asset::Usdc, c.real_usdc)?;
    }
    if c.real_sol > 0 {
        liquidator.real_debit(Asset::Sol, c.real_sol)?;
        market.reserve_add(Asset::Sol, c.real_sol)?;
    }
    if c.redeemed > 0 {
        market.reserve_sub(Asset::Usdc, c.redeemed)?;
    }
    for &(asset, mask, amount) in &c.burns {
        burn(market, ledger, asset, mask, amount)?;
    }
    for &(asset, mask, amount) in &c.mints {
        mint(market, ledger, asset, mask, amount)?;
    }
    let n = usize::from(worlds);
    let mut usdc = c.singles[1].clone();
    let (mut sold, mut received) = (vec![0u128; n], vec![0u128; n]);
    let mut sold_pools = Vec::new();
    for w in (0..worlds).filter(|w| masks::contains(p, *w)) {
        let i = usize::from(w);
        let amount = c.singles[0][i];
        if amount == 0 {
            continue;
        }
        let Some(pool_id) = market.world_pool(w) else {
            fail!(PoolNotInitialized, "PoolNotInitialized({w})");
        };
        let mut holder = Holder {
            user: liquidator,
            ledger: Some(ledger),
        };
        let (swap, _) = swap_exact_in(
            config,
            Some(market),
            pools,
            &mut holder,
            pool_id,
            true,
            amount,
            0,
            now,
        )?;
        sold[i] = amount;
        received[i] = swap.amount_out;
        usdc[i] = add(usdc[i], swap.amount_out)?;
        sold_pools.push((w, pool_id));
    }
    let cfg = market.price_cfg;
    for (w, pool_id) in sold_pools {
        if !world_quote_of(config, pools.get(pool_id)?, &cfg, now).liquidation_priced() {
            fail!(CashOutUnpricesWorld, "CashOutUnpricesWorld({w})");
        }
    }
    let (merged, left_usdc) = merge_plan(&usdc, p);
    if merged > 0 {
        for w in (0..worlds).filter(|w| masks::contains(p, *w)) {
            burn(market, ledger, Asset::Usdc, 1 << w, merged)?;
        }
        market.reserve_sub(Asset::Usdc, merged)?;
    }
    let cash = add(add(c.real_usdc, c.redeemed)?, merged)?;
    if cash < min_out {
        fail!(CashOutBelowMin, "CashOutBelowMin({cash}, {min_out})");
    }
    liquidator.real_credit(Asset::Usdc, cash)?;
    Ok(CashOut {
        sold,
        received,
        merged,
        real_usdc: c.real_usdc,
        redeemed: c.redeemed,
        cash,
        left_usdc,
        dead: c.dead,
        guard_ok: true,
    })
}

/// The cash-out a liquidation would produce, on copies of the pools. Returns the first world the sale would leave
/// without a liquidation price, if any.
pub fn quote_cash_out(
    config: &Config,
    market: &Market,
    pools: &PoolSet,
    pieces: &[CollateralKey],
    seized: &[u128],
    now: u64,
) -> R<(CashOut, Option<u8>)> {
    let (worlds, p) = (market.world_count, market.possible);
    let c = convert(market, pieces, seized)?;
    let n = usize::from(worlds);
    let cfg = market.price_cfg;
    let mut usdc = c.singles[1].clone();
    let (mut sold, mut received) = (vec![0u128; n], vec![0u128; n]);
    let mut unpriced = None;
    for w in (0..worlds).filter(|w| masks::contains(p, *w)) {
        let i = usize::from(w);
        let amount = c.singles[0][i];
        if amount == 0 {
            continue;
        }
        let Some(pool) = pools.world(market, w) else {
            fail!(PoolNotInitialized, "PoolNotInitialized({w})");
        };
        let (after, got) = crate::logic::pools::simulate_swap(config, Some(market), pool, true, amount, now)?;
        sold[i] = amount;
        received[i] = got;
        usdc[i] = add(usdc[i], got)?;
        if unpriced.is_none() && !world_quote_of(config, &after, &cfg, now).liquidation_priced() {
            unpriced = Some(w);
        }
    }
    let (merged, left_usdc) = merge_plan(&usdc, p);
    let out = CashOut {
        sold,
        received,
        merged,
        real_usdc: c.real_usdc,
        redeemed: c.redeemed,
        cash: add(add(c.real_usdc, c.redeemed)?, merged)?,
        left_usdc,
        dead: c.dead,
        guard_ok: unpriced.is_none(),
    };
    Ok((out, unpriced))
}

// ---------------------------------------------------------------------------------------------------------------
// Assessment, for views and the at-risk list
// ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiquidationState {
    None,
    Liquidatable,
    PausedHalted,
    PausedNoPrice,
    Paused,
    PausedReference,
}

impl LiquidationState {
    pub fn name(self) -> &'static str {
        match self {
            LiquidationState::None => "none",
            LiquidationState::Liquidatable => "liquidatable",
            LiquidationState::PausedHalted => "paused_halted",
            LiquidationState::PausedNoPrice => "paused_no_price",
            LiquidationState::Paused => "paused",
            LiquidationState::PausedReference => "paused_reference",
        }
    }
}

pub struct Assessment {
    pub debt: u128,
    pub liq: Valuation,
    pub liq_health: Health,
    pub borrow: Valuation,
    pub borrow_health: Health,
    pub status: LiquidationState,
    pub unpriced_world: Option<u8>,
    pub cap: u128,
    pub fsr: u128,
    pub max_repay: u128,
    pub write_off_ready: bool,
}

/// Where a loan stands, at `market` (already projected to now) and `snap`.
pub fn assess(
    config: &Config,
    market: &Market,
    tier: Tier,
    loan: &Loan,
    snap: &PriceSnapshot,
    now: u64,
) -> R<Assessment> {
    let t = &market.tiers[tier.index()];
    let m = &t.market;
    let debt = debt_of(m, loan);
    let c = &t.state.config;
    let liq_px = snap.prices(PriceMode::Liquidate);
    let liq = value_pieces(market, &liq_px, &loan.pieces)?;
    let liq_health = health_of(&liq, debt, c.lltv);
    let borrow_px = snap.prices(PriceMode::Borrow);
    let borrow = value_pieces(market, &borrow_px, &loan.pieces)?;
    let borrow_health = health_of(&borrow, debt, c.borrow_ltv);
    let guarded = liq.sol_exposure != 0 && snap.liquidation_guard().is_some();
    let (status, unpriced_world) = if risk::is_healthy(liq_health.hf) {
        (LiquidationState::None, None)
    } else if liquidations_paused(config, now) {
        (LiquidationState::Paused, None)
    } else if market.halted() {
        (LiquidationState::PausedHalted, None)
    } else if guarded {
        (LiquidationState::PausedReference, None)
    } else if liq.unpriced != 0 {
        (
            LiquidationState::PausedNoPrice,
            Some(masks::lowest_world(liq.unpriced)),
        )
    } else {
        (LiquidationState::Liquidatable, None)
    };
    let (cap, fsr) = match liq_health.hf {
        Some(hf) if debt > 0 => (
            risk::liquidation_cap(
                debt,
                hf,
                config.lending.full_liquidation_hf,
                config.lending.small_loan,
            ),
            risk::full_seize_repay(liq_health.lowest, c.liquidation_bonus),
        ),
        _ => (0, 0),
    };
    let max_repay = if status == LiquidationState::Liquidatable {
        cap.min(fsr)
    } else {
        0
    };
    let write_off_ready = debt > 0 && liq.unpriced == 0 && liq.max_value() == 0;
    Ok(Assessment {
        debt,
        liq,
        liq_health,
        borrow,
        borrow_health,
        status,
        unpriced_world,
        cap,
        fsr,
        max_repay,
        write_off_ready,
    })
}

/// A market's tiers projected to `now` (interest and insurance), for views.
pub fn projected(market: &Market, now: u64) -> Market {
    let mut m = market.clone();
    for t in m.tiers.iter_mut() {
        if let Ok(p) = project(&t.market, &t.state, now) {
            t.market = p.market;
            t.state.insurance = p.insurance;
        }
    }
    m
}
