# Origami Verse on Solana

Hold SOL in the futures you like and dollars in the futures you fear, and borrow real USDC against all of it at
once. A market combines one to three real events; every way they can turn out is a **world**. You split SOL or USDC
into one copy per world, trade each world on its own pool or order book, and lenders count only your **worst world**.

**Live on devnet:** https://origami-verse-solana.vercel.app (connect Phantom or Solflare on devnet, then press
**Get test tokens** in the wallet menu).

This repository is the Solana port of the NEAR version (`multiverse-near`). The protocol, the maths and the screens
are the same; [docs/SOLANA-PORT.md](docs/SOLANA-PORT.md) maps one onto the other. It runs on a local validator or
devnet with test tokens. It is not audited and nothing in it is real money.

## Layout

| Path | What |
|---|---|
| `programs/multiverse` | The Anchor program: events, markets, verse tokens, pools, order books, the router, lending, the Root LP, the oracle, pauses |
| `programs/faucet` | Holds the mint authority of the test SOL and USDC mints and mints up to a cap per call to anyone |
| `crates/multiverse-math` | The protocol maths (AMM, TWAP, lending, seeding), shared by the program and the view engine |
| `crates/multiverse-wasm` | The view engine: the NEAR view methods (`trade_view`, `borrow_view`, `list_markets`, ...) in Rust over a snapshot of the program's accounts, compiled to WASM for Node and the browser |
| `sdk` | `@multiverse/sdk`: PDAs, units, the compute budget, every instruction builder (`Mv`), account snapshots |
| `scripts` | Localnet, provisioning, the demo seed, the demo loans, the keeper and the resolver |
| `ui` | The app (Next.js): the NEAR app's screens on the Solana wallet adapter |
| `deployments` | `<network>.json` written by provisioning (gitignored), persona keys, demo outcomes |

## Requirements

Rust 1.98.1 (`rust-toolchain.toml`), Agave / Solana CLI 4.1, Anchor CLI 1.2, wasm-pack 0.13, Node 22 or newer and
pnpm 10.

## Run it locally

```sh
pnpm install
pnpm build:program          # anchor build: target/deploy/*.so and the IDLs
pnpm sync-idl               # copy the IDLs and types into sdk/src/idl
pnpm build:wasm             # the view engine for scripts (pkg-node) and the app (ui/src/wasm, ui/public/wasm)

pnpm -C scripts localnet    # a fresh validator with both programs; leave it running
pnpm -C scripts provision   # mints, faucets, initialize, the reporter; writes deployments/localnet.json
pnpm -C scripts seed        # events, markets, pools, Bob's supply, Ravi's bid, the demo loans
pnpm -C ui dev              # http://localhost:5173
```

In the app, connect a wallet (on localnet the list offers a **Burner Wallet**), fund it with
`solana airdrop 10 <address> --url localhost`, then press **Get test tokens** in the wallet menu.

On localnet the seed lets the world pools price loans after a minute (`--min-age 60`) instead of the default half
hour, so it opens the guide's two demo loans right away. Elsewhere, run `pnpm -C scripts seed-loans` once the pools
are old enough. With `--min-age` the seed also shortens the TWAP window to two minutes, so the anchor market prices
proposals soon after seeding. The Fed event (`/propose/?kind=market&events=2`) has no market of its own and is the
quickest one to propose. Restart `pnpm -C ui dev` after provisioning: the app reads the mint ids when it starts.

The localnet Burner Wallet keeps its key in the browser's local storage, so a reload keeps the same funded wallet.

Other scripts:

```sh
pnpm -C scripts keeper --once                # finalize answers past their dispute window, refresh Pyth, list unhealthy loans
pnpm -C scripts resolver --target team       # report the demo outcomes (deployments/demo-outcomes.json)
pnpm -C scripts resolver --target fomc       # report the past Fed meeting from FRED; --finalize waits and finalizes
```

## Devnet

Deploy the programs with `anchor deploy --provider.cluster devnet`, then run the scripts with
`SOLANA_NETWORK=devnet` (and `RPC_URL` for your own endpoint). Provisioning funds the reporter from the owner key
(`KEYPAIR`, else `~/.config/solana/id.json`). Build the app for it with `NEXT_PUBLIC_NETWORK=devnet`
(`pnpm -C ui dev:devnet`).

## Tests

```sh
cargo test -p multiverse-math        # the maths
cargo test -p multiverse             # the program in LiteSVM (needs pnpm build:program first)
cargo test -p multiverse-wasm        # the views against accounts the real program wrote
pnpm -r typecheck
pnpm -r test                         # sdk, scripts and the app's unit tests
```

## How the app talks to the chain

The app keeps the NEAR app's transaction shape (`ui/src/chain/solana/tx.ts`), and
`ui/src/chain/solana/translate.ts` turns each one into program instructions. A token transfer becomes `deposit` plus
the action on the internal balance. Anything that pays out ends with `withdraw` back to the wallet. Accounts the action
needs (the user record, a ledger, a loan, token accounts) are opened first, and fills owed from the order book are
settled first. It is all one transaction, or two when it does not fit.

Views run in the browser: `ui/src/chain/solana/rpc.ts` loads every program account with one `getProgramAccounts`
into the WASM engine and asks it the same view methods the NEAR contract answered.

## Not ported

- **Parts of the proposal catalogue.** Proposing, pledging, review, opening and seed shares work as on NEAR, with
  three differences: a pledge that reaches the goal does not open the market by itself (anyone presses **Open the
  market**, which runs as a few transactions); a full board refuses a new proposal instead of evicting the weakest;
  and there is no storage fund (each proposal's reserve pays the rent of what its opening creates).
- **OutLayer.** Outcomes come from the reporter key (`pnpm -C scripts resolver`) or the owner; the SOL/USD reference
  from the reporter or a Pyth price account.
- The NEAR staging, release and end-to-end tooling.
