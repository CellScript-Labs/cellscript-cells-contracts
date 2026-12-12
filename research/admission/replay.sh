#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
repo=research/admission
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
export CARGO_TARGET_DIR="$PWD/target/admission"
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
unset CELLS_FRESH
./scripts/prepare.sh --node
./scripts/prepare.sh --admission
cargo fmt --manifest-path "$repo/Cargo.toml" --check
cargo build --manifest-path "$repo/Cargo.toml" --bins --examples --locked
replay() {
  cargo test --manifest-path "$repo/Cargo.toml" --bin cells-signed --locked
  "$CARGO_TARGET_DIR/debug/stage"
  "$CARGO_TARGET_DIR/debug/cells-admission"
  node "$repo/check.mjs"
}
export REVIEW_DIR="$PWD/target/cells-review"
"$CARGO_TARGET_DIR/debug/cells-signed" --profiles
replay
cmp "$repo/evidence.json" "$REVIEW_DIR/evidence.json"
if [[ ${1:-} == --fresh ]]; then
  export CKB_BIN="${CKB_BIN:?supply the local CKB executable matching node/ckb.rev}"
  RUN_DIR=$(mktemp -d "$PWD/target/devnet.XXXXXXXX")
  export RUN_DIR
  "$CARGO_TARGET_DIR/debug/cells-signed"
  export CELLS_FRESH="$RUN_DIR" REVIEW_DIR="$RUN_DIR/reviews"
  replay
  printf 'Fresh signed SDK evidence %s/evidence.json\n' "$REVIEW_DIR"
fi
