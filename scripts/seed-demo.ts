// Seeds the demo on a fresh deployment and prints the report the app is checked against: the Alpenglow x Fed
// market (4 worlds) and the Alpenglow market (2), their world and odds pools, the spot pool at the implied price,
// Bob's USDC supply in both, Ravi's bid on DELAYED·HOLDS and Alice's wallet.
//
//   SOLANA_NETWORK=localnet pnpm seed [--spot-from 2x2|binary] [--no-ravi] [--min-age 60]
//
// ODDS_SHIPS_BPS (default 6667) and ODDS_CUTS_BPS (default 100) set the odds pools.

import { parseArgs } from "node:util";

import { bookPda, configPda, ledgerPda, Mv, poolPda, roundDownToStep, toRawCeil, USDC_DECIMALS, userPda, WAD } from "@multiverse/sdk";
import { getOrCreateAssociatedTokenAccount, transfer } from "@solana/spl-token";
import { type Keypair, LAMPORTS_PER_SOL, PublicKey, SystemProgram, Transaction, sendAndConfirmTransaction } from "@solana/web3.js";

import {
  ALICE_SOL,
  ALICE_USDC,
  BOB_SUPPLY,
  checkBps,
  DEMO_EVENTS,
  fmt2,
  fmt4,
  fmtOdds,
  independentOdds,
  MASK_DELAYED_HOLDS,
  ODDS_CUTS_FALLBACK_BPS,
  ODDS_POOL_DEPTH,
  ODDS_SHIPS_BPS,
  oddsPairs,
  orderCost,
  RAVI_BID_SOL,
  RAVI_EXPIRY_SEC,
  raviBidPrice,
  SEED_2X2,
  SEED_BINARY,
  seedReserves,
  singles,
  SPOT_DEPTH,
  sumOver,
  wmul,
  type WorldSeed,
} from "./lib/demo.ts";
import { Views } from "./lib/engine.ts";
import { seedLoans } from "./lib/loans.ts";
import {
  airdrop,
  chainNowSec,
  client,
  connection,
  exists,
  NETWORK,
  ownerKeypair,
  persona,
  readDeployments,
  send,
  waitForChainTime,
  writeDeployments,
} from "./lib/env.ts";
import type { DemoRecord, ScenarioViewJson } from "./lib/types.ts";

const { values: opts } = parseArgs({
  options: {
    "spot-from": { type: "string", default: "2x2" },
    "no-ravi": { type: "boolean", default: false },
    "min-age": { type: "string", default: NETWORK === "localnet" ? "60" : "" },
  },
});

const solRaw = (internal: bigint): bigint => internal / 10n ** 9n;
const usdcRaw = (internal: bigint): bigint => toRawCeil(internal, USDC_DECIMALS);

async function counts(mv: Mv): Promise<{ events: bigint; markets: bigint; pools: bigint }> {
  const c = await mv.program.account.config.fetch(configPda());
  return { events: BigInt(c.eventCount.toString()), markets: BigInt(c.marketCount.toString()), pools: BigInt(c.poolCount.toString()) };
}

/** Fee SOL and an internal account for a persona; its wallet gets `sol` / `usdc` (internal units) from the owner. */
async function setUpPersona(mv: Mv, owner: Keypair, who: Keypair, name: string, sol: bigint, usdc: bigint): Promise<void> {
  if ((await connection.getBalance(who.publicKey)) < LAMPORTS_PER_SOL / 20) {
    if (NETWORK === "localnet") await airdrop(who.publicKey, 10);
    else {
      const t = new Transaction().add(SystemProgram.transfer({ fromPubkey: owner.publicKey, toPubkey: who.publicKey, lamports: LAMPORTS_PER_SOL / 10 }));
      await sendAndConfirmTransaction(connection, t, [owner]);
    }
  }
  for (const [asset, amount, raw] of [
    ["sol", sol, solRaw(sol)],
    ["usdc", usdc, usdcRaw(usdc)],
  ] as const) {
    const ata = await getOrCreateAssociatedTokenAccount(connection, owner, mv.mint(asset), who.publicKey);
    if (amount > 0n) await transfer(connection, owner, mv.ata(owner.publicKey, asset), ata.address, owner, raw);
  }
  if (!(await exists(userPda(who.publicKey)))) await send(mv, [await mv.openUser(who.publicKey)], [who], `${name}: account`);
}

