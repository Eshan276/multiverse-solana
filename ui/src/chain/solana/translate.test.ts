import { PublicKey, type TransactionInstruction } from "@solana/web3.js";
import { describe, expect, it } from "vitest";

import { orderMask, parsePiece, translate, UnsupportedAction, type TranslateCtx } from "./translate";
import { call, ftTransferCall } from "./tx";

const PROGRAM = "CQuFBtK9oT3B5pRPzwCxfZtApmXrQmCbADKZ9CBgeFYQ";
const SOL = new PublicKey("2REyfSArucx6cYBeuhnsF8dmbskr2EEiuNJafCguuLa1");
const USDC = new PublicKey("8xqE8Rv2cLYLxCT4zXMi6yWxT6Ew9wiCuRDFNrXDLGfW");
const OWNER = new PublicKey("Exy14fYLBVGjdxHSzh79UPjG8BTHhBBn6m3gMPspKJL3");
const BORROWER = "FFGSyWALPeJbjRpE7QYVGGPMXTWtixHZankCs3U9SJTi";

/** Every SDK builder records its name and arguments as a fake instruction. */
function fakeMv() {
  const mv = new Proxy(
    { mints: { sol: SOL, usdc: USDC } } as Record<string | symbol, unknown>,
    {
      get(target, prop) {
        if (prop in target) return target[prop];
        if (prop === "ata") return (_owner: PublicKey, asset: string) => new PublicKey(asset === "sol" ? SOL : USDC);
        if (prop === "then") return undefined;
        return (...args: unknown[]) => ({ name: String(prop), args }) as unknown as TransactionInstruction;
      },
    },
  );
  return mv as unknown as TranslateCtx["mv"];
}

function ctx(existing = true, views: Record<string, unknown> = {}): TranslateCtx {
  return {
    mv: fakeMv(),
    owner: OWNER,
    programId: PROGRAM,
    view: async <T,>(method: string) => {
      if (method in views) return views[method] as T;
      if (method === "owed_orders") return [] as T;
      if (method === "get_scenario") return { scenario_id: 1, root: 15, possible: 15, world_count: 4, pool_ids: [1, 2, 3, 4, 5, 6, 7] } as T;
      if (method === "get_pool") return { kind: "within", scenario_id: 1 } as T;
      throw new Error(`unexpected view ${method}`);
    },
    exists: async (keys) => keys.map(() => existing),
  };
}

const names = (ixs: TransactionInstruction[]) => ixs.map((i) => (i as unknown as { name: string }).name);
const argsOf = (ixs: TransactionInstruction[], name: string) => (ixs.find((i) => (i as unknown as { name: string }).name === name) as unknown as { args: unknown[] }).args;

