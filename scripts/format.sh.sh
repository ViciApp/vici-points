#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(realpath "$0")")/.."

print_help() {
  cat <<-EOF

	Formats bash scripts.

	Usage: $0 [--list | --check | --modified | [--] FILE...]

	Options:
	  --list, -l      Print the files that count as shell scripts.
	  --check, -c     Show the diff shfmt would apply, without writing.
	  --modified, -m  Format only the modified files.
	  --help          Show this help message and exit.

	With no option, every shell script is formatted in place.
	EOF
}

# Lists all files that should be formatted. lint.sh.sh reads this list too,
# so a failing git ls-files must fail the call instead of yielding no files.
list_files() {
  local files
  files="$(git ls-files)" || return
  filter <<<"$files"
}

# Selects eligible files; filenames are read from stdin, one line per filename.
filter() {
  while read -r line; do if [[ "$line" = *.sh ]] || grep -qw Bourne <<<"$(file "$line")"; then echo "$line"; fi; done
}

# Formatting options
options=(-i 2)

case "${1:-}" in
--help) print_help && exit 0 ;;
--list | -l) list_files ;;
--check | -c) list_files | xargs -P8 -I{} shfmt "${options[@]}" -d "{}" ;;
--modified | -m) git ls-files --modified | filter | xargs -P8 -I{} shfmt -l -w "${options[@]}" "{}" ;;
"") list_files | xargs -P8 -I{} shfmt -l -w "${options[@]}" "{}" ;;
--)
  shift 1
  for file in "$@"; do shfmt -l -w "${options[@]}" "$file"; done
  ;;
*) for file in "$@"; do shfmt -l -w "${options[@]}" "$file"; done ;;
esac
