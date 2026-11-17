// The read source on Solana. Program views run in the browser: every account the program owns is fetched with one
// `getProgramAccounts`, loaded into the WASM view engine (crates/multiverse-wasm, the program's own logic), and the
// engine answers the NEAR view methods with the NEAR JSON. Token views (`ft_balance_of`, `faucet_config`, ...) are
// answered from the token accounts. One snapshot serves every view for a short while; a transaction drops it.

import { faucetPda, FAUCET_PROGRAM_ID, PROGRAM_ID } from "@multiverse/sdk";
import { getAssociatedTokenAddressSync } from "@solana/spl-token";
import { Connection, PublicKey } from "@solana/web3.js";

import type { AccountInfo, ReadSource } from "../data/source";
import { ENV } from "../env";
import type { TxOutcome } from "./outcome";

export class TransportError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "TransportError";
  }
}

export class ChainError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "ChainError";
  }
}

export const isTransportError = (e: unknown): boolean => e instanceof TransportError;

/** How long one snapshot answers views before the next read fetches a new one. */
export const SNAPSHOT_MS = 1_500;
export const MAX_IN_FLIGHT = 6;

interface Engine {
  clear(): void;
  add_account(data: Uint8Array): boolean;
  set_now(now: bigint): void;
  view(method: string, args: string): string;
}

/** The wasm-bindgen module (ui/src/wasm, built by scripts/build-wasm.sh; the binary is served from /wasm/). */
async function loadEngine(): Promise<Engine> {
  const mod = (await import("../../wasm/multiverse_wasm.js")) as unknown as {
    default: (o: { module_or_path: string }) => Promise<unknown>;
    Engine: new () => Engine;
  };
  await mod.default({ module_or_path: "/wasm/multiverse_wasm_bg.wasm" });
  return new mod.Engine();
}

/** At most `max` jobs at once; the rest wait their turn. */
export function limiter(max: number): <T>(job: () => Promise<T>) => Promise<T> {
  let active = 0;
  const queue: (() => void)[] = [];
  return async <T>(job: () => Promise<T>): Promise<T> => {
    if (active >= max) await new Promise<void>((r) => queue.push(r));
    active += 1;
    try {
      return await job();
    } finally {
      active -= 1;
      queue.shift()?.();
    }
  };
}

export interface SolanaReadSource extends ReadSource {
  connection: Connection;
  /** Drops the snapshot: the next view reads the chain again (after a transaction). */
  invalidate(): void;
}

