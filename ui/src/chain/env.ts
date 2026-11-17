export type Network = "localnet" | "devnet";
export type Chain = Network;

const NETWORKS: readonly Network[] = ["localnet", "devnet"];

function parseAccounts(raw: string | undefined): Record<string, string> {
  try {
    const v = JSON.parse(raw || "{}") as unknown;
    return v && typeof v === "object" ? (v as Record<string, string>) : {};
  } catch {
    return {};
  }
}

const network: Network = (NETWORKS as readonly string[]).includes(process.env.NEXT_PUBLIC_NETWORK ?? "")
  ? (process.env.NEXT_PUBLIC_NETWORK as Network)
  : "localnet";
const primaryRpc = process.env.NEXT_PUBLIC_RPC_URL || (network === "devnet" ? "https://api.devnet.solana.com" : "http://127.0.0.1:8899");
const listedRpcs = (process.env.NEXT_PUBLIC_RPC_URLS || "")
  .split(",")
  .map((s) => s.trim())
  .filter(Boolean);

export const ENV = {
  /** Which deployment this build is for. */
  network,
  /** The cluster it runs on (the same name). */
  chain: network as Chain,
  /** The Origami Verse program id (base58); screens call it the contract. */
  contractId: process.env.NEXT_PUBLIC_CONTRACT_ID || "CQuFBtK9oT3B5pRPzwCxfZtApmXrQmCbADKZ9CBgeFYQ",
  faucetProgramId: process.env.NEXT_PUBLIC_FAUCET_PROGRAM_ID || "BX1EA7asuKwxMVHCjuMN67Hc6q52dSD5yQpzioh7jMEF",
  /** The test SOL and USDC mints (base58); screens call them token ids. */
  solId: process.env.NEXT_PUBLIC_SOL_ID || "",
  usdcId: process.env.NEXT_PUBLIC_USDC_ID || "",
  /** Tried in order on transport errors. */
  rpcUrls: listedRpcs.length > 0 ? listedRpcs : [primaryRpc],
  explorer: process.env.NEXT_PUBLIC_EXPLORER || "https://explorer.solana.com",
  /** The deployment's owner and demo persona keys (base58) by name: owner, reporter, alice, carl, ... */
  accounts: parseAccounts(process.env.NEXT_PUBLIC_ACCOUNTS),
  /** What the admin screen tells the operator to run to reset the demo; "" where it is never reset. */
  resetCommand: process.env.NEXT_PUBLIC_RESET_COMMAND || "",
  webVersion: process.env.NEXT_PUBLIC_WEB_VERSION || "dev",
  gitSha: process.env.NEXT_PUBLIC_GIT_SHA || "dev",
  /** The program state version this build speaks. */
  stateVersion: Number(process.env.NEXT_PUBLIC_STATE_VERSION || "1"),
};

/** "localnet" or "devnet". */
export const networkLabel = (): string => ENV.network;

/** Design-data build. Code that loads the fixtures tests the variable literally so a real build drops it. */
export const FIXTURES = process.env.NEXT_PUBLIC_FIXTURES === "1";

/** Pre-launch build: every route shows one notice and reads nothing. */
export const PRELAUNCH = process.env.NEXT_PUBLIC_PRELAUNCH === "1";

/** The explorer's cluster query: devnet by name, localnet as a custom RPC. */
function cluster(): string {
  if (ENV.network === "devnet") return "?cluster=devnet";
  return `?cluster=custom&customUrl=${encodeURIComponent(ENV.rpcUrls[0] ?? "http://127.0.0.1:8899")}`;
}

export const txUrl = (signature: string): string | undefined => (ENV.explorer ? `${ENV.explorer}/tx/${signature}${cluster()}` : undefined);
export const accountUrl = (id: string): string | undefined => (ENV.explorer ? `${ENV.explorer}/address/${id}${cluster()}` : undefined);
