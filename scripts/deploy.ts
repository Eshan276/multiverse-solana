// Sets up a fresh deployment: the test SOL and USDC mints (the owner's demo stash minted first, then the mint
// authority handed to the faucet PDA), both faucets, the program's config and the reporter. Writes
// deployments/<network>.json.
//
//   SOLANA_NETWORK=localnet pnpm provision     (programs preloaded by `pnpm localnet`)
//   SOLANA_NETWORK=devnet pnpm provision          (after `anchor deploy --provider.cluster devnet`)
//
// DISPUTE_WINDOW_SEC (default 600).

import { configPda, FAUCET_PROGRAM_ID, faucetPda, Mv, PROGRAM_ID, userPda } from "@multiverse/sdk";
import { AuthorityType, createMint, getOrCreateAssociatedTokenAccount, mintTo, setAuthority } from "@solana/spl-token";
import { LAMPORTS_PER_SOL, PublicKey } from "@solana/web3.js";

import { FAUCET_CAP_SOL, FAUCET_CAP_USDC, OWNER_STASH_SOL, OWNER_STASH_USDC } from "./lib/demo.ts";
import { airdrop, connection, ensureFunded, exists, NETWORK, ownerKeypair, persona, RPC_URL, send, writeDeployments } from "./lib/env.ts";

async function requireProgram(id: PublicKey, name: string): Promise<void> {
  const info = await connection.getAccountInfo(id);
  if (!info?.executable) {
    throw new Error(
      NETWORK === "localnet"
        ? `${name} (${id}) is not loaded; start the validator with \`pnpm localnet\``
        : `${name} (${id}) is not deployed; run \`anchor deploy --provider.cluster devnet\``,
    );
  }
}

async function main(): Promise<void> {
  const owner = ownerKeypair();
  console.log(`${NETWORK} via ${RPC_URL}; owner ${owner.publicKey.toBase58()}`);
  await requireProgram(PROGRAM_ID, "multiverse");
  await requireProgram(FAUCET_PROGRAM_ID, "faucet");
  if (NETWORK === "localnet" && (await connection.getBalance(owner.publicKey)) < 50 * LAMPORTS_PER_SOL) {
    await airdrop(owner.publicKey, 500);
  }
  if (await exists(configPda())) throw new Error(`the program is already initialized (${configPda()}); reset the validator`);

  console.log("mints");
  const sol = await createMint(connection, owner, owner.publicKey, null, 9);
  const usdc = await createMint(connection, owner, owner.publicKey, null, 6);
  for (const [mint, raw] of [
    [sol, OWNER_STASH_SOL],
    [usdc, OWNER_STASH_USDC],
  ] as const) {
    const ata = await getOrCreateAssociatedTokenAccount(connection, owner, mint, owner.publicKey);
    await mintTo(connection, owner, mint, ata.address, owner, raw);
    await setAuthority(connection, owner, mint, owner, AuthorityType.MintTokens, faucetPda(mint));
  }
  const mv = new Mv(connection, { sol, usdc });
  await send(
    mv,
    [await mv.initFaucet(owner.publicKey, sol, "SOL", FAUCET_CAP_SOL), await mv.initFaucet(owner.publicKey, usdc, "USDC", FAUCET_CAP_USDC)],
    [owner],
    "faucets",
  );

  console.log("program");
  const window = Number(process.env.DISPUTE_WINDOW_SEC || 600);
  await send(mv, [await mv.initialize(owner.publicKey, window)], [owner], `initialize (dispute window ${window}s)`);
  const reporter = persona("reporter");
  await ensureFunded(reporter.publicKey, 0.5);
  const ixs = [await mv.setReporter(owner.publicKey, reporter.publicKey)];
  if (!(await exists(userPda(owner.publicKey)))) ixs.push(await mv.openUser(owner.publicKey));
  await send(mv, ixs, [owner], `reporter ${reporter.publicKey.toBase58()}`);

  writeDeployments({
    network: NETWORK,
    rpcUrl: RPC_URL,
    programId: PROGRAM_ID.toBase58(),
    faucetProgramId: FAUCET_PROGRAM_ID.toBase58(),
    owner: owner.publicKey.toBase58(),
    solMint: sol.toBase58(),
    usdcMint: usdc.toBase58(),
    personas: { reporter: reporter.publicKey.toBase58() },
    deployedAt: new Date().toISOString(),
  });
  console.log(`deployments/${NETWORK}.json written: SOL ${sol.toBase58()}, USDC ${usdc.toBase58()}`);
}

main().catch((err: unknown) => {
  console.error(err instanceof Error ? err.message : err);
  process.exitCode = 1;
});
