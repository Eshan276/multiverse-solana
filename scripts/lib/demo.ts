// The demo on Solana: the NEAR demo's shape (a 2x2 market, a binary one, the odds and spot pools, a lender and a
// resting bid) with Solana's event and SOL prices. Amounts are internal (18 decimals).

import { WAD } from "@multiverse/sdk";

/** Worlds of the 2x2 market: world = ships digit + 2 x fed digit. */
export const MASK_L_SHAPE = 0xe;
export const MASK_DELAYED_HOLDS = 0x8;
export const MASK_BIN_DELAYED = 0x2;
export const MASK_SHIPS_CUTS = 0x1;

export interface EventSpec {
  key: "alpenglow" | "fed" | "pastFed";
  question: string;
  outcomeNames: [string, string];
  rule: string;
  deadlineSec: number;
  source: string;
  category: number;
}

/** Categories as the app shows them. */
export const CATEGORY = { crypto: 1, macro: 2 } as const;

export const DEMO_EVENTS: readonly EventSpec[] = [
  {
    key: "alpenglow",
    question: "Will Alpenglow be live on Solana mainnet by Mar 31, 2027?",
    outcomeNames: ["SHIPS", "DELAYED"],
    rule:
      "SHIPS if the Alpenglow consensus protocol (Votor and Rotor) is active on Solana mainnet-beta before " +
      "2027-04-01 00:00 UTC; otherwise DELAYED. During the hackathon this event is resolved from a " +
      "team-controlled outcomes file (demo).",
    deadlineSec: 1806537599,
    source: "https://github.com/anza-xyz/agave/releases",
    category: CATEGORY.crypto,
  },
  {
    key: "fed",
    question: "Will the Fed cut at its December meeting?",
    outcomeNames: ["CUTS", "HOLDS"],
    rule:
      "CUTS if and only if the upper limit of the federal funds target range (FRED DFEDTARU) after the Dec 8-9, 2026 " +
      "FOMC meeting is lower than before it; otherwise HOLDS (a hike resolves HOLDS).",
    deadlineSec: 1796842800,
    source: "https://fred.stlouisfed.org/series/DFEDTARU",
    category: CATEGORY.macro,
  },
  {
    key: "pastFed",
    question: "Did the Fed cut at its October 27-28, 2026 meeting?",
    outcomeNames: ["CUTS", "HOLDS"],
    rule:
      "CUTS if and only if both limits of the federal funds target range (FRED DFEDTARU and DFEDTARL) are lower on " +
      "2026-10-29 than on 2026-10-27; HOLDS if neither is; if they disagree, nothing is reported.",
    deadlineSec: 1793210400,
    source: "https://fred.stlouisfed.org/series/DFEDTARL",
    category: CATEGORY.macro,
  },
];

const e18 = (n: bigint): bigint => n * WAD;
/** USDC per SOL in cents: `cents(18_500n)` is 185.00. */
const cents = (n: bigint): bigint => (n * WAD) / 100n;

export interface WorldSeed {
  price: bigint;
  depth: bigint;
}

/** World pools: USDC per SOL and SOL depth per world. DELAYED·HOLDS is the thin one. */
export const SEED_2X2: readonly WorldSeed[] = [
  { price: cents(18_500n), depth: e18(2_000n) },
  { price: cents(15_000n), depth: e18(2_000n) },
  { price: cents(16_500n), depth: e18(2_000n) },
  { price: cents(12_500n), depth: e18(800n) },
];
export const SEED_BINARY: readonly WorldSeed[] = [
  { price: cents(17_000n), depth: e18(2_000n) },
  { price: cents(14_000n), depth: e18(2_000n) },
];

export const ODDS_POOL_DEPTH = e18(200_000n);
export const SPOT_DEPTH = e18(2_000n);
export const BOB_SUPPLY = e18(100_000n);
export const ALICE_SOL = e18(40n);
export const ALICE_USDC = e18(50n);
export const RAVI_DISCOUNT_BPS = 200n;
export const RAVI_BID_SOL = e18(20n);
export const RAVI_EXPIRY_SEC = 30 * 24 * 3600;
export const ODDS_SHIPS_BPS = 6667;
export const ODDS_CUTS_FALLBACK_BPS = 100;

/** What `deploy` mints to the owner before handing the mints to the faucet (raw units). */
export const OWNER_STASH_SOL = 20_000n * 10n ** 9n;
export const OWNER_STASH_USDC = 5_000_000n * 10n ** 6n;
/** The faucet's cap per call, in raw units (the app's drop is under it). */
export const FAUCET_CAP_SOL = 100n * 10n ** 9n;
export const FAUCET_CAP_USDC = 20_000n * 10n ** 6n;

export const wmul = (a: bigint, b: bigint): bigint => (a * b) / WAD;
export const singles = (worldCount: number): number[] => Array.from({ length: worldCount }, (_, w) => 1 << w);

export function checkBps(bps: number, name: string): void {
  if (!Number.isInteger(bps) || bps <= 0 || bps >= 10_000) throw new Error(`${name} must be between 1 and 9999`);
}

/** Odds of independent events from basis points, WAD per world, summing to exactly 1e18. */
export function independentOdds(worldCount: 2 | 4, shipsBps: number, cutsBps: number): bigint[] {
  const s = BigInt(shipsBps);
  const c = BigInt(cutsBps);
  if (worldCount === 2) return [s * 10n ** 14n, (10_000n - s) * 10n ** 14n];
  const k = 10n ** 10n;
  return [s * c * k, (10_000n - s) * c * k, s * (10_000n - c) * k, (10_000n - s) * (10_000n - c) * k];
}

/** Sibling pairs of the odds tree, parents first (the program's order). */
export function oddsPairs(worldCount: number): [number, number][] {
  if (worldCount === 2) return [[0x1, 0x2]];
  if (worldCount === 4) return [[0x3, 0xc], [0x1, 0x2], [0x4, 0x8]];
  return [];
}

export const sumOver = (q: readonly bigint[], mask: number): bigint =>
  q.reduce((sum, v, w) => (mask & (1 << w) ? sum + v : sum), 0n);

/** Reserves pricing an odds pool at `qx : qy`: the less likely side gets `depth`. */
export function seedReserves(qx: bigint, qy: bigint, depth: bigint): [bigint, bigint] {
  if (qx === 0n && qy === 0n) throw new Error("both odds are zero");
  return qx <= qy ? [depth, (depth * qx) / qy] : [(depth * qy) / qx, depth];
}

export const orderCost = (amount: bigint, price: bigint): bigint => (amount * price + WAD - 1n) / WAD;
export const raviBidPrice = (poolPrice: bigint): bigint => (poolPrice * (10_000n - RAVI_DISCOUNT_BPS)) / 10_000n;

export function fmtFixed(x: bigint, digits: number): string {
  const negative = x < 0n;
  const abs = negative ? -x : x;
  const kept = abs / 10n ** BigInt(18 - digits);
  const base = 10n ** BigInt(digits);
  const text = digits === 0 ? `${kept}` : `${kept / base}.${(kept % base).toString().padStart(digits, "0")}`;
  return negative && kept > 0n ? `-${text}` : text;
}
export const fmt2 = (x: bigint): string => fmtFixed(x, 2);
export const fmt4 = (x: bigint): string => fmtFixed(x, 4);
export const fmtOdds = (q: bigint): string => `${fmt2(q * 100n + 5n * 10n ** 15n)}%`;
