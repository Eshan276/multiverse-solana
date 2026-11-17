// The read side: every account the program owns, fetched in one `getProgramAccounts`, for the WASM view engine
// (`Engine.add_account` per account, then `Engine.view(method, args)`).

import type { Connection, PublicKey } from "@solana/web3.js";

import { PROGRAM_ID } from "./pda.ts";

export interface RawAccount {
  pubkey: PublicKey;
  data: Uint8Array;
}

export interface ProgramSnapshot {
  accounts: RawAccount[];
  /** The cluster clock at the snapshot's slot (unix seconds). */
  nowSec: number;
  slot: number;
}

/** The minimal engine surface the snapshot feeds (the wasm-bindgen `Engine`). */
export interface ViewEngine {
  clear(): void;
  add_account(data: Uint8Array): boolean;
  set_now(nowSec: bigint): void;
  view(method: string, argsJson: string): string;
}

export async function fetchSnapshot(connection: Connection, programId: PublicKey = PROGRAM_ID): Promise<ProgramSnapshot> {
  const [accounts, slot] = await Promise.all([
    connection.getProgramAccounts(programId, { commitment: "confirmed" }),
    connection.getSlot("confirmed"),
  ]);
  const time = await connection.getBlockTime(slot).catch(() => null);
  return {
    accounts: accounts.map((a) => ({ pubkey: a.pubkey, data: new Uint8Array(a.account.data) })),
    nowSec: time ?? Math.floor(Date.now() / 1000),
    slot,
  };
}

export function loadEngine(engine: ViewEngine, snap: ProgramSnapshot): number {
  engine.clear();
  engine.set_now(BigInt(snap.nowSec));
  let n = 0;
  for (const a of snap.accounts) if (engine.add_account(a.data)) n += 1;
  return n;
}

/** A view through the engine, parsed. Throws the NEAR panic text on errors. */
export function view<T>(engine: ViewEngine, method: string, args: Record<string, unknown> = {}): T {
  return JSON.parse(engine.view(method, JSON.stringify(args, (_k, v) => (typeof v === "bigint" ? v.toString() : v)))) as T;
}
