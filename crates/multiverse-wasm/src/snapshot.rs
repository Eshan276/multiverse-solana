//! A snapshot of every account the program owns, as the app fetches it with `getProgramAccounts`, indexed the
//! way the views look things up.

use std::collections::BTreeMap;

use anchor_lang::prelude::Pubkey;
use anchor_lang::{AccountDeserialize, Discriminator};
use multiverse::state::*;

#[derive(Default, Clone)]
pub struct Snapshot {
    pub now: u64,
    pub config: Option<Config>,
    pub events: BTreeMap<u64, Event>,
    pub markets: BTreeMap<u64, Market>,
    pub pools: BTreeMap<u64, Pool>,
    pub positions: BTreeMap<(u64, Pubkey), Position>,
    pub users: BTreeMap<Pubkey, UserAccount>,
    pub ledgers: BTreeMap<(u64, Pubkey), Ledger>,
    pub books: BTreeMap<(u64, u8), Book>,
    pub loans: BTreeMap<(u64, u8, Pubkey), Loan>,
    pub deposits: BTreeMap<(u64, u8, Pubkey), Deposit>,
    pub root_shares: BTreeMap<(u64, Pubkey), RootShare>,
    pub proposals: BTreeMap<u64, Proposal>,
    pub pledges: BTreeMap<(u64, Pubkey), Pledge>,
}

fn is<T: Discriminator>(data: &[u8]) -> bool {
    data.len() >= 8 && &data[..8] == T::DISCRIMINATOR
}

fn de<T: AccountDeserialize>(data: &[u8]) -> Option<T> {
    T::try_deserialize(&mut &data[..]).ok()
}

impl Snapshot {
    /// Adds one account's data; unknown kinds are ignored. Returns whether it was recognised.
    pub fn add(&mut self, data: &[u8]) -> bool {
        macro_rules! put {
            ($t:ty, $f:expr) => {
                if is::<$t>(data) {
                    if let Some(v) = de::<$t>(data) {
                        $f(self, v);
                        return true;
                    }
                    return false;
                }
            };
        }
        put!(Config, |s: &mut Self, v| s.config = Some(v));
        put!(Event, |s: &mut Self, v: Event| {
            s.events.insert(v.id, v);
        });
        put!(Market, |s: &mut Self, v: Market| {
            s.markets.insert(v.id, v);
        });
        put!(Pool, |s: &mut Self, v: Pool| {
            s.pools.insert(v.id, v);
        });
        put!(Position, |s: &mut Self, v: Position| {
            s.positions.insert((v.pool_id, v.owner), v);
        });
        put!(UserAccount, |s: &mut Self, v: UserAccount| {
            s.users.insert(v.owner, v);
        });
        put!(Ledger, |s: &mut Self, v: Ledger| {
            s.ledgers.insert((v.market_id, v.owner), v);
        });
        put!(Book, |s: &mut Self, v: Book| {
            s.books.insert((v.market_id, v.mask), v);
        });
        put!(Loan, |s: &mut Self, v: Loan| {
            s.loans.insert((v.market_id, v.tier, v.owner), v);
        });
        put!(Deposit, |s: &mut Self, v: Deposit| {
            s.deposits.insert((v.market_id, v.tier, v.owner), v);
        });
        put!(RootShare, |s: &mut Self, v: RootShare| {
            s.root_shares.insert((v.market_id, v.owner), v);
        });
        put!(Proposal, |s: &mut Self, v: Proposal| {
            s.proposals.insert(v.id, v);
        });
        put!(Pledge, |s: &mut Self, v: Pledge| {
            s.pledges.insert((v.proposal_id, v.owner), v);
        });
        false
    }

    pub fn ledger(&self, market: u64, owner: &Pubkey) -> Option<&Ledger> {
        self.ledgers.get(&(market, *owner))
    }

    /// What filled orders in book (market, mask) owe `owner` and `settle_orders` has not collected yet: (sol, usdc).
    pub fn owed(&self, market: u64, mask: u8, owner: &Pubkey) -> (u128, u128) {
        self.books.get(&(market, mask)).map_or((0, 0), |b| {
            b.orders
                .iter()
                .filter(|o| o.maker == *owner)
                .fold((0u128, 0u128), |(s, u), o| (s.saturating_add(o.owed_sol), u.saturating_add(o.owed_usdc)))
        })
    }

    /// A verse balance as the account sees it: the ledger plus what its filled orders owe it there (NEAR credited
    /// fills at once; here the account's next transaction in the market settles them first).
    pub fn verse_balance(&self, market: u64, owner: &Pubkey, asset: Asset, mask: u8) -> u128 {
        let held = self.ledger(market, owner).map_or(0, |l| l.balance(asset, mask));
        let (sol, usdc) = self.owed(market, mask, owner);
        held.saturating_add(if asset == Asset::Sol { sol } else { usdc })
    }

    pub fn real_balance(&self, owner: &Pubkey, asset: Asset) -> u128 {
        self.users.get(owner).map_or(0, |u| u.real[asset.index()])
    }
}
