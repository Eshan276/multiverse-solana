// Amounts: the program keeps every balance at 18 decimals ("internal", WAD); tokens move in raw units of the
// mint's decimals (SOL 9, USDC 6). Withdrawals pay whole raw units and leave the dust.

export const WAD = 10n ** 18n;
export const INTERNAL_DECIMALS = 18;
export const SOL_DECIMALS = 9;
export const USDC_DECIMALS = 6;

export type AssetName = "sol" | "usdc";
export const ASSETS: readonly AssetName[] = ["sol", "usdc"];
export const decimalsOf = (a: AssetName): number => (a === "sol" ? SOL_DECIMALS : USDC_DECIMALS);

const scale = (decimals: number): bigint => 10n ** BigInt(INTERNAL_DECIMALS - decimals);

export const toInternal = (raw: bigint, decimals: number): bigint => raw * scale(decimals);
/** Floor: what a withdrawal of `internal` pays. */
export const toRaw = (internal: bigint, decimals: number): bigint => internal / scale(decimals);
/** Ceiling: the raw deposit that covers `internal`. */
export const toRawCeil = (internal: bigint, decimals: number): bigint => (internal + scale(decimals) - 1n) / scale(decimals);
export const internalStep = (decimals: number): bigint => scale(decimals);
export const roundUpToStep = (x: bigint, decimals: number): bigint => toRawCeil(x, decimals) * scale(decimals);
export const roundDownToStep = (x: bigint, decimals: number): bigint => toRaw(x, decimals) * scale(decimals);

export function parseUnits(human: string, decimals: number): bigint {
  const t = human.trim();
  if (!/^\d+(\.\d+)?$/.test(t)) throw new Error(`not an amount: ${human}`);
  const [int, frac = ""] = t.split(".");
  if (frac.length > decimals) throw new Error(`more than ${decimals} decimals: ${human}`);
  return BigInt(int) * 10n ** BigInt(decimals) + BigInt(frac.padEnd(decimals, "0") || "0");
}

export function formatUnits(x: bigint, decimals: number, maxFraction = decimals): string {
  const neg = x < 0n;
  const a = neg ? -x : x;
  const base = 10n ** BigInt(decimals);
  let frac = (a % base).toString().padStart(decimals, "0").slice(0, maxFraction).replace(/0+$/, "");
  const text = `${a / base}${frac ? `.${frac}` : ""}`;
  return neg ? `-${text}` : text;
}

/** WAD of a human amount: `wad("1.5")`. */
export const wad = (human: string | number): bigint => parseUnits(String(human), INTERNAL_DECIMALS);
