//! Root LP. A deposit of real SOL and real USDC splits into every live world and adds the same share of every
//! world pool's vault position (and of the vault's idle tokens); a share is a claim on `1 / supply` of all of it.
//! What a deposit cannot place comes back: the part common to every world merges back to real, the rest stays in
//! the depositor's ledger as single-world tokens. Withdrawing reverses it.
//!
//! The vault's positions live on the pools (`Pool::root_position`), its idle tokens in `Market::root_lp`.

use multiverse_math::cpmm;
use multiverse_math::fixed::{checked_mul_div, mul_div, Rounding};

use crate::error::{add, sub, Fail, MvError, R};
use crate::fail;
use crate::logic::core::{merge, split};
use crate::logic::pools::{change_held, PoolSet};
use crate::masks;
use crate::state::{Asset, Ledger, Market, PositionState, RootShare, UserAccount, VerseKey};

pub const MINIMUM_SHARES: u128 = 1_000;
pub const SHARE_DECIMALS: u8 = 18;

pub struct LiveWorld {
    pub world: u8,
    pub pool_id: u64,
    pub amm: cpmm::Pool,
    pub position: PositionState,
    pub sol_idle: u128,
    pub usdc_idle: u128,
    pub sol_fees: u128,
    pub usdc_fees: u128,
}

impl LiveWorld {
    pub fn mask(&self) -> u8 {
        1 << self.world
    }

    pub fn held(&self) -> R<(u128, u128)> {
        Ok((add(self.sol_idle, self.sol_fees)?, add(self.usdc_idle, self.usdc_fees)?))
    }

    pub fn amounts(&self, liquidity: u128, rounding: Rounding) -> R<(u128, u128)> {
        if liquidity == 0 {
            return Ok((0, 0));
        }
        self.amm
            .amounts_for_liquidity(liquidity, rounding)
            .map_err(|e| Fail::with(MvError::PoolError, format!("{e}")))
    }

    pub fn withdrawal(&self, shares: u128, supply: u128) -> R<(u128, u128)> {
        let liquidity = mul_div(shares, self.position.liquidity, supply, Rounding::Down);
        let (sol, usdc) = self.amounts(liquidity, Rounding::Down)?;
        let (sol_held, usdc_held) = self.held()?;
        Ok((
            add(sol, mul_div(shares, sol_held, supply, Rounding::Down))?,
            add(usdc, mul_div(shares, usdc_held, supply, Rounding::Down))?,
        ))
    }
}

#[derive(Clone, Copy, Default)]
struct Leg {
    liquidity: u128,
    sol_idle: u128,
    usdc_idle: u128,
}

fn affordable(amount: u128, unit: u128, need: u128, supply: u128) -> u128 {
    if need == 0 {
        return u128::MAX;
    }
    amount
        .checked_sub(unit)
        .and_then(|a| a.checked_sub(2))
        .map_or(0, |spare| {
            checked_mul_div(spare, supply, need, Rounding::Down).unwrap_or(u128::MAX)
        })
}

/// Every possible world with its pool; `PoolNotInitialized(w)` if one is missing or empty.
pub fn live_worlds(market: &Market, pools: &PoolSet) -> R<Vec<LiveWorld>> {
    let mut out = Vec::new();
    for world in (0..market.world_count).filter(|w| masks::contains(market.possible, *w)) {
        let Some(pool) = pools.world(market, world).filter(|p| !p.amm.to_math().is_empty()) else {
            fail!(PoolNotInitialized, "PoolNotInitialized({world})");
        };
        let amm = pool.amm.to_math();
        let position = pool.root_position;
        let (sol_fees, usdc_fees) = position.to_math().pending_fees(&amm);
        let w = usize::from(world);
        out.push(LiveWorld {
            world,
            pool_id: pool.id,
            amm,
            position,
            sol_idle: market.root_lp.sol_idle[w],
            usdc_idle: market.root_lp.usdc_idle[w],
            sol_fees,
            usdc_fees,
        });
    }
    Ok(out)
}

/// Whether every possible world has a pool with liquidity (the Root LP is open).
pub fn pooled(market: &Market, pools: &PoolSet) -> bool {
    (0..market.world_count)
        .filter(|w| masks::contains(market.possible, *w))
        .all(|w| {
            pools
                .world(market, w)
                .is_some_and(|p| !p.amm.to_math().is_empty())
        })
}

