//! Pools: creation (owner), positions, liquidity and swaps.

use anchor_lang::prelude::*;

use super::io::{live, now};
use crate::fail;
use crate::logic::pools::{self, Holder, PoolSet};
use crate::state::*;

#[derive(Accounts)]
pub struct CreatePool<'info> {
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = owner)]
    pub config: Box<Account<'info, Config>>,
    /// The market (verse pools); writable to register the pool.
    #[account(mut, seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump)]
    pub market: Option<Box<Account<'info, Market>>>,
    #[account(
        init, payer = owner, space = 8 + Pool::INIT_SPACE,
        seeds = [POOL_SEED, &(config.pool_count + 1).to_le_bytes()], bump,
    )]
    pub pool: Box<Account<'info, Pool>>,
    #[account(
        init, payer = owner, space = 8 + Position::INIT_SPACE,
        seeds = [POSITION_SEED, &(config.pool_count + 1).to_le_bytes(), owner.key().as_ref()], bump,
    )]
    pub position: Box<Account<'info, Position>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(mut, has_one = owner, seeds = [LEDGER_SEED, &ledger.market_id.to_le_bytes(), owner.key().as_ref()], bump = ledger.bump)]
    pub ledger: Option<Box<Account<'info, Ledger>>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

/// Owner: a world pool (`Within`), an odds pool (`Between`, masks in any order) or the spot pool, seeded with the
/// owner's tokens (verse tokens from the ledger, real ones for spot).
pub fn create_pool(ctx: Context<CreatePool>, kind: PoolKind, amount0: u128, amount1: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Mint)?;
    let (kind, amount0, amount1) = match kind {
        PoolKind::Between { mask0, mask1 } if mask0 > mask1 => (PoolKind::Between { mask0: mask1, mask1: mask0 }, amount1, amount0),
        k => (k, amount0, amount1),
    };
    let id = a.config.pool_count + 1;
    let market_id = match (kind, a.market.as_deref()) {
        (PoolKind::Spot, _) => {
            if a.config.spot_pool != 0 {
                fail!(AlreadyInitialized, "AlreadyInitialized({})", a.config.spot_pool);
            }
            0
        }
        (_, Some(m)) => {
            pools::admit_pair(m, kind)?;
            m.id
        }
        (_, None) => fail!(UnknownScenario),
    };
    let mut pool = Pool {
        id,
        bump: ctx.bumps.pool,
        market_id,
        kind,
        amm: AmmState::default(),
        flow_volumes: [0; multiverse_math::flow::WINDOW],
        flow_count: 0,
        twap_newest: 0,
        twap: Vec::new(),
        root_position: PositionState::default(),
        seed_position: PositionState::default(),
    };
    let (position, _) = pools::new_pool_state(&mut pool, amount0, amount1, now()?)?;
    let (t0, t1) = pool.tokens();
    if market_id != 0 && a.ledger.as_ref().is_none_or(|l| l.market_id != market_id) {
        fail!(WrongAccount);
    }
    let mut holder = Holder {
        user: &mut a.user,
        ledger: a.ledger.as_deref_mut().map(|l| &mut **l),
    };
    holder.pay_in(&[(t0, amount0), (t1, amount1)])?;
    match a.market.as_deref_mut() {
        Some(m) if market_id != 0 => pools::register_pool(m, &pool)?,
        _ => a.config.spot_pool = id,
    }
    a.config.pool_count = id;
    a.pool.set_inner(pool);
    a.position.set_inner(Position {
        owner: a.owner.key(),
        pool_id: id,
        bump: ctx.bumps.position,
        position,
    });
    Ok(())
}

#[derive(Accounts)]
#[instruction(pool_id: u64)]
pub struct OpenPosition<'info> {
    #[account(seeds = [POOL_SEED, &pool_id.to_le_bytes()], bump = pool.bump)]
    pub pool: Box<Account<'info, Pool>>,
    #[account(
        init, payer = owner, space = 8 + Position::INIT_SPACE,
        seeds = [POSITION_SEED, &pool_id.to_le_bytes(), owner.key().as_ref()], bump,
    )]
    pub position: Box<Account<'info, Position>>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn open_position(ctx: Context<OpenPosition>, pool_id: u64) -> Result<()> {
    ctx.accounts.position.set_inner(Position {
        owner: ctx.accounts.owner.key(),
        pool_id,
        bump: ctx.bumps.position,
        position: PositionState::default(),
    });
    Ok(())
}

