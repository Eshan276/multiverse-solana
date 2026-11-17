// The NEAR app's transactions (tx.ts) as Solana instructions. Each FunctionCall becomes the program's instruction
// for the same action; a token transfer (`ft_transfer_call`) becomes `deposit` + the action of its `msg` on the
// internal balance; and an action that pays out on NEAR (a borrow, a redemption, a refund) ends with `withdraw` of
// that asset back to the wallet. The accounts an action needs and the wallet does not have yet (the user record, a
// ledger, a loan, a book, a token account) are opened first in the same transaction.

import {
  bookPda,
  depositPda,
  ledgerPda,
  loanPda,
  marketPda,
  type Mv,
  poolPda,
  type ProposalRef,
  rootSharePda,
  TIER_CODE,
  type CollateralArg,
  type PlanFill,
  type Tier,
  userPda,
} from "@multiverse/sdk";
import { PublicKey, type TransactionInstruction } from "@solana/web3.js";

import type { Asset } from "../types";
import type { FunctionCall, Tx } from "./tx";

export const U128_MAX = (1n << 128n) - 1n;

/** What the translation reads: the program's views (the engine) and which accounts exist. */
export interface TranslateCtx {
  mv: Mv;
  owner: PublicKey;
  programId: string;
  view<T>(method: string, args: Record<string, unknown>): Promise<T>;
  exists(keys: PublicKey[]): Promise<boolean[]>;
}

export interface Translated {
  /** Accounts to open first (their own transaction when everything does not fit in one). */
  setup: TransactionInstruction[];
  /** The actions, then the payouts. */
  main: TransactionInstruction[];
  /** Follow-up transactions, in order (an opening's pools). */
  after?: TransactionInstruction[][];
}

/** How many `open_pools` steps go in one transaction. */
export const POOLS_PER_TX = 4;

/** `open_steps`: an opening's state and the next ids its steps create. */
type OpenSteps = {
  proposal_id: number;
  status: string;
  kind: "market" | "new_event";
  proposer: string;
  event_ids: number[];
  question: string;
  market_id: number;
  next_event_id: number;
  next_market_id: number;
  next_pool_id: number;
  pools_to_create: number;
};
type StaleProposal = { proposal_id: number; proposer: string; kind: "market" | "new_event"; event_ids: number[]; question: string };

export class UnsupportedAction extends Error {
  constructor(what: string) {
    super(what);
    this.name = "UnsupportedAction";
  }
}

type ScenarioInfo = { scenario_id: number; root: number; possible: number; world_count: number; pool_ids: number[] };

const big = (x: unknown, what: string): bigint => {
  if (typeof x === "string" && /^\d+$/.test(x)) return BigInt(x);
  if (typeof x === "number" && Number.isInteger(x) && x >= 0) return BigInt(x);
  if (typeof x === "bigint") return x;
  throw new Error(`${what}: not an amount (${String(x)})`);
};
const num = (x: unknown, what: string): number => Number(big(x, what));
const tierOf = (x: unknown): Tier => (x === "safe" || x === "bold" ? x : "normal");
/** An order id is `market << 40 | mask << 32 | seq`: its book is the mask's. */
export const orderMask = (id: bigint): number => Number((id >> 32n) & 0xffn);
const assetOf = (x: unknown): Asset => {
  if (x === "sol" || x === "usdc") return x;
  throw new Error(`unknown asset ${String(x)}`);
};

/** A collateral piece id as the views give it: "sol" / "usdc" for real tokens, "<market>:<asset>:<mask>" for a world token. */
export function parsePiece(piece: string): CollateralArg {
  if (piece === "sol" || piece === "usdc") return { kind: "real", asset: piece };
  const m = /^(\d+):(sol|usdc):(\d+)$/.exec(piece);
  if (!m) throw new Error(`unknown collateral piece ${piece}`);
  return { kind: "verse", asset: m[2] as Asset, mask: Number(m[3]) };
}

const OUTLAYER = "OutLayer is not part of the Solana deployment; the reference comes from the reporter or Pyth.";

