// The resolver's chain side: reads events through the view engine and writes as the reporter.

import { readFile } from "node:fs/promises";

import { eventPda, type Mv } from "@multiverse/sdk";
import type { Keypair } from "@solana/web3.js";

import type { Views } from "./engine.ts";
import { chainNowSec, send } from "./env.ts";
import { fomcOutcome } from "./fred.ts";
import type { ResolverDeps } from "./resolver.ts";
import type { EventView } from "./types.ts";

/** Every market of the event: they halt, unhalt and resolve with it. */
export async function marketsOf(mv: Mv, eventId: number): Promise<bigint[]> {
  const e = await mv.program.account.event.fetch(eventPda(eventId));
  return e.marketIds.map((m) => BigInt(m.toString()));
}

export function reporterDeps(mv: Mv, views: Views, reporter: Keypair, outcomesFile: string): ResolverDeps {
  return {
    async getEvent(eventId) {
      await views.refresh();
      return views.view<EventView>("get_event", { event_id: eventId });
    },
    nowSec: chainNowSec,
    fomcOutcome: (before, after) => fomcOutcome(before, after),
    async teamFile() {
      return JSON.parse(await readFile(outcomesFile, "utf8")) as unknown;
    },
    async report(eventId, outcome, evidence) {
      const ix = await mv.reportOutcome(reporter.publicKey, BigInt(eventId), outcome, evidence, await marketsOf(mv, eventId));
      await send(mv, [ix], [reporter], `event ${eventId}: reported outcome ${outcome}`);
    },
    async finalize(eventId) {
      const ix = await mv.finalize(reporter.publicKey, BigInt(eventId), await marketsOf(mv, eventId));
      await send(mv, [ix], [reporter], `event ${eventId}: finalized`);
    },
    log: (line) => console.log(line),
  };
}
