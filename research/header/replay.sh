#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
./scripts/prepare.sh --header
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_TARGET_DIR="$PWD/target/header"
cargo build --locked --manifest-path research/header/Cargo.toml
cd research/header/gather
if "$CARGO_TARGET_DIR/debug/gather-check" build --target riscv64-elf --target-profile ckb \
  --entry-action inspect --artifact-assurance independent --production --frozen \
  >"$CARGO_TARGET_DIR/reproducer.log" 2>&1; then
  echo "Re-evaluate the compatibility record. This revision accepted the reproducer." >&2
  exit 1
fi
grep -E 'E2400.*V2420.*__ckb_transaction_blake2b_gather.*write without private stack provenance' \
  "$CARGO_TARGET_DIR/reproducer.log"
