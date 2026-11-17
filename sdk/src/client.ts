// Instruction builders for every program call. Each returns plain `TransactionInstruction`s; `Mv.tx` wraps a
// list with the compute budget. Core calls work on the internal balances, so a call that spends real tokens is
// `deposit` + call, and one that pays out is call + `withdraw`, in the same transaction.

import { BN, Program, type Provider } from "@anchor-lang/core";
import { Buffer } from "buffer";
import {
  ASSOCIATED_TOKEN_PROGRAM_ID,
  createAssociatedTokenAccountIdempotentInstruction,
  getAssociatedTokenAddressSync,
  TOKEN_PROGRAM_ID,
} from "@solana/spl-token";
import {
  type AccountMeta,
  type Connection,
  PublicKey,
  SystemProgram,
  Transaction,
  type TransactionInstruction,
} from "@solana/web3.js";

import { budget } from "./budget.ts";
import type { Faucet } from "./idl/faucet.ts";
import faucetIdl from "./idl/faucet.json" with { type: "json" };
import type { Multiverse } from "./idl/multiverse.ts";
import multiverseIdl from "./idl/multiverse.json" with { type: "json" };
import {
  bookPda,
  configPda,
  depositPda,
  eventPda,
  faucetPda,
  ledgerPda,
  loanPda,
  marketPda,
  pledgePda,
  poolPda,
  positionPda,
  proposalPda,
  questionIndexPda,
  setIndexPda,
  rootSharePda,
  userPda,
  vaultPda,
} from "./pda.ts";
import type { AssetName } from "./units.ts";

export type Ix = TransactionInstruction;
export type Tier = "safe" | "normal" | "bold";
export const TIER_CODE: Record<Tier, number> = { normal: 0, safe: 1, bold: 2 };
export const TIERS: readonly Tier[] = ["safe", "normal", "bold"];

export type PoolKindArg =
  | { kind: "within"; world: number }
  | { kind: "between"; mask0: number; mask1: number }
  | { kind: "spot" };

export type CollateralArg = { kind: "real"; asset: AssetName } | { kind: "verse"; asset: AssetName; mask: number };

export const PAUSE_FLAGS = ["trade", "mint", "transfer", "lend", "liquidate", "oracle", "pledge", "exit"] as const;
export type PauseFlagName = (typeof PAUSE_FLAGS)[number];
export const pauseBits = (flags: readonly PauseFlagName[]): number =>
  flags.reduce((b, f) => b | (1 << PAUSE_FLAGS.indexOf(f)), 0);

/** A new event's opening shape: the odds of outcome 0 and each outcome's SOL price multiplier, in bps. */
export interface OpeningTermsArg {
  odds0Bps: number;
  multBps: [number, number];
}

/** What the end of a proposal needs to know about it. */
export interface ProposalRef {
  id: bigint;
  proposer: PublicKey;
  kind: "market" | "new_event";
  /** A market proposal's events. */
  events: readonly bigint[];
  /** A new event's question. */
  question: string;
}

/** The index a live proposal holds: its event set's or its question's. */
export const proposalIndex = (p: ProposalRef): Promise<PublicKey> =>
  p.kind === "market" ? Promise.resolve(setIndexPda(p.events)) : questionIndexPda(p.question);

const terms = (t: OpeningTermsArg) => ({ odds0Bps: t.odds0Bps, multBps: t.multBps });

export interface PlanFill {
  orderId: bigint;
  amount: bigint;
}

const bn = (x: bigint | number): BN => new BN(x.toString());
const optBn = (x: bigint | null | undefined): BN | null => (x === null || x === undefined ? null : bn(x));
const asset = (a: AssetName) => (a === "sol" ? { sol: {} } : { usdc: {} });
const tierCode = (t: Tier): number => TIER_CODE[t];

function poolKind(k: PoolKindArg) {
  switch (k.kind) {
    case "within":
      return { within: { world: k.world } };
    case "between":
      return { between: { mask0: k.mask0, mask1: k.mask1 } };
    case "spot":
      return { spot: {} };
  }
}

function collateral(c: CollateralArg) {
  return c.kind === "real" ? { real: { 0: asset(c.asset) } } : { verse: { asset: asset(c.asset), mask: c.mask } };
}

const meta = (pubkey: PublicKey, isWritable: boolean): AccountMeta => ({ pubkey, isSigner: false, isWritable });

/** Remaining accounts are all written back: pools and books by trades, events by `create_market`, markets by the oracle. */
export const writable = (keys: readonly PublicKey[]): AccountMeta[] => keys.map((k) => meta(k, true));
export const readOnly = (keys: readonly PublicKey[]): AccountMeta[] => keys.map((k) => meta(k, false));

