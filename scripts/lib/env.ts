// Network, keys and the deployments file.
//
//   SOLANA_NETWORK=localnet|devnet (default localnet); RPC_URL overrides the endpoint.
//   KEYPAIR: the owner's keypair file (default ~/.config/solana/id.json).

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { Mv } from "@multiverse/sdk";
import { Connection, Keypair, PublicKey, SystemProgram, Transaction, sendAndConfirmTransaction, type TransactionInstruction } from "@solana/web3.js";

export const REPO_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
export const NETWORK = (process.env.SOLANA_NETWORK || "localnet") as "localnet" | "devnet";
if (NETWORK !== "localnet" && NETWORK !== "devnet") throw new Error("SOLANA_NETWORK must be localnet or devnet");
export const RPC_URL = process.env.RPC_URL || (NETWORK === "localnet" ? "http://127.0.0.1:8899" : "https://api.devnet.solana.com");

export const connection = new Connection(RPC_URL, "confirmed");

export function readKeypair(path: string): Keypair {
  return Keypair.fromSecretKey(Uint8Array.from(JSON.parse(readFileSync(path, "utf8")) as number[]));
}

export const ownerKeypair = (): Keypair => readKeypair(process.env.KEYPAIR || join(homedir(), ".config", "solana", "id.json"));

/** Demo personas' keys, kept out of git under deployments/keys/<network>/. */
export function persona(name: string): Keypair {
  const dir = join(REPO_ROOT, "deployments", "keys", NETWORK);
  const file = join(dir, `${name}.json`);
  if (existsSync(file)) return readKeypair(file);
  mkdirSync(dir, { recursive: true });
  const kp = Keypair.generate();
  writeFileSync(file, JSON.stringify(Array.from(kp.secretKey)), { mode: 0o600 });
  return kp;
}

export interface Deployments {
  network: string;
  rpcUrl: string;
  programId: string;
  faucetProgramId: string;
  owner: string;
  solMint: string;
  usdcMint: string;
  personas: Record<string, string>;
  deployedAt: string;
}

const deploymentsFile = (): string => join(REPO_ROOT, "deployments", `${NETWORK}.json`);

export function readDeployments(): Deployments {
  const f = deploymentsFile();
  if (!existsSync(f)) throw new Error(`no ${f}; run \`pnpm provision\` first`);
  return JSON.parse(readFileSync(f, "utf8")) as Deployments;
}

export function writeDeployments(d: Deployments): void {
  mkdirSync(dirname(deploymentsFile()), { recursive: true });
  writeFileSync(deploymentsFile(), `${JSON.stringify(d, null, 2)}\n`);
}

export function client(d: Deployments): Mv {
  return new Mv(connection, { sol: new PublicKey(d.solMint), usdc: new PublicKey(d.usdcMint) });
}

/** Sends `ixs` with the compute budget, signed by `signers` (the first pays). */
export async function send(mv: Mv, ixs: TransactionInstruction[], signers: Keypair[], label: string, units?: number): Promise<string> {
  try {
    const sig = await sendAndConfirmTransaction(connection, mv.tx(ixs, units), signers, { commitment: "confirmed" });
    console.log(`  ${label}`);
    return sig;
  } catch (err) {
    const logs = (err as { logs?: string[] }).logs ?? (err as { transactionLogs?: string[] }).transactionLogs;
    const tail = logs ? `\n    ${logs.slice(-8).join("\n    ")}` : "";
    throw new Error(`${label} failed: ${err instanceof Error ? err.message : String(err)}${tail}`);
  }
}

export async function airdrop(to: PublicKey, sol: number): Promise<void> {
  const sig = await connection.requestAirdrop(to, sol * 1e9);
  await connection.confirmTransaction(sig, "confirmed");
}

export async function exists(key: PublicKey): Promise<boolean> {
  return (await connection.getAccountInfo(key, "confirmed")) !== null;
}

export async function chainNowSec(): Promise<number> {
  const slot = await connection.getSlot("confirmed");
  return (await connection.getBlockTime(slot)) ?? Math.floor(Date.now() / 1000);
}

export async function waitForChainTime(at: number, what: string): Promise<void> {
  for (;;) {
    const now = await chainNowSec();
    if (now >= at) return;
    const wait = Math.min(at - now, 30);
    console.log(`  waiting ${at - now}s for ${what}`);
    await new Promise((r) => setTimeout(r, wait * 1000));
  }
}

/** Fee SOL for a bot or persona: an airdrop on localnet, a transfer from the owner on devnet. */
export async function ensureFunded(who: PublicKey, minSol = 0.05): Promise<void> {
  if ((await connection.getBalance(who, "confirmed")) >= minSol * 1e9) return;
  if (NETWORK === "localnet") return airdrop(who, 10);
  const owner = ownerKeypair();
  const t = new Transaction().add(SystemProgram.transfer({ fromPubkey: owner.publicKey, toPubkey: who, lamports: Math.round(minSol * 4 * 1e9) }));
  await sendAndConfirmTransaction(connection, t, [owner], { commitment: "confirmed" });
}
