#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/environment.sh
base="$PWD"
export CELLS_CONTRACTS_DIR="$base/target/artifacts" CELLS_PRICE_DIR="$base/target/artifacts"
# Keep the upstream assertions intact, including the exact sale Lock exits.
(
  cd .deps/cells-contracts/tests
  cargo test --locked --no-fail-fast -- --test-threads=1 2>&1 | tee "$base/target/untouched.log"
  git diff --exit-code
)
log=target/untouched.log
[[ $(grep -c '^test .* \.\.\. ok$' "$log") == 191 ]]
[[ $(grep -c '^test .* \.\.\. ignored' "$log") == 3 ]]
