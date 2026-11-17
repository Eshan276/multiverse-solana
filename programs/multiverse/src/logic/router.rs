//! The router: one-instruction trades on a scenario. A conditional sell splits real SOL into every possible world
//! and sells it for USDC in the worlds of `mask` (planned order fills first, the rest into the world pools); a
//! conditional buy does the same from USDC. With `to_lending` every resulting single-world piece goes into the
//! account's loan as collateral.

use anchor_lang::prelude::*;
use multiverse_math::orders::cost;

use crate::error::{add, R};
use crate::fail;
use crate::logic::core::{redeem, split};
use crate::logic::lending::{self, Tier};
use crate::logic::orders::{fill_order, BookSet};
use crate::logic::pools::{swap_exact_in, Holder, PoolSet};
use crate::masks;
use crate::state::{order_location, Asset, CollateralKey, Config, LendingParams, Ledger, Loan, Market, Side, UserAccount};

pub const MAX_TRADE_FILLS: usize = 20;
pub const MAX_TRADE_FILLS_8W: usize = 16;

pub fn max_trade_fills(world_count: u8) -> usize {
    if world_count <= 4 {
        MAX_TRADE_FILLS
    } else {
        MAX_TRADE_FILLS_8W
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanFill {
    pub order_id: u64,
    pub amount: u128,
}

#[derive(Clone, Copy, Debug)]
pub struct Trade {
    pub amount: u128,
    pub mask: u8,
    pub buy: bool,
    pub to_lending: bool,
}

impl Trade {
    pub fn asset_in(&self) -> Asset {
        if self.buy {
            Asset::Usdc
        } else {
            Asset::Sol
        }
    }
}

/// Runs a conditional trade from `user.real`. Returns what each world produced. `loan` is required with
/// `to_lending`.
#[allow(clippy::too_many_arguments)]
pub fn trade(
    config: &Config,
    market: &mut Market,
    pools: &mut PoolSet,
    books: &mut BookSet,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    loan: Option<&mut Loan>,
    t: Trade,
    plans: &[Vec<PlanFill>],
    min_out: &[u128],
    now: u64,
) -> R<Vec<u128>> {
    if t.amount == 0 {
        fail!(ZeroAmount);
    }
    let (world_count, possible, root) = (market.world_count, market.possible, market.root());
    if t.mask == 0 || t.mask & !possible != 0 {
        fail!(BadSellMask, "BadSellMask({})", t.mask);
    }
    let n = usize::from(world_count);
    if plans.len() != n || min_out.len() != n {
        fail!(LengthMismatch);
    }
    let fills: usize = plans.iter().map(Vec::len).sum();
    let max = max_trade_fills(world_count);
    if fills > max {
        fail!(TooManyFills, "TooManyFills({fills}, {max})");
    }
    let singles = masks::single_worlds(possible);
    split(market, user, ledger, t.asset_in(), root, &singles, t.amount)?;

    let mut out = vec![0u128; n];
    let mut to_pool = vec![0u128; n];
    for w in 0..world_count {
        let i = usize::from(w);
        if !masks::contains(t.mask, w) {
            if !plans[i].is_empty() {
                fail!(BadPlan, "BadPlan({w})");
            }
            continue;
        }
        let mut left = t.amount;
        for f in &plans[i] {
            let (spent, got) = fill_planned(market, books, ledger, &t, w, f, left, now)?;
            left -= spent;
            out[i] = add(out[i], got)?;
        }
        to_pool[i] = left;
    }

    for w in 0..world_count {
        let i = usize::from(w);
        if to_pool[i] == 0 {
            continue;
        }
        let Some(pool_id) = market.world_pool(w) else {
            fail!(PoolNotInitialized, "PoolNotInitialized({w})");
        };
        let mut holder = Holder {
            user,
            ledger: Some(ledger),
        };
        let (swap, _) = swap_exact_in(
            config,
            Some(market),
            pools,
            &mut holder,
            pool_id,
            !t.buy,
            to_pool[i],
            0,
            now,
        )?;
        out[i] = add(out[i], swap.amount_out)?;
    }

    let mut loan = loan;
    for w in 0..world_count {
        if !masks::contains(possible, w) {
            continue;
        }
        let i = usize::from(w);
        let traded = masks::contains(t.mask, w);
        if traded && out[i] < min_out[i] {
            fail!(InsufficientOutput, "InsufficientOutput({w}, {}, {})", out[i], min_out[i]);
        }
        let (asset, amount) = if traded {
            (if t.buy { Asset::Sol } else { Asset::Usdc }, out[i])
        } else {
            (t.asset_in(), t.amount)
        };
        if amount == 0 || !t.to_lending {
            continue;
        }
        let Some(loan) = loan.as_deref_mut() else {
            fail!(WrongAccount);
        };
        let piece = CollateralKey::Verse {
            asset,
            mask: 1 << w,
        };
        lending::deposit_collateral(market, user, Some(ledger), loan, piece, amount)?;
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn fill_planned(
    market: &Market,
    books: &mut BookSet,
    ledger: &mut Ledger,
    t: &Trade,
    w: u8,
    f: &PlanFill,
    left: u128,
    now: u64,
) -> R<(u128, u128)> {
    let id = f.order_id;
    let side = if t.buy { Side::Ask } else { Side::Bid };
    let (sid, mask) = order_location(id);
    let price = match books.order(id) {
        Some(o) if o.side == side && sid == market.id && mask == 1 << w => o.price,
        _ => fail!(PlanOrderMismatch, "PlanOrderMismatch({w}, {id})"),
    };
    let amount = f.amount;
    let spent = if t.buy { cost(amount, price) } else { amount };
    if spent > left {
        fail!(BadPlan, "BadPlan({w})");
    }
    let limit = if t.buy { u128::MAX } else { 0 };
    let book = books.get_mut(sid, mask)?;
    let fill = fill_order(market, book, ledger, id, amount, limit, now)?;
    Ok((spent, fill.received))
}

/// Repays the loan from `user.real` (if any debt), takes every piece back and redeems the collapsed ones into
/// `user.real`. Returns the amount repaid.
#[allow(clippy::too_many_arguments)]
pub fn close_after_resolution(
    market: &mut Market,
    tier: Tier,
    params: &LendingParams,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    loan: &mut Loan,
    budget: Option<u128>,
    now: u64,
) -> R<(u128, u32)> {
    lending::accrue(market, tier, now)?;
    let debt = lending::debt_of(&market.tiers[tier.index()].market, loan);
    let mut repaid = 0;
    if debt != 0 {
        if let Some(budget) = budget {
            if budget < debt {
                fail!(InsufficientRepayment, "InsufficientRepayment({budget}, {debt})");
            }
        }
        repaid = lending::repay(market, tier, params, user, loan, u128::MAX, now)?;
    }
    let pieces = lending::withdraw_all_collateral(market, tier, user, Some(ledger), loan, None, now)?;
    let possible = market.possible;
    for p in &pieces {
        if let CollateralKey::Verse { asset, mask } = p.key {
            if masks::is_collapsed(mask, possible) {
                redeem(market, user, ledger, asset, mask, p.amount)?;
            }
        }
    }
    Ok((repaid, pieces.len() as u32))
}
