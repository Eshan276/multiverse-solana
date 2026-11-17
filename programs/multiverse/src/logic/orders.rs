//! The order book. Limit orders on any live non-root verse of a market. A bid buys SOL-if-mask at a price in USDC
//! per SOL and escrows USDC-if-mask; an ask sells SOL-if-mask and escrows it. Only the USDC leg rounds: whoever pays
//! USDC pays the ceiling, whoever is paid from a bid's escrow gets the floor, so an open bid always covers every
//! fill still possible.
//!
//! An order fills only in the epoch it was posted in, before its expiry, while its verse is live and while the
//! market is not halted. Posting and cancelling work at any time.
//!
//! Solana: a fill cannot reach the maker's ledger (the taker would have to pass every maker's account), so what a
//! fill pays the maker, and a closed bid's leftover escrow, is kept on the order as `owed_sol` / `owed_usdc` until
//! the maker runs `settle_orders`. A closed order leaves the book once it owes nothing.

use multiverse_math::orders::{cost, proceeds};

use crate::error::{add, sub, R};
use crate::fail;
use crate::masks;
use crate::state::{
    order_id, order_location, Asset, Book, Ledger, Market, Order, Side, UserAccount, BOOK_CAPACITY,
    MAX_OPEN_ORDERS_PER_MAKER,
};
use anchor_lang::prelude::Pubkey;

pub const MIN_ORDER_AMOUNT: u128 = 1_000_000_000_000_000;
pub const MIN_ORDER_VALUE: u128 = 100_000_000_000_000;

/// The books an instruction loaded.
#[derive(Clone, Default)]
pub struct BookSet {
    pub books: Vec<Book>,
    pub dirty: Vec<bool>,
}

impl BookSet {
    pub fn new(books: Vec<Book>) -> Self {
        let dirty = vec![false; books.len()];
        Self { books, dirty }
    }

    pub fn get_mut(&mut self, market: u64, mask: u8) -> R<&mut Book> {
        match self
            .books
            .iter()
            .position(|b| b.market_id == market && b.mask == mask)
        {
            Some(i) => {
                self.dirty[i] = true;
                Ok(&mut self.books[i])
            }
            None => fail!(BookNotLoaded, "BookNotLoaded({market}, {mask})"),
        }
    }

    pub fn order(&self, id: u64) -> Option<&Order> {
        let (market, mask) = order_location(id);
        self.books
            .iter()
            .find(|b| b.market_id == market && b.mask == mask)?
            .orders
            .iter()
            .find(|o| o.id == id)
    }
}

/// Posts an order for `maker` from its ledger.
#[allow(clippy::too_many_arguments)]
pub fn post_order(
    market: &Market,
    book: &mut Book,
    user: &mut UserAccount,
    ledger: &mut Ledger,
    side: Side,
    price: u128,
    amount: u128,
    expiry_sec: u64,
    now: u64,
) -> R<u64> {
    if amount == 0 {
        fail!(ZeroAmount);
    }
    if amount < MIN_ORDER_AMOUNT {
        fail!(OrderTooSmall, "OrderTooSmall({amount}, {MIN_ORDER_AMOUNT})");
    }
    if price == 0 {
        fail!(ZeroPrice);
    }
    let notional = cost(amount, price);
    if notional < MIN_ORDER_VALUE {
        fail!(OrderValueTooSmall, "OrderValueTooSmall({notional}, {MIN_ORDER_VALUE})");
    }
    if expiry_sec <= now {
        fail!(ExpiryInPast, "ExpiryInPast({expiry_sec})");
    }
    let mask = book.mask;
    let root = market.root();
    if mask == 0 || mask == root || !masks::is_subset(mask, root) {
        fail!(InvalidMask, "InvalidMask({mask})");
    }
    if !market.is_live(mask) {
        fail!(DeadVerse, "DeadVerse({mask})");
    }
    if user.open_orders >= MAX_OPEN_ORDERS_PER_MAKER {
        fail!(TooManyOpenOrders, "TooManyOpenOrders({MAX_OPEN_ORDERS_PER_MAKER})");
    }
    if book.orders.len() >= BOOK_CAPACITY {
        fail!(BookFull, "BookFull({}, {mask})", market.id);
    }
    let escrow = match side {
        Side::Ask => amount,
        Side::Bid => notional,
    };
    book.next_seq = book.next_seq.wrapping_add(1).max(1);
    let id = order_id(market.id, mask, book.next_seq);
    ledger.debit(side.escrow_asset(), mask, escrow)?;
    book.orders.push(Order {
        id,
        maker: user.owner,
        side,
        expiry_sec,
        epoch: market.resolution_count,
        price,
        amount,
        remaining: amount,
        escrow,
        owed_sol: 0,
        owed_usdc: 0,
    });
    user.open_orders += 1;
    Ok(id)
}

/// What a fill moved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fill {
    pub order_id: u64,
    /// SOL-if-mask filled.
    pub amount: u128,
    /// USDC-if-mask that changed hands.
    pub usdc_amount: u128,
    pub remaining: u128,
    /// What the taker paid and received.
    pub paid: u128,
    pub received: u128,
    /// Whether the order closed (its maker's open-order count drops when it settles).
    pub closed: bool,
}

