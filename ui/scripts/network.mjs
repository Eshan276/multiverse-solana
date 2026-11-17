import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const UI = join(dirname(fileURLToPath(import.meta.url)), "..");
export const DEPLOYMENTS = join(UI, "..", "deployments");

export const NETWORKS = ["localnet", "devnet"];
export const CHAIN = { localnet: "localnet", devnet: "devnet" };
const HINT = {
  localnet: "start the validator (pnpm -C scripts localnet), then pnpm -C scripts provision && pnpm -C scripts seed",
  devnet: "deploy the programs (anchor deploy --provider.cluster devnet), then SOLANA_NETWORK=devnet pnpm -C scripts provision",
};
/** Only localnet is ever reset. */
const RESET = { localnet: "pnpm -C scripts localnet (restarts with --reset), then provision and seed" };

/** The program state version this build speaks. */
export const STATE_VERSION = "1";

export function webVersion() {
  return JSON.parse(readFileSync(join(UI, "package.json"), "utf8")).version;
}

export function gitSha(env = process.env, cwd = UI) {
  if (env.GIT_SHA) return env.GIT_SHA.slice(0, 7);
  try {
    return execFileSync("git", ["rev-parse", "--short=7", "HEAD"], { cwd, stdio: ["ignore", "pipe", "ignore"] }).toString().trim() || "dev";
  } catch {
    return "dev";
  }
}

/** deployments/<network>.json, or an error that says how to create it. */
export function readDeployment(network, dir = DEPLOYMENTS) {
  if (!NETWORKS.includes(network)) throw new Error(`NEXT_PUBLIC_NETWORK must be one of ${NETWORKS.join(", ")}, not "${network}"`);
  const file = join(dir, `${network}.json`);
  if (!existsSync(file)) throw new Error(`${file} is missing; ${HINT[network]}`);
  return JSON.parse(readFileSync(file, "utf8"));
}

/** The NEXT_PUBLIC_* values of a build for `network` (localnet unless NEXT_PUBLIC_NETWORK names another). */
export function networkEnv(network = process.env.NEXT_PUBLIC_NETWORK || "localnet", env = process.env, dir = DEPLOYMENTS) {
  const d = readDeployment(network, dir);
  const pick = (key, value) => env[key] || value || "";
  return {
    NEXT_PUBLIC_NETWORK: network,
    NEXT_PUBLIC_CHAIN: CHAIN[network],
    NEXT_PUBLIC_RPC_URL: pick("NEXT_PUBLIC_RPC_URL", d.rpcUrl),
    NEXT_PUBLIC_CONTRACT_ID: pick("NEXT_PUBLIC_CONTRACT_ID", d.programId),
    NEXT_PUBLIC_FAUCET_PROGRAM_ID: pick("NEXT_PUBLIC_FAUCET_PROGRAM_ID", d.faucetProgramId),
    NEXT_PUBLIC_SOL_ID: pick("NEXT_PUBLIC_SOL_ID", d.solMint),
    NEXT_PUBLIC_USDC_ID: pick("NEXT_PUBLIC_USDC_ID", d.usdcMint),
    NEXT_PUBLIC_EXPLORER: pick("NEXT_PUBLIC_EXPLORER", "https://explorer.solana.com"),
    // the owner and the demo personas (reporter, alice, carl, ...), for the guide's live parts
    NEXT_PUBLIC_ACCOUNTS: JSON.stringify({ owner: d.owner ?? "", ...(d.personas ?? {}) }),
    NEXT_PUBLIC_RESET_COMMAND: env.NEXT_PUBLIC_RESET_COMMAND ?? RESET[network] ?? "",
    NEXT_PUBLIC_WEB_VERSION: webVersion(),
    NEXT_PUBLIC_GIT_SHA: gitSha(env),
    NEXT_PUBLIC_STATE_VERSION: STATE_VERSION,
    NEXT_PUBLIC_PRELAUNCH: env.NEXT_PUBLIC_PRELAUNCH === "1" ? "1" : "0",
  };
}
