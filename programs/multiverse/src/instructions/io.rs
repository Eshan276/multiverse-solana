//! Loading and storing program accounts passed as remaining accounts, the clock, pause checks and token moves.
//!
//! Remaining accounts are recognised by owner (this program) and discriminator; their contents can be trusted
//! because only this program writes accounts it owns, so a `Pool`'s `id` is the pool's id. Duplicates are
//! rejected. Only accounts the logic changed are written back, and those must be writable.

use anchor_lang::prelude::*;
use anchor_lang::{AccountDeserialize, AccountSerialize, Discriminator};
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::error::{Fail, MvError};
use crate::logic::orders::BookSet;
use crate::logic::pools::PoolSet;
use crate::state::{Asset, Book, Config, Market, PauseFlag, Pool, UserAccount, CONFIG_SEED};

pub fn now() -> Result<u64> {
    Ok(Clock::get()?.unix_timestamp.max(0) as u64)
}

pub fn live(config: &Config, flag: PauseFlag) -> Result<()> {
    if config.pause.is_paused(flag) {
        return Err(Fail::with(MvError::Paused, format!("Paused({})", flag.name())).into());
    }
    Ok(())
}

pub fn is<T: Discriminator>(ai: &AccountInfo) -> bool {
    ai.owner == &crate::ID
        && ai
            .try_borrow_data()
            .is_ok_and(|d| d.len() >= 8 && &d[..8] == T::DISCRIMINATOR)
}

pub fn load<T: AccountDeserialize + Discriminator>(ai: &AccountInfo) -> Result<T> {
    if ai.owner != &crate::ID {
        return Err(Fail::with(MvError::WrongAccount, format!("WrongAccount({})", ai.key)).into());
    }
    let data = ai.try_borrow_data()?;
    T::try_deserialize(&mut &data[..])
}

/// Kept out of line so each account's temporary gets its own stack frame.
#[inline(never)]
fn load_into<T: AccountDeserialize + Discriminator>(into: &mut Vec<T>, ai: &AccountInfo) -> Result<()> {
    into.push(load::<T>(ai)?);
    Ok(())
}

pub fn store<T: AccountSerialize>(ai: &AccountInfo, value: &T) -> Result<()> {
    if !ai.is_writable {
        return Err(Fail::with(MvError::WrongAccount, format!("NotWritable({})", ai.key)).into());
    }
    let mut data = ai.try_borrow_mut_data()?;
    let mut writer: &mut [u8] = &mut data[..];
    value.try_serialize(&mut writer)
}

/// The pools, books and markets among the remaining accounts.
pub struct Remaining<'a, 'info> {
    pub pools: PoolSet,
    pool_infos: Vec<&'a AccountInfo<'info>>,
    pub books: BookSet,
    book_infos: Vec<&'a AccountInfo<'info>>,
    pub markets: Vec<Market>,
    market_infos: Vec<&'a AccountInfo<'info>>,
}

impl<'a, 'info> Remaining<'a, 'info> {
    pub fn load(accounts: &'a [AccountInfo<'info>]) -> Result<Self> {
        Self::load_with(accounts, false)
    }

    /// With `with_markets`, markets among the accounts are loaded (and always written back) too.
    pub fn load_with(accounts: &'a [AccountInfo<'info>], with_markets: bool) -> Result<Self> {
        let mut seen: Vec<&Pubkey> = Vec::with_capacity(accounts.len());
        let (mut pools, mut pool_infos) = (Vec::new(), Vec::new());
        let (mut books, mut book_infos) = (Vec::new(), Vec::new());
        let (mut markets, mut market_infos) = (Vec::new(), Vec::new());
        for ai in accounts {
            if seen.contains(&ai.key) {
                return Err(Fail::with(MvError::WrongAccount, format!("Duplicate({})", ai.key)).into());
            }
            seen.push(ai.key);
            if is::<Pool>(ai) {
                load_into(&mut pools, ai)?;
                pool_infos.push(ai);
            } else if is::<Book>(ai) {
                load_into(&mut books, ai)?;
                book_infos.push(ai);
            } else if with_markets && is::<Market>(ai) {
                load_into(&mut markets, ai)?;
                market_infos.push(ai);
            }
        }
        Ok(Self {
            pools: PoolSet::new(pools),
            pool_infos,
            books: BookSet::new(books),
            book_infos,
            markets,
            market_infos,
        })
    }

    /// Writes back changed pools and books, and every market.
    pub fn store(&mut self) -> Result<()> {
        for (i, ai) in self.pool_infos.iter().enumerate() {
            if self.pools.dirty[i] {
                store(ai, &self.pools.pools[i])?;
            }
        }
        for (i, ai) in self.book_infos.iter().enumerate() {
            if self.books.dirty[i] {
                crate::logic::orders::compact(&mut self.books.books[i]);
                store(ai, &self.books.books[i])?;
            }
        }
        for (i, ai) in self.market_infos.iter().enumerate() {
            store(ai, &self.markets[i])?;
        }
        Ok(())
    }
}

/// Moves `raw` from a wallet token account into the vault.
pub fn pull<'info>(
    token_program: &Program<'info, Token>,
    from: &Account<'info, TokenAccount>,
    vault: &Account<'info, TokenAccount>,
    authority: &Signer<'info>,
    raw: u64,
) -> Result<()> {
    if raw == 0 {
        return Ok(());
    }
    token::transfer(
        CpiContext::new(
            token_program.key(),
            Transfer {
                from: from.to_account_info(),
                to: vault.to_account_info(),
                authority: authority.to_account_info(),
            },
        ),
        raw,
    )
}

/// Moves `raw` from the vault to a token account, signed by the Config PDA.
pub fn push<'info>(
    token_program: &Program<'info, Token>,
    config: &Account<'info, Config>,
    vault: &Account<'info, TokenAccount>,
    to: &Account<'info, TokenAccount>,
    raw: u64,
) -> Result<()> {
    if raw == 0 {
        return Ok(());
    }
    let bump = [config.bump];
    let seeds: &[&[u8]] = &[CONFIG_SEED, &bump];
    token::transfer(
        CpiContext::new_with_signer(
            token_program.key(),
            Transfer {
                from: vault.to_account_info(),
                to: to.to_account_info(),
                authority: config.to_account_info(),
            },
            &[seeds],
        ),
        raw,
    )
}

/// The asset of a token account's mint, checking the vault is the program's vault for it.
pub fn asset_of(config: &Config, mint: &Pubkey, vault: &Pubkey) -> Result<Asset> {
    let Some(asset) = config.asset_by_mint(mint) else {
        return Err(Fail::with(MvError::WrongMint, format!("WrongMint({mint})")).into());
    };
    if &config.asset(asset).vault != vault {
        return Err(Fail::with(MvError::WrongAccount, format!("WrongVault({vault})")).into());
    }
    Ok(asset)
}

/// Pays out everything of `asset` the user holds inside the program, in whole raw units.
pub fn sweep<'info>(
    token_program: &Program<'info, Token>,
    config: &Account<'info, Config>,
    vault: &Account<'info, TokenAccount>,
    to: &Account<'info, TokenAccount>,
    user: &mut UserAccount,
    asset: Asset,
    amount: Option<u128>,
) -> Result<u64> {
    let cfg = config.asset(asset);
    let want = amount.unwrap_or(user.real_of(asset));
    let (raw, _) = cfg.to_raw(want);
    let raw = u64::try_from(raw).map_err(|_| Fail::new(MvError::ArithmeticOverflow))?;
    user.real_debit(asset, cfg.to_internal(raw))?;
    push(token_program, config, vault, to, raw)?;
    Ok(raw)
}
