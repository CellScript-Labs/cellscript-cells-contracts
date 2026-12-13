#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
base=$PWD
lab="$base/research/current"
pin=$(cat "$lab/compiler.rev")
translation=$(cat research/interop/translation.rev)
git cat-file -e "$translation^{commit}" || { echo 'Use a full clone of this repository.' >&2; exit 1; }
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
unset CELLS_FRESH CELLS_CONTRACTS_DIR CELLS_PRICE_DIR
./scripts/prepare.sh --current
./scripts/oracle.sh
work=$(mktemp -d "$base/target/current.XXXXXXXX")
compiler=${CELLSCRIPT_REPO:-"$work/compiler.git"}
if [[ -z ${CELLSCRIPT_REPO:-} ]]; then
  git init --bare -q "$compiler"
  git -C "$compiler" fetch --no-tags --depth=1 https://github.com/CellScript-Labs/CellScript.git "$pin"
fi
export CARGO_TARGET_DIR="$work/host"
dir="$work/cells"
mkdir -p "$dir/.deps/roadmap" "$dir/target"
git archive "$translation" | tar -x -C "$dir"
git -C "$compiler" archive "$pin" | tar -x -C "$dir/.deps/roadmap"
for dep in ckb ckb-sdk-rust cells-contracts riscv; do
  ln -s "$base/.deps/$dep" "$dir/.deps/$dep"
done
ln -s roadmap "$dir/.deps/cellscript"
for dep in cargo rustup mainnet; do
  ln -s "$base/target/$dep" "$dir/target/$dep"
done
cd "$dir"
patch --batch --fuzz=0 -p1 <"$base/research/interop/exact.patch"
cp "$lab/compiler.rev" .
cargo test --locked --test oracle
cargo run --locked
cargo test --locked --test paired
cp target/measurements.json "$work/boolean.json"

patch --batch --fuzz=0 -p1 <"$lab/failure.patch"
repo=research/admission
cp "$lab"/{compiler.rev,signed.json} "$repo/"
cp "$lab"/package/*.lock "$repo/package/"
cargo fmt --check
cargo fmt --manifest-path "$repo/Cargo.toml" --check
cargo run --locked
cmp "$lab/compiler.json" target/compiler.json
cargo test --locked --test paired
cmp "$lab/measurements.json" target/measurements.json
node "$lab/compare.mjs" "$work/boolean.json" target/measurements.json
(
  source scripts/environment.sh
  export CELLS_CONTRACTS_DIR="$dir/target/artifacts" CELLS_PRICE_DIR="$dir/target/artifacts"
  cd .deps/cells-contracts/tests
  log="$dir/target/untouched.log"
  cargo test --locked --no-fail-fast -- --test-threads=1 2>&1 | tee "$log"
  [[ $(grep -c '^test .* \.\.\. ok$' "$log") == 191 ]]
  [[ $(grep -c '^test .* \.\.\. ignored' "$log") == 3 ]]
  git diff --exit-code
)

export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc" REVIEW_DIR="$dir/target/cells-review"
cargo build --manifest-path "$repo/Cargo.toml" --bins --examples --locked
replay() {
  cargo test --manifest-path "$repo/Cargo.toml" --bin cells-signed --locked
  "$CARGO_TARGET_DIR/debug/stage"
  "$CARGO_TARGET_DIR/debug/cells-admission"
  node "$repo/check.mjs"
}
"$CARGO_TARGET_DIR/debug/cells-signed" --profiles
replay
cmp "$lab/evidence.json" "$REVIEW_DIR/evidence.json"
# Rebuild the second deployment from its own network-specific source locks.
(
  cd "$dir"
  export REVIEW_DIR="$dir/target/repeat-review"
  mv target/signed-review target/first-profiles
  cp "$lab/repeat/signed.json" "$repo/"
  cp "$lab"/repeat/package/*.lock "$repo/package/"
  "$CARGO_TARGET_DIR/debug/cells-signed" --profiles
  replay
  cmp "$lab/repeat/evidence.json" "$REVIEW_DIR/evidence.json"
)
if [[ ${1:-} == --fresh ]]; then
  export CKB_BIN="${CKB_BIN:?supply the local CKB executable matching node/ckb.rev}"
  RUN_DIR=$(mktemp -d "$dir/target/devnet.XXXXXXXX")
  export RUN_DIR
  "$CARGO_TARGET_DIR/debug/cells-signed"
  export CELLS_FRESH="$RUN_DIR" REVIEW_DIR="$RUN_DIR/reviews"
  replay
fi
printf 'Signed SDK evidence %s/evidence.json\n' "$REVIEW_DIR"
