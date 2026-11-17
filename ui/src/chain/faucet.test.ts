import { describe, expect, it } from "vitest";
import type { TokenCfg } from "./domain";
import { capOf, dropLabel, faucetMints, mintLabel, mintTx, wholeTokens } from "./faucet";
import { GAS_LIGHT } from "./solana/tx";

const E18 = 10n ** 18n;
const E9 = 10n ** 9n;
const tokens: { sol: TokenCfg; usdc: TokenCfg } = {
  sol: { tokenId: "SoLMint1111111111111111111111111111111111111", decimals: 9, symbol: "SOL" },
  usdc: { tokenId: "UsdcMint111111111111111111111111111111111111", decimals: 6, symbol: "USDC" },
};

describe("the test faucet", () => {
  it("mints 100 SOL and 5,000 USDC in token units to an empty wallet", () => {
    const mints = faucetMints(tokens, { sol: 0n, usdc: 0n });
    expect(mints.map((m) => [m.asset, m.tokenId, m.amount])).toEqual([
      ["sol", "SoLMint1111111111111111111111111111111111111", 100n * E9],
      ["usdc", "UsdcMint111111111111111111111111111111111111", 5_000_000_000n],
    ]);
    expect(mints.map((m) => m.internal)).toEqual([100n * E18, 5_000n * E18]);
    expect(mints.map(mintLabel)).toEqual(["100 SOL", "5,000 USDC"]);
  });

  it("skips a token the wallet already holds the drop of, and both once it holds both", () => {
    expect(faucetMints(tokens, { sol: 100n * E18, usdc: 4_999n * E18 }).map((m) => m.asset)).toEqual(["usdc"]);
    expect(faucetMints(tokens, { sol: 100n * E18 - 1n, usdc: 5_000n * E18 }).map((m) => m.asset)).toEqual(["sol"]);
    expect(faucetMints(tokens, { sol: 3_000n * E18, usdc: 9_000n * E18 })).toEqual([]);
  });

  it("stays within the faucet's caps of 100 SOL and 20,000 USDC per call", () => {
    const mints = faucetMints(tokens, { sol: 0n, usdc: 0n }, { sol: 100n * E9, usdc: 20_000_000_000n });
    expect(mints.map((m) => m.amount)).toEqual([100n * E9, 5_000_000_000n]);
  });

  it("never asks for more than a smaller per-call cap", () => {
    const mints = faucetMints(tokens, { sol: 0n, usdc: 0n }, { sol: 50n * E9 + E9 / 2n, usdc: 20_000_000_000n });
    expect(mints.map((m) => m.amount)).toEqual([50n * E9 + E9 / 2n, 5_000_000_000n]);
    expect(mints[0].internal).toBe(50n * E18 + E18 / 2n);
    expect(mintLabel(mints[0])).toBe("50.50 SOL");
    // A zero or missing cap leaves the drop alone: the contract has the last word.
    expect(faucetMints(tokens, { sol: 0n, usdc: 0n }, { sol: 0n }).map((m) => m.amount)[0]).toBe(100n * E9);
  });

  it("calls mint on the token for the caller itself, with no deposit", () => {
    const tx = mintTx("UsdcMint111111111111111111111111111111111111", "Visitor111111111111111111111111111111111111", 5_000_000_000n);
    expect(tx).toEqual({
      receiverId: "UsdcMint111111111111111111111111111111111111",
      actions: [
        {
          type: "FunctionCall",
          params: { methodName: "mint", args: { account_id: "Visitor111111111111111111111111111111111111", amount: "5000000000" }, gas: GAS_LIGHT, deposit: "0" },
        },
      ],
    });
  });

  it("reads the cap from faucet_config and rejects nonsense", () => {
    expect(capOf({ owner_id: "Owner11111111111111111111111111111111111111", max_mint_per_call: "100000000000" })).toBe(100n * E9);
    expect(capOf({ owner_id: "x", max_mint_per_call: "-1" })).toBeUndefined();
    expect(capOf({ owner_id: "x", max_mint_per_call: "1e9" })).toBeUndefined();
    expect(capOf(undefined)).toBeUndefined();
    expect(capOf(null)).toBeUndefined();
  });

  it("names the drop", () => {
    expect(dropLabel(tokens)).toBe("100 SOL and 5,000 USDC");
    expect(wholeTokens(5_000n, 6)).toBe(5_000_000_000n);
    expect(wholeTokens(100n, 9)).toBe(100n * E9);
  });
});