export interface Mints {
  sol: PublicKey;
  usdc: PublicKey;
}

export class Mv {
  readonly program: Program<Multiverse>;
  readonly faucet: Program<Faucet>;

  constructor(
    readonly connection: Connection,
    readonly mints: Mints,
  ) {
    const provider: Provider = { connection };
    this.program = new Program(multiverseIdl as Multiverse, provider);
    this.faucet = new Program(faucetIdl as Faucet, provider);
  }

  /** Reads the mints from the config account. */
  static async load(connection: Connection): Promise<Mv> {
    const probe = new Mv(connection, { sol: PublicKey.default, usdc: PublicKey.default });
    const c = await probe.program.account.config.fetch(configPda());
    return new Mv(connection, { sol: c.assets[0].mint, usdc: c.assets[1].mint });
  }

  get m() {
    return this.program.methods;
  }

  mint(a: AssetName): PublicKey {
    return a === "sol" ? this.mints.sol : this.mints.usdc;
  }

  ata(owner: PublicKey, a: AssetName): PublicKey {
    return getAssociatedTokenAddressSync(this.mint(a), owner, true);
  }

  /** Wraps the instructions with the heap frame and CU limit. */
  tx(ixs: readonly Ix[], units?: number): Transaction {
    const t = new Transaction();
    t.add(...budget(units), ...ixs);
    return t;
  }

  // ---------------------------------------------------------------------------------------------------------
  // Accounts and real tokens
  // ---------------------------------------------------------------------------------------------------------

  createAta(payer: PublicKey, owner: PublicKey, a: AssetName): Ix {
    return createAssociatedTokenAccountIdempotentInstruction(
      payer,
      this.ata(owner, a),
      owner,
      this.mint(a),
      TOKEN_PROGRAM_ID,
      ASSOCIATED_TOKEN_PROGRAM_ID,
    );
  }

  openUser(owner: PublicKey): Promise<Ix> {
    return this.m.openUser().accountsStrict({ user: userPda(owner), owner, systemProgram: SystemProgram.programId }).instruction();
  }

  openLedger(market: bigint, owner: PublicKey, payer = owner): Promise<Ix> {
    return this.m
      .openLedger(bn(market), owner)
      .accountsStrict({ ledger: ledgerPda(market, owner), market: marketPda(market), payer, systemProgram: SystemProgram.programId })
      .instruction();
  }

  closeLedger(market: bigint, owner: PublicKey): Promise<Ix> {
    return this.m.closeLedger().accountsStrict({ ledger: ledgerPda(market, owner), owner }).instruction();
  }