export function createRpcSource(urls: string[], maxInFlight = MAX_IN_FLIGHT): SolanaReadSource {
  const connections = urls.map((u) => new Connection(u, "confirmed"));
  let current = 0;
  const limit = limiter(maxInFlight);
  const conn = (): Connection => connections[current] ?? connections[0]!;

  /** Tries each RPC in turn on transport errors. */
  async function withFailover<T>(f: (c: Connection) => Promise<T>): Promise<T> {
    let last: unknown;
    for (let i = 0; i < connections.length; i++) {
      const c = connections[(current + i) % connections.length]!;
      try {
        const out = await limit(() => f(c));
        current = (current + i) % connections.length;
        return out;
      } catch (e) {
        last = e;
      }
    }
    throw new TransportError(last instanceof Error ? last.message : String(last));
  }

  let engine: Promise<Engine> | undefined;
  let loaded: Promise<Engine> | undefined;
  let loadedAt = 0;

  async function fresh(): Promise<Engine> {
    if (loaded && Date.now() - loadedAt < SNAPSHOT_MS) return loaded;
    engine ??= loadEngine();
    const started = Date.now();
    const next = (async () => {
      const e = await engine!;
      const [accounts, slot] = await withFailover((c) => Promise.all([c.getProgramAccounts(PROGRAM_ID, { commitment: "confirmed" }), c.getSlot("confirmed")]));
      const time = await withFailover((c) => c.getBlockTime(slot)).catch(() => null);
      e.clear();
      e.set_now(BigInt(time ?? Math.floor(Date.now() / 1000)));
      for (const a of accounts) e.add_account(new Uint8Array(a.account.data));
      return e;
    })();
    loaded = next;
    loadedAt = started;
    next.catch(() => {
      if (loaded === next) loaded = undefined;
    });
    return next;
  }

  const mintAsset = (id: string): "sol" | "usdc" | null => (id === ENV.solId ? "sol" : id === ENV.usdcId ? "usdc" : null);

  async function tokenView<T>(mint: PublicKey, method: string, args: Record<string, unknown>): Promise<T> {
    switch (method) {
      case "ft_balance_of": {
        const ata = getAssociatedTokenAddressSync(mint, new PublicKey(String(args.account_id)), true);
        const bal = await withFailover((c) => c.getTokenAccountBalance(ata, "confirmed")).catch(() => null);
        return (bal?.value.amount ?? "0") as T;
      }
      case "storage_balance_of": {
        const ata = getAssociatedTokenAddressSync(mint, new PublicKey(String(args.account_id)), true);
        const info = await withFailover((c) => c.getAccountInfo(ata, "confirmed"));
        return (info ? { total: "0", available: "0" } : null) as T;
      }
      case "storage_balance_bounds":
        return { min: "0", max: null } as T;
      case "faucet_config": {
        const info = await withFailover((c) => c.getAccountInfo(faucetPda(mint), "confirmed"));
        if (!info || !info.owner.equals(FAUCET_PROGRAM_ID)) return null as T;
        // Faucet { mint: 32, owner: 32, max_mint_per_call: u64, symbol, bump } after the 8-byte discriminator.
        const d = info.data;
        const owner = new PublicKey(d.subarray(40, 72)).toBase58();
        const cap = new DataView(d.buffer, d.byteOffset + 72, 8).getBigUint64(0, true);
        return { owner_id: owner, max_mint_per_call: cap.toString() } as T;
      }
      case "ft_metadata": {
        const supply = await withFailover((c) => c.getTokenSupply(mint, "confirmed"));
        return { decimals: supply.value.decimals, symbol: mintAsset(mint.toBase58()) === "sol" ? "SOL" : "USDC" } as T;
      }
      default:
        throw new ChainError(`MethodNotFound(${method})`);
    }
  }

  return {
    get connection() {
      return conn();
    },
    invalidate() {
      loaded = undefined;
      loadedAt = 0;
    },
    async view<T>(contractId: string, method: string, args: Record<string, unknown> = {}): Promise<T> {
      if (contractId === ENV.contractId) {
        const e = await fresh();
        let out: string;
        try {
          out = e.view(method, JSON.stringify(args, (_k, v: unknown) => (typeof v === "bigint" ? v.toString() : v)));
        } catch (err) {
          throw new ChainError(typeof err === "string" ? err : err instanceof Error ? err.message : String(err));
        }
        return JSON.parse(out) as T;
      }
      if (mintAsset(contractId)) return tokenView<T>(new PublicKey(contractId), method, args);
      throw new ChainError(`unknown account ${contractId}`);
    },
    async txStatus(hash: string): Promise<TxOutcome> {
      const tx = await withFailover((c) => c.getTransaction(hash, { commitment: "confirmed", maxSupportedTransactionVersion: 0 }));
      if (!tx) throw new TransportError(`transaction ${hash} not found yet`);
      return { signature: hash, logs: tx.meta?.logMessages ?? [], err: tx.meta?.err ?? null, slot: tx.slot };
    },
    async account(accountId: string): Promise<AccountInfo> {
      const info = await withFailover((c) => c.getAccountInfo(new PublicKey(accountId), "confirmed"));
      return {
        codeHash: info?.executable ? accountId : "11111111111111111111111111111111",
        amount: String(info?.lamports ?? 0),
        storageUsage: 0,
      };
    },
  };
}
