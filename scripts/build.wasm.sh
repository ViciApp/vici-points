#!/usr/bin/env bash
set -euo pipefail

print_help() {
  cat <<-EOF

	Builds one canister crate to release wasm32 with the locked dependencies and
	prints the path of the wasm on stdout.

	Usage: $0 CRATE

	EOF
}

[[ "${1:-}" != "--help" ]] || {
  print_help
  exit 0
}
[[ -n "${1:-}" ]] || {
  print_help >&2
  exit 1
}

crate="$1"

# Cargo writes its progress to stderr, so stdout carries only the path.
cargo build --locked --target wasm32-unknown-unknown --release -p "$crate"
echo "target/wasm32-unknown-unknown/release/${crate//-/_}.wasm"
