// The WASM view engine in Node (`pnpm build:wasm` first): the same views the app reads.

import { createRequire } from "node:module";
import { join } from "node:path";

import { fetchSnapshot, loadEngine, view as viewOf, type ViewEngine } from "@multiverse/sdk";

import { connection, REPO_ROOT } from "./env.ts";

const require = createRequire(import.meta.url);

export class Views {
  private constructor(private readonly engine: ViewEngine) {}

  static async load(): Promise<Views> {
    const pkg = join(REPO_ROOT, "crates", "multiverse-wasm", "pkg-node", "multiverse_wasm.js");
    let mod: { Engine: new () => ViewEngine };
    try {
      mod = require(pkg) as { Engine: new () => ViewEngine };
    } catch {
      throw new Error(`no view engine at ${pkg}; run \`pnpm build:wasm\``);
    }
    const v = new Views(new mod.Engine());
    await v.refresh();
    return v;
  }

  async refresh(): Promise<void> {
    loadEngine(this.engine, await fetchSnapshot(connection));
  }

  view<T>(method: string, args: Record<string, unknown> = {}): T {
    return viewOf<T>(this.engine, method, args);
  }
}
