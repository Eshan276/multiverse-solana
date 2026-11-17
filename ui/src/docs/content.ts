// The guide, as data: /docs/ renders it (views/Docs.tsx) and docs-md.test.ts writes the same words to public/docs.md
// and public/llms.txt, so the page and the Markdown copy cannot drift apart. Text uses three inline marks only:
// **bold**, `code` and [label](href). Every protocol number below is the program's own (programs/multiverse/src)
// or a view of the seeded demo (scripts/seed-demo.ts); the page also reads the live ones from the chain ("live").
import { BRAND } from '../chain/brand'
import { links } from '../config'

export type Block =
  | { type: 'p'; text: string }
  | { type: 'list'; items: string[]; ordered?: boolean }
  | { type: 'table'; head: string[]; rows: string[][] }
  | { type: 'code'; text: string }
  | { type: 'terms'; items: [string, string][] }
  | { type: 'note'; text: string }
  | { type: 'h3'; text: string }
  /** A part of the page read from the chain when it opens. The Markdown copy prints `md` in its place. */
  | { type: 'live'; widget: LiveWidget; md: string }
  /** A drawn figure on the web page; the Markdown copy prints `md` in its place. */
  | { type: 'figure'; figure: 'worlds'; md: string }

export type LiveWidget = 'loans' | 'tiers' | 'config' | 'txs' | 'accounts'
export type DocSection = { id: string; title: string; toc: string; blocks: Block[] }
export type DocIds = { contract: string; sol: string; usdc: string; accounts?: Record<string, string> }

/** The deployment's other keys, from deployments/<network>.json (the owner and the demo personas). */
export function accountsOf(ids: DocIds) {
  const named = ids.accounts ?? {}
  return {
    ...ids,
    owner: named.owner || 'the owner key',
    reporter: named.reporter || 'the reporter key',
    persona: (name: string) => named[name] || name,
  }
}

export const SITE_URL = 'http://localhost:5173'
export const README_URL = 'README.md'
/** A site path or a full URL, absolute either way (for the Markdown copies). */
export const absoluteUrl = (u: string): string => (u.startsWith('/') ? `${SITE_URL}${u}` : u)
export const WHITEPAPER_URL = absoluteUrl(links.whitepaper)

export const DOCS_TITLE = 'How it works'
export const DOCS_LEDE = `The complete guide to ${BRAND.name}: what it is, how every part works, what each number means and how to use each screen. If you read only this page, you should understand all of it.`

const p = (text: string): Block => ({ type: 'p', text })
const ul = (...items: string[]): Block => ({ type: 'list', items })
const ol = (...items: string[]): Block => ({ type: 'list', items, ordered: true })
const h3 = (text: string): Block => ({ type: 'h3', text })
const note = (text: string): Block => ({ type: 'note', text })
const table = (head: string[], ...rows: string[][]): Block => ({ type: 'table', head, rows })
const code = (text: string): Block => ({ type: 'code', text })

