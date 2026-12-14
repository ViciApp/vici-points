#!/usr/bin/env bash

set -euo pipefail

function generate_did() {
  local canister=$1

  # dfx.json owns where the interface lives; reading it first fails before the build.
  local did
  did="$(jq -re ".canisters.$canister.candid" dfx.json)"

  local wasm
  wasm="$(./scripts/build.wasm.sh "$canister")"

  candid-extractor "$wasm" >"$did"
}

generate_did minter