describe("NEAR-shaped transactions as Solana instructions", () => {
  it("splits from the wallet: deposit, then split on the internal balance", async () => {
    const tx = ftTransferCall(SOL.toBase58(), PROGRAM, 2_000_000_000n, { action: "split", scenario_id: 1, to_masks: [1, 2, 4, 8] });
    const { setup, main } = await translate(tx, ctx());
    expect(setup).toEqual([]);
    expect(names(main)).toEqual(["deposit", "split"]);
    expect(argsOf(main, "deposit")).toEqual([OWNER, "sol", 2_000_000_000n]);
    // 2 SOL in 18 decimals, from the root mask
    expect(argsOf(main, "split")).toEqual([OWNER, 1n, "sol", 15, [1, 2, 4, 8], 2n * 10n ** 18n]);
  });

  it("opens what a first action needs before it", async () => {
    const tx = ftTransferCall(SOL.toBase58(), PROGRAM, 1_000_000_000n, { action: "split", scenario_id: 1, to_masks: [1, 2, 4, 8] });
    const { setup } = await translate(tx, ctx(false));
    expect(names(setup)).toEqual(["openUser", "createAta", "openLedger"]);
  });

  it("borrows against the market's pools and sends the USDC to the wallet", async () => {
    const { main } = await translate(call(PROGRAM, "borrow", { scenario_id: 1, amount: "100000000000000000000", tier: "normal" }), ctx());
    expect(names(main)).toEqual(["borrow", "withdraw"]);
    expect((argsOf(main, "borrow")[4] as PublicKey[]).length).toBe(7);
    expect(argsOf(main, "withdraw")).toEqual([OWNER, "usdc", null]);
  });

  it("repays all with the maximum and returns what the debt did not use", async () => {
    const tx = ftTransferCall(USDC.toBase58(), PROGRAM, 100_100_000n, { action: "repay", scenario_id: 1, all: true });
    const { main } = await translate(tx, ctx());
    expect(names(main)).toEqual(["deposit", "repay", "withdraw"]);
    expect(argsOf(main, "repay")[4]).toBe((1n << 128n) - 1n);
  });

  it("liquidates for cash with the deposit as the budget", async () => {
    const tx = ftTransferCall(USDC.toBase58(), PROGRAM, 50_000_000n, {
      action: "liquidate",
      scenario_id: 1,
      account_id: BORROWER,
      repay_amount: "max",
      receive: "cash",
      min_out: "1",
      tier: "bold",
    });
    const { main } = await translate(tx, ctx());
    expect(names(main)).toEqual(["deposit", "liquidate", "withdraw", "withdraw"]);
    const [, borrower, sid, tier, plan] = argsOf(main, "liquidate") as [unknown, PublicKey, bigint, string, Record<string, unknown>];
    expect([borrower.toBase58(), sid, tier]).toEqual([BORROWER, 1n, "bold"]);
    expect(plan).toEqual({ repay: null, budget: 50n * 10n ** 18n, receive: "cash", minOut: 1n });
  });

  it("finalizes, disputes and resolves with every market of the event", async () => {
    const c = ctx(true, { get_event: { market_ids: [1, 3] } });
    expect(argsOf((await translate(call(PROGRAM, "finalize", { event_id: 2 }), c)).main, "finalize")).toEqual([OWNER, 2n, [1n, 3n]]);
    expect(argsOf((await translate(call(PROGRAM, "dispute", { event_id: 2 }), c)).main, "dispute")).toEqual([OWNER, 2n, [1n, 3n]]);
    expect(argsOf((await translate(call(PROGRAM, "admin_resolve", { event_id: 2, outcome: 1 }), c)).main, "adminResolve")).toEqual([OWNER, 2n, 1, [1n, 3n]]);
  });

  it("cancels and fills orders in the book their id names", async () => {
    const id = (1n << 40n) | (8n << 32n) | 7n;
    expect(orderMask(id)).toBe(8);
    const { main } = await translate(call(PROGRAM, "cancel_order", { order_id: id.toString() }), ctx());
    expect(argsOf(main, "cancelOrder")).toEqual([OWNER, 1n, 8, id]);
  });

  it("closes after resolution and redeems both assets to the wallet", async () => {
    const { main } = await translate(call(PROGRAM, "close_after_resolution", { scenario_id: 1, tier: "safe" }), ctx());
    expect(names(main)).toEqual(["closeAfterResolution", "withdraw", "withdraw"]);
  });

  it("mints from the faucet into the caller's token account", async () => {
    const { main } = await translate(call(USDC.toBase58(), "mint", { account_id: OWNER.toBase58(), amount: "5000000000" }), ctx());
    expect(names(main)).toEqual(["faucetMint"]);
  });

  it("settles what filled orders owe before acting in that market", async () => {
    const tx = ftTransferCall(SOL.toBase58(), PROGRAM, 1_000_000_000n, { action: "split", scenario_id: 1, to_masks: [1, 2, 4, 8] });
    const { setup, main } = await translate(tx, ctx(true, { owed_orders: [{ scenario_id: 1, mask: 2, sol: "0", usdc: "80" }] }));
    expect(names(setup)).toEqual(["settleOrders"]);
    expect(argsOf(setup, "settleOrders")).toEqual([OWNER, 1n, 2]);
    expect(names(main)).toEqual(["deposit", "split"]);
  });

  it("reads collateral pieces", () => {
    expect(parsePiece("sol")).toEqual({ kind: "real", asset: "sol" });
    expect(parsePiece("1:usdc:14")).toEqual({ kind: "verse", asset: "usdc", mask: 14 });
    expect(() => parsePiece("nonsense")).toThrow();
  });

  it("says what Solana does not have", async () => {
    await expect(translate(call(PROGRAM, "request_resolution", { event_id: 1 }), ctx())).rejects.toBeInstanceOf(UnsupportedAction);
    await expect(translate(call(PROGRAM, "propose_market", { event_ids: [1] }), ctx())).rejects.toThrow(/proposals/i);
    await expect(translate(call("someone.near", "ft_transfer", {}), ctx())).rejects.toThrow(/unknown receiver/);
  });
});
