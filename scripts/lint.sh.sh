#!/usr/bin/env bash

set -euo pipefail

cd "$(dirname "$(realpath "$0")")/.." || exit

print_help() {
  cat <<-EOF

	Lints bash scripts
	EOF
}

options=(-e SC1090 -e SC1091)

case "${1:-}" in
--help) print_help && exit 0 ;;
  # format.sh.sh owns which files count as shell scripts, so lint and format
  # always look at the same set.
"") ./scripts/format.sh.sh --list | xargs -P8 -I{} shellcheck "${options[@]}" "{}" ;;
esac
