//! Events, outcome reports and the dispute window; the outside SOL/USD reference.
//!
//! A report opens a proposal: every market using the event halts (swaps, fills, borrowing and liquidation stop)
//! until the proposal is disputed (the halt lifts) or finalized after the dispute window (each market drops the
//! worlds where the event went the other way).

use crate::error::R;
use crate::fail;
use crate::logic::core::resolve;
use crate::state::{
    Config, Event, Market, ProposedBy, ReferenceConfig, ReferenceState, MAX_EVIDENCE_BYTES, MAX_OUTCOME_NAME_BYTES,
    MAX_QUESTION_BYTES, MAX_RULE_BYTES, MAX_SOURCE_BYTES, REFERENCE_SOURCE_PYTH, REFERENCE_SOURCE_REPORTER, WAD,
};

pub fn check_event_text(question: &str, outcome_names: &[String], rule: &str, source: &str) -> R<()> {
    if question.is_empty() || rule.is_empty() {
        fail!(EmptyText);
    }
    if outcome_names.len() != 2 {
        fail!(NotBinary, "NotBinary({})", outcome_names.len());
    }
    if outcome_names.iter().any(String::is_empty) {
        fail!(EmptyText);
    }
    if question.len() > MAX_QUESTION_BYTES {
        fail!(TextTooLong, "TextTooLong(question)");
    }
    if rule.len() > MAX_RULE_BYTES {
        fail!(TextTooLong, "TextTooLong(rule)");
    }
    if outcome_names.iter().any(|n| n.len() > MAX_OUTCOME_NAME_BYTES) {
        fail!(TextTooLong, "TextTooLong(outcome_names)");
    }
    if source.len() > MAX_SOURCE_BYTES {
        fail!(TextTooLong, "TextTooLong(source)");
    }
    Ok(())
}

pub fn finalizable_at(config: &Config, e: &Event) -> u64 {
    if e.proposal_open {
        e.proposed_at_sec.saturating_add(config.params.dispute_window_sec)
    } else {
        0
    }
}

/// Every market of the event must be passed (and nothing else of another event's): `MarketsMissing(event)`.
pub fn check_markets(e: &Event, markets: &[Market]) -> R<()> {
    let complete = e
        .market_ids
        .iter()
        .all(|id| markets.iter().any(|m| m.id == *id));
    if !complete || markets.iter().any(|m| m.event_index(e.id).is_none()) {
        fail!(MarketsMissing, "MarketsMissing({})", e.id);
    }
    Ok(())
}

fn set_halt(e: &Event, markets: &mut [Market], on: bool) {
    for m in markets.iter_mut() {
        if let Some(k) = m.event_index(e.id) {
            if on {
                m.halted_events |= 1 << k;
            } else {
                m.halted_events &= !(1 << k);
            }
        }
    }
}

/// Opens a proposal on the event and halts its markets.
pub fn propose(config: &Config, e: &mut Event, markets: &mut [Market], outcome: u8, by: ProposedBy, now: u64) -> R<()> {
    if e.finalized {
        fail!(AlreadyFinalized, "AlreadyFinalized({})", e.id);
    }
    if e.proposal_open {
        fail!(ProposalAlreadyOpen, "ProposalAlreadyOpen({})", e.id);
    }
    if outcome >= e.outcome_count() {
        fail!(InvalidOutcome, "InvalidOutcome({outcome})");
    }
    now.checked_add(config.params.dispute_window_sec)
        .ok_or(crate::error::MvError::ArithmeticOverflow)?;
    check_markets(e, markets)?;
    e.proposal_open = true;
    e.proposed_outcome = outcome;
    e.proposed_at_sec = now;
    e.proposed_by = by;
    set_halt(e, markets, true);
    Ok(())
}

pub fn report(
    config: &Config,
    e: &mut Event,
    markets: &mut [Market],
    outcome: u8,
    evidence: String,
    now: u64,
) -> R<()> {
    if evidence.len() > MAX_EVIDENCE_BYTES {
        fail!(EvidenceTooLong, "EvidenceTooLong({}, {MAX_EVIDENCE_BYTES})", evidence.len());
    }
    propose(config, e, markets, outcome, ProposedBy::Reporter, now)?;
    e.evidence = evidence;
    Ok(())
}