async function createEvents(mv: Mv, owner: Keypair): Promise<Record<"alpenglow" | "fed" | "pastFed", bigint>> {
  const ids: Partial<Record<"alpenglow" | "fed" | "pastFed", bigint>> = {};
  for (const e of DEMO_EVENTS) {
    const id = (await counts(mv)).events + 1n;
    await send(mv, [await mv.createEvent(owner.publicKey, id, e)], [owner], `event ${id}: ${e.question}`);
    ids[e.key] = id;
  }
  return ids as Record<"alpenglow" | "fed" | "pastFed", bigint>;
}

async function createMarket(mv: Mv, owner: Keypair, events: bigint[]): Promise<bigint> {
  const id = (await counts(mv)).markets + 1n;
  await send(
    mv,
    [await mv.createMarket(owner.publicKey, id, events), await mv.openLedger(id, owner.publicKey)],
    [owner],
    `market ${id} over events [${events.join(", ")}]`,
  );
  return id;
}

/** Splits enough of both assets into every world, then opens each world's pool at its price. */
async function seedWorlds(mv: Mv, owner: Keypair, market: bigint, seeds: readonly WorldSeed[]): Promise<void> {
  const maxSol = seeds.reduce((m, s) => (s.depth > m ? s.depth : m), 0n);
  const maxUsdc = seeds.reduce((m, s) => (wmul(s.depth, s.price) > m ? wmul(s.depth, s.price) : m), 0n);
  const root = (1 << seeds.length) - 1;
  const masks = singles(seeds.length);
  const o = owner.publicKey;
  await send(
    mv,
    [await mv.split(o, market, "sol", root, masks, maxSol), await mv.split(o, market, "usdc", root, masks, maxUsdc)],
    [owner],
    `market ${market}: split ${fmt2(maxSol)} SOL and ${fmt2(maxUsdc)} USDC into ${seeds.length} worlds`,
  );
  for (const [w, s] of seeds.entries()) {
    const id = (await counts(mv)).pools + 1n;
    const usdc = wmul(s.depth, s.price);
    await send(
      mv,
      [await mv.createPool(o, id, market, { kind: "within", world: w }, s.depth, usdc)],
      [owner],
      `pool ${id}: world ${w} at ${fmt2(s.price)} (${fmt2(s.depth)} SOL deep)`,
    );
  }
}

/** One odds pool per pair of the tree, the less likely side `ODDS_POOL_DEPTH` deep. */
async function seedOdds(mv: Mv, owner: Keypair, market: bigint, q: bigint[]): Promise<void> {
  const root = (1 << q.length) - 1;
  const o = owner.publicKey;
  for (const [x, y] of oddsPairs(q.length)) {
    const rest = root & ~(x | y);
    const [ax, ay] = seedReserves(sumOver(q, x), sumOver(q, y), ODDS_POOL_DEPTH);
    const id = (await counts(mv)).pools + 1n;
    await send(
      mv,
      [
        await mv.split(o, market, "usdc", root, rest ? [x, y, rest] : [x, y], ODDS_POOL_DEPTH),
        await mv.createPool(o, id, market, { kind: "between", mask0: x, mask1: y }, ax, ay),
      ],
      [owner],
      `pool ${id}: odds ${x}/${y} at ${fmtOdds(sumOver(q, x))} : ${fmtOdds(sumOver(q, y))}`,
    );
  }
}

