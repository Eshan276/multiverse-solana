import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { WAD } from "@multiverse/sdk";

import { DEMO_EVENTS, independentOdds, oddsPairs, orderCost, raviBidPrice, seedReserves, SEED_2X2, sumOver } from "./demo.ts";

describe("demo", () => {
  it("odds sum to one", () => {
    for (const n of [2, 4] as const) assert.equal(independentOdds(n, 6667, 100).reduce((a, b) => a + b, 0n), WAD);
  });
  it("odds pools price the pair at the odds", () => {
    const q = independentOdds(4, 6667, 100);
    for (const [x, y] of oddsPairs(4)) {
      const [ax, ay] = seedReserves(sumOver(q, x), sumOver(q, y), 1000n * WAD);
      // share_x = ay / (ax + ay) for a pool pricing x at qx / (qx + qy)
      const want = (sumOver(q, x) * WAD) / (sumOver(q, x) + sumOver(q, y));
      const got = (ay * WAD) / (ax + ay);
      assert.ok(want - got < 10n ** 6n && got - want < 10n ** 6n, `${x}/${y}`);
    }
  });
  it("Ravi bids 2% under the thin world", () => {
    assert.equal(raviBidPrice(SEED_2X2[3]!.price), (125n * WAD * 98n) / 100n);
    assert.equal(orderCost(20n * WAD, 1n), 20n);
  });
  it("event texts fit the program's limits", () => {
    for (const e of DEMO_EVENTS) {
      assert.ok(Buffer.byteLength(e.question) <= 280);
      assert.ok(Buffer.byteLength(e.rule) <= 1024);
      assert.ok(Buffer.byteLength(e.source) <= 256);
    }
  });
});
