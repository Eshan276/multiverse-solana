// Proposes event outcomes as the reporter: the past FOMC meeting from FRED, the demo grid events from the
// team-controlled outcomes file. With --finalize it waits out the dispute window and finalizes.
//
//   SOLANA_NETWORK=localnet pnpm resolver [--target fomc|team|all] [--finalize] [--every 300]

import { join } from "node:path";
import { parseArgs } from "node:util";

import { Views } from "./lib/engine.ts";
import { client, ensureFunded, NETWORK, persona, readDeployments, REPO_ROOT, RPC_URL, waitForChainTime } from "./lib/env.ts";
import { reporterDeps } from "./lib/reporter.ts";
import { parseTarget, resolveOnce, resolverEvents, type ResolverDeps } from "./lib/resolver.ts";
import type { DemoRecord, EventView } from "./lib/types.ts";

const { values: opts } = parseArgs({
  options: {
    target: { type: "string", default: "fomc" },
    finalize: { type: "boolean", default: false },
    every: { type: "string" },
    outcomes: { type: "string", default: join(REPO_ROOT, "deployments", "demo-outcomes.json") },
  },
});

async function pass(views: Views, deps: ResolverDeps): Promise<void> {
  await views.refresh();
  const demo = views.view<{ demo: DemoRecord | null }>("get_app_config").demo;
  if (!demo) throw new Error("no demo record on chain; run `pnpm seed` first");
  const events = resolverEvents(demo, parseTarget(opts.target));
  if (events.length === 0) {
    console.log("nothing to look after");
    return;
  }
  const run = await resolveOnce(events, deps, opts.finalize);
  if (!opts.finalize || run.proposed.length === 0) return;
  await waitForChainTime(Math.max(...run.proposed.map((r) => r.finalizableAt)), "the dispute window");
  for (const { eventId } of run.proposed) {
    const e = await deps.getEvent(eventId);
    if (e.proposal_open) await deps.finalize(eventId);
    else console.log(`  event ${eventId}: no longer open (disputed or resolved meanwhile), not finalizing`);
  }
}

async function main(): Promise<void> {
  const d = readDeployments();
  const mv = client(d);
  const reporter = persona("reporter");
  await ensureFunded(reporter.publicKey);
  console.log(`${NETWORK} via ${RPC_URL}; program ${d.programId}; reporter ${reporter.publicKey}; target ${opts.target}`);
  const views = await Views.load();
  const deps = reporterDeps(mv, views, reporter, opts.outcomes);
  const every = opts.every === undefined ? 0 : Number(opts.every);
  if (!Number.isInteger(every) || every < 0) throw new Error("--every must be a whole number of seconds");
  for (;;) {
    await pass(views, deps);
    if (every === 0) return;
    await new Promise((resolve) => setTimeout(resolve, every * 1_000));
  }
}

export type { EventView };

main().catch((err: unknown) => {
  console.error(err instanceof Error ? err.message : err);
  process.exitCode = 1;
});
