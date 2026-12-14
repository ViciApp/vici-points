#!/usr/bin/env bash
set -euo pipefail

print_help() {
  cat <<-EOF

	Reinstalls one canister on mainnet: writes its init arguments, then installs
	it in reinstall mode with them. This wipes the canister's state.

	Usage: $0 CANISTER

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

canister="$1"

DFX_NETWORK=ic "./scripts/build.$canister.args.sh" init
# A missing entry fails here, before dfx runs with an empty path.
args="$(jq -re ".canisters.$canister.init_arg_file" dfx.json)"
dfx canister install "$canister" --mode reinstall --ic --argument-file "$args" --upgrade-unchanged
