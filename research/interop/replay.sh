#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
source_repo=$(realpath "${1:?supply a local CellScript repository containing both compiler revisions}")
base=$PWD
lab=$base/research/interop
unset CELLS_FRESH
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
./scripts/prepare.sh --node
./scripts/prepare.sh --admission
if [[ ! -x .deps/cells-contracts/tests/target/debug/price-hash || ! -f target/measurements.json ]]; then
  ./scripts/check.sh
fi
study=$(mktemp -d "$base/target/interop.XXXXXXXX")
export CARGO_TARGET_DIR="$study/host"
for arm in compiler candidate; do
  dir="$study/$arm"
  mkdir -p "$dir/.deps/roadmap" "$dir/target"
  git archive "$(cat "$lab/translation.rev")" | tar -x -C "$dir"
  git -C "$source_repo" archive "$(cat "$lab/$arm.rev")" | tar -x -C "$dir/.deps/roadmap"
  for dep in ckb ckb-sdk-rust cells-contracts riscv; do
    ln -s "$base/.deps/$dep" "$dir/.deps/$dep"
  done
done
cd "$study/compiler"
ln -s roadmap .deps/cellscript
ln -s "$base/target/rustup" target/rustup
ln -s "$base/target/cargo" target/cargo
patch --batch --fuzz=0 -p1 <"$lab/exact.patch"
cp "$lab/compiler.rev" .
repo=research/admission
cp "$lab"/{compiler.rev,signed.json,evidence.json} "$repo/"
cp "$lab"/package/*.lock "$repo/package/"
cp "$lab/check-mixed.rs" "$repo/src/bin/"
cargo run --locked
cargo test --locked --test paired
cmp "$lab/measurements.json" target/measurements.json
./scripts/replay.sh

export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc" REVIEW_DIR="$PWD/target/cells-review"
cargo build --manifest-path "$repo/Cargo.toml" --bins --examples --locked
"$CARGO_TARGET_DIR/debug/cells-signed" --profiles
cargo test --manifest-path "$repo/Cargo.toml" --bin cells-signed --locked
"$CARGO_TARGET_DIR/debug/stage"
"$CARGO_TARGET_DIR/debug/cells-admission"
node "$repo/check.mjs"
cmp "$lab/evidence.json" "$REVIEW_DIR/evidence.json"
mixed="$REVIEW_DIR/purchase-mixed.json"
if "$SDK_CLI" protocol bundle check "$mixed" --artifact-assurance independent -o target/prior.json; then
  echo 'The prior compiler unexpectedly accepted the mixed bundle.' >&2
  exit 1
fi
cargo build --manifest-path "$study/candidate/$repo/Cargo.toml" --example cellc --locked
"$SDK_CLI" protocol bundle check "$mixed" --artifact-assurance independent -o target/candidate.json
"$CARGO_TARGET_DIR/debug/check-mixed"
for control in missing stale; do
  if [[ $control == missing ]]; then
    jq 'del(.deployment_lines)' "$mixed" >"$REVIEW_DIR/control.json"
    reason='active deployment-line admission evidence'
  else
    jq '.deployment_lines[0].admission_cell_data="0x00"' "$mixed" >"$REVIEW_DIR/control.json"
    reason='does not commit'
  fi
  if "$SDK_CLI" protocol bundle check "$REVIEW_DIR/control.json" --artifact-assurance independent >"target/$control.log" 2>&1; then
    exit 1
  fi
  grep -F "$reason" "target/$control.log"
done
printf 'Reports under %s/target\n' "$PWD"
