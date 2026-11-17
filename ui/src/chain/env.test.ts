import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CHAIN, NETWORKS, gitSha, networkEnv, webVersion } from "../../scripts/network.mjs";

function deployments(files: Record<string, object>): string {
  const dir = mkdtempSync(join(tmpdir(), "mv-deployments-"));
  for (const [network, body] of Object.entries(files)) writeFileSync(join(dir, `${network}.json`), JSON.stringify(body));
  return dir;
}

const LOCALNET = {
  rpcUrl: "http://127.0.0.1:8899",
  programId: "CQuFBtK9oT3B5pRPzwCxfZtApmXrQmCbADKZ9CBgeFYQ",
  faucetProgramId: "BX1EA7asuKwxMVHCjuMN67Hc6q52dSD5yQpzioh7jMEF",
  solMint: "2REyfSArucx6cYBeuhnsF8dmbskr2EEiuNJafCguuLa1",
  usdcMint: "8xqE8Rv2cLYLxCT4zXMi6yWxT6Ew9wiCuRDFNrXDLGfW",
};

describe("networks and build settings", () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    vi.resetModules();
  });

  it("knows localnet and devnet", () => {
    expect(NETWORKS).toEqual(["localnet", "devnet"]);
    expect(CHAIN).toEqual({ localnet: "localnet", devnet: "devnet" });
  });

  it("builds localnet with the ids of deployments/localnet.json", () => {
    const dir = deployments({ localnet: LOCALNET });
    const e = networkEnv("localnet", { GIT_SHA: "abcdef0123" }, dir);
    expect(e).toMatchObject({
      NEXT_PUBLIC_NETWORK: "localnet",
      NEXT_PUBLIC_CHAIN: "localnet",
      NEXT_PUBLIC_CONTRACT_ID: LOCALNET.programId,
      NEXT_PUBLIC_FAUCET_PROGRAM_ID: LOCALNET.faucetProgramId,
      NEXT_PUBLIC_SOL_ID: LOCALNET.solMint,
      NEXT_PUBLIC_USDC_ID: LOCALNET.usdcMint,
      NEXT_PUBLIC_RPC_URL: "http://127.0.0.1:8899",
      NEXT_PUBLIC_EXPLORER: "https://explorer.solana.com",
      NEXT_PUBLIC_GIT_SHA: "abcdef0",
      NEXT_PUBLIC_STATE_VERSION: "1",
      NEXT_PUBLIC_PRELAUNCH: "0",
    });
    expect(e.NEXT_PUBLIC_RESET_COMMAND).toMatch(/pnpm -C scripts localnet/);
    // a value set in the environment wins over the file
    expect(networkEnv("localnet", { NEXT_PUBLIC_RPC_URL: "http://10.0.0.2:8899" }, dir).NEXT_PUBLIC_RPC_URL).toBe("http://10.0.0.2:8899");
    expect(networkEnv("localnet", { NEXT_PUBLIC_PRELAUNCH: "1" }, dir).NEXT_PUBLIC_PRELAUNCH).toBe("1");
  });

  it("never resets devnet", () => {
    const dir = deployments({ devnet: { ...LOCALNET, rpcUrl: "https://api.devnet.solana.com" } });
    expect(networkEnv("devnet", {}, dir)).toMatchObject({ NEXT_PUBLIC_CHAIN: "devnet", NEXT_PUBLIC_RESET_COMMAND: "" });
  });

  it("says how to create a missing deployment file, per network", () => {
    const dir = deployments({});
    expect(() => networkEnv("localnet", {}, dir)).toThrow(/localnet\.json is missing; start the validator/);
    expect(() => networkEnv("devnet", {}, dir)).toThrow(/devnet\.json is missing; deploy the programs/);
    expect(() => networkEnv("mainnet", {}, dir)).toThrow(/must be one of localnet, devnet/);
  });

  it("reads the git sha from GIT_SHA, else the checkout, else says dev", () => {
    expect(gitSha({ GIT_SHA: "0123456789abcdef" })).toBe("0123456");
    expect(gitSha({}, mkdtempSync(join(tmpdir(), "mv-no-git-")))).toBe("dev");
    expect(webVersion()).toMatch(/^\d+\.\d+\.\d+$/);
  });

  it("derives the RPC and explorer links from the build variables", async () => {
    vi.stubEnv("NEXT_PUBLIC_NETWORK", "devnet");
    vi.stubEnv("NEXT_PUBLIC_RPC_URL", "");
    let m = await import("./env");
    expect(m.ENV).toMatchObject({ network: "devnet", chain: "devnet", resetCommand: "" });
    expect(m.ENV.rpcUrls).toEqual(["https://api.devnet.solana.com"]);
    expect(m.networkLabel()).toBe("devnet");
    expect(m.txUrl("sig")).toBe("https://explorer.solana.com/tx/sig?cluster=devnet");

    vi.resetModules();
    vi.stubEnv("NEXT_PUBLIC_NETWORK", "localnet");
    vi.stubEnv("NEXT_PUBLIC_RPC_URL", "http://127.0.0.1:8899");
    m = await import("./env");
    expect(m.ENV.rpcUrls).toEqual(["http://127.0.0.1:8899"]);
    expect(m.accountUrl("abc")).toBe("https://explorer.solana.com/address/abc?cluster=custom&customUrl=http%3A%2F%2F127.0.0.1%3A8899");
    expect(m.ENV.stateVersion).toBe(1);
  });
});