#[derive(Accounts)]
pub struct Liquidity<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [POOL_SEED, &pool.id.to_le_bytes()], bump = pool.bump)]
    pub pool: Box<Account<'info, Pool>>,
    #[account(
        mut, has_one = owner, constraint = position.pool_id == pool.id,
        seeds = [POSITION_SEED, &pool.id.to_le_bytes(), owner.key().as_ref()], bump = position.bump,
    )]
    pub position: Box<Account<'info, Position>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, has_one = owner, constraint = ledger.market_id == pool.market_id,
        seeds = [LEDGER_SEED, &ledger.market_id.to_le_bytes(), owner.key().as_ref()], bump = ledger.bump,
    )]
    pub ledger: Option<Box<Account<'info, Ledger>>>,
    pub owner: Signer<'info>,
}

pub fn add_liquidity(ctx: Context<Liquidity>, amount0: u128, amount1: u128, min_liquidity: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Mint)?;
    let mut holder = Holder {
        user: &mut a.user,
        ledger: a.ledger.as_deref_mut().map(|l| &mut **l),
    };
    let mut position = a.position.position;
    pools::add_liquidity(&a.config, &mut a.pool, &mut position, &mut holder, amount0, amount1, min_liquidity, now()?)?;
    a.position.position = position;
    Ok(())
}

/// Removes `liquidity` (0 only collects fees) with the fees earned.
pub fn remove_liquidity(ctx: Context<Liquidity>, liquidity: u128, min0: u128, min1: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Exit)?;
    let mut holder = Holder {
        user: &mut a.user,
        ledger: a.ledger.as_deref_mut().map(|l| &mut **l),
    };
    let mut position = a.position.position;
    if position.is_empty() {
        fail!(NoPosition);
    }
    pools::remove_liquidity(&mut a.pool, &mut position, &mut holder, liquidity, min0, min1)?;
    a.position.position = position;
    Ok(())
}

#[derive(Accounts)]
pub struct Swap<'info> {
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(seeds = [MARKET_SEED, &market.id.to_le_bytes()], bump = market.bump, constraint = market.id == pool.market_id)]
    pub market: Option<Box<Account<'info, Market>>>,
    #[account(mut, seeds = [POOL_SEED, &pool.id.to_le_bytes()], bump = pool.bump)]
    pub pool: Box<Account<'info, Pool>>,
    #[account(mut, seeds = [USER_SEED, owner.key().as_ref()], bump = user.bump)]
    pub user: Box<Account<'info, UserAccount>>,
    #[account(
        mut, has_one = owner, constraint = ledger.market_id == pool.market_id,
        seeds = [LEDGER_SEED, &ledger.market_id.to_le_bytes(), owner.key().as_ref()], bump = ledger.bump,
    )]
    pub ledger: Option<Box<Account<'info, Ledger>>>,
    pub owner: Signer<'info>,
}

pub fn swap(ctx: Context<Swap>, zero_for_one: bool, amount_in: u128, min_out: u128) -> Result<()> {
    let a = &mut *ctx.accounts;
    live(&a.config, PauseFlag::Trade)?;
    let mut set = PoolSet::new(vec![(**a.pool).clone()]);
    let id = a.pool.id;
    let mut holder = Holder {
        user: &mut a.user,
        ledger: a.ledger.as_deref_mut().map(|l| &mut **l),
    };
    let market = a.market.as_deref().map(|m| &**m);
    pools::swap_exact_in(&a.config, market, &mut set, &mut holder, id, zero_for_one, amount_in, min_out, now()?)?;
    a.pool.set_inner(set.pools.remove(0));
    Ok(())
}
