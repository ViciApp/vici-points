#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(realpath "$0")")/.."

print_help() {
  cat <<-EOF

	Checks that no Rust source file grows past its line cap.

	New files get MAX_LINES. Files already over it are pinned at their size when
	the gate was added (rounded up to the next CAP_STEP) and may only go down: lower the
	cap when a file shrinks, and remove the entry once it is under MAX_LINES.

	EOF
}

[[ "${1:-}" != "--help" ]] || {
  print_help
  exit 0
}

MAX_LINES=400
# Caps are multiples of this, so a cap this far above its file is stale.
CAP_STEP=50

# Baseline: "path cap", one per line. Only lower these numbers.
BASELINE="
src/minter/src/services/reserve.rs 450
src/minter/src/api/admin/api.rs 450
"

# wc pads its count with spaces on macOS.
line_count() {
  wc -l <"$1" | tr -d ' '
}

cap_for() {
  local file=$1
  local cap
  cap="$(awk -v f="$file" '$1 == f { print $2 }' <<<"$BASELINE")"
  echo "${cap:-$MAX_LINES}"
}

errors=0

# Read the list first: a failing git must stop the lint, not leave it with
# nothing to check. Untracked files are listed too, so a new file is capped
# before it is added.
files="$(git ls-files --cached --others --exclude-standard 'src/*.rs')"

while IFS= read -r file; do
  [[ -n "$file" ]] || continue
  lines="$(line_count "$file")"
  cap="$(cap_for "$file")"
  if ((lines > cap)); then
    echo "ERROR: $file has $lines lines, over its cap of $cap. Split it."
    errors=$((errors + 1))
  fi
done <<<"$files"

while read -r file cap; do
  [[ -n "$file" ]] || continue
  if [[ ! -f "$file" ]]; then
    echo "ERROR: baseline entry $file no longer exists. Remove it from $0."
    errors=$((errors + 1))
    continue
  fi
  lines="$(line_count "$file")"
  if ((lines <= MAX_LINES)); then
    echo "ERROR: $file is down to $lines lines, under $MAX_LINES. Remove its baseline entry from $0."
    errors=$((errors + 1))
  elif ((cap - lines >= CAP_STEP)); then
    echo "ERROR: $file is down to $lines lines; lower its baseline cap from $cap in $0."
    errors=$((errors + 1))
  fi
done <<<"$BASELINE"

((errors == 0))