async function main(): Promise<void> {
  const spotFrom = opts["spot-from"];
  if (spotFrom !== "2x2" && spotFrom !== "binary") throw new Error("--spot-from must be 2x2 or binary");
  const shipsBps = Number(process.env.ODDS_SHIPS_BPS || ODDS_SHIPS_BPS);
  const cutsBps = Number(process.env.ODDS_CUTS_BPS || ODDS_CUTS_FALLBACK_BPS);
  checkBps(shipsBps, "ODDS_SHIPS_BPS");
  checkBps(cutsBps, "ODDS_CUTS_BPS");
  const d = readDeployments();
  const mv = client(d);
  const owner = ownerKeypair();
  if (owner.publicKey.toBase58() !== d.owner) throw new Error(`KEYPAIR is ${owner.publicKey}, the deployment's owner is ${d.owner}`);
  const o = owner.publicKey;
  if ((await counts(mv)).markets > 0n) throw new Error("markets exist already; seed a fresh deployment");
  console.log(`${NETWORK}: seeding program ${d.programId}`);

  // Everything the owner seeds comes from its internal balance.
  const usdcNeed = 2_000_000n * WAD;
  const solNeed = 6_000n * WAD;
  await send(mv, [await mv.deposit(o, "sol", solRaw(solNeed)), await mv.deposit(o, "usdc", usdcRaw(usdcNeed))], [owner], "owner: deposit the seed");

  console.log("events and markets");
  const ev = await createEvents(mv, owner);
  const m2x2 = await createMarket(mv, owner, [ev.alpenglow, ev.fed]);
  const mBin = await createMarket(mv, owner, [ev.alpenglow]);

  console.log("world pools");
  await seedWorlds(mv, owner, m2x2, SEED_2X2);
  const poolsAt = await chainNowSec();
  await seedWorlds(mv, owner, mBin, SEED_BINARY);

  console.log("odds pools");
  await seedOdds(mv, owner, m2x2, independentOdds(4, shipsBps, cutsBps));
  await seedOdds(mv, owner, mBin, independentOdds(2, shipsBps, cutsBps));

  console.log("spot pool");
  const views = await Views.load();
  const anchor = views.view<{ scenario: ScenarioViewJson }>("trade_view", { scenario_id: Number(spotFrom === "binary" ? mBin : m2x2) });
  const implied = BigInt(anchor.scenario.implied_spot);
  if (implied === 0n) throw new Error("the implied spot is 0: a pool or the odds are missing");
  const spotId = (await counts(mv)).pools + 1n;
  await send(
    mv,
    [await mv.createPool(o, spotId, null, { kind: "spot" }, SPOT_DEPTH, roundDownToStep(wmul(SPOT_DEPTH, implied), USDC_DECIMALS))],
    [owner],
    `pool ${spotId}: spot at ${fmt4(implied)}`,
  );

  // proposals price new markets from the anchor market's implied spot
  const anchorId = spotFrom === "binary" ? mBin : m2x2;
  await send(mv, [await mv.setMarketAnchors(o, [anchorId])], [owner], `anchor market ${anchorId}: proposals price from it`);

  if (opts["min-age"]) {
    const minAge = Number(opts["min-age"]);
    // proposals price from a full TWAP window (30 min by default): a short one lets a fresh localnet propose soon
    const window = Math.max(64, 2 * minAge);
    await send(mv, [await mv.setTwapWindow(o, window)], [owner], `TWAP window ${window}s`);
    for (const m of [m2x2, mBin]) {
      await send(
        mv,
        [await mv.setMarketPriceConfig(o, m, { minAgeSec: minAge, minDepth: 1000n * WAD, reference: false, maxDeviation: WAD / 10n, maxHaircut: WAD / 5n })],
        [owner],
        `market ${m}: prices trusted after ${minAge}s`,
      );
    }
  }

  console.log("personas");
  const alice = persona("alice");
  const bob = persona("bob");
  const ravi = persona("ravi");
  const raviPrice = raviBidPrice(SEED_2X2[3]!.price);
  const raviEscrow = orderCost(RAVI_BID_SOL, raviPrice);
  await setUpPersona(mv, owner, alice, "alice", ALICE_SOL, ALICE_USDC);
  await setUpPersona(mv, owner, bob, "bob", 0n, 2n * BOB_SUPPLY);
  await setUpPersona(mv, owner, ravi, "ravi", 0n, opts["no-ravi"] ? 0n : raviEscrow);

  console.log("Bob's supply");
  for (const m of [m2x2, mBin]) {
    await send(
      mv,
      [await mv.openDeposit(bob.publicKey, m, "normal"), await mv.deposit(bob.publicKey, "usdc", usdcRaw(BOB_SUPPLY)), await mv.supply(bob.publicKey, m, "normal", BOB_SUPPLY)],
      [bob],
      `bob: supply ${fmt2(BOB_SUPPLY)} USDC in market ${m}`,
    );
  }

  let raviOrder: string | null = null;
  if (!opts["no-ravi"]) {
    console.log("Ravi's bid");
    if (!(await exists(bookPda(m2x2, MASK_DELAYED_HOLDS)))) {
      await send(mv, [await mv.openBook(o, m2x2, MASK_DELAYED_HOLDS)], [owner], `book ${m2x2}/${MASK_DELAYED_HOLDS}`);
    }
    const expiry = (await chainNowSec()) + RAVI_EXPIRY_SEC;
    const ixs = [];
    if (!(await exists(ledgerPda(m2x2, ravi.publicKey)))) ixs.push(await mv.openLedger(m2x2, ravi.publicKey));
    ixs.push(
      await mv.deposit(ravi.publicKey, "usdc", usdcRaw(raviEscrow)),
      await mv.postOrder(ravi.publicKey, m2x2, MASK_DELAYED_HOLDS, { side: "bid", price: raviPrice, amount: RAVI_BID_SOL, expirySec: expiry, fromReal: true }),
    );
    await send(mv, ixs, [ravi], `ravi: bid ${fmt4(raviPrice)} for ${fmt2(RAVI_BID_SOL)} SOL`);
    const book = await mv.program.account.book.fetch(bookPda(m2x2, MASK_DELAYED_HOLDS));
    raviOrder = book.orders.at(-1)?.id.toString() ?? null;
  }

  const record: DemoRecord = {
    alpenglow_event: Number(ev.alpenglow),
    fed_event: Number(ev.fed),
    past_fed_event: Number(ev.pastFed),
    scenario_2x2: Number(m2x2),
    scenario_binary: Number(mBin),
    implied_spot: implied.toString(),
    odds_ships_bps: shipsBps,
    odds_cuts_bps: cutsBps,
    odds_source: process.env.ODDS_CUTS_BPS ? "env" : "fallback",
    seeded_at_sec: await chainNowSec(),
    seeded_block: await connection.getSlot("confirmed"),
    spot_from: spotFrom,
    ravi_order: raviOrder,
  };
  await send(mv, [await mv.setDemoRecord(o, record)], [owner], "demo record");
  const carl = persona("carl");
  writeDeployments({
    ...d,
    personas: { ...d.personas, alice: alice.publicKey.toBase58(), bob: bob.publicKey.toBase58(), ravi: ravi.publicKey.toBase58(), carl: carl.publicKey.toBase58() },
  });

  // the guide's two loans, once the pool averages are old enough to lend on
  const minAge = opts["min-age"] ? Number(opts["min-age"]) : null;
  if (minAge !== null && minAge <= 300) {
    console.log("demo loans");
    await waitForChainTime(poolsAt + minAge + 2, "the pool averages to age");
    for (const line of await seedLoans(mv, views, owner, m2x2, alice, carl)) console.log(`  ${line}`);
  } else {
    console.log("demo loans: run pnpm -C scripts seed-loans once the pools are older than the market's min_age_sec");
  }

  await views.refresh();
  report(views, record, poolPda(spotId));
}