/// Cancels the open proposal within the dispute window; the markets resume.
pub fn dispute(config: &Config, e: &mut Event, markets: &mut [Market], now: u64) -> R<()> {
    if !e.proposal_open {
        fail!(NoOpenProposal, "NoOpenProposal({})", e.id);
    }
    let ends = u128::from(e.proposed_at_sec) + u128::from(config.params.dispute_window_sec);
    if u128::from(now) >= ends {
        fail!(DisputeWindowOver, "DisputeWindowOver({})", e.id);
    }
    check_markets(e, markets)?;
    e.proposal_open = false;
    set_halt(e, markets, false);
    Ok(())
}

fn finalize_proposal(e: &mut Event, markets: &mut [Market]) -> R<()> {
    let outcome = e.proposed_outcome;
    e.proposal_open = false;
    e.finalized = true;
    e.outcome = outcome;
    for m in markets.iter_mut() {
        resolve(m, e.id, outcome)?;
    }
    Ok(())
}

/// Finalizes the open proposal once the dispute window is over (anyone).
pub fn finalize(config: &Config, e: &mut Event, markets: &mut [Market], now: u64) -> R<()> {
    if !e.proposal_open {
        fail!(NoOpenProposal, "NoOpenProposal({})", e.id);
    }
    let at = finalizable_at(config, e);
    if now < at {
        fail!(DisputeWindowNotOver, "DisputeWindowNotOver({}, {at})", e.id);
    }
    check_markets(e, markets)?;
    finalize_proposal(e, markets)
}

/// Owner: cancels any open proposal and finalizes `outcome` at once.
pub fn admin_resolve(config: &Config, e: &mut Event, markets: &mut [Market], outcome: u8, now: u64) -> R<()> {
    check_markets(e, markets)?;
    if e.proposal_open {
        e.proposal_open = false;
        set_halt(e, markets, false);
    }
    propose(config, e, markets, outcome, ProposedBy::Admin, now)?;
    finalize_proposal(e, markets)
}

// ---------------------------------------------------------------------------------------------------------------
// Reference
// ---------------------------------------------------------------------------------------------------------------

pub const MAX_CLOCK_AHEAD_SEC: u64 = 60;
pub const MAX_SPREAD_BPS: u32 = 2_000;
pub const MIN_RESULT_DELAY_SEC: u64 = 30;
pub const MAX_RESULT_DELAY_SEC: u64 = 600;
pub const MIN_BORROW_MAX_AGE_SEC: u64 = 300;
pub const MAX_BORROW_MAX_AGE_SEC: u64 = 86_400;
pub const MIN_LIQUIDATION_MAX_AGE_SEC: u64 = 60;
pub const MAX_LIQUIDATION_MAX_AGE_SEC: u64 = 900;
pub const MAX_REFERENCE_PRICE: u128 = 1_000_000 * WAD;

pub fn check_reference_config(c: &ReferenceConfig) -> R<()> {
    if !c.enabled {
        return Ok(());
    }
    let field = if c.max_spread_bps == 0 || c.max_spread_bps > MAX_SPREAD_BPS {
        Some("max_spread_bps")
    } else if !(MIN_RESULT_DELAY_SEC..=MAX_RESULT_DELAY_SEC).contains(&c.max_result_delay_sec) {
        Some("max_result_delay_sec")
    } else if !(MIN_BORROW_MAX_AGE_SEC..=MAX_BORROW_MAX_AGE_SEC).contains(&c.borrow_max_age_sec) {
        Some("borrow_max_age_sec")
    } else if !(MIN_LIQUIDATION_MAX_AGE_SEC..=MAX_LIQUIDATION_MAX_AGE_SEC).contains(&c.liquidation_max_age_sec)
        || c.liquidation_max_age_sec > c.borrow_max_age_sec
    {
        Some("liquidation_max_age_sec")
    } else if c.min_price == 0 || c.min_price >= c.max_price {
        Some("min_price")
    } else if c.max_price > MAX_REFERENCE_PRICE {
        Some("max_price")
    } else {
        None
    };
    if let Some(field) = field {
        fail!(BadReferenceConfig, "BadReferenceConfig({field})");
    }
    Ok(())
}

