// Opens the guide's two demo loans (lib/loans.ts) on the seeded 2x2 market; seed runs it itself on localnet.
//   pnpm -C scripts seed-loans
import { Views } from "./lib/engine.ts";
import { client, ownerKeypair, persona, readDeployments, writeDeployments } from "./lib/env.ts";
import { seedLoans } from "./lib/loans.ts";
import type { DemoRecord } from "./lib/types.ts";

async function main(): Promise<void> {
  const d = readDeployments();
  const mv = client(d);
  const views = await Views.load();
  await views.refresh();
  const demo = views.view<{ demo: DemoRecord | null }>("get_app_config", {}).demo;
  if (!demo) throw new Error("no demo record: run pnpm -C scripts seed first");
  const alice = persona("alice");
  const carl = persona("carl");
  for (const line of await seedLoans(mv, views, ownerKeypair(), BigInt(demo.scenario_2x2), alice, carl)) console.log(`  ${line}`);
  writeDeployments({ ...d, personas: { ...d.personas, alice: alice.publicKey.toBase58(), carl: carl.publicKey.toBase58() } });
}

main().catch((err: unknown) => {
  console.error(err instanceof Error ? err.message : err);
  process.exitCode = 1;
});