export async function translate(tx: Tx, ctx: TranslateCtx): Promise<Translated> {
  const { mv, owner } = ctx;
  const setup: TransactionInstruction[] = [];
  const main: TransactionInstruction[] = [];
  const after: TransactionInstruction[][] = [];
  const payouts = new Set<Asset>();
  const opened = new Set<string>();
  const scenarios = new Map<number, ScenarioInfo>();

  const scenario = async (sid: number): Promise<ScenarioInfo> => {
    let s = scenarios.get(sid);
    if (!s) {
      s = await ctx.view<ScenarioInfo>("get_scenario", { scenario_id: sid });
      scenarios.set(sid, s);
    }
    return s;
  };
  const pools = async (sid: number): Promise<PublicKey[]> => (await scenario(sid)).pool_ids.map((id) => poolPda(id));
  const books = (sid: number, plans: PlanFill[][]): PublicKey[] => {
    const masks = new Set(plans.flat().map((f) => orderMask(f.orderId)));
    return [...masks].map((mask) => bookPda(sid, mask));
  };

  /** Opens `key` with `make` first unless it exists (or this transaction already opens it). */
  const ensure = async (key: PublicKey, make: () => Promise<TransactionInstruction> | TransactionInstruction) => {
    const k = key.toBase58();
    if (opened.has(k)) return;
    opened.add(k);
    const [there] = await ctx.exists([key]);
    if (!there) setup.push(await make());
  };
  const ensureUser = () => ensure(userPda(owner), () => mv.openUser(owner));
  const ensureAta = (asset: Asset, who: PublicKey = owner) => ensure(mv.ata(who, asset), () => mv.createAta(owner, who, asset));
  /** Collects what filled orders owe the account in `sid` (the views count it as held already) before acting there. */
  const settled = new Set<number>();
  const settleFirst = async (sid: number) => {
    if (settled.has(sid)) return;
    settled.add(sid);
    const owed = await ctx.view<{ mask: number }[]>("owed_orders", { account_id: owner.toBase58(), scenario_id: sid }).catch(() => []);
    for (const o of owed) setup.push(await mv.settleOrders(owner, BigInt(sid), o.mask));
  };
  const ensureLedger = async (sid: number) => {
    await ensure(ledgerPda(sid, owner), () => mv.openLedger(BigInt(sid), owner));
    await settleFirst(sid);
  };
  const ensureLoan = (sid: number, tier: Tier) => ensure(loanPda(sid, TIER_CODE[tier], owner), () => mv.openLoan(owner, BigInt(sid), tier));
  const ensureDeposit = (sid: number, tier: Tier) => ensure(depositPda(sid, TIER_CODE[tier], owner), () => mv.openDeposit(owner, BigInt(sid), tier));
  const ensureRootShare = (sid: number) => ensure(rootSharePda(sid, owner), () => mv.openRootShare(owner, BigInt(sid)));
  const ensureBook = (sid: number, mask: number) => ensure(bookPda(sid, mask), () => mv.openBook(owner, BigInt(sid), mask));

  // ---- proposals ----
  const refOf = (p: { proposal_id: number; proposer: string; kind: string; event_ids: number[]; question: string }): ProposalRef => ({
    id: BigInt(p.proposal_id),
    proposer: new PublicKey(p.proposer),
    kind: p.kind === "market" ? "market" : "new_event",
    events: p.kind === "market" ? p.event_ids.map(BigInt) : [],
    question: p.question,
  });
  const steps = (id: number) => ctx.view<OpenSteps>("open_steps", { proposal_id: id });
  /** The markets and pools an opening or a proposal prices from. */
  const pricing = async (events: readonly number[]): Promise<PublicKey[]> => {
    const markets = await ctx.view<{ scenario_id: number; pool_ids: number[] }[]>("pricing_markets", { event_ids: events });
    return markets.flatMap((m) => [marketPda(m.scenario_id), ...m.pool_ids.map((id) => poolPda(id))]);
  };
  /** Ended proposals holding what this action needs (a set, a question, an event slot, the proposer's count) settle first. */
  const settleStale = async (args: Record<string, unknown>) => {
    const stale = await ctx.view<StaleProposal[]>("settle_first", { account_id: owner.toBase58(), ...args });
    for (const p of stale) setup.push(await mv.settleProposal(owner, refOf(p)));
  };
  const nextProposalId = async (): Promise<bigint> => BigInt(await ctx.view<number>("proposal_count", {})) + 1n;
  const marketEvents = async (id: number): Promise<bigint[]> => {
    const st = await steps(id);
    return st.kind === "market" ? st.event_ids.map(BigInt) : [];
  };

  const plansOf = (x: unknown): PlanFill[][] =>
    ((x as { order_id: string; amount: string }[][] | undefined) ?? []).map((p) =>
      p.map((f) => ({ orderId: big(f.order_id, "order_id"), amount: big(f.amount, "fill amount") })),
    );
  const minOutOf = (x: unknown): bigint[] => ((x as string[] | undefined) ?? []).map((v) => big(v, "min_out"));

  const trade = async (sid: number, buy: boolean, amount: bigint, mask: number, a: Record<string, unknown>) => {
    await ensureLedger(sid);
    const toLending = Boolean(a.to_lending);
    const tier = tierOf(a.tier);
    if (toLending) await ensureLoan(sid, tier);
    const plans = plansOf(a.plans);
    main.push(
      await mv.conditionalTrade(owner, BigInt(sid), {
        buy,
        amount,
        mask,
        plans,
        minOut: minOutOf(a.min_out),
        toLending,
        tier,
        pools: await pools(sid),
        books: books(sid, plans),
      }),
    );
  };

  /** A direct call to the program. */
  const program = async (method: string, a: Record<string, unknown>) => {
    switch (method) {
      case "conditional_sell":
        return trade(num(a.scenario_id, "scenario_id"), false, big(a.amount, "amount"), num(a.sell_mask, "sell_mask"), a);
      case "conditional_buy":
        return trade(num(a.scenario_id, "scenario_id"), true, big(a.amount, "amount"), num(a.buy_mask, "buy_mask"), a);
      case "post_order": {
        const sid = num(a.scenario_id, "scenario_id");
        const mask = num(a.mask, "mask");
        await ensureLedger(sid);
        await ensureBook(sid, mask);
        main.push(
          await mv.postOrder(owner, BigInt(sid), mask, {
            side: a.side === "bid" ? "bid" : "ask",
            price: big(a.price, "price"),
            amount: big(a.amount, "amount"),
            expirySec: num(a.expiry_sec, "expiry_sec"),
            fromReal: false,
          }),
        );
        return;
      }
      case "cancel_order":
      case "fill_order": {
        const id = big(a.order_id, "order_id");
        const sid = Number(id >> 40n);
        await ensureLedger(sid);
        main.push(
          method === "cancel_order"
            ? await mv.cancelOrder(owner, BigInt(sid), orderMask(id), id)
            : await mv.fillOrder(owner, BigInt(sid), orderMask(id), id, big(a.amount, "amount"), big(a.limit_price, "limit_price")),
        );
        return;
      }
      case "settle_orders": {
        const sid = num(a.scenario_id, "scenario_id");
        main.push(await mv.settleOrders(owner, BigInt(sid), num(a.mask, "mask")));
        return;
      }
      case "swap": {
        const pool = await ctx.view<{ scenario_id: number | null }>("get_pool", { pool_id: num(a.pool_id, "pool_id") });
        const sid = pool?.scenario_id ?? 0;
        if (sid) await ensureLedger(sid);
        main.push(await mv.swap(owner, big(a.pool_id, "pool_id"), BigInt(sid), Boolean(a.zero_for_one), big(a.amount_in, "amount_in"), big(a.min_out, "min_out")));
        return;
      }
      case "merge": {
        const sid = num(a.scenario_id, "scenario_id");
        const asset = assetOf(a.asset);
        const toMask = num(a.to_mask, "to_mask");
        await settleFirst(sid);
        main.push(await mv.merge(owner, BigInt(sid), asset, (a.from_masks as number[]) ?? [], toMask, big(a.amount, "amount")));
        if (toMask === (await scenario(sid)).root) payouts.add(asset);
        return;
      }
      case "redeem": {
        const asset = assetOf(a.asset);
        await settleFirst(num(a.scenario_id, "scenario_id"));
        main.push(await mv.redeem(owner, big(a.scenario_id, "scenario_id"), asset, num(a.mask, "mask"), big(a.amount, "amount")));
        payouts.add(asset);
        return;
      }
      case "withdraw": {
        const asset = assetOf(a.asset);
        await ensureAta(asset);
        main.push(await mv.withdraw(owner, asset, a.amount === null || a.amount === undefined ? null : big(a.amount, "amount")));
        return;
      }
      case "borrow": {
        const sid = num(a.scenario_id, "scenario_id");
        main.push(await mv.borrow(owner, BigInt(sid), tierOf(a.tier), big(a.amount, "amount"), await pools(sid)));
        payouts.add("usdc");
        return;
      }
      case "withdraw_collateral": {
        const sid = num(a.scenario_id, "scenario_id");
        const piece = parsePiece(String(a.piece));
        main.push(await mv.withdrawCollateral(owner, BigInt(sid), tierOf(a.tier), piece, big(a.amount, "amount"), await pools(sid)));
        if (piece.kind === "real") payouts.add(piece.asset);
        return;
      }
      case "withdraw_supply": {
        const sid = num(a.scenario_id, "scenario_id");
        main.push(await mv.withdrawSupply(owner, BigInt(sid), tierOf(a.tier), a.amount === null || a.amount === undefined ? null : big(a.amount, "amount")));
        payouts.add("usdc");
        return;
      }
      case "close_after_resolution": {
        const sid = num(a.scenario_id, "scenario_id");
        await ensureLedger(sid);
        main.push(await mv.closeAfterResolution(owner, BigInt(sid), tierOf(a.tier), null));
        payouts.add("sol").add("usdc");
        return;
      }
      case "lp_withdraw": {
        const sid = num(a.scenario_id, "scenario_id");
        const worlds = await worldPools(sid);
        main.push(
          await mv.rootWithdraw(owner, BigInt(sid), big(a.shares, "shares"), minOutOf(a.min_sol_out), minOutOf(a.min_usdc_out), worlds),
        );
        return;
      }
      case "write_off_bad_debt": {
        const sid = num(a.scenario_id, "scenario_id");
        main.push(await mv.writeOffBadDebt(owner, new PublicKey(String(a.account_id)), BigInt(sid), tierOf(a.tier), await pools(sid)));
        return;
      }
      case "finalize":
      case "dispute":
      case "admin_resolve": {
        const eventId = num(a.event_id, "event_id");
        const e = await ctx.view<{ market_ids?: number[] }>("get_event", { event_id: eventId });
        const markets = (e.market_ids ?? []).map((m) => BigInt(m));
        main.push(
          method === "finalize"
            ? await mv.finalize(owner, BigInt(eventId), markets)
            : method === "dispute"
              ? await mv.dispute(owner, BigInt(eventId), markets)
              : await mv.adminResolve(owner, BigInt(eventId), num(a.outcome, "outcome"), markets),
        );
        return;
      }
      case "pause":
        main.push(await mv.pause(owner, (a.flags as string[]) as never, String(a.reason ?? "")));
        return;
      case "unpause":
        main.push(await mv.unpause(owner, (a.flags as string[]) as never, a.liquidation_grace_sec === null || a.liquidation_grace_sec === undefined ? null : num(a.liquidation_grace_sec, "grace")));
        return;
      case "set_market_listing":
        main.push(await mv.setListed(owner, big(a.scenario_id, "scenario_id"), Boolean(a.listed)));
        return;
      case "propose_market": {
        const events = ((a.event_ids as number[]) ?? []).map((e) => num(e, "event_id"));
        await ensureUser();
        await settleStale({ event_ids: events });
        main.push(await mv.proposeMarket(owner, await nextProposalId(), events.map(BigInt), await pricing(events)));
        return;
      }
      case "propose_event": {
        const t = a.terms as { odds0_bps: number; mult_bps: [number, number] };
        const question = String(a.question ?? "");
        await ensureUser();
        await settleStale({ question });
        main.push(
          await mv.proposeEvent(
            owner,
            await nextProposalId(),
            {
              question,
              outcomeNames: (a.outcome_names as string[]) ?? [],
              rule: String(a.rule ?? ""),
              source: String(a.source ?? ""),
              deadlineSec: num(a.deadline_sec, "deadline_sec"),
              category: num(a.category ?? 0, "category"),
              terms: { odds0Bps: t.odds0_bps, multBps: t.mult_bps },
            },
            await pricing([]),
          ),
        );
        return;
      }
      case "cancel_proposal":
      case "reject_proposal":
      case "settle_proposal": {
        const ref = refOf(await steps(num(a.proposal_id, "proposal_id")));
        main.push(
          method === "cancel_proposal"
            ? await mv.cancelProposal(owner, ref)
            : method === "reject_proposal"
              ? await mv.rejectProposal(owner, ref, Boolean(a.forfeit_bond))
              : await mv.settleProposal(owner, ref),
        );
        return;
      }
      case "approve_proposal": {
        const st = await steps(num(a.proposal_id, "proposal_id"));
        const t = a.terms as { odds0_bps: number; mult_bps: [number, number] } | null | undefined;
        const terms = t ? { odds0Bps: t.odds0_bps, multBps: t.mult_bps } : null;
        main.push(await mv.approveProposal(owner, BigInt(st.proposal_id), new PublicKey(st.proposer), terms, terms ? await pricing([]) : []));
        return;
      }
      case "top_up_proposal":
        main.push(await mv.topUpProposal(owner, big(a.proposal_id, "proposal_id"), deposit));
        return;
      case "withdraw_pledge": {
        const id = num(a.proposal_id, "proposal_id");
        const amount = (x: unknown) => (x === null || x === undefined ? null : big(x, "amount"));
        main.push(await mv.withdrawPledge(owner, BigInt(id), amount(a.sol), amount(a.usdc), await marketEvents(id)));
        payouts.add("sol").add("usdc");
        return;
      }
      case "claim_unused":
        main.push(await mv.claimUnused(owner, big(a.proposal_id, "proposal_id")));
        payouts.add("sol").add("usdc");
        return;
      case "seed_withdraw": {
        const id = num(a.proposal_id, "proposal_id");
        const sid = (await steps(id)).market_id;
        await ensureLedger(sid);
        main.push(
          await mv.seedWithdraw(
            owner,
            BigInt(id),
            BigInt(sid),
            a.shares === null || a.shares === undefined ? null : big(a.shares, "shares"),
            minOutOf(a.min_sol_out),
            minOutOf(a.min_usdc_out),
            await pools(sid),
          ),
        );
        payouts.add("sol").add("usdc");
        return;
      }
      case "open_market": {
        // a crank: the market and its seeding, then the pools a few per transaction
        const st = await steps(num(a.proposal_id, "proposal_id"));
        const id = BigInt(st.proposal_id);
        const proposer = new PublicKey(st.proposer);
        let market: number;
        if (st.status === "pledging") {
          market = st.next_market_id;
          main.push(
            st.kind === "market"
              ? await mv.openMarketProposal(owner, id, BigInt(market), st.event_ids.map(BigInt), await pricing(st.event_ids))
              : await mv.openEventProposal(owner, id, st.question, BigInt(st.next_event_id), BigInt(market), await pricing([])),
          );
        } else if (st.status === "opening") {
          market = st.market_id;
        } else {
          throw new Error(`Proposal ${st.proposal_id} is ${st.status}; only a pledging proposal opens.`);
        }
        const creates: TransactionInstruction[] = [];
        for (let i = 0; i < st.pools_to_create; i++) creates.push(await mv.openPools(owner, id, proposer, BigInt(market), BigInt(st.next_pool_id + i)));
        if (main.length === 0) main.push(...creates.splice(0, POOLS_PER_TX));
        for (let i = 0; i < creates.length; i += POOLS_PER_TX) after.push(creates.slice(i, i + POOLS_PER_TX));
        return;
      }
      case "storage_deposit":
        await ensureUser();
        return;
      case "storage_withdraw":
      case "storage_unregister":
        throw new UnsupportedAction("Nothing to withdraw: on Solana the rent of your accounts stays with them.");
      case "request_reference":
      case "request_resolution":
        throw new UnsupportedAction(OUTLAYER);
      default:
        throw new UnsupportedAction(`${method} is not available on Solana.`);
    }
  };

  const worldPools = async (sid: number): Promise<PublicKey[]> => {
    const s = await scenario(sid);
    const out: PublicKey[] = [];
    for (const id of s.pool_ids) {
      const p = await ctx.view<{ kind: string } | null>("get_pool", { pool_id: id });
      if (p?.kind === "within") out.push(poolPda(id));
    }
    return out;
  };

  /** A token transfer: deposit, then the action its msg names, on the internal balance. */
  const transferCall = async (asset: Asset, a: Record<string, unknown>) => {
    const raw = big(a.amount, "amount");
    const msg = JSON.parse(String(a.msg ?? "{}")) as Record<string, unknown>;
    await ensureUser();
    await ensureAta(asset);
    main.push(await mv.deposit(owner, asset, raw));
    const internal = raw * 10n ** BigInt(18 - (asset === "sol" ? 9 : 6));
    const sid = msg.scenario_id === undefined ? 0 : num(msg.scenario_id, "scenario_id");
    const tier = tierOf(msg.tier);
    switch (msg.action) {
      case "deposit":
        return;
      case "split": {
        await ensureLedger(sid);
        main.push(await mv.split(owner, BigInt(sid), asset, (await scenario(sid)).root, (msg.to_masks as number[]) ?? [], internal));
        return;
      }
      case "conditional_sell":
        return trade(sid, false, internal, num(msg.sell_mask, "sell_mask"), msg);
      case "conditional_buy":
        return trade(sid, true, internal, num(msg.buy_mask, "buy_mask"), msg);
      case "post_order": {
        const mask = num(msg.mask, "mask");
        await ensureLedger(sid);
        await ensureBook(sid, mask);
        main.push(
          await mv.postOrder(owner, BigInt(sid), mask, {
            side: msg.side === "bid" ? "bid" : "ask",
            price: big(msg.price, "price"),
            amount: big(msg.amount, "amount"),
            expirySec: num(msg.expiry_sec, "expiry_sec"),
            fromReal: true,
          }),
        );
        return;
      }
      case "supply":
        await ensureDeposit(sid, tier);
        main.push(await mv.supply(owner, BigInt(sid), tier, internal));
        return;
      case "repay":
        main.push(await mv.repay(owner, owner, BigInt(sid), tier, msg.all ? U128_MAX : internal));
        payouts.add("usdc");
        return;
      case "deposit_collateral":
        await ensureLoan(sid, tier);
        main.push(await mv.depositCollateral(owner, BigInt(sid), tier, { kind: "real", asset }, internal));
        return;
      case "close_after_resolution":
        await ensureLedger(sid);
        main.push(await mv.closeAfterResolution(owner, BigInt(sid), tier, internal));
        payouts.add("sol").add("usdc");
        return;
      case "lp_deposit": {
        await ensureLedger(sid);
        await ensureRootShare(sid);
        const sol = big(msg.sol_amount, "sol_amount");
        main.push(await mv.rootDeposit(owner, BigInt(sid), sol, internal, big(msg.min_shares ?? "0", "min_shares"), await worldPools(sid)));
        payouts.add("sol").add("usdc");
        return;
      }
      case "liquidate": {
        await ensureLedger(sid);
        await ensureAta("sol");
        const repay = msg.repay_amount === "max" || msg.repay_amount === undefined ? null : big(msg.repay_amount, "repay_amount");
        const receive = msg.receive === "cash" ? "cash" : "tokens";
        main.push(
          await mv.liquidate(
            owner,
            new PublicKey(String(msg.account_id)),
            BigInt(sid),
            tier,
            { repay, budget: internal, receive, minOut: msg.min_out === undefined ? null : big(msg.min_out, "min_out") },
            await pools(sid),
          ),
        );
        payouts.add("sol").add("usdc");
        return;
      }
      case "fund_insurance":
        main.push(await mv.fundInsurance(owner, BigInt(sid), tier, internal));
        return;
      case "pledge": {
        const id = num(msg.proposal_id, "proposal_id");
        main.push(await mv.pledge(owner, BigInt(id), asset, internal, await marketEvents(id)));
        return;
      }
      default:
        throw new UnsupportedAction(`${String(msg.action)} is not available on Solana.`);
    }
  };

  /** A call to a token: `ft_transfer_call`, the faucet's `mint`, or a token account (`storage_deposit`). */
  const token = async (asset: Asset, method: string, a: Record<string, unknown>) => {
    switch (method) {
      case "ft_transfer_call":
        if (String(a.receiver_id) !== ctx.programId) throw new Error(`transfers go to the program, not ${String(a.receiver_id)}`);
        return transferCall(asset, a);
      case "mint": {
        const to = new PublicKey(String(a.account_id));
        await ensureAta(asset, to);
        main.push(await mv.faucetMint(to, asset, big(a.amount, "amount")));
        return;
      }
      case "storage_deposit":
        await ensureAta(asset, a.account_id ? new PublicKey(String(a.account_id)) : owner);
        return;
      default:
        throw new UnsupportedAction(`${method} on a token is not available on Solana.`);
    }
  };

  let deposit = 0n;
  for (const action of tx.actions as FunctionCall[]) {
    const { methodName, args } = action.params;
    deposit = BigInt(action.params.deposit ?? "0");
    if (tx.receiverId === ctx.programId) await program(methodName, args);
    else if (tx.receiverId === mv.mints.sol.toBase58()) await token("sol", methodName, args);
    else if (tx.receiverId === mv.mints.usdc.toBase58()) await token("usdc", methodName, args);
    else throw new UnsupportedAction(`unknown receiver ${tx.receiverId}`);
  }
  for (const asset of payouts) {
    await ensureAta(asset);
    main.push(await mv.withdraw(owner, asset, null));
  }
  return after.length ? { setup, main, after } : { setup, main };
}