export function docsSections(ids: DocIds): DocSection[] {
  const a = accountsOf(ids)
  const N = BRAND.name
  return [
    {
      id: 'start',
      toc: 'Start here',
      title: `What ${N} is`,
      blocks: [
        p(`${N} lets you hold SOL in the futures you like and dollars in the futures you fear, and borrow real USDC against all of it at once. You pick one to three real events, like “Will the Fed cut in December?”. Every way those events can turn out is a **world**. Your money is split into one copy per world, and you decide, world by world, what to hold. A lender then looks only at your **worst world** and lends you real USDC against it.`),
        p('Why this matters: in normal DeFi you can only say “sell if SOL hits $5”. You cannot say “sell if Alpenglow is delayed”. A prediction market lets you bet on one event, but the money is stuck until the answer comes, and a bet that pays nothing in some future gets no credit from lenders. Here, a position that is safe in every world is worth something today, so you can borrow against it.'),
        p(`${N} runs on Solana as one program (\`${a.contract}\`) with test SOL and test USDC, on a local validator or devnet. Nothing on it is real money.`),
        h3('The idea in five lines'),
        ol(
          '**Split**: 1 SOL becomes one “SOL-if-world” token in every world. Together they are always worth exactly 1 SOL.',
          '**Trade inside a world**: each world has its own SOL/USDC pool, so you can sell SOL only in the worlds you fear.',
          '**Borrow**: lenders value your collateral in every world and count only the lowest value.',
          '**Resolve**: when an event is answered from its public source, the worlds that did not happen die.',
          '**Redeem**: when one world is left, its tokens turn back into real SOL or USDC, one for one.',
        ),
        note(`${BRAND.credit.text}.`),
      ],
    },
    {
      id: 'example',
      toc: 'A worked example',
      title: 'A worked example',
      blocks: [
        p('The main market on the site asks two questions: **Will Alpenglow ship on Solana mainnet by 31 March 2027?** (SHIPS or DELAYED) and **Will the Fed cut at its 8–9 December 2026 meeting?** (CUTS or HOLDS). Two yes-or-no questions give four worlds: Ships & cuts, Delayed & cuts, Ships & holds, Delayed & holds.'),
        p('Say you hold 100 SOL and you worry that Alpenglow gets delayed. Here is what you do:'),
        ol(
          '**Split** 100 SOL. You now hold 100 SOL-if-world tokens in each of the four worlds.',
          '**Sell** the SOL in the two “Delayed” worlds for USDC in those worlds. You keep SOL in the two “Ships” worlds.',
          'Now, if Alpenglow ships, you still have your 100 SOL. If it is delayed, you hold dollars instead, so a SOL crash after a delay does not hurt you.',
          '**Borrow** real USDC against this mix. The lender checks all four worlds and lends against the weakest one.',
        ),
        p('The demo seed opens the pools at $185 for SOL in Ships & cuts, $165 in Ships & holds, $150 in Delayed & cuts and $125 in Delayed & holds (the `world_prices` of `list_markets`; trading moves them). The market thinks SOL is worth less if Alpenglow is delayed. Selling 100 SOL in Delayed & holds at $125 gives you about 12,500 USDC that exists only in that world, before the pool fee and price impact.'),
        p('The page below shows two real loans on this market, read from the chain as you open it: one backed by plain SOL, one hedged like the example above.'),
        { type: 'live', widget: 'loans', md: '(On the web page: two live loans on market 1, Carl with plain SOL and Alice hedged, drawn as bars per world with their health factors. \`pnpm -C scripts seed-loans\` opens them.)' },
      ],
    },
    {
      id: 'worlds',
      toc: 'Events and worlds',
      title: 'Events, outcomes and worlds',
      blocks: [
        p('An **event** is one real question with exactly two **outcomes**, a deadline, a written **rule** that says how it is decided, and a public **source** (for example FRED for Fed decisions, or the Agave release notes for a Solana upgrade). The rule is stored on chain with the event.'),
        p('A **market** (the program calls it a scenario) combines one, two or three events. Every combination of their outcomes is a **world**. One event gives 2 worlds, two events give 4, three give 8. The program allows at most 3 events and 8 worlds per market (`max_events`, `max_worlds` in `get_app_config`).'),
        p('Worlds are numbered from 0 by a simple rule: world = (outcome of event A) + 2 × (outcome of event B) + 4 × (outcome of event C), where the first outcome counts as 0 and the second as 1. In the Alpenglow × Fed market:'),
        table(['World', 'Alpenglow', 'Fed', 'Number'], ['Ships & cuts', 'SHIPS (0)', 'CUTS (0)', '0'], ['Delayed & cuts', 'DELAYED (1)', 'CUTS (0)', '1'], ['Ships & holds', 'SHIPS (0)', 'HOLDS (1)', '2'], ['Delayed & holds', 'DELAYED (1)', 'HOLDS (1)', '3']),
        p('A **mask** is a set of worlds written as bits: bit w is on when world w is in the set. Mask 1 (binary 0001) is world 0 alone. Mask 14 (binary 1110) is every world except world 0. Mask 15 (1111) is all four worlds, which is the same thing as the real asset.'),
        { type: 'figure', figure: 'worlds', md: '| | Fed cuts | Fed holds |\n|---|---|---|\n| Ships | Ships & cuts (world 0) | **Ships & holds (world 2)** |\n| Delayed | **Delayed & cuts (world 1)** | **Delayed & holds (world 3)** |\n\nThe bold L-shape, every world but Ships & cuts, is mask 14 (0b1110); all four together are the root, mask 15, which is the real asset itself.' },
        p('Exactly one world will come true. When an event is answered, every world that disagrees with the answer becomes **dead** (impossible). Events can be answered in any order.'),
      ],
    },
    {
      id: 'verses',
      toc: 'Verse tokens',
      title: 'Verse tokens: split, merge, redeem',
      blocks: [
        p('A **verse token** is one asset (SOL or USDC) on one mask of one market. “SOL-if-world-2” pays 1 SOL if world 2 comes true and nothing otherwise. Verse tokens live inside the program: your balances in one market sit in your ledger account for that market (a PDA), named `{market}:{asset}:{mask}`, for example `1:sol:14`, with 18 decimals.'),
        h3('Split'),
        p('**Splitting** puts real SOL or USDC into the program and gives you the same amount in every world still possible. 10 SOL in a 4-world market becomes 10 SOL-if-0, 10 SOL-if-1, 10 SOL-if-2 and 10 SOL-if-3.'),
        p('**Why 1 SOL equals one token in every world:** exactly one world will happen. If you hold one token in every world, you are sure to hold 1 SOL in whichever world comes true. So the full set is worth exactly 1 SOL, no more and no less. This is also why splitting is free of price risk.'),
        h3('Merge'),
        p('**Merging** is the reverse. If you hold the same amount in every world still possible, you can turn it back into real tokens at any time, before or after any answer.'),
        h3('Redeem'),
        p('When the answers leave only one possible world, that world’s tokens **redeem** one for one into real SOL or USDC. Tokens of dead worlds are worth nothing. You can also redeem a token whose mask covers every world still possible (it is then “collapsed”: certain to pay).'),
        h3('The backing rule'),
        p('In every possible world, for each asset, what all verse tokens pay in that world adds up to exactly what the program holds for the market. This is the protocol’s central invariant. Anyone can read the market’s reserves and per-world supply with the `world_supply` view, the program’s tests check it after their actions, and the **Checks** tab of a market page shows it while you hold a position there. It means the program can always pay every winner in full.'),
      ],
    },
    {
      id: 'prices',
      toc: 'Prices are chances',
      title: 'Prices are chances',
      blocks: [
        p('A USDC-if-world token pays $1 only if that world happens. If the market thinks the world has a 30% chance, the token trades near $0.30. So the price of a world’s dollar is the market’s **chance** for that world, and the chances of all possible worlds add up to 100%.'),
        p('In the same way, SOL inside one world has its own price in dollars of that world. The market’s overall SOL price (the **implied spot**) is the chance-weighted average of the world prices: add up chance × SOL price over all worlds. The seeded Alpenglow × Fed market opens near $152 (`implied_spot`).'),
        p('These two kinds of prices answer two different questions: “how likely is this world?” (odds pools) and “what is SOL worth if this world happens?” (world pools).'),
      ],
    },
    {
      id: 'pools',
      toc: 'World pools and odds pools',
      title: 'World pools and odds pools',
      blocks: [
        p('A **pool** is an automatic market maker: it holds two tokens and quotes a price from how much of each it holds. Anyone can swap with it at any time. Each market has two kinds:'),
        ul(
          '**World pools**: one per world, trading SOL-if-world against USDC-if-world. They set SOL’s price inside each world. Lending reads these.',
          '**Odds pools**: they trade the dollar of one outcome against the dollar of the other (for example USDC-if-SHIPS against USDC-if-DELAYED). They set each outcome’s chance.',
        ),
        p('The Alpenglow × Fed market has 7 pools (`pool_count`), four of them world pools. A new combination of events opens with chances that treat its events as independent (it multiplies each event’s chance); trading corrects that over time.'),
        p('**Fees.** Each swap pays a pool fee of 0.3% (`fee_base_pips` 3000), which rises toward 1.5% (`fee_cap_pips` 15000) when the pool’s last 8 swaps went mostly one way.'),
        p('**Average prices.** Each pool keeps a time-weighted average price (TWAP) over 30 minutes (`twap_window_sec` 1800). Lending uses this average, not the last trade, so one large trade cannot fake a price.'),
        p('**When pools stop.** A pool stops trading from the moment an answer to one of its market’s events is proposed until that answer is finalized (see Resolution), and for good once its world is dead.'),
        { type: 'live', widget: 'config', md: '(On the web page: the live TWAP window, pool fees, dispute window, minimum loan and price-check settings, read from `get_app_config` and `price_check`.)' },
      ],
    },
    {
      id: 'orderbook',
      toc: 'The order book',
      title: 'The order book',
      blocks: [
        p('Next to the pools, each world has an **order book**: a list of standing offers from people.'),
        ul(
          'A **bid** is an offer to buy SOL-if-world at a price you set, paid in USDC-if-world. You lock that USDC-if-world when you post it.',
          'An **ask** is an offer to sell SOL-if-world at a price you set. You lock that SOL-if-world when you post it.',
          'A **fill** happens when someone takes your offer, fully or in part. You receive the other token in that world.',
          '**Cancel** takes back whatever part of your order has not been filled. Orders also carry an expiry time.',
          'An order fills only until the next answer: once any event of the market is answered, older orders can no longer fill, and you cancel them to get your tokens back.',
        ),
        p('Limits from the program: an order must be at least 0.001 SOL (`MIN_ORDER_AMOUNT`) and worth at least 0.0001 USDC, one account can have at most 64 open orders (`MAX_OPEN_ORDERS_PER_MAKER`), and one trade fills at most 20 orders (16 in an 8-world market; `max_trade_fills`, `max_trade_fills_8w`).'),
        h3('Pool or order book?'),
        ul(
          'Use the **pool** when you want it done now. You pay the fee and the price moves against you as you trade more.',
          'Use the **order book** when you want a set price and can wait, or when the pool is thin and a large trade would move it a lot.',
          'You do not have to choose: on the **Order book** page, a trade first fills the best orders (up to five per transaction there), then swaps the rest in the pool, or leaves the rest as your own limit order, all in one transaction.',
        ),
        p('Every trade carries a minimum you will accept (`min_out`). The site sets it to the quote less 0.5% on the pool part, so if the price moves more than that before your transaction lands, the trade is refused and nothing moves.'),
      ],
    },
    {
      id: 'hedging',
      toc: 'Hedging',
      title: 'Hedging',
      blocks: [
        p('**Hedging** means removing a risk you do not want. In this market, the risk is “SOL falls in the worlds where things go badly”.'),
        p('The **Hedge** tab of a market does it in one transaction: it takes SOL from your wallet, splits it into every world, and sells the SOL in the worlds you pick for USDC in those worlds. You keep SOL in the rest.'),
        p('Example: you hold 100 SOL and pick Delayed & cuts and Delayed & holds. After the hedge you hold 100 SOL-if-Ships & cuts, 100 SOL-if-Ships & holds, and the USDC the pools paid in the two Delayed worlds. If Alpenglow ships, you have your SOL. If it is delayed, you have dollars.'),
        p('Turn on **Keep the result as loan collateral** and the result goes straight into a loan position in the tier you choose, ready to borrow against. The Borrow page offers the same as **Sell SOL into collateral**; the program action is `conditional_sell` with `to_lending: true` and a `tier`.'),
        p('A hedge has a cost: the pool fee, the price impact, and the upside you give up in the worlds where you sold.'),
      ],
    },
    {
      id: 'lending',
      toc: 'Lending',
      title: 'Lending: lenders and borrowers',
      blocks: [
        p('Lending happens on markets marked lendable (today: market 1, Alpenglow × Fed). There are two sides:'),
        ul(
          '**Lenders** supply real USDC to a tier of a market. They earn interest from borrowers. They can withdraw whatever is not lent out at that moment.',
          '**Borrowers** post collateral (verse tokens and real SOL or USDC) in one tier and borrow real USDC from that tier. A loan is owed the same in every world.',
        ),
        p('The USDC you borrow is real. It leaves the program into your wallet and you can use it anywhere.'),
        p('The smallest loan is 100 USDC (`min_loan`). One loan can hold at most 20 different collateral pieces (`max_collateral_pieces`).'),
      ],
    },
    {
      id: 'worst-world',
      toc: 'Worst-world value',
      title: 'Worst-world valuation',
      blocks: [
        p('A lender values your collateral separately in each world that is still possible:'),
        ul(
          'SOL-if-world counts at SOL’s price in that world, where it pays, and zero in every other world.',
          'USDC-if-world counts in full where it pays, and zero elsewhere.',
          'Real SOL counts in every world, at each world’s SOL price. Real USDC counts in full in every world.',
        ),
        p('Then it takes the **lowest** of those values. That is your worst world.'),
        p('**Why the worst world?** Your debt is the same in every world, and only one world will come true. The lender does not know which. The only number that is safe whichever world happens is the minimum. If the lender counted an average, a world where your collateral is worth little could come true and leave a loss.'),
        p('**Why answers cannot create bad debt.** When an event is answered, worlds disappear from the list. The minimum over fewer worlds can only be the same or higher. So resolution can only raise your health, never lower it, in any order of answers.'),
        p('This is why hedging helps you borrow more. Plain SOL is weakest wherever SOL is cheapest, and it falls in every world when SOL falls. Dollars in the worlds you fear do not fall with SOL, so your worst world stays higher.'),
        p('For new loans, each world’s SOL is valued at the lower of its live pool price and its 30-minute average. A world without a trusted price (pool too young or too thin) counts zero toward new loans. For the anchor market, a world pool needs to be 30 minutes old (`min_age_sec` 1800) and hold 50,000 USDC of depth (`min_depth`), per `get_market_price_config`.'),
      ],
    },
    {
      id: 'tiers',
      toc: 'Safe, Normal, Bold',
      title: 'Tiers: Safe, Normal and Bold',
      blocks: [
        p('A lendable market has three **tiers**. Each tier is its own pool of lenders with its own limits and rates. A loan lives in one tier. Lenders pick the risk they want; borrowers pick how much they want to borrow.'),
        p('**Borrow up to** is the largest loan as a share of your worst world. **Liquidated at** is the line where your loan can be liquidated. The gap between them (10 points) means a loan that was just opened cannot be liquidated in the same moment. **Bonus** is the extra a liquidator receives.'),
        table(
          ['Tier', 'Borrow up to', 'Liquidated at', 'Bonus', 'Rate at 0% use', 'Rate at 80% use', 'Rate at 100% use'],
          ['Safe', '50%', '60%', '5%', '1%', '5%', '50%'],
          ['Normal', '60%', '70%', '6%', '2%', '8%', '60%'],
          ['Bold', '70%', '80%', '8%', '3%', '12%', '75%'],
        ),
        p('Rates are yearly borrow rates (APR) and follow **utilization**, the share of a tier’s USDC that is lent out. Below 80% use (the “kink”, `rate_kink`) the rate climbs gently from the base; above it, it climbs steeply. No new loan can push a tier past 90% use (`max_utilization`), so lenders can usually withdraw. These are the program’s compiled defaults (`TierState::builtin`) and the values the staging tiers hold (`lending_tiers`).'),
        p('**Lenders earn** the borrow rate on the part that is lent out, less 10% (`reserve_factor`), which goes to the tier’s insurance fund.'),
        { type: 'live', widget: 'tiers', md: '(On the web page: the three tiers of market 1 read live from `lending_tiers`, with the current borrow and supply rates at today’s use.)' },
      ],
    },
    {
      id: 'health',
      toc: 'Health and interest',
      title: 'Health factor, interest, borrow, repay',
      blocks: [
        p('The **health factor** tells you how safe a loan is: health = worst-world value × the tier’s liquidation line ÷ debt. At 1 or above the loan is safe. Below 1, anyone can liquidate part of it.'),
        p('Example in the Normal tier (liquidated at 70%): your worst world is worth 1,000 USDC and you owe 500 USDC. Health = 1,000 × 0.70 ÷ 500 = 1.40. If SOL falls and your worst world drops to 700 USDC, health = 700 × 0.70 ÷ 500 = 0.98, and the loan can be liquidated.'),
        p('The most you can borrow is worst-world value × the borrow line (60% in Normal), minus what you already owe: 1,000 × 0.60 = 600 USDC in the example.'),
        p('**Interest** accrues every second on what you owe, at the tier’s current rate. Your debt grows slowly over time; the page shows the current rate.'),
        p('**Repay** any amount at any time, as long as what is left is either nothing or at least the 100 USDC minimum loan. “Repay all” sends slightly more than your debt (debt × 1.001, capped by your wallet) and the program refunds the rest. Repaying is never paused.'),
        p('**Add collateral** at any time to raise your health. Adding collateral is never paused. **Take back** collateral while the loan stays healthy enough.'),
        p('**Closing after resolution.** Once an event of the market is answered, one transaction on the **Resolve** page (**Close … and redeem**) repays the loan with USDC from your wallet, takes back all your collateral, turns every piece that is now certain to pay into real SOL or USDC, and sends it to your wallet. Pieces of worlds still open stay yours as tokens.'),
      ],
    },
    {
      id: 'liquidation',
      toc: 'Liquidation',
      title: 'Liquidation, insurance and bad debt',
      blocks: [
        p('**Liquidation** protects lenders. When a loan’s health falls below 1, anyone (a person or a bot) can repay part of the debt with their own USDC and take collateral in return, plus the tier’s bonus.'),
        ul(
          '**How much:** normally up to half of the debt per liquidation (`close_factor` 0.5). The whole loan can be repaid when health is below 0.9 (`full_liquidation_hf`) or the debt is under 200 USDC (`small_loan`).',
          '**What the liquidator gets:** the same fraction of every collateral piece, plus the bonus (5%, 6% or 8% by tier). Cutting every piece by the same fraction keeps the worst world the worst.',
          '**Tokens or cash:** the liquidator can receive the world tokens themselves, or ask the program to sell them for USDC in the same transaction (“Cash (USDC)”), with a minimum they will accept.',
          '**When it waits:** liquidation is held back from the moment an answer is proposed until it is finalized, while a world’s pool is too young or thin to price, while the `liquidate` flag is paused (and for a grace period after it is unpaused: 1,800 seconds by default), and when a fresh outside SOL price is more than 10% above the pools’ price (the guard, below).',
        ),
        p('The **At-risk loans** page lists every loan below a health you choose and lets you liquidate from there. The keeper bot (below) also liquidates on its own.'),
        h3('Insurance and bad debt'),
        p('Each tier has an **insurance fund**. It fills from 10% of all interest and from donations (the **Insure** tab on the Lend page; donations cannot be taken back).'),
        p('**Bad debt** is debt left after a loan has no collateral worth anything. It is written off at once: by the liquidation that takes the last collateral, or by anyone with `write_off_bad_debt` (the **Write off** button on the At-risk page) for a loan whose collateral is worth nothing in every possible world. The tier’s insurance fund pays first. Only what insurance cannot cover is shared by the tier’s lenders (their supply is written down). Each tier’s totals are public: `bad_debt_covered` and `bad_debt_socialized` in `lending_tiers`.'),
      ],
    },
    {
      id: 'reference',
      toc: 'Outside SOL/USD check',
      title: 'The outside SOL/USD check',
      blocks: [
        p('The world pools could, in theory, drift away from the real SOL price. So the owner can turn on, per market, a check against an outside **reference price** for SOL/USD (`set_market_price_config` with `reference: true`). The program compares the price its pools imply (from their 30-minute averages) with that reference.'),
        p('The reference comes from one of two places (`set_reference_config`): the **reporter** key posts it with `report_reference` (the keeper does this), or anyone calls `refresh_reference_pyth`, which reads a Pyth SOL/USD price account the config names. A price must be posted within `max_result_delay_sec` of being observed, be newer than the stored one and lie between `min_price` and `max_price`; a Pyth price must also have a confidence band under `max_spread_bps`.'),
        ul(
          '**Too far apart:** if the pools’ price and the reference differ by more than 10% (`max_deviation`), new borrowing pauses for that market.',
          '**Pools too high:** if the pools imply a higher price than the reference, collateral counts at the lower, outside level for new loans.',
          '**Pools too low:** if a fresh reference (at most `liquidation_max_age_sec` old) is more than 10% above the pools’ price, liquidation waits, so nobody is liquidated on a crashed pool. Otherwise the reference can lower liquidation prices by at most 20% (`max_haircut`).',
          '**Stale price:** if the reference is older than `borrow_max_age_sec`, new borrowing pauses. Repaying, adding collateral and leaving never pause.',
        ),
        p('The local demo leaves the check off (`get_reference_config` is empty), so lending reads the pools alone.'),
      ],
    },
    {
      id: 'resolution',
      toc: 'Resolution',
      title: 'Resolution: how answers are decided',
      blocks: [
        p('Every event has a written rule and a public source. An answer reaches the program in one of two ways:'),
        ul(
          `**The reporter** (\`${a.reporter}\`) proposes an outcome with its evidence (\`report_outcome\`). \`pnpm -C scripts resolver\` does this from \`deployments/demo-outcomes.json\`, or from FRED for a Fed question.`,
          '**The owner** resolves directly (`admin_resolve`), for emergencies.',
        ),
        p('A proposed answer then sits in a **dispute window** (`dispute_window_sec`, 600 seconds by default). During it, the owner can dispute it (cancel it, so a new answer can be proposed). After it, anyone can **finalize** the answer (`finalize`), which makes it permanent. Then the losing worlds die. From the moment an answer is proposed until it is finalized, every market on that event pauses its pool swaps, order fills, new borrowing and liquidations; repaying, adding collateral and posting or cancelling orders still work.'),
        p('When every event of a market is final, one world is left: its tokens **redeem** one for one into real SOL or USDC, and loans can be closed.'),
      ],
    },
    {
      id: 'proposals',
      toc: 'Proposals',
      title: 'Proposals and pledges',
      blocks: [
        p('Anyone can propose a market: a **combination** of one to three events that already trade, or a **new event** with its own question, rule and source. A proposal attaches a bond plus a storage reserve. A new event waits for the owner’s review first; a combination collects pledges straight away.'),
        p('People **pledge** SOL or USDC toward the goal, and can take a pledge back until the market opens. Once the pledges reach the goal and the opening checks pass, **anyone** can press **Open the market**: it creates the market and its pools over a few transactions, and the reserve pays their rent. Pledges become the first liquidity, as **seed shares** that unlock after the lock period; the part the pools could not use is yours to claim back at once.'),
        p('A proposal that expires, is cancelled or rejected refunds every pledge in full. The bond comes back unless the proposer cancels, or the proposal ends with less than a tenth of its goal pledged.'),
      ],
    },
    {
      id: 'keeper',
      toc: 'The keeper',
      title: 'The keeper',
      blocks: [
        p('A **keeper** is a small program that does routine work nobody should have to do by hand. Ours is `pnpm -C scripts keeper`, which runs a round every minute (or once with `--once`). Each round it:'),
        ol(
          '**Finalizes answers** whose dispute window has passed.',
          '**Refreshes the outside SOL/USD price** from Pyth when a Pyth account is configured.',
          '**Lists unhealthy loans**: every loan below health 1, with what a liquidation would repay. Liquidating is one click on the At-risk page.',
        ),
        p('Nothing depends on the keeper for safety. If it stops, the reference grows stale and new borrowing pauses on markets that check it; anyone can still finalize and liquidate.'),
      ],
    },
    {
      id: 'safety',
      toc: 'Safety',
      title: 'Safety: pauses, invariants, storage',
      blocks: [
        p('**Pause flags.** The owner (or a guardian, if set) can pause one group of actions at a time without stopping the rest. There are eight flags: `trade`, `mint`, `transfer`, `lend`, `liquidate`, `oracle`, `pledge` and `exit` (only the owner may set `exit`; only the owner may unpause). Repaying, adding collateral, plain deposits and views are never paused. `pause_state` shows what is paused.'),
        p('**Invariants.** The backing rule (every world balances) holds after every instruction, and the program’s tests check it. Answers can only raise health. Every instruction that moves value needs the owner’s signature.'),
        p('**All or nothing.** Real tokens move into your internal balance with `deposit` and out with `withdraw`, in the same transaction as the action. If any step fails, the whole transaction fails and nothing moves. There is no separate token approval.'),
        p('**Accounts and rent.** Each record you own (your user account, a ledger per market, a loan, a supply position, an order book entry) is a program account that holds a small rent deposit in SOL, paid when the site first opens it.'),
        p('**Not audited.** This is demo code with test tokens. Treat it as a working demo.'),
      ],
    },
    {
      id: 'costs',
      toc: 'Costs and wallets',
      title: 'Costs, SOL and wallets',
      blocks: [
        p('You need a Solana wallet and a little SOL for fees. The trading tokens are test SOL and test USDC from the site; real SOL only pays fees and rent.'),
        table(
          ['What', 'Cost'],
          ['A transaction', '5,000 lamports a signature (0.000005 SOL)'],
          ['Your first action (user record, token accounts)', 'about 0.004 SOL of rent, kept in those accounts'],
          ['A new market ledger, loan or supply position', 'about 0.002–0.02 SOL of rent each'],
        ),
        p('Every transaction asks for a 256 KiB heap and up to 1.4 million compute units: the 8-world lending math needs them. The fee does not change with the units used unless the wallet adds a priority fee.'),
        h3('Getting SOL for fees'),
        ul(
          '**On a local validator:** `solana airdrop 10 <address> --url localhost`. The burner wallet in the wallet list is funded the same way.',
          '**On devnet:** [faucet.solana.com](https://faucet.solana.com), or `solana airdrop 1 <address> --url devnet`.',
        ),
        h3('Test tokens'),
        p('Open the wallet menu (top right) and press **Get test tokens**. The faucet program mints up to 100 SOL and 20,000 USDC per call to anyone; the site asks for 100 test SOL and 5,000 test USDC. Test tokens have no value.'),
        h3('Wallets that work'),
        p('Any Wallet Standard wallet: **Phantom**, **Solflare**, **Backpack** and others. Point the wallet at the same cluster as the site (localnet or devnet). On localnet the list also offers a **Burner Wallet** that lives in the browser.'),
      ],
    },
    {
      id: 'guides',
      toc: 'Step-by-step guides',
      title: 'Step-by-step guides',
      blocks: [
        h3('Connect and get test tokens'),
        ol('Press **Connect wallet** (top right) and pick your wallet.', 'Open the wallet menu and press **Get test tokens**. Approve each step in your wallet.', 'The menu now shows your SOL and USDC.'),
        h3('Split or merge'),
        ol('Open [Markets](/markets/) and pick a market.', 'In the ticket on the right, the **Fund** tab splits SOL or USDC into every world. Enter an amount and press the **Split into …** button.', 'To merge, press **Merge a full set back** under the Fund ticket. It opens the Split page in merge mode; press **Merge back into …**.'),
        h3('Hedge (sell SOL in the worlds you fear)'),
        ol('On a market, press **Hedge** next to each world you fear, or open the **Hedge** tab.', 'Enter the SOL to hedge. The ticket shows what you get and what you hold after.', 'Optionally turn on keeping the result as loan collateral and pick a **Collateral tier**.', 'Press **Sell SOL in N worlds** and approve.'),
        h3('Trade on the order book'),
        ol('Open [Order book](/orders/) and pick a market and a world.', 'This page trades what you already hold inside that world. If you hold nothing there, press **Add funds** (it opens the Split page) and split first.', 'Pick the order type: **Market** fills the best orders, then the pool; **Limit** takes the orders that cross your price, then leaves the rest on the book at your price until it fills, you cancel it or it expires (**Good for**). A limit order never uses the pool.', 'In the buy or the sell ticket, enter the SOL amount and press **Buy SOL** or **Sell SOL**. Your orders are under **Open orders (…)**; cancel one with **Cancel**.'),
        h3('Lend USDC'),
        ol('Open [Lend](/lend/) and pick a tier (Safe, Normal or Bold).', 'In **Supply**, enter the USDC to supply and press **Supply …**.', 'To leave, open **Withdraw**, enter an amount or press **Max** (the button reads **Withdraw all** when the tier can pay it all now). **Insure** donates to the tier’s insurance fund.'),
        h3('Borrow'),
        ol('Get collateral: hedge with collateral kept, or use **Add collateral** on the [Borrow](/borrow/) page to post SOL or USDC.', 'Pick the tier (Safe, Normal or Bold) and switch to **Borrow**. Enter the USDC to borrow; the page shows your new health.', 'Press **Borrow …** and approve. The USDC arrives in your wallet.'),
        h3('Repay'),
        ol('On the Borrow page, choose **Repay**.', 'Enter the USDC to repay, or press **All** (the button then reads **Repay all**). Approve.'),
        h3('Liquidate'),
        ol('Open [At-risk loans](/liquidate/) and set the health to show.', 'Press **Liquidate** on a loan below 1 and choose **Max** or **An amount**, and **Cash (USDC)** or **World tokens**.', 'Press **Liquidate for cash** or **Liquidate for tokens** and approve.'),
        h3('New markets'),
        ol('Open [Propose](/propose/), choose **Combine events** or **A new event**, and step through to **Propose** (it attaches the bond and reserve).', 'On the proposal’s page, pledge SOL or USDC. When the goal is reached, anyone presses **Open the market** and approves each transaction.', 'After the lock, **Withdraw seed shares** on the same page; **Claim the unused part** any time after it opens.'),
        h3('Resolve, finalize, redeem'),
        ol('Open [Resolve](/resolve/) and pick a market. Each event shows where it stands: Open, Proposed, Dispute window, Final.', 'The reporter proposes answers (`pnpm -C scripts resolver`). After the dispute window, press **Finalize**.', 'Once an answer is final, press **Redeem** to turn tokens that are now certain to pay into real tokens, and close any loan with **Close … and redeem**.'),
        h3('Your positions'),
        p('[Portfolio](/portfolio/) lists your **Positions** and **Open orders** across markets.'),
      ],
    },
    {
      id: 'live',
      toc: 'This deployment',
      title: 'This deployment',
      blocks: [
        p(`Everything runs in one program with test tokens. Run it yourself: \`pnpm -C scripts localnet\`, then \`provision\`, \`seed\` and \`pnpm -C ui dev\`. This build reads these accounts (open them on the explorer):`),
        { type: 'live', widget: 'accounts', md: [
          `- Program: \`${a.contract}\``,
          `- Owner: \`${a.owner}\``,
          `- Reporter: \`${a.reporter}\``,
          `- Test SOL mint: \`${a.sol}\``,
          `- Test USDC mint: \`${a.usdc}\``,
        ].join('\n') },
      ],
    },
    {
      id: 'developers',
      toc: 'For developers and agents',
      title: 'For developers and agents',
      blocks: [
        p(`This part is for programs and people who want to call the program directly. The whole guide is also at [/docs.md](/docs.md) as plain Markdown, and [/llms.txt](/llms.txt) points to it. The TypeScript SDK (\`sdk/\`, \`@multiverse/sdk\`) builds every instruction; the view engine (\`crates/multiverse-wasm\`) answers the views below from the program’s accounts.`),
        h3('Accounts and decimals'),
        table(
          ['Role', 'Account', 'Decimals'],
          ['Program (verse tokens in ledger PDAs)', `\`${a.contract}\``, '18 (internal)'],
          ['Test SOL mint (SPL)', `\`${a.sol}\``, '9'],
          ['Test USDC mint (SPL)', `\`${a.usdc}\``, '6'],
          ['Owner', `\`${a.owner}\``, ''],
          ['Reporter', `\`${a.reporter}\``, ''],
        ),
        p('Amounts inside the program (instruction args and views) are 18-decimal integers, whatever the token. `deposit` and `withdraw` take the token’s own units (9 for SOL, 6 for USDC). Example: 25 USDC is `25000000` in `deposit` and `25000000000000000000` in `supply`.'),
        h3('Main views'),
        p('Views are not RPC calls: load every account the program owns (`getProgramAccounts`) into the view engine (`Engine.add_account`), then call `Engine.view(method, argsJson)`. `fetchSnapshot` and `view` in the SDK do both.'),
        table(
          ['View', 'Arguments', 'Returns'],
          ['`get_app_config`', '`{}`', 'owner, reporter, mints, dispute window, TWAP, fees, limits, lending defaults'],
          ['`list_markets`', '`{ from_id, limit, listed_only }`', 'markets with events, worlds, odds, world prices, implied spot, depth, lendable'],
          ['`get_events`', '`{ event_ids: [1, 2] }`', 'questions, rules, outcomes, deadlines, answers, market ids'],
          ['`lending_tiers`', '`{ scenario_id }`', 'each tier’s supply, borrow, rates, insurance, config'],
          ['`get_reference` / `get_reference_config`', '`{}`', 'the outside SOL/USD price and its rules'],
          ['`get_market_price_config` / `price_check`', '`{ scenario_id }`', 'how a market prices worlds for lending'],
          ['`liquidation_quote`', '`{ scenario_id, account_id, tier, repay_amount, receive }`', 'what a liquidation would repay and seize'],
          ['`pause_state`', '`{}`', 'paused flags'],
          ['`mt_batch_balance_of`', '`{ account_id, token_ids }`', 'verse balances, token id `{market}:{asset}:{mask}`'],
        ),
        h3('Main instructions'),
        p('Each transaction starts with a 256 KiB heap request and a 1.4M compute-unit limit (`budget()` in the SDK). Pools and order books an instruction touches go in its remaining accounts.'),
        code([
          'open_user / open_ledger(market) / open_loan(tier) / open_deposit(tier)   (once each, pay rent)',
          'deposit(asset, raw) · withdraw(asset, amount | null)                    (real tokens in and out)',
          'split(market, asset, from_mask, to_masks, amount) · merge(…) · redeem(…)',
          'conditional_trade(market, buy, amount, mask, plans, min_out, to_lending, borrow)',
          'post_order · cancel_order · fill_order · settle_orders',
          'supply · withdraw_supply · deposit_collateral · withdraw_collateral · borrow · repay',
          'liquidate(market, tier, repay, budget, receive, min_out)',
          'root_deposit · root_withdraw                                           (the Root LP)',
          'report_outcome · dispute · finalize · admin_resolve                   (markets of the event writable)',
        ].join('\n')),
        p('`tier` is `safe`, `normal` or `bold`. A typical action is one transaction: `deposit`, the action on your internal balance, then `withdraw(asset, null)` of anything it paid out.'),
        h3('Errors'),
        p('A refused instruction logs `Error: <code>` and fails, for example `Paused(trade)`, `ReferenceStale(4000, 3600)` or `InsufficientBalance(…)`. The site turns each into plain words.'),
      ],
    },
    {
      id: 'glossary',
      toc: 'Glossary',
      title: 'Glossary',
      blocks: [
        { type: 'terms', items: [
          ['Event', 'One real yes-or-no question with a rule, a public source and a deadline.'],
          ['Outcome', 'One of an event’s two answers, like SHIPS or DELAYED.'],
          ['Market (scenario)', 'One to three events together, with all their worlds, pools and order books.'],
          ['World', 'One combination of the events’ answers. 1, 2 or 3 events make 2, 4 or 8 worlds.'],
          ['Mask', 'A set of worlds as bits; bit w on means world w is in the set.'],
          ['Verse token', 'One asset on one mask of one market, for example SOL-if-world-2. It pays in the worlds of its mask only.'],
          ['Split / merge', 'Turn real tokens into the same amount in every world, or a full set back into real tokens.'],
          ['Redeem', 'Turn the surviving world’s tokens into real tokens, one for one.'],
          ['Dead world', 'A world an answer has ruled out. Its tokens are worth nothing.'],
          ['Chance', 'The price of a world’s dollar: what the market thinks the world’s probability is.'],
          ['Implied spot', 'The chance-weighted average of SOL’s price across worlds.'],
          ['World pool', 'An automatic market maker trading SOL-if-world against USDC-if-world.'],
          ['Odds pool', 'An automatic market maker trading one outcome’s dollar against the other’s.'],
          ['TWAP', 'Time-weighted average price, here over 30 minutes.'],
          ['Bid / ask', 'A standing offer to buy / to sell at a set price.'],
          ['Tier', 'Safe, Normal or Bold: a separate lending pool with its own limits and rates.'],
          ['Worst world', 'The world where your collateral is worth least. Loans are measured on it.'],
          ['Health factor', 'Worst-world value × liquidation line ÷ debt. Below 1, the loan can be liquidated.'],
          ['Utilization', 'The share of a tier’s USDC that is lent out. Rates follow it.'],
          ['Liquidation', 'Repaying part of an unhealthy loan in exchange for its collateral plus a bonus.'],
          ['Insurance fund', 'A tier’s reserve that pays bad debt before lenders do.'],
          ['Reference price', 'The outside SOL/USD median that lending checks the pools against.'],
          ['Reporter', 'The account that proposes answers with evidence and posts the reference price.'],
          ['Dispute window', 'The time after a proposed answer during which the owner can dispute it.'],
          ['Keeper', 'The script that finalizes answers, refreshes the reference price and lists unhealthy loans.'],
          ['Rent', 'The SOL an account holds to stay on chain; it comes back when the account closes.'],
          ['PDA', 'An account the program owns at an address derived from seeds, like your ledger for a market.'],
        ] },
      ],
    },
    {
      id: 'faq',
      toc: 'FAQ',
      title: 'Questions people ask',
      blocks: [
        h3('Is this real money?'),
        p('No. It runs on a local Solana validator or devnet with test tokens that have no value.'),
        h3('Why does splitting not cost anything?'),
        p('Because one token in every world is worth exactly one real token: exactly one world will happen. You only pay the transaction fee.'),
        h3('Can I lose more than I put in?'),
        p('You can lose your collateral if your loan is liquidated, but you never owe more than your loan: the USDC you borrowed is yours to keep.'),
        h3('Why can I not borrow on some markets?'),
        p('Only markets marked lendable have tiers. Today that is market 1, Alpenglow × Fed. Borrowing also pauses when the outside price is stale or far from the pools.'),
        h3('What happens to my tokens in a world that dies?'),
        p('They are worth nothing. That is the other side of holding dollars or SOL only in some worlds.'),
        h3('Who decides the answers?'),
        p('The rule and public source of each event. The reporter proposes; after the dispute window anyone can finalize.'),
        h3('Why did my first action cost more than the fee?'),
        p('It opened your records (the user account, a ledger, token accounts). Each holds a small rent deposit in SOL.'),
        h3('Can a program or a bot use this?'),
        p('Yes. Read [/docs.md](/docs.md), then use the SDK and the view engine described in the developers section.'),
      ],
    },
    {
      id: 'limits',
      toc: 'Limits and gaps',
      title: 'Limits and known gaps',
      blocks: [
        ul(
          '**Localnet and devnet only, test tokens, not audited.** Nothing here is real money.',
          '**At most three events per market.** Each event doubles the worlds and the pools that need liquidity.',
          '**Opening is a button, not automatic.** A proposal that reaches its goal waits until someone presses **Open the market**. A full board refuses new proposals instead of replacing the weakest one.',
          '**Prices lag up to 30 minutes.** Loans use 30-minute averages, so in a fast crash the program reacts late, and someone with enough money could hold one world’s price down for that window.',
          '**The outside price needs the keeper or Pyth.** On a market that checks it, a stale SOL/USD price pauses new borrowing until someone refreshes it.',
          '**Joint odds start out independent.** A new combination opens as if its events do not affect each other; only trading corrects that.',
          '**One lendable market.** Lending runs on market 1 only; the others are for trading.',
                    '**One transaction per action.** An action must fit Solana’s 1,232-byte transaction; 8-world trades that also fill many orders may need two.',
          '**No decision markets yet.** They are on the [roadmap page](/decision-markets/), not in the program.',
        ),
      ],
    },
  ]
}
