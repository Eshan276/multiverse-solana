// The test faucet: the faucet program (programs/faucet) holds the mint authority of the test SOL and USDC mints and
// mints at most `max_mint_per_call` token units per call to anyone. The wallet opens the receiver's token account
// in the same transaction, so a visitor needs nothing first.
import type { TokenCfg } from "./domain";
import { fmt, ONE } from "./format";
import { call, GAS_LIGHT, type Tx } from "./solana/tx";
import type { Asset } from "./types";
import { toInternal } from "./units";

/** Whole tokens per click: enough for a sale, a borrow and a Root LP deposit. */
export const FAUCET_DROP: Record<Asset, bigint> = { sol: 100n, usdc: 5_000n };

/** What `faucet_config` returns. */
export type FaucetConfig = { owner_id: string; max_mint_per_call: string };

export type FaucetMint = {
  asset: Asset;
  tokenId: string;
  symbol: string;
  /** Token units, as the mint call takes them. */
  amount: bigint;
  /** The same amount in the 18-decimal units every screen formats. */
  internal: bigint;
};

/** Token units of `whole` tokens. */
export const wholeTokens = (whole: bigint, decimals: number): bigint => whole * 10n ** BigInt(decimals);

/**
 * The mints one click sends: one per token whose wallet balance (18-decimal) is below the drop, never above the
 * token's per-call cap (token units) when it is known. A wallet that already holds the drop of both gets nothing.
 */
export function faucetMints(
  tokens: { sol: TokenCfg; usdc: TokenCfg },
  balances: { sol: bigint; usdc: bigint },
  caps: Partial<Record<Asset, bigint>> = {},
): FaucetMint[] {
  const out: FaucetMint[] = [];
  for (const asset of ["sol", "usdc"] as const) {
    const token = tokens[asset];
    const drop = wholeTokens(FAUCET_DROP[asset], token.decimals);
    if (balances[asset] >= toInternal(drop, token.decimals)) continue;
    const cap = caps[asset];
    const amount = cap !== undefined && cap > 0n && cap < drop ? cap : drop;
    out.push({ asset, tokenId: token.tokenId, symbol: token.symbol, amount, internal: toInternal(amount, token.decimals) });
  }
  return out;
}

/** The faucet mint, to the caller's own account (translated into the faucet program's `mint`). */
export const mintTx = (tokenId: string, accountId: string, amount: bigint): Tx =>
  call(tokenId, "mint", { account_id: accountId, amount: amount.toString() }, "0", GAS_LIGHT);

/** A cap read from `faucet_config`, or undefined when the answer makes no sense. */
export function capOf(cfg: FaucetConfig | null | undefined): bigint | undefined {
  if (!cfg || !/^\d+$/.test(cfg.max_mint_per_call)) return undefined;
  return BigInt(cfg.max_mint_per_call);
}

/** "2,000 SOL", "5,000 USDC"; two decimals when a cap cut the amount to a fraction. */
export const mintLabel = (m: Pick<FaucetMint, "internal" | "symbol">): string => `${fmt(m.internal, m.internal % ONE === 0n ? 0 : 2)} ${m.symbol}`;

/** "2,000 SOL and 5,000 USDC" for the standard drop of the two tokens. */
export function dropLabel(tokens: { sol: TokenCfg; usdc: TokenCfg }): string {
  return (["sol", "usdc"] as const)
    .map((a) => mintLabel({ internal: toInternal(wholeTokens(FAUCET_DROP[a], tokens[a].decimals), tokens[a].decimals), symbol: tokens[a].symbol }))
    .join(" and ");
}
