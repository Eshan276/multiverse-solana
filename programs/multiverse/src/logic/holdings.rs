//! Balances. Verse tokens held by an account live in its `Ledger`; tokens held by pools, order escrow, collateral
//! and the vaults live in those records ("custody") and count toward supply all the same. Real balances inside the
//! program live in `UserAccount.real`.
//!
//! `Market.world_supply[asset][w]` is the supply of every verse token covering world `w`. It changes only on mint
//! and burn, which keeps invariant 1 checkable per world: in every possible world it equals the reserves.

use crate::error::{add, R};
use crate::fail;
use crate::masks;
use crate::state::{Asset, Ledger, Market, UserAccount, VerseEntry, VerseKey, LEDGER_CAPACITY};

impl Ledger {
    pub fn credit(&mut self, asset: Asset, mask: u8, amount: u128) -> R<()> {
        if amount == 0 {
            return Ok(());
        }
        match self
            .entries
            .iter_mut()
            .find(|e| e.asset == asset && e.mask == mask)
        {
            Some(e) => e.amount = add(e.amount, amount)?,
            None => {
                if self.entries.len() >= LEDGER_CAPACITY {
                    fail!(LedgerFull, "LedgerFull({LEDGER_CAPACITY})");
                }
                self.entries.push(VerseEntry {
                    asset,
                    mask,
                    amount,
                });
            }
        }
        Ok(())
    }

    pub fn debit(&mut self, asset: Asset, mask: u8, amount: u128) -> R<()> {
        if amount == 0 {
            return Ok(());
        }
        let balance = self.balance(asset, mask);
        if balance < amount {
            let key = VerseKey::new(self.market_id, asset, mask);
            fail!(
                InsufficientBalance,
                "InsufficientBalance({}, {}, {balance}, {amount})",
                self.owner,
                key.token_id()
            );
        }
        let i = self
            .entries
            .iter()
            .position(|e| e.asset == asset && e.mask == mask)
            .unwrap_or_default();
        if balance == amount {
            self.entries.swap_remove(i);
        } else {
            self.entries[i].amount = balance - amount;
        }
        Ok(())
    }
}

impl UserAccount {
    pub fn real_of(&self, asset: Asset) -> u128 {
        self.real[asset.index()]
    }

    pub fn real_credit(&mut self, asset: Asset, amount: u128) -> R<()> {
        let i = asset.index();
        self.real[i] = add(self.real[i], amount)?;
        Ok(())
    }

    pub fn real_debit(&mut self, asset: Asset, amount: u128) -> R<()> {
        let i = asset.index();
        let balance = self.real[i];
        if balance < amount {
            fail!(
                InsufficientBalance,
                "InsufficientBalance({}, {asset}, {balance}, {amount})",
                self.owner
            );
        }
        self.real[i] = balance - amount;
        Ok(())
    }
}

impl Market {
    /// Mint into custody: supply goes up, nobody's ledger changes.
    pub fn add_supply(&mut self, asset: Asset, mask: u8, amount: u128) -> R<()> {
        self.bump_supply(asset, mask, amount, true)
    }

    /// Burn from custody.
    pub fn sub_supply(&mut self, asset: Asset, mask: u8, amount: u128) -> R<()> {
        self.bump_supply(asset, mask, amount, false)
    }

    fn bump_supply(&mut self, asset: Asset, mask: u8, amount: u128, up: bool) -> R<()> {
        masks::check_mask(mask, self.root())?;
        if mask == self.root() {
            fail!(NoTokenForRoot);
        }
        let counts = &mut self.world_supply[asset.index()];
        for w in 0..self.world_count {
            if !masks::contains(mask, w) {
                continue;
            }
            let c = &mut counts[usize::from(w)];
            *c = if up {
                c.checked_add(amount)
            } else {
                c.checked_sub(amount)
            }
            .ok_or(crate::error::MvError::ArithmeticOverflow)?;
        }
        Ok(())
    }

    pub fn reserve(&self, asset: Asset) -> u128 {
        self.reserves[asset.index()]
    }

    pub fn reserve_add(&mut self, asset: Asset, amount: u128) -> R<()> {
        let i = asset.index();
        self.reserves[i] = add(self.reserves[i], amount)?;
        Ok(())
    }

    pub fn reserve_sub(&mut self, asset: Asset, amount: u128) -> R<()> {
        let i = asset.index();
        self.reserves[i] = crate::error::sub(self.reserves[i], amount)?;
        Ok(())
    }
}

/// Mint to an account's ledger.
pub fn mint(market: &mut Market, ledger: &mut Ledger, asset: Asset, mask: u8, amount: u128) -> R<()> {
    market.add_supply(asset, mask, amount)?;
    ledger.credit(asset, mask, amount)
}

/// Burn from an account's ledger.
pub fn burn(market: &mut Market, ledger: &mut Ledger, asset: Asset, mask: u8, amount: u128) -> R<()> {
    ledger.debit(asset, mask, amount)?;
    market.sub_supply(asset, mask, amount)
}