fn reject(c: &ReferenceConfig, stored: &ReferenceState, price: u128, observed_at: u64, now: u64) -> Option<String> {
    if observed_at > now.saturating_add(MAX_CLOCK_AHEAD_SEC) {
        return Some("observed in the future".to_string());
    }
    let late = now.saturating_sub(observed_at);
    if late > c.max_result_delay_sec {
        return Some(format!("late by {late} s"));
    }
    if observed_at <= stored.observed_at {
        return Some("older than stored".to_string());
    }
    if price < c.min_price || price > c.max_price {
        return Some("out of bounds".to_string());
    }
    None
}

/// Stores a reported price (reporter or Pyth) if it passes the checks.
pub fn store_reference(
    config: &mut Config,
    price: u128,
    observed_at: u64,
    source: u8,
    spread_bps: u32,
    now: u64,
) -> R<()> {
    let c = &config.reference_config;
    if !c.enabled {
        fail!(ReferenceNotConfigured);
    }
    if source == REFERENCE_SOURCE_PYTH && spread_bps > c.max_spread_bps {
        fail!(BadReference, "BadReference(spread {spread_bps} bps)");
    }
    if let Some(note) = reject(c, &config.reference, price, observed_at, now) {
        fail!(BadReference, "BadReference({note})");
    }
    config.reference = ReferenceState {
        price,
        observed_at,
        stored_at: now,
        source,
        spread_bps: if source == REFERENCE_SOURCE_REPORTER { 0 } else { spread_bps },
    };
    Ok(())
}

/// A Pyth `PriceUpdateV2` account's SOL/USD price as WAD, its publish time and confidence in bps.
///
/// Layout (Borsh, after the 8-byte discriminator): write_authority (32), verification_level (1 byte tag; `Full`
/// = 1, `Partial` = 0 followed by num_signatures u8), price_message { feed_id [32], price i64, conf u64, exponent
/// i32, publish_time i64, prev_publish_time i64, ema_price i64, ema_conf u64 }, posted_slot u64.
pub fn parse_pyth(data: &[u8], feed_id: &[u8; 32]) -> R<(u128, u64, u32)> {
    let bad = || crate::error::Fail::new(crate::error::MvError::BadPythAccount);
    let mut at = 8 + 32;
    let level = *data.get(at).ok_or_else(bad)?;
    at += 1;
    match level {
        0 => at += 1,
        1 => {}
        _ => return Err(bad()),
    }
    // Only fully verified updates are accepted.
    if level != 1 {
        return Err(bad());
    }
    let take = |at: usize, n: usize| data.get(at..at + n).ok_or_else(bad);
    if take(at, 32)? != feed_id {
        return Err(bad());
    }
    at += 32;
    let price = i64::from_le_bytes(take(at, 8)?.try_into().map_err(|_| bad())?);
    let conf = u64::from_le_bytes(take(at + 8, 8)?.try_into().map_err(|_| bad())?);
    let expo = i32::from_le_bytes(take(at + 16, 4)?.try_into().map_err(|_| bad())?);
    let publish = i64::from_le_bytes(take(at + 20, 8)?.try_into().map_err(|_| bad())?);
    if price <= 0 || publish <= 0 || !(-18..=0).contains(&expo) {
        return Err(bad());
    }
    let scale = 10u128.pow((18 + expo) as u32);
    let wad = (price as u128).checked_mul(scale).ok_or_else(bad)?;
    let spread = (u128::from(conf) * 10_000 / price as u128).min(u128::from(u32::MAX)) as u32;
    Ok((wad, publish as u64, spread))
}
