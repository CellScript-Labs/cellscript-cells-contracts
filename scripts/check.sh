#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
./scripts/prepare.sh
cmp .deps/cells-contracts/LICENSE licenses/LusoCryptoLabs-MIT
cmp .deps/cellscript/LICENSE-MIT licenses/CellScript-MIT
cargo fmt --check
./scripts/oracle.sh
cargo test --locked --test oracle
cargo run --locked
cmp docs/compiler.json target/compiler.json
./scripts/replay.sh
cargo test --locked --test paired
cmp docs/measurements.json target/measurements.json
