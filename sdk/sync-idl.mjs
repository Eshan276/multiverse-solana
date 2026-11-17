// Copies the IDLs and their types from `anchor build` into the SDK.
import { copyFileSync } from "node:fs";
const root = new URL("../", import.meta.url);
for (const name of ["multiverse", "faucet"]) {
  copyFileSync(new URL(`target/idl/${name}.json`, root), new URL(`sdk/src/idl/${name}.json`, root));
  copyFileSync(new URL(`target/types/${name}.ts`, root), new URL(`sdk/src/idl/${name}.ts`, root));
}
console.log("idl synced");
