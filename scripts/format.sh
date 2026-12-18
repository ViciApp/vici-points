#!/usr/bin/env bash

set -euo pipefail

cd "$(dirname "$(realpath "$0")")/.."

set -x
# cargo sort rewrites Cargo.toml, which cargo fmt reads: running both at once
# lets cargo fmt see a half-written manifest.
./scripts/format.cargo.sh
time xargs -P8 -I{} bash -c "{}" <<EOF
./scripts/format.rust.sh
./scripts/format.sh.sh
EOF
