//! Split, merge, redeem and resolution.
//!
//! A market's real assets sit in `Market.reserves`, which moves only on a root split (+), a merge to root (-) and
//! a redeem (-). Splits and merges otherwise just burn and mint, 1:1 with no rounding. That keeps invariant 1: in
//! every possible world, the supply of the verse tokens covering that world equals the reserves.

use crate::error::R;
use crate::fail;
use crate::logic::holdings::{burn, mint};
use crate::masks::{self, MAX_EVENTS, MAX_WORLDS};
use crate::state::{Asset, Event, Ledger, Market, UserAccount, MAX_MARKETS_PER_EVENT};

/// The checks of a new market on `events` (in that order): `BadEventCount(n)`, then per event `DuplicateEvent`,
/// `EventNotOpen` (finalized or deciding), `TooManyWorlds` and `TooManyScenarios`. Returns the outcome counts.
pub fn check_new_market(events: &[&Event]) -> R<Vec<u8>> {
    let n = events.len();
    if n == 0 || n > MAX_EVENTS {
        fail!(BadEventCount, "BadEventCount({n})");
    }
    let mut worlds: u64 = 1;
    let mut outcome_counts = Vec::with_capacity(n);
    for (k, e) in events.iter().enumerate() {
        if events[..k].iter().any(|x| x.id == e.id) {
            fail!(DuplicateEvent, "DuplicateEvent({})", e.id);
        }
        let outcomes = e.outcome_count();
        if outcomes < 2 || e.finalized || e.proposal_open {
            fail!(EventNotOpen, "EventNotOpen({})", e.id);
        }
        worlds *= u64::from(outcomes);
        if worlds > u64::from(MAX_WORLDS) {
            fail!(TooManyWorlds, "TooManyWorlds({worlds})");
        }
        if e.market_ids.len() >= MAX_MARKETS_PER_EVENT {
            fail!(TooManyScenarios, "TooManyScenarios({})", e.id);
        }
        outcome_counts.push(outcomes);
    }
    Ok(outcome_counts)
}

/// Splits `amount` of `from_mask` into each of `to_masks`. From root it draws the real asset from `user.real` into
/// the reserves; any other mask burns the account's tokens.
pub fn split(
    market: &mut Market,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    asset: Asset,
    from_mask: u8,
    to_masks: &[u8],
    amount: u128,
) -> R<()> {
    let (root, possible) = (market.root(), market.possible);
    if amount == 0 {
        fail!(ZeroAmount);
    }
    masks::check_mask(from_mask, root)?;
    if !masks::is_live(from_mask, possible) {
        fail!(DeadVerse, "DeadVerse({from_mask})");
    }
    masks::check_partition(possible, from_mask, to_masks)?;
    if from_mask == root {
        market.reserve_add(asset, amount)?;
        user.real_debit(asset, amount)?;
    } else {
        burn(market, ledger, asset, from_mask, amount)?;
    }
    for &m in to_masks {
        mint(market, ledger, asset, m, amount)?;
    }
    Ok(())
}

/// Merges `amount` of each of `from_masks` into `to_mask`. Into root it releases the real asset into `user.real`
/// and returns the amount released.
pub fn merge(
    market: &mut Market,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    asset: Asset,
    from_masks: &[u8],
    to_mask: u8,
    amount: u128,
) -> R<u128> {
    let (root, possible) = (market.root(), market.possible);
    if amount == 0 {
        fail!(ZeroAmount);
    }
    masks::check_mask(to_mask, root)?;
    masks::check_partition(possible, to_mask, from_masks)?;
    for &m in from_masks {
        burn(market, ledger, asset, m, amount)?;
    }
    if to_mask == root {
        market.reserve_sub(asset, amount)?;
        user.real_credit(asset, amount)?;
        Ok(amount)
    } else {
        mint(market, ledger, asset, to_mask, amount)?;
        Ok(0)
    }
}

/// A mask covering every world still possible is worth exactly one unit of the asset: it redeems 1:1 into
/// `user.real`.
pub fn redeem(
    market: &mut Market,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    asset: Asset,
    mask: u8,
    amount: u128,
) -> R<()> {
    let (root, possible) = (market.root(), market.possible);
    if amount == 0 {
        fail!(ZeroAmount);
    }
    masks::check_mask(mask, root)?;
    if mask == root {
        fail!(NoTokenForRoot);
    }
    if !masks::is_collapsed(mask, possible) {
        fail!(NotCollapsed, "NotCollapsed({mask})");
    }
    burn(market, ledger, asset, mask, amount)?;
    market.reserve_sub(asset, amount)?;
    user.real_credit(asset, amount)
}

/// Applies an event's outcome to one market: worlds where the event went the other way are removed from
/// `possible`, and the resolution count (the order book's epoch) goes up. Returns the worlds removed.
pub fn resolve(market: &mut Market, event_id: u64, outcome: u8) -> R<u8> {
    let Some(k) = market.event_index(event_id) else {
        fail!(EventNotInScenario, "EventNotInScenario({}, {event_id})", market.id);
    };
    if market.resolved_events & (1 << k) != 0 {
        fail!(EventAlreadyResolved, "EventAlreadyResolved({}, {event_id})", market.id);
    }
    if outcome >= market.outcome_counts[k] {
        fail!(InvalidOutcome, "InvalidOutcome({outcome})");
    }
    let keep = market.worlds_with(k, outcome);
    let removed = market.possible & !keep;
    market.possible &= keep;
    market.resolved_events |= 1 << k;
    market.resolution_count += 1;
    market.halted_events &= !(1 << k);
    Ok(removed)
}

/// The label NEAR gave a mask: `"ANY"` for root, the outcome names joined by `·` for a single world or a
/// cylinder, else the bits from the highest world down (`"0b1110"`).
pub fn verse_label(market: &Market, events: &[&Event], mask: u8) -> String {
    let root = market.root();
    if mask == root {
        return "ANY".to_string();
    }
    let n = market.event_ids.len();
    let name = |k: usize, o: u8| {
        events
            .get(k)
            .and_then(|e| e.outcome_names.get(usize::from(o)).cloned())
            .unwrap_or_else(|| format!("{o}"))
    };
    if masks::is_single_world(mask) {
        let w = masks::lowest_world(mask);
        return (0..n)
            .map(|k| name(k, masks::digit(w, market.stride(k), market.outcome_counts[k])))
            .collect::<Vec<_>>()
            .join("·");
    }
    for size in 1..n {
        for subset in (1u32..1 << n).filter(|b| b.count_ones() as usize == size) {
            let picked: Vec<usize> = (0..n).filter(|k| subset >> k & 1 == 1).collect();
            let combos: usize = picked
                .iter()
                .map(|k| usize::from(market.outcome_counts[*k]))
                .product();
            for combo in 0..combos {
                let mut outcomes = vec![0u8; picked.len()];
                let mut rest = combo;
                for (slot, k) in picked.iter().enumerate().rev() {
                    let count = usize::from(market.outcome_counts[*k]);
                    outcomes[slot] = (rest % count) as u8;
                    rest /= count;
                }
                let cylinder = picked
                    .iter()
                    .zip(&outcomes)
                    .fold(root, |m, (k, o)| m & market.worlds_with(*k, *o));
                if cylinder == mask {
                    return picked
                        .iter()
                        .zip(&outcomes)
                        .map(|(k, o)| name(*k, *o))
                        .collect::<Vec<_>>()
                        .join("·");
                }
            }
        }
    }
    let bits: String = (0..market.world_count)
        .rev()
        .map(|w| if masks::contains(mask, w) { '1' } else { '0' })
        .collect();
    format!("0b{bits}")
}
