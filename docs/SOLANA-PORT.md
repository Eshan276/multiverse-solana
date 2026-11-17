# Porting Origami Verse from NEAR to Solana

This repository is the Solana version of Origami Verse (`multiverse-near`). The protocol, the maths and the screens
are the same; what changes is how state is stored, how tokens move, where views run and how outcomes and prices
reach the chain. This file is the map between the two.

## What maps to what

| NEAR | Solana |
|---|---|
| One contract account with `LookupMap`s | One Anchor program (`programs/multiverse`) with one PDA per record |
| wNEAR (NEP-141, 24 decimals) | tSOL, an SPL mint (9 decimals) with a faucet (`programs/faucet`) |
| USDC (NEP-141, 6 decimals) | tUSDC, an SPL mint (6 decimals) with the same faucet |
| `ft_transfer_call` + `msg` action, refunds of the unused part | `deposit` into `UserAccount.real`, the action on that balance, `withdraw` of the rest, in one transaction (the app's `translate.ts` composes them) |
| `ft_transfer` payouts and `on_payout` re-credit | Synchronous `transfer_checked` from the program vault; it cannot fail half-way |
| Internal real balances (deposits, dust, failed payouts) | `UserAccount.real`: every real token the account has in the program; `withdraw(asset, None)` pays it all out |
| NEP-245 verse tokens `{scenario}:{asset}:{mask}` | Entries in a per-market `Ledger` PDA, moved with `transfer_verse` |
| NEP-145 storage deposits | Rent, paid by whoever creates the account (`open_user`, a first ledger, a book) |
| 1 yoctoNEAR on value-moving calls | Signer checks |
| Function-call keys for the reporter | A `reporter` pubkey in `Config`, accepted only by `report_outcome`, `finalize` and `report_reference` |
| OutLayer (FRED guest, NEAR/USD guest) | The keeper's resolver reads FRED and reports with the reporter key; the SOL/USD reference also comes permissionlessly from a Pyth `PriceUpdateV2` account (`refresh_reference_pyth`) |
| On-chain views (`trade_view`, `borrow_view`, ...) | The same views in Rust, compiled to WASM (`crates/multiverse-wasm`), over a snapshot of the program's accounts |
| NEP-297 logs | Anchor events |
| Contract upgrade + `migrate` | Upgradeable program; fresh deployment, no v1 state to migrate |

## Units

Unchanged: every amount inside the program is an 18-decimal integer. tSOL (9 decimals) and tUSDC (6) are both at
most 18 decimals, so `to_internal` is an exact multiplication and `to_raw` floors, leaving the dust in
`UserAccount.real`. Prices are WAD-scaled USDC per SOL; fees are pips; time is whole seconds of `Clock::unix_timestamp`.

## Accounts

| Account | Seeds | Holds |
|---|---|---|
| `Config` | `["config"]` | owner, pending owner, guardian, reporter, the two assets, protocol params, pause flags, lending params, catalogue params, default tiers, default price config, the SOL/USD reference, counters, bookkeeping totals |
| vault | `["vault", mint]` | an SPL token account per asset, authority `Config`; every real token the program holds |
| `Event` | `["event", id]` | question, rule, outcome names, deadline, the proposal / dispute / final state, meta (source, category, proposer), the markets using it and its live proposals |
| `Market` | `["market", id]` | the scenario (events, worlds, `possible`, resolution count), the events with an open proposal, reserves, per-world supply, pool ids, the three lending tiers, price config, listing, Root LP vault, seed vault |
| `Pool` | `["pool", id]` | kind (world / odds / spot), the constant-product state, swap flow, TWAP ring, and the positions of the Root LP and the seed vault |
| `Position` | `["position", pool, owner]` | one account's own liquidity in one pool |
| `UserAccount` | `["user", owner]` | internal real balances, open order count, live proposal and pledge counts |
| `Ledger` | `["ledger", market, owner]` | the account's verse tokens in that market |
| `Book` | `["book", market, mask]` | the open orders on one verse, with what each filled order owes its maker |
| `Loan` | `["loan", market, tier, owner]` | borrow shares and up to 20 collateral pieces |
| `Deposit` | `["deposit", market, tier, owner]` | supply shares and principal in one tier |
| `RootShare` | `["root", market, owner]` | Root LP shares |

### Differences forced by the account model

- **Order fills credit the maker later.** A taker cannot be asked to pass every maker's ledger, so a fill adds to the
  order's `owed` and the maker collects it with `settle_orders`. The views count owed fills as held, and the app
  settles them (`owed_orders`) at the start of the maker's next transaction in that market. Escrow and fill maths are unchanged.
- **Halting.** `report_outcome`, `dispute` and `finalize` take the event's markets as remaining accounts and keep
  `Market.halted_events` in step, so trades never need the event accounts.
- **Proposals open by crank.** A NEAR pledge that reached the goal scheduled the opening itself. Here anyone opens a
  ready proposal: `open_market_proposal` (or `open_event_proposal`, which also creates the event) creates the market,
  books the pledges into it and plans the pools; `open_pools` then creates one pool per call, and the last call lists
  the market and returns the proposer's bond and unused reserve. The app sends these as a few transactions in order.
  Each step's rent is paid back from the proposal's reserve, so opening costs the opener only fees.
- **Proposal state.** `Proposal` `["proposal", id]` holds its bond and reserve as lamports; `Pledge`
  `["pledge", id, owner]`; and an index PDA per event set (`["set", ids]`) or question (`["question", sha256]`) keeps
  one live proposal per market. Status changes lazily: `settle_proposal` (anyone) applies an expiry or a void and
  frees the index; the app settles ended proposals that block an action at the start of its transaction.
- **Not ported from the catalogue:** eviction and slot outranking (a full board refuses with `TooManyProposals`) and
  the storage fund. Forfeited bonds stay in the config account.
- **Big transactions.** A market can name an address lookup table (`set_lookup_table`); the app sends legacy
  transactions and, when account setup and the action do not fit together, sends the setup first.

## Views

`crates/multiverse-wasm` loads a snapshot (every program account, decoded with the program's own types) and answers
the NEAR view methods with the same JSON, so the app's decode layer stays as it was. Quotes run the program's own
swap and fill code on a copy of the state, so a quote equals execution as on NEAR.

The app loads the engine in the browser (`ui/src/chain/solana/rpc.ts`): one `getProgramAccounts` per snapshot,
dropped after each transaction.
