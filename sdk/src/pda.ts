// Program-derived addresses, the seeds of programs/multiverse/src/state.rs and the faucet.

import { PublicKey } from "@solana/web3.js";

import faucetIdl from "./idl/faucet.json" with { type: "json" };
import multiverseIdl from "./idl/multiverse.json" with { type: "json" };

export const PROGRAM_ID = new PublicKey(multiverseIdl.address);
export const FAUCET_PROGRAM_ID = new PublicKey(faucetIdl.address);
export const PYTH_RECEIVER_ID = new PublicKey("rec5EKMGg6MxZYaMdyBfgwp4d5rB9T1VQH5pJv5LtFJ");

const enc = new TextEncoder();

export function u64le(n: bigint | number): Uint8Array {
  const b = new Uint8Array(8);
  new DataView(b.buffer).setBigUint64(0, BigInt(n), true);
  return b;
}

function find(seeds: Uint8Array[], program = PROGRAM_ID): PublicKey {
  return PublicKey.findProgramAddressSync(seeds, program)[0];
}

const s = (t: string): Uint8Array => enc.encode(t);

export const configPda = (): PublicKey => find([s("config")]);
export const vaultPda = (mint: PublicKey): PublicKey => find([s("vault"), mint.toBytes()]);
export const eventPda = (id: bigint | number): PublicKey => find([s("event"), u64le(id)]);
export const marketPda = (id: bigint | number): PublicKey => find([s("market"), u64le(id)]);
export const poolPda = (id: bigint | number): PublicKey => find([s("pool"), u64le(id)]);
export const positionPda = (pool: bigint | number, owner: PublicKey): PublicKey =>
  find([s("position"), u64le(pool), owner.toBytes()]);
export const userPda = (owner: PublicKey): PublicKey => find([s("user"), owner.toBytes()]);
export const ledgerPda = (market: bigint | number, owner: PublicKey): PublicKey =>
  find([s("ledger"), u64le(market), owner.toBytes()]);
export const bookPda = (market: bigint | number, mask: number): PublicKey =>
  find([s("book"), u64le(market), Uint8Array.of(mask)]);
export const loanPda = (market: bigint | number, tier: number, owner: PublicKey): PublicKey =>
  find([s("loan"), u64le(market), Uint8Array.of(tier), owner.toBytes()]);
export const depositPda = (market: bigint | number, tier: number, owner: PublicKey): PublicKey =>
  find([s("deposit"), u64le(market), Uint8Array.of(tier), owner.toBytes()]);
export const rootSharePda = (market: bigint | number, owner: PublicKey): PublicKey =>
  find([s("root"), u64le(market), owner.toBytes()]);
export const faucetPda = (mint: PublicKey): PublicKey => find([s("faucet"), mint.toBytes()], FAUCET_PROGRAM_ID);

export const proposalPda = (id: bigint | number): PublicKey => find([s("proposal"), u64le(id)]);
export const pledgePda = (proposal: bigint | number, owner: PublicKey): PublicKey =>
  find([s("pledge"), u64le(proposal), owner.toBytes()]);

/** The canonical key of an event set: ids ascending, zero-padded to three, as little-endian u64s. */
export function setSeed(ids: readonly (bigint | number)[]): Uint8Array {
  const sorted = ids.map(BigInt).sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  const out = new Uint8Array(24);
  sorted.slice(0, 3).forEach((id, i) => out.set(u64le(id), i * 8));
  return out;
}

/** The index of a market proposal's event set. */
export const setIndexPda = (ids: readonly (bigint | number)[]): PublicKey => find([s("set"), setSeed(ids)]);

/** `sha256(lowercase_ascii(trim(question)))`, as the program hashes it. */
export async function questionHash(question: string): Promise<Uint8Array> {
  const normal = question.trim().replace(/[A-Z]/g, (c) => c.toLowerCase());
  return new Uint8Array(await globalThis.crypto.subtle.digest("SHA-256", enc.encode(normal)));
}

/** The index of a new-event proposal's question. */
export const questionIndexPda = async (question: string): Promise<PublicKey> => find([s("question"), await questionHash(question)]);