/// Fills `amount` of order `id` for the taker holding `ledger`. A bid fill takes SOL-if-mask from the taker and
/// pays USDC-if-mask from escrow; an ask fill takes USDC-if-mask (the ceiling) and pays SOL-if-mask.
pub fn fill_order(
    market: &Market,
    book: &mut Book,
    taker: &mut Ledger,
    id: u64,
    amount: u128,
    limit_price: u128,
    now: u64,
) -> R<Fill> {
    if amount == 0 {
        fail!(ZeroAmount);
    }
    let Some(o) = book.orders.iter_mut().find(|o| o.id == id && o.is_open()) else {
        fail!(OrderNotOpen, "OrderNotOpen({id})");
    };
    if amount > o.remaining {
        fail!(AmountExceedsRemaining, "AmountExceedsRemaining({id}, {amount}, {})", o.remaining);
    }
    if now >= o.expiry_sec {
        fail!(OrderExpired, "OrderExpired({id}, {})", o.expiry_sec);
    }
    let mask = book.mask;
    if !market.is_live(mask) {
        fail!(DeadVerse, "DeadVerse({mask})");
    }
    if market.resolution_count != o.epoch {
        fail!(StaleOrder, "StaleOrder({id}, {}, {})", o.epoch, market.resolution_count);
    }
    if market.halted() {
        fail!(ScenarioHalted, "ScenarioHalted({})", market.id);
    }
    let beyond = match o.side {
        Side::Bid => o.price < limit_price,
        Side::Ask => o.price > limit_price,
    };
    if beyond {
        fail!(PriceBeyondLimit, "PriceBeyondLimit({id}, {}, {limit_price})", o.price);
    }
    o.remaining -= amount;
    let fill = match o.side {
        Side::Bid => {
            let received = proceeds(amount, o.price);
            if received == 0 {
                fail!(ZeroValue);
            }
            o.escrow = sub(o.escrow, received)?;
            taker.debit(Asset::Sol, mask, amount)?;
            taker.credit(Asset::Usdc, mask, received)?;
            o.owed_sol = add(o.owed_sol, amount)?;
            if o.remaining == 0 {
                o.owed_usdc = add(o.owed_usdc, core::mem::take(&mut o.escrow))?;
            }
            Fill {
                order_id: id,
                amount,
                usdc_amount: received,
                remaining: o.remaining,
                paid: amount,
                received,
                closed: o.remaining == 0,
            }
        }
        Side::Ask => {
            let paid = cost(amount, o.price);
            o.escrow = sub(o.escrow, amount)?;
            taker.debit(Asset::Usdc, mask, paid)?;
            taker.credit(Asset::Sol, mask, amount)?;
            o.owed_usdc = add(o.owed_usdc, paid)?;
            Fill {
                order_id: id,
                amount,
                usdc_amount: paid,
                remaining: o.remaining,
                paid,
                received: amount,
                closed: o.remaining == 0,
            }
        }
    };
    Ok(fill)
}

/// Cancels the maker's open order: the escrow comes back (into what the order owes). Returns the refund.
pub fn cancel_order(book: &mut Book, maker: &Pubkey, id: u64) -> R<u128> {
    let Some(o) = book.orders.iter_mut().find(|o| o.id == id && &o.maker == maker) else {
        fail!(NotMaker, "NotMaker({id})");
    };
    if !o.is_open() {
        fail!(OrderNotOpen, "OrderNotOpen({id})");
    }
    o.remaining = 0;
    let refund = core::mem::take(&mut o.escrow);
    match o.side {
        Side::Bid => o.owed_usdc = add(o.owed_usdc, refund)?,
        Side::Ask => o.owed_sol = add(o.owed_sol, refund)?,
    }
    Ok(refund)
}

/// Moves everything the book owes `maker` into its ledger and drops the maker's closed orders. Returns
/// `(sol, usdc, orders closed)`.
pub fn settle(book: &mut Book, user: &mut UserAccount, ledger: &mut Ledger) -> R<(u128, u128, u16)> {
    let mask = book.mask;
    let (mut sol, mut usdc, mut closed) = (0u128, 0u128, 0u16);
    for o in book.orders.iter_mut().filter(|o| o.maker == user.owner) {
        sol = add(sol, core::mem::take(&mut o.owed_sol))?;
        usdc = add(usdc, core::mem::take(&mut o.owed_usdc))?;
        if !o.is_open() {
            closed += 1;
        }
    }
    let owner = user.owner;
    book.orders.retain(|o| !(o.maker == owner && !o.is_open()));
    ledger.credit(Asset::Sol, mask, sol)?;
    ledger.credit(Asset::Usdc, mask, usdc)?;
    user.open_orders = user.open_orders.saturating_sub(closed);
    Ok((sol, usdc, closed))
}

/// Drops closed orders that owe nothing, whoever made them (housekeeping on every write to a book).
pub fn compact(book: &mut Book) {
    book.orders.retain(|o| o.is_open() || o.owes());
}

/// An order is fillable now.
pub fn is_live_order(market: &Market, mask: u8, o: &Order, now: u64) -> bool {
    o.is_open() && now < o.expiry_sec && o.epoch == market.resolution_count && market.is_live(mask)
}
