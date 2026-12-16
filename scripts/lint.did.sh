#!/usr/bin/env bash
set -euo pipefail

print_help() {
  cat <<-EOF

	Checks that no local candid file listed in dfx.json uses Result or Result_N
	(the ledger and index URLs are skipped): each endpoint defines its own named
	result type.

	EOF
}

[[ "${1:-}" != "--help" ]] || {
  print_help
  exit 0
}

# Only the candid files this repo writes: the ledger and index ones are URLs to
# DFINITY's release, not files on disk.
mapfile -t CANDID_FILES < <(jq -r '.canisters[].candid // empty | select(. != "" and (startswith("http") | not))' dfx.json)

((${#CANDID_FILES[@]})) || {
  echo "ERROR: No candid files found in dfx.json (.canisters[].candid)."
  exit 1
}

check_result_types() {
  local candid_file=$1 status=0
  # grep exits 1 for no match and 2 when it cannot read the path (missing,
  # a directory, unreadable): only 1 means the file is clean.
  { grep -nw Result -- "$candid_file" || grep -nE 'Result_[0-9]' -- "$candid_file"; } || status=$?
  ((status != 2)) || {
    echo "ERROR: $candid_file, listed in dfx.json, cannot be read."
    exit 1
  }
  ((status != 0)) || {
    echo "ERROR: $candid_file should not contain Result or Result_[0-9]."
    echo "       Please define custom Result types with specific names."
    exit 1
  }
}

check() {
  local f
  for f in "${CANDID_FILES[@]}"; do
    check_result_types "$f"
  done
}

check
