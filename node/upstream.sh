#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/environment.sh
base="$PWD"
export CELLS_TREASURY_LOCK_HASH="$1" CELLS_SALE_LOCK_CODE_HASH="$2" CELLS_PRICE_CELL_TYPE_HASH="$3"
export CARGO_TARGET_DIR="$base/target/local-reference"
cd .deps/cells-contracts
make build CARGO='cargo --locked'
cp "$CARGO_TARGET_DIR/riscv64imac-unknown-none-elf/release/$4" "$5/"