fn plan_deposit(market: &Market, worlds: &[LiveWorld], sol: u128, usdc: u128) -> R<(u128, Vec<Leg>)> {
    let supply = market.root_lp.supply;
    if supply == 0 {
        let liquidity: Vec<u128> = worlds
            .iter()
            .map(|x| x.amm.liquidity_for_amounts(sol, usdc))
            .collect();
        let total = liquidity.iter().copied().min().unwrap_or(0);
        if total <= MINIMUM_SHARES {
            fail!(DepositTooSmall);
        }
        let legs = liquidity
            .into_iter()
            .map(|l| Leg {
                liquidity: l,
                ..Leg::default()
            })
            .collect();
        return Ok((total - MINIMUM_SHARES, legs));
    }
    let mut shares = u128::MAX;
    for x in worlds {
        let (sol_pos, usdc_pos) = x.amounts(x.position.liquidity, Rounding::Up)?;
        let (sol_unit, usdc_unit) = x.amounts(1, Rounding::Up)?;
        let (sol_held, usdc_held) = x.held()?;
        let s = affordable(sol, sol_unit, add(sol_pos, sol_held)?, supply)
            .min(affordable(usdc, usdc_unit, add(usdc_pos, usdc_held)?, supply));
        shares = shares.min(s);
    }
    if shares == 0 || shares == u128::MAX && worlds.is_empty() {
        fail!(DepositTooSmall);
    }
    let up = |amount: u128| mul_div(shares, amount, supply, Rounding::Up);
    let mut legs = Vec::new();
    for x in worlds {
        let (sol_held, usdc_held) = x.held()?;
        legs.push(Leg {
            liquidity: up(x.position.liquidity),
            sol_idle: up(sol_held),
            usdc_idle: up(usdc_held),
        });
    }
    Ok((shares, legs))
}

/// What a deposit would give: shares and, per world, the SOL and USDC the vault keeps.
pub fn preview_deposit(market: &Market, pools: &PoolSet, sol: u128, usdc: u128) -> R<(u128, Vec<u128>, Vec<u128>)> {
    if sol == 0 || usdc == 0 {
        fail!(ZeroAmount);
    }
    let n = usize::from(market.world_count);
    let worlds = live_worlds(market, pools)?;
    let (shares, legs) = plan_deposit(market, &worlds, sol, usdc)?;
    let (mut sol_kept, mut usdc_kept) = (vec![0; n], vec![0; n]);
    for (x, leg) in worlds.iter().zip(&legs) {
        let (s, u) = x.amounts(leg.liquidity, Rounding::Up)?;
        let w = usize::from(x.world);
        sol_kept[w] = add(s, leg.sol_idle)?;
        usdc_kept[w] = add(u, leg.usdc_idle)?;
    }
    Ok((shares, sol_kept, usdc_kept))
}

fn book_fees(market: &mut Market, world: u8, sol: u128, usdc: u128) -> R<()> {
    let w = usize::from(world);
    market.root_lp.sol_idle[w] = add(market.root_lp.sol_idle[w], sol)?;
    market.root_lp.usdc_idle[w] = add(market.root_lp.usdc_idle[w], usdc)?;
    Ok(())
}

fn merge_common(
    market: &mut Market,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    singles: &[u8],
    amounts: &[(u128, u128)],
) -> R<(u128, u128)> {
    let root = market.root();
    let sol = amounts.iter().map(|a| a.0).min().unwrap_or(0);
    let usdc = amounts.iter().map(|a| a.1).min().unwrap_or(0);
    for (asset, amount) in [(Asset::Sol, sol), (Asset::Usdc, usdc)] {
        if amount > 0 {
            merge(market, user, ledger, asset, singles, root, amount)?;
        }
    }
    Ok((sol, usdc))
}

/// Deposits real SOL and USDC from `user.real`. Returns `(shares, sol refund, usdc refund)`; the refunds are back
/// in `user.real`.
#[allow(clippy::too_many_arguments)]
pub fn deposit(
    market: &mut Market,
    pools: &mut PoolSet,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    share: &mut RootShare,
    sol: u128,
    usdc: u128,
    min_shares: u128,
) -> R<(u128, u128, u128)> {
    if sol == 0 || usdc == 0 {
        fail!(ZeroAmount);
    }
    let worlds = live_worlds(market, pools)?;
    let (shares, legs) = plan_deposit(market, &worlds, sol, usdc)?;
    if shares < min_shares {
        fail!(TooFewShares, "TooFewShares({shares}, {min_shares})");
    }
    if market.root_lp.supply == 0 {
        market.root_lp.supply = MINIMUM_SHARES;
    }
    market.root_lp.supply = add(market.root_lp.supply, shares)?;
    share.shares = add(share.shares, shares)?;
    let root = market.root();
    let singles: Vec<u8> = worlds.iter().map(LiveWorld::mask).collect();
    split(market, user, ledger, Asset::Sol, root, &singles, sol)?;
    split(market, user, ledger, Asset::Usdc, root, &singles, usdc)?;
    let mut back = Vec::new();
    for (x, leg) in worlds.iter().zip(&legs) {
        let pool = pools.get_mut(x.pool_id)?;
        let mut position = pool.root_position;
        let moved = if leg.liquidity == 0 && position.is_empty() {
            (0, 0)
        } else {
            let r = change_held(pool, &mut position, leg.liquidity, true)?;
            pool.root_position = position;
            book_fees(market, x.world, r.fees0, r.fees1)?;
            (r.amount0, r.amount1)
        };
        let w = usize::from(x.world);
        market.root_lp.sol_idle[w] = add(market.root_lp.sol_idle[w], leg.sol_idle)?;
        market.root_lp.usdc_idle[w] = add(market.root_lp.usdc_idle[w], leg.usdc_idle)?;
        let sol_kept = add(moved.0, leg.sol_idle)?;
        let usdc_kept = add(moved.1, leg.usdc_idle)?;
        ledger.debit(Asset::Sol, x.mask(), sol_kept)?;
        ledger.debit(Asset::Usdc, x.mask(), usdc_kept)?;
        back.push((sub(sol, sol_kept)?, sub(usdc, usdc_kept)?));
    }
    let (sol_refund, usdc_refund) = merge_common(market, user, ledger, &singles, &back)?;
    Ok((shares, sol_refund, usdc_refund))
}

