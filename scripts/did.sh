#!/usr/bin/env bash

set -euo pipefail

function generate_did() {
  local canister=$1

  local wasm
  wasm="$(./scripts/build.wasm.sh "$canister")"

  candid-extractor "$wasm" >"src/$canister/$canister.did"
}

generate_did minter