  /** Real tokens from the owner's token account into the internal balance. */
  deposit(owner: PublicKey, a: AssetName, raw: bigint): Promise<Ix> {
    return this.m
      .deposit(bn(raw))
      .accountsStrict({
        config: configPda(),
        user: userPda(owner),
        from: this.ata(owner, a),
        vault: vaultPda(this.mint(a)),
        owner,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .instruction();
  }

  /** The internal balance (or `amount` of it, internal units) back to the wallet; dust under a raw unit stays. */
  withdraw(owner: PublicKey, a: AssetName, amount: bigint | null = null): Promise<Ix> {
    return this.m
      .withdraw(optBn(amount))
      .accountsStrict({
        config: configPda(),
        user: userPda(owner),
        to: this.ata(owner, a),
        vault: vaultPda(this.mint(a)),
        owner,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .instruction();
  }

  transferVerse(owner: PublicKey, to: PublicKey, market: bigint, a: AssetName, mask: number, amount: bigint): Promise<Ix> {
    return this.m
      .transferVerse(asset(a), mask, bn(amount))
      .accountsStrict({ config: configPda(), from: ledgerPda(market, owner), to: ledgerPda(market, to), owner })
      .instruction();
  }

  /** Faucet: mints `raw` test tokens to the owner's token account. */
  faucetMint(owner: PublicKey, a: AssetName, raw: bigint): Promise<Ix> {
    const mint = this.mint(a);
    return this.faucet.methods
      .mint(bn(raw))
      .accountsStrict({ faucet: faucetPda(mint), mint, to: this.ata(owner, a), tokenProgram: TOKEN_PROGRAM_ID })
      .instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Verse tokens
  // ---------------------------------------------------------------------------------------------------------

  private verse(market: bigint, owner: PublicKey) {
    return { config: configPda(), market: marketPda(market), user: userPda(owner), ledger: ledgerPda(market, owner), owner };
  }

  split(owner: PublicKey, market: bigint, a: AssetName, from: number, to: readonly number[], amount: bigint): Promise<Ix> {
    return this.m.split(asset(a), from, Buffer.from(to), bn(amount)).accountsStrict(this.verse(market, owner)).instruction();
  }

  merge(owner: PublicKey, market: bigint, a: AssetName, from: readonly number[], to: number, amount: bigint): Promise<Ix> {
    return this.m.merge(asset(a), Buffer.from(from), to, bn(amount)).accountsStrict(this.verse(market, owner)).instruction();
  }

  redeem(owner: PublicKey, market: bigint, a: AssetName, mask: number, amount: bigint): Promise<Ix> {
    return this.m.redeem(asset(a), mask, bn(amount)).accountsStrict(this.verse(market, owner)).instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Events, markets, oracle
  // ---------------------------------------------------------------------------------------------------------

  createEvent(
    owner: PublicKey,
    id: bigint,
    e: { question: string; outcomeNames: string[]; rule: string; deadlineSec: number; source?: string; category?: number },
  ): Promise<Ix> {
    return this.m
      .createEvent(e.question, e.outcomeNames, e.rule, bn(e.deadlineSec), e.source ?? "", e.category ?? 0)
      .accountsStrict({ config: configPda(), event: eventPda(id), owner, systemProgram: SystemProgram.programId })
      .instruction();
  }

  createMarket(owner: PublicKey, id: bigint, events: readonly bigint[]): Promise<Ix> {
    return this.m
      .createMarket()
      .accountsStrict({ config: configPda(), market: marketPda(id), owner, systemProgram: SystemProgram.programId })
      .remainingAccounts(writable(events.map(eventPda)))
      .instruction();
  }

  /** `markets`: every market of the event (they halt, unhalt or resolve with it). */
  reportOutcome(caller: PublicKey, event: bigint, outcome: number, evidence: string, markets: readonly bigint[]): Promise<Ix> {
    return this.m
      .reportOutcome(outcome, evidence)
      .accountsStrict({ config: configPda(), event: eventPda(event), caller })
      .remainingAccounts(writable(markets.map(marketPda)))
      .instruction();
  }

  dispute(caller: PublicKey, event: bigint, markets: readonly bigint[]): Promise<Ix> {
    return this.m
      .dispute()
      .accountsStrict({ config: configPda(), event: eventPda(event), caller })
      .remainingAccounts(writable(markets.map(marketPda)))
      .instruction();
  }

  finalize(caller: PublicKey, event: bigint, markets: readonly bigint[]): Promise<Ix> {
    return this.m
      .finalize()
      .accountsStrict({ config: configPda(), event: eventPda(event), caller })
      .remainingAccounts(writable(markets.map(marketPda)))
      .instruction();
  }

  adminResolve(caller: PublicKey, event: bigint, outcome: number, markets: readonly bigint[]): Promise<Ix> {
    return this.m
      .adminResolve(outcome)
      .accountsStrict({ config: configPda(), event: eventPda(event), caller })
      .remainingAccounts(writable(markets.map(marketPda)))
      .instruction();
  }

  reportReference(caller: PublicKey, price: bigint, observedAt: number): Promise<Ix> {
    return this.m.reportReference(bn(price), bn(observedAt)).accountsStrict({ config: configPda(), caller }).instruction();
  }

  refreshReferencePyth(priceUpdate: PublicKey): Promise<Ix> {
    return this.m.refreshReferencePyth().accountsStrict({ config: configPda(), priceUpdate }).instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Pools
  // ---------------------------------------------------------------------------------------------------------

  /** Owner: pool `id` (the config's `pool_count + 1`), seeded from the owner's ledger (real balance for spot). */
  createPool(owner: PublicKey, id: bigint, market: bigint | null, kind: PoolKindArg, amount0: bigint, amount1: bigint): Promise<Ix> {
    return this.m
      .createPool(poolKind(kind), bn(amount0), bn(amount1))
      .accountsStrict({
        config: configPda(),
        market: market === null ? null : marketPda(market),
        pool: poolPda(id),
        position: positionPda(id, owner),
        user: userPda(owner),
        ledger: market === null ? null : ledgerPda(market, owner),
        owner,
        systemProgram: SystemProgram.programId,
      })
      .instruction();
  }

  openPosition(owner: PublicKey, pool: bigint): Promise<Ix> {
    return this.m
      .openPosition(bn(pool))
      .accountsStrict({ pool: poolPda(pool), position: positionPda(pool, owner), owner, systemProgram: SystemProgram.programId })
      .instruction();
  }

  private liquidity(owner: PublicKey, pool: bigint, market: bigint) {
    return {
      config: configPda(),
      pool: poolPda(pool),
      position: positionPda(pool, owner),
      user: userPda(owner),
      ledger: market === 0n ? null : ledgerPda(market, owner),
      owner,
    };
  }

  /** `market` 0 for the spot pool. */
  addLiquidity(owner: PublicKey, pool: bigint, market: bigint, amount0: bigint, amount1: bigint, minLiquidity = 0n): Promise<Ix> {
    return this.m
      .addLiquidity(bn(amount0), bn(amount1), bn(minLiquidity))
      .accountsStrict(this.liquidity(owner, pool, market))
      .instruction();
  }

  removeLiquidity(owner: PublicKey, pool: bigint, market: bigint, liquidity: bigint, min0 = 0n, min1 = 0n): Promise<Ix> {
    return this.m
      .removeLiquidity(bn(liquidity), bn(min0), bn(min1))
      .accountsStrict(this.liquidity(owner, pool, market))
      .instruction();
  }

  swap(owner: PublicKey, pool: bigint, market: bigint, zeroForOne: boolean, amountIn: bigint, minOut: bigint): Promise<Ix> {
    const spot = market === 0n;
    return this.m
      .swap(zeroForOne, bn(amountIn), bn(minOut))
      .accountsStrict({
        config: configPda(),
        market: spot ? null : marketPda(market),
        pool: poolPda(pool),
        user: userPda(owner),
        ledger: spot ? null : ledgerPda(market, owner),
        owner,
      })
      .instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Order book
  // ---------------------------------------------------------------------------------------------------------

  openBook(payer: PublicKey, market: bigint, mask: number): Promise<Ix> {
    return this.m
      .openBook(mask)
      .accountsStrict({ market: marketPda(market), book: bookPda(market, mask), payer, systemProgram: SystemProgram.programId })
      .instruction();
  }

  private book(owner: PublicKey, market: bigint, mask: number) {
    return { ...this.verse(market, owner), book: bookPda(market, mask) };
  }

  postOrder(
    owner: PublicKey,
    market: bigint,
    mask: number,
    o: { side: "bid" | "ask"; price: bigint; amount: bigint; expirySec: number; fromReal: boolean },
  ): Promise<Ix> {
    return this.m
      .postOrder(o.side === "bid" ? { bid: {} } : { ask: {} }, bn(o.price), bn(o.amount), bn(o.expirySec), o.fromReal)
      .accountsStrict(this.book(owner, market, mask))
      .instruction();
  }

  cancelOrder(owner: PublicKey, market: bigint, mask: number, orderId: bigint): Promise<Ix> {
    return this.m.cancelOrder(bn(orderId)).accountsStrict(this.book(owner, market, mask)).instruction();
  }

  settleOrders(owner: PublicKey, market: bigint, mask: number): Promise<Ix> {
    return this.m.settleOrders().accountsStrict(this.book(owner, market, mask)).instruction();
  }

  fillOrder(owner: PublicKey, market: bigint, mask: number, orderId: bigint, amount: bigint, limitPrice: bigint): Promise<Ix> {
    return this.m.fillOrder(bn(orderId), bn(amount), bn(limitPrice)).accountsStrict(this.book(owner, market, mask)).instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Router and Root LP
  // ---------------------------------------------------------------------------------------------------------

  /**
   * A conditional sell (real SOL into USDC in the worlds of `mask`) or buy. `pools`: the world pools used (all of
   * the market's pools when borrowing); `books`: the books of the planned fills.
   */
  conditionalTrade(
    owner: PublicKey,
    market: bigint,
    t: {
      buy: boolean;
      amount: bigint;
      mask: number;
      plans?: PlanFill[][];
      minOut?: bigint[];
      toLending?: boolean;
      borrow?: bigint;
      tier?: Tier;
      pools: PublicKey[];
      books?: PublicKey[];
    },
  ): Promise<Ix> {
    const lending = Boolean(t.toLending) || (t.borrow ?? 0n) > 0n;
    return this.m
      .conditionalTrade(
        t.buy,
        bn(t.amount),
        t.mask,
        (t.plans ?? []).map((p) => p.map((f) => ({ orderId: bn(f.orderId), amount: bn(f.amount) }))),
        (t.minOut ?? []).map(bn),
        Boolean(t.toLending),
        bn(t.borrow ?? 0n),
      )
      .accountsStrict({
        ...this.verse(market, owner),
        loan: lending ? loanPda(market, tierCode(t.tier ?? "normal"), owner) : null,
      })
      .remainingAccounts(writable([...t.pools, ...(t.books ?? [])]))
      .instruction();
  }

  closeAfterResolution(owner: PublicKey, market: bigint, tier: Tier, budgetUsdc: bigint | null = null): Promise<Ix> {
    return this.m
      .closeAfterResolution(optBn(budgetUsdc))
      .accountsStrict({ ...this.verse(market, owner), loan: loanPda(market, tierCode(tier), owner) })
      .instruction();
  }

  openRootShare(owner: PublicKey, market: bigint): Promise<Ix> {
    return this.m
      .openRootShare()
      .accountsStrict({ market: marketPda(market), share: rootSharePda(market, owner), owner, systemProgram: SystemProgram.programId })
      .instruction();
  }

  /** `pools`: the market's world pools. */
  rootDeposit(owner: PublicKey, market: bigint, sol: bigint, usdc: bigint, minShares: bigint, pools: PublicKey[]): Promise<Ix> {
    return this.m
      .rootDeposit(bn(sol), bn(usdc), bn(minShares))
      .accountsStrict({ ...this.verse(market, owner), share: rootSharePda(market, owner) })
      .remainingAccounts(writable(pools))
      .instruction();
  }

  rootWithdraw(owner: PublicKey, market: bigint, shares: bigint, minSol: bigint[], minUsdc: bigint[], pools: PublicKey[]): Promise<Ix> {
    return this.m
      .rootWithdraw(bn(shares), minSol.map(bn), minUsdc.map(bn))
      .accountsStrict({ ...this.verse(market, owner), share: rootSharePda(market, owner) })
      .remainingAccounts(writable(pools))
      .instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Proposals and pledges
  // ---------------------------------------------------------------------------------------------------------

  /** `pricing`: the anchor markets and their pools (the goal is priced now). */
  async proposeEvent(
    proposer: PublicKey,
    id: bigint,
    e: { question: string; outcomeNames: string[]; rule: string; source: string; deadlineSec: number; category: number; terms: OpeningTermsArg },
    pricing: PublicKey[],
  ): Promise<Ix> {
    return this.m
      .proposeEvent(e.question, e.outcomeNames, e.rule, e.source, bn(e.deadlineSec), e.category, terms(e.terms))
      .accountsStrict({
        config: configPda(),
        proposal: proposalPda(id),
        index: await questionIndexPda(e.question),
        user: userPda(proposer),
        proposer,
        systemProgram: SystemProgram.programId,
      })
      .remainingAccounts(readOnly(pricing))
      .instruction();
  }

  /** `pricing`: every market of one of the events, the anchor and reference markets, and their pools. */
  proposeMarket(proposer: PublicKey, id: bigint, events: readonly bigint[], pricing: PublicKey[]): Promise<Ix> {
    return this.m
      .proposeMarket(events.map(bn))
      .accountsStrict({
        config: configPda(),
        proposal: proposalPda(id),
        index: setIndexPda(events),
        user: userPda(proposer),
        proposer,
        systemProgram: SystemProgram.programId,
      })
      .remainingAccounts([...writable(events.map(eventPda)), ...readOnly(pricing)])
      .instruction();
  }

  private async endAccounts(p: ProposalRef, caller: PublicKey) {
    return {
      config: configPda(),
      proposal: proposalPda(p.id),
      index: await proposalIndex(p),
      proposerUser: userPda(p.proposer),
      proposer: p.proposer,
      caller,
    };
  }

  async cancelProposal(caller: PublicKey, p: ProposalRef): Promise<Ix> {
    return this.m
      .cancelProposal()
      .accountsStrict(await this.endAccounts(p, caller))
      .remainingAccounts(writable(p.events.map(eventPda)))
      .instruction();
  }

  async rejectProposal(owner: PublicKey, p: ProposalRef, forfeitBond: boolean): Promise<Ix> {
    return this.m.rejectProposal(forfeitBond).accountsStrict(await this.endAccounts(p, owner)).instruction();
  }

  /** Anyone: applies an ended proposal's status (a no-op while it lives). */
  async settleProposal(caller: PublicKey, p: ProposalRef): Promise<Ix> {
    return this.m
      .settleProposal()
      .accountsStrict(await this.endAccounts(p, caller))
      .remainingAccounts(writable(p.events.map(eventPda)))
      .instruction();
  }

  /** `pricing` is needed only when the terms change. */
  approveProposal(owner: PublicKey, id: bigint, proposer: PublicKey, t: OpeningTermsArg | null, pricing: PublicKey[] = []): Promise<Ix> {
    return this.m
      .approveProposal(t ? terms(t) : null)
      .accountsStrict({ config: configPda(), proposal: proposalPda(id), proposer, owner })
      .remainingAccounts(readOnly(pricing))
      .instruction();
  }

  topUpProposal(payer: PublicKey, id: bigint, lamports: bigint): Promise<Ix> {
    return this.m
      .topUpProposal(bn(lamports))
      .accountsStrict({ config: configPda(), proposal: proposalPda(id), payer, systemProgram: SystemProgram.programId })
      .instruction();
  }

  /** From the internal balance. `events`: a market proposal's events. */
  pledge(owner: PublicKey, id: bigint, a: AssetName, amount: bigint, events: readonly bigint[]): Promise<Ix> {
    return this.m
      .pledge(asset(a), bn(amount))
      .accountsStrict({
        config: configPda(),
        proposal: proposalPda(id),
        pledge: pledgePda(id, owner),
        user: userPda(owner),
        owner,
        systemProgram: SystemProgram.programId,
      })
      .remainingAccounts(readOnly(events.map(eventPda)))
      .instruction();
  }

  private pledgeOut(owner: PublicKey, id: bigint) {
    return { config: configPda(), proposal: proposalPda(id), pledge: pledgePda(id, owner), user: userPda(owner), owner };
  }

  /** Into the internal balance; `null` = all of that asset. */
  withdrawPledge(owner: PublicKey, id: bigint, sol: bigint | null, usdc: bigint | null, events: readonly bigint[]): Promise<Ix> {
    return this.m
      .withdrawPledge(optBn(sol), optBn(usdc))
      .accountsStrict(this.pledgeOut(owner, id))
      .remainingAccounts(readOnly(events.map(eventPda)))
      .instruction();
  }

  claimUnused(owner: PublicKey, id: bigint): Promise<Ix> {
    return this.m.claimUnused().accountsStrict(this.pledgeOut(owner, id)).instruction();
  }

  /** `pools`: every pool of the market. */
  seedWithdraw(owner: PublicKey, id: bigint, market: bigint, shares: bigint | null, minSol: bigint[], minUsdc: bigint[], pools: PublicKey[]): Promise<Ix> {
    return this.m
      .seedWithdraw(optBn(shares), minSol.map(bn), minUsdc.map(bn))
      .accountsStrict({
        config: configPda(),
        proposal: proposalPda(id),
        pledge: pledgePda(id, owner),
        market: marketPda(market),
        user: userPda(owner),
        ledger: ledgerPda(market, owner),
        owner,
      })
      .remainingAccounts(writable(pools))
      .instruction();
  }

  /** `market`: the next market id. `pricing` as for `proposeMarket`. */
  openMarketProposal(payer: PublicKey, id: bigint, market: bigint, events: readonly bigint[], pricing: PublicKey[]): Promise<Ix> {
    return this.m
      .openMarketProposal()
      .accountsStrict({
        config: configPda(),
        proposal: proposalPda(id),
        market: marketPda(market),
        index: setIndexPda(events),
        payer,
        systemProgram: SystemProgram.programId,
      })
      .remainingAccounts([...writable(events.map(eventPda)), ...readOnly(pricing)])
      .instruction();
  }

  /** `event`, `market`: the next ids. `pricing`: the anchor markets and their pools. */
  async openEventProposal(payer: PublicKey, id: bigint, question: string, event: bigint, market: bigint, pricing: PublicKey[]): Promise<Ix> {
    return this.m
      .openEventProposal()
      .accountsStrict({
        config: configPda(),
        proposal: proposalPda(id),
        event: eventPda(event),
        market: marketPda(market),
        index: await questionIndexPda(question),
        payer,
        systemProgram: SystemProgram.programId,
      })
      .remainingAccounts(readOnly(pricing))
      .instruction();
  }

  /** Creates the opening's next pool; `pool`: the next pool id. */
  openPools(payer: PublicKey, id: bigint, proposer: PublicKey, market: bigint, pool: bigint): Promise<Ix> {
    return this.m
      .openPools()
      .accountsStrict({
        config: configPda(),
        proposal: proposalPda(id),
        market: marketPda(market),
        pool: poolPda(pool),
        proposerUser: userPda(proposer),
        proposer,
        payer,
        systemProgram: SystemProgram.programId,
      })
      .instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Lending
  // ---------------------------------------------------------------------------------------------------------

  openLoan(owner: PublicKey, market: bigint, tier: Tier): Promise<Ix> {
    return this.m
      .openLoan(tierCode(tier))
      .accountsStrict({ market: marketPda(market), loan: loanPda(market, tierCode(tier), owner), owner, systemProgram: SystemProgram.programId })
      .instruction();
  }

  openDeposit(owner: PublicKey, market: bigint, tier: Tier): Promise<Ix> {
    return this.m
      .openDeposit(tierCode(tier))
      .accountsStrict({
        market: marketPda(market),
        deposit: depositPda(market, tierCode(tier), owner),
        owner,
        systemProgram: SystemProgram.programId,
      })
      .instruction();
  }

  private supplyAccounts(owner: PublicKey, market: bigint, tier: Tier) {
    return {
      config: configPda(),
      market: marketPda(market),
      user: userPda(owner),
      deposit: depositPda(market, tierCode(tier), owner),
      owner,
    };
  }

  supply(owner: PublicKey, market: bigint, tier: Tier, amount: bigint): Promise<Ix> {
    return this.m.supply(bn(amount)).accountsStrict(this.supplyAccounts(owner, market, tier)).instruction();
  }

  withdrawSupply(owner: PublicKey, market: bigint, tier: Tier, amount: bigint | null = null): Promise<Ix> {
    return this.m.withdrawSupply(optBn(amount)).accountsStrict(this.supplyAccounts(owner, market, tier)).instruction();
  }

  fundInsurance(owner: PublicKey, market: bigint, tier: Tier, amount: bigint): Promise<Ix> {
    return this.m
      .fundInsurance(tierCode(tier), bn(amount))
      .accountsStrict({ config: configPda(), market: marketPda(market), user: userPda(owner), owner })
      .instruction();
  }

  withdrawInsurance(owner: PublicKey, market: bigint, tier: Tier, amount: bigint): Promise<Ix> {
    return this.m
      .withdrawInsurance(tierCode(tier), bn(amount))
      .accountsStrict({ config: configPda(), market: marketPda(market), user: userPda(owner), owner })
      .instruction();
  }

  private loanAccounts(owner: PublicKey, market: bigint, tier: Tier, withLedger: boolean) {
    return {
      config: configPda(),
      market: marketPda(market),
      user: userPda(owner),
      ledger: withLedger ? ledgerPda(market, owner) : null,
      loan: loanPda(market, tierCode(tier), owner),
      owner,
    };
  }

  depositCollateral(owner: PublicKey, market: bigint, tier: Tier, piece: CollateralArg, amount: bigint): Promise<Ix> {
    return this.m
      .depositCollateral(collateral(piece), bn(amount))
      .accountsStrict(this.loanAccounts(owner, market, tier, piece.kind === "verse"))
      .instruction();
  }

  /** `pools`: every pool of the market while there is debt (the withdrawal is priced). */
  withdrawCollateral(owner: PublicKey, market: bigint, tier: Tier, piece: CollateralArg, amount: bigint, pools: PublicKey[] = []): Promise<Ix> {
    return this.m
      .withdrawCollateral(collateral(piece), bn(amount))
      .accountsStrict(this.loanAccounts(owner, market, tier, piece.kind === "verse"))
      .remainingAccounts(writable(pools))
      .instruction();
  }

  /** `pools`: every pool of the market. */
  borrow(owner: PublicKey, market: bigint, tier: Tier, amount: bigint, pools: PublicKey[]): Promise<Ix> {
    return this.m
      .borrow(bn(amount))
      .accountsStrict(this.loanAccounts(owner, market, tier, false))
      .remainingAccounts(writable(pools))
      .instruction();
  }

  /** Repays `borrower`'s loan from the payer's real USDC, at most `maxAmount`. */
  repay(payer: PublicKey, borrower: PublicKey, market: bigint, tier: Tier, maxAmount: bigint): Promise<Ix> {
    return this.m
      .repay(bn(maxAmount))
      .accountsStrict({
        config: configPda(),
        market: marketPda(market),
        user: userPda(payer),
        loan: loanPda(market, tierCode(tier), borrower),
        payer,
      })
      .instruction();
  }

  liquidate(
    liquidator: PublicKey,
    borrower: PublicKey,
    market: bigint,
    tier: Tier,
    l: { repay: bigint | null; budget: bigint; receive: "tokens" | "cash"; minOut: bigint | null },
    pools: PublicKey[],
  ): Promise<Ix> {
    return this.m
      .liquidate(optBn(l.repay), bn(l.budget), l.receive === "cash" ? { cash: {} } : { tokens: {} }, optBn(l.minOut))
      .accountsStrict({
        config: configPda(),
        market: marketPda(market),
        loan: loanPda(market, tierCode(tier), borrower),
        user: userPda(liquidator),
        ledger: ledgerPda(market, liquidator),
        liquidator,
      })
      .remainingAccounts(writable(pools))
      .instruction();
  }

  writeOffBadDebt(caller: PublicKey, borrower: PublicKey, market: bigint, tier: Tier, pools: PublicKey[]): Promise<Ix> {
    return this.m
      .writeOffBadDebt()
      .accountsStrict({ config: configPda(), market: marketPda(market), loan: loanPda(market, tierCode(tier), borrower), caller })
      .remainingAccounts(writable(pools))
      .instruction();
  }

  accrue(market: bigint): Promise<Ix> {
    return this.m.accrue().accountsStrict({ market: marketPda(market) }).instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Admin
  // ---------------------------------------------------------------------------------------------------------

  initialize(owner: PublicKey, disputeWindowSec: number): Promise<Ix> {
    return this.m
      .initialize(bn(disputeWindowSec))
      .accountsStrict({
        config: configPda(),
        solMint: this.mints.sol,
        usdcMint: this.mints.usdc,
        solVault: vaultPda(this.mints.sol),
        usdcVault: vaultPda(this.mints.usdc),
        owner,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .instruction();
  }

  private ownerOnly(owner: PublicKey) {
    return { config: configPda(), owner };
  }

  private ownerMarket(owner: PublicKey, market: bigint) {
    return { config: configPda(), market: marketPda(market), owner };
  }

  setDemoRecord(owner: PublicKey, record: unknown): Promise<Ix> {
    return this.m.setDemoRecord(JSON.stringify(record)).accountsStrict(this.ownerOnly(owner)).instruction();
  }

  /** The anchor markets new markets take their SOL price from (the rest of the catalogue's parameters kept). */
  async setMarketAnchors(owner: PublicKey, anchors: readonly bigint[]): Promise<Ix> {
    const config = await this.program.account.config.fetch(configPda());
    const params = { ...config.marketParams, anchors: [0, 1, 2].map((i) => bn(anchors[i] ?? 0n)) };
    return this.m.setMarketParams(params).accountsStrict(this.ownerOnly(owner)).instruction();
  }

  setReporter(owner: PublicKey, reporter: PublicKey | null): Promise<Ix> {
    return this.m.setReporter(reporter).accountsStrict(this.ownerOnly(owner)).instruction();
  }

  setGuardian(owner: PublicKey, guardian: PublicKey | null): Promise<Ix> {
    return this.m.setGuardian(guardian).accountsStrict(this.ownerOnly(owner)).instruction();
  }

  /** The TWAP window (at least 64 s): how long a pool's average must cover before a price is trusted. */
  async setTwapWindow(owner: PublicKey, sec: number): Promise<Ix> {
    const config = await this.program.account.config.fetch(configPda());
    return this.m.setParams({ ...config.params, twapWindowSec: bn(sec) }).accountsStrict(this.ownerOnly(owner)).instruction();
  }

  setDisputeWindow(owner: PublicKey, sec: number): Promise<Ix> {
    return this.m.setDisputeWindow(bn(sec)).accountsStrict(this.ownerOnly(owner)).instruction();
  }

  setMarketPriceConfig(
    owner: PublicKey,
    market: bigint,
    c: { minAgeSec: number; minDepth: bigint; reference: boolean; maxDeviation: bigint; maxHaircut: bigint },
  ): Promise<Ix> {
    return this.m
      .setMarketPriceConfig({
        minAgeSec: bn(c.minAgeSec),
        minDepth: bn(c.minDepth),
        reference: c.reference,
        maxDeviation: bn(c.maxDeviation),
        maxHaircut: bn(c.maxHaircut),
      })
      .accountsStrict(this.ownerMarket(owner, market))
      .instruction();
  }

  setListed(owner: PublicKey, market: bigint, listed: boolean): Promise<Ix> {
    return this.m.setListed(listed).accountsStrict(this.ownerMarket(owner, market)).instruction();
  }

  setLookupTable(owner: PublicKey, market: bigint, table: PublicKey): Promise<Ix> {
    return this.m.setLookupTable(table).accountsStrict(this.ownerMarket(owner, market)).instruction();
  }

  setTierFrozen(owner: PublicKey, market: bigint, tier: Tier, frozen: boolean): Promise<Ix> {
    return this.m.setTierFrozen(tierCode(tier), frozen).accountsStrict(this.ownerMarket(owner, market)).instruction();
  }

  /** Owner or guardian. */
  pause(caller: PublicKey, flags: readonly PauseFlagName[], reason: string): Promise<Ix> {
    return this.m.pause(pauseBits(flags), reason).accountsStrict({ config: configPda(), caller }).instruction();
  }

  unpause(owner: PublicKey, flags: readonly PauseFlagName[], liquidationGraceSec: number | null = null): Promise<Ix> {
    return this.m
      .unpause(pauseBits(flags), liquidationGraceSec === null ? null : bn(liquidationGraceSec))
      .accountsStrict(this.ownerOnly(owner))
      .instruction();
  }

  // ---------------------------------------------------------------------------------------------------------
  // Faucet admin
  // ---------------------------------------------------------------------------------------------------------

  initFaucet(owner: PublicKey, mint: PublicKey, symbol: string, maxMintPerCall: bigint): Promise<Ix> {
    return this.faucet.methods
      .initFaucet(symbol, bn(maxMintPerCall))
      .accountsStrict({ faucet: faucetPda(mint), mint, owner, systemProgram: SystemProgram.programId })
      .instruction();
  }
}
