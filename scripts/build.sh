#!/usr/bin/env bash

set -euo pipefail

wasm="$(./scripts/build.wasm.sh minter)"

gzip -c "$wasm" >"$wasm.gz"

./scripts/download.ledger.sh
