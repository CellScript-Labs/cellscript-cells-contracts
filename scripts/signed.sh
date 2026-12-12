#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CELLS_FRESH
./scripts/prepare.sh --node
if [[ ! -f target/artifacts/account-lock ||
      ! -f .deps/cells-contracts/target/test-treasury/riscv64imac-unknown-none-elf/release/account-lock ||
      ! -f target/rustup/settings.toml ]]; then
  ./scripts/check.sh
fi
export CARGO_TARGET_DIR="$PWD/target/node"
cargo fmt --manifest-path node/Cargo.toml --check
cargo run --locked --manifest-path node/Cargo.toml -- --profiles
cargo test --locked --manifest-path node/Cargo.toml
if [[ ${1:-} == --fresh ]]; then
  export CKB_BIN="${CKB_BIN:?supply the local CKB executable matching node/ckb.rev}"
  RUN_DIR=$(mktemp -d "$PWD/target/devnet.XXXXXXXX")
  export RUN_DIR
  cargo run --locked --manifest-path node/Cargo.toml
  CELLS_FRESH="$RUN_DIR" cargo test --locked --manifest-path node/Cargo.toml
  printf 'Fresh verified history %s/signed.json\n' "$RUN_DIR"
fi