function report(views: Views, record: DemoRecord, spot: PublicKey): void {
  console.log("\nseed report");
  for (const sid of [record.scenario_2x2, record.scenario_binary]) {
    const t = views.view<{ scenario: ScenarioViewJson }>("trade_view", { scenario_id: sid });
    const s = t.scenario;
    console.log(`  market ${sid}: ${s.world_count} worlds, implied spot ${fmt4(BigInt(s.implied_spot))}`);
    for (const w of s.worlds) console.log(`    ${w.label.padEnd(16)} ${fmt2(BigInt(w.sol_price)).padStart(8)} USDC/SOL  odds ${fmtOdds(BigInt(w.odds))}`);
  }
  const pool = views.view<{ price: string }>("get_spot_pool");
  console.log(`  spot pool ${spot.toBase58()} at ${fmt4(BigInt(pool.price))}`);
  const tiers = views.view<{ tier: string; market: { total_supply: string } }[]>("lending_tiers", { scenario_id: record.scenario_2x2 });
  console.log(`  normal tier supply in market ${record.scenario_2x2}: ${fmt2(BigInt(tiers.find((t) => t.tier === "normal")!.market.total_supply))} USDC`);
  console.log(`  ravi order: ${record.ravi_order ?? "none"}`);
}

main().catch((err: unknown) => {
  console.error(err instanceof Error ? err.message : err);
  process.exitCode = 1;
});
