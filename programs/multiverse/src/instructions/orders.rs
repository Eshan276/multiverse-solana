//! The order book: one `Book` account per verse (market, mask).

use anchor_lang::prelude::*;

use super::io::{live, now};
use crate::fail;
use crate::logic::core;
use crate::logic::orders;
use crate::masks;
use crate::state::*;

#[derive(Accounts)]
#[instruction(mask: u8)]
pub struct OpenBook<'info> {
    #[account(seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(
        init, payer = payer, space = 8 + Book::INIT_SPACE,
        seeds = [BOOK_SEED, &market.id.to_le_bytes(), &[mask]], bump,
    )]
    pub book: Box<Account<'info, Book>>,
    #[account(mut)]
    pub payer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// Anyone: opens the book of a non-root verse.
pub fn open_book(ctx: Context<OpenBook>, mask: u8) -> Result<()> {
    let m = &ctx.accounts.market;
    let root = m.root();
    if mask == 0 || mask == root || !masks::is_subset(mask, root) {
        fail!(InvalidMask, "InvalidMask({mask})");
    }
    ctx.accounts.book.set_inner(Book {
        market_id: m.id,
        mask,
        bump: ctx.bumps.book,
        next_seq: 0,
        orders: Vec::new(),
    });
    Ok(())
}

#[derive(Accounts)]
pub struct BookAction<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Box<Account<'info, Market>>,
    #[account(
        mut, constraint = book.market_id == market.id,
        seeds = [BOOK_SEED, &market.id.to_le_bytes(), &[book.mask]], bump = book.bump,
    )]
    pub book: Box<Account<'info, Book>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, has_one = owner, constraint = ledger.market_id == market.id,
        seeds = [LEDGER_SEED, &market.id.to_le_bytes(), owner.key().as_ref()], bump = ledger.bump,
    )]
    pub ledger: Box<Account<'info, Ledger>>,
    pub owner: Signer<'info>,
}

/// Posts an order escrowed from the ledger (`from_real`: first split the escrow from real, NEAR's
/// `ft_transfer_call` post).
pub fn post_order(
    ctx: Context<BookAction>,
    side: Side,
    price: u128,
    amount: u128,
    expiry_sec: u64,
    from_real: bool,
) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Trade)?;
    let now = now()?;
    if from_real {
        let escrow = match side {
            Side::Ask => amount,
            Side::Bid => multiverse_math::orders::cost(amount, price),
        };
        if escrow == 0 {
            fail!(ZeroAmount);
        }
        let mask = a.book.mask;
        let (root, possible) = (a.market.root(), a.market.possible);
        let mut parts = vec![mask];
        parts.extend(masks::single_worlds(possible & !mask));
        core::split(&mut a.market, &mut a.user, &mut a.ledger, side.escrow_asset(), root, &parts, escrow)?;
    }
    orders::compact(&mut a.book);
    let id = orders::post_order(&a.market, &mut a.book, &mut a.user, &mut a.ledger, side, price, amount, expiry_sec, now)?;
    msg!("order {}", id);
    Ok(())
}

/// Cancels the maker's order and settles what the book owes the maker.
pub fn cancel_order(ctx: Context<BookAction>, order_id: u64) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    let owner = a.owner.key();
    orders::cancel_order(&mut a.book, &owner, order_id)?;
    orders::settle(&mut a.book, &mut a.user, &mut a.ledger)?;
    orders::compact(&mut a.book);
    Ok(())
}

/// Moves what fills and closed orders owe the maker into the maker's ledger.
pub fn settle_orders(ctx: Context<BookAction>) -> Result<()> {
    let a = &mut *ctx.accounts;
    orders::settle(&mut a.book, &mut a.user, &mut a.ledger)?;
    orders::compact(&mut a.book);
    Ok(())
}

pub fn fill_order(ctx: Context<BookAction>, order_id: u64, amount: u128, limit_price: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Trade)?;
    orders::fill_order(&a.market, &mut a.book, &mut a.ledger, order_id, amount, limit_price, now()?)?;
    orders::compact(&mut a.book);
    Ok(())
}