/// Burns `shares` for their part of every world. Returns the real SOL and USDC merged into `user.real`; what does
/// not merge stays in the ledger as single-world tokens.
#[allow(clippy::too_many_arguments)]
pub fn withdraw(
    market: &mut Market,
    pools: &mut PoolSet,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    share: &mut RootShare,
    shares: u128,
    min_sol_out: &[u128],
    min_usdc_out: &[u128],
) -> R<(u128, u128)> {
    if shares == 0 {
        fail!(ZeroAmount);
    }
    let supply = market.root_lp.supply;
    if supply == 0 {
        fail!(NoDeposits, "NoDeposits({})", market.id);
    }
    let n = usize::from(market.world_count);
    if min_sol_out.len() != n || min_usdc_out.len() != n {
        fail!(LengthMismatch);
    }
    let worlds = live_worlds(market, pools)?;
    if share.shares < shares {
        fail!(
            InsufficientBalance,
            "InsufficientBalance({}, {}, {shares})",
            share.owner,
            share.shares
        );
    }
    share.shares -= shares;
    market.root_lp.supply = sub(supply, shares)?;
    let mut outs = Vec::new();
    for x in &worlds {
        let w = usize::from(x.world);
        let pool = pools.get_mut(x.pool_id)?;
        let mut position = pool.root_position;
        let liquidity = mul_div(shares, position.liquidity, supply, Rounding::Down);
        let (mut sol_held, mut usdc_held) = (market.root_lp.sol_idle[w], market.root_lp.usdc_idle[w]);
        let mut principal = (0, 0);
        if liquidity != 0 || !position.is_empty() {
            let r = change_held(pool, &mut position, liquidity, false)?;
            pool.root_position = position;
            sol_held = add(sol_held, r.fees0)?;
            usdc_held = add(usdc_held, r.fees1)?;
            principal = (r.amount0, r.amount1);
        }
        let sol_part = mul_div(shares, sol_held, supply, Rounding::Down);
        let usdc_part = mul_div(shares, usdc_held, supply, Rounding::Down);
        market.root_lp.sol_idle[w] = sol_held - sol_part;
        market.root_lp.usdc_idle[w] = usdc_held - usdc_part;
        outs.push((add(principal.0, sol_part)?, add(principal.1, usdc_part)?));
    }
    for (x, out) in worlds.iter().zip(&outs) {
        let w = usize::from(x.world);
        for (asset, amount, min) in [
            (Asset::Sol, out.0, min_sol_out[w]),
            (Asset::Usdc, out.1, min_usdc_out[w]),
        ] {
            if amount < min {
                let token = VerseKey::new(market.id, asset, x.mask()).token_id();
                fail!(InsufficientOutput, "InsufficientOutput({w}, {token}, {amount}, {min})");
            }
        }
    }
    for (x, out) in worlds.iter().zip(&outs) {
        ledger.credit(Asset::Sol, x.mask(), out.0)?;
        ledger.credit(Asset::Usdc, x.mask(), out.1)?;
    }
    let singles: Vec<u8> = worlds.iter().map(LiveWorld::mask).collect();
    merge_common(market, user, ledger, &singles, &outs)
}

/// What `shares` would withdraw per world.
pub fn preview_withdraw(market: &Market, pools: &PoolSet, shares: u128) -> R<(Vec<u128>, Vec<u128>)> {
    let n = usize::from(market.world_count);
    let (mut sol, mut usdc) = (vec![0; n], vec![0; n]);
    let supply = market.root_lp.supply;
    if shares == 0 || supply == 0 {
        return Ok((sol, usdc));
    }
    for x in live_worlds(market, pools)? {
        let (s, u) = x.withdrawal(shares, supply)?;
        sol[usize::from(x.world)] = s;
        usdc[usize::from(x.world)] = u;
    }
    Ok((sol, usdc))
}
