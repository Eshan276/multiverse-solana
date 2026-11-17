// The keeper: finalizes proposals whose dispute window is over (anyone may), refreshes the Pyth reference when
// one is configured, and lists loans that can be liquidated or written off.
//
//   SOLANA_NETWORK=localnet pnpm keeper [--every 60] [--once]

import { parseArgs } from "node:util";

import { PublicKey } from "@solana/web3.js";

import { Views } from "./lib/engine.ts";
import { chainNowSec, client, ensureFunded, NETWORK, persona, readDeployments, RPC_URL, send } from "./lib/env.ts";
import { marketsOf } from "./lib/reporter.ts";
import type { EventView } from "./lib/types.ts";

const { values: opts } = parseArgs({
  options: {
    every: { type: "string", default: "60" },
    once: { type: "boolean", default: false },
  },
});

interface BorrowerRow {
  account_id: string;
  debt: string;
  health_factor: string | null;
  liquidation: string;
  write_off_ready: boolean;
}

async function main(): Promise<void> {
  const d = readDeployments();
  const mv = client(d);
  const keeper = persona("reporter");
  await ensureFunded(keeper.publicKey);
  const views = await Views.load();
  console.log(`${NETWORK} via ${RPC_URL}; keeper ${keeper.publicKey}`);
  for (;;) {
    await views.refresh();
    const cfg = views.view<{ event_count: number; scenario_count: number }>("get_app_config");
    const now = await chainNowSec();
    for (let id = 1; id <= cfg.event_count; id++) {
      const e = views.view<EventView>("get_event", { event_id: id });
      if (e.proposal_open && !e.finalized && now >= e.finalizable_at_sec) {
        await send(mv, [await mv.finalize(keeper.publicKey, BigInt(id), await marketsOf(mv, id))], [keeper], `event ${id}: finalized`).catch((err: unknown) =>
          console.log(`  event ${id}: ${err instanceof Error ? err.message : err}`),
        );
      }
    }
    const ref = views.view<{ enabled: boolean; pyth_account: string | null } | null>("get_reference_config");
    if (ref?.enabled && ref.pyth_account) {
      await send(mv, [await mv.refreshReferencePyth(new PublicKey(ref.pyth_account))], [keeper], "reference: refreshed from Pyth").catch((err: unknown) =>
        console.log(`  reference: ${err instanceof Error ? err.message : err}`),
      );
    }
    for (let sid = 1; sid <= cfg.scenario_count; sid++) {
      for (const tier of ["safe", "normal", "bold"]) {
        const page = views.view<{ rows: BorrowerRow[] }>("borrowers", { scenario_id: sid, tier });
        for (const r of page.rows.filter((x) => x.liquidation !== "none" || x.write_off_ready)) {
          console.log(`  market ${sid} ${tier}: ${r.account_id} debt ${r.debt} hf ${r.health_factor ?? "inf"} ${r.liquidation}${r.write_off_ready ? " (write-off ready)" : ""}`);
        }
      }
    }
    if (opts.once) return;
    await new Promise((resolve) => setTimeout(resolve, Number(opts.every) * 1_000));
  }
}

main().catch((err: unknown) => {
  console.error(err instanceof Error ? err.message : err);
  process.exitCode = 1;
});
