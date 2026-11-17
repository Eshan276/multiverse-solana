#!/usr/bin/env bash
# A local validator with both programs loaded at their ids (`anchor build` first). Ledger in test-ledger/.
set -euo pipefail
cd "$(dirname "$0")/.."
MV=$(node -e 'console.log(require("./target/idl/multiverse.json").address)')
FAUCET=$(node -e 'console.log(require("./target/idl/faucet.json").address)')
exec solana-test-validator --reset --ledger test-ledger --quiet \
  --bpf-program "$MV" target/deploy/multiverse.so \
  --bpf-program "$FAUCET" target/deploy/faucet.so "$@"
