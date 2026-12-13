#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a compiler clone containing compiler.rev}")
sdk=$(realpath "${2:?provide a CKB SDK clone containing research/admission/sdk.rev}")
: "${CELLC:?provide an absolute path to cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/dual-sdk.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
base=research/authoring-v16
(cd "$lab" && sha256sum --check receipts.sha256)
driver=research/admission
mkdir -p .deps/{roadmap,ckb-sdk-rust} target
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -x -C .deps/roadmap
git -C "$sdk" archive "$(cat "$driver/sdk.rev")" | tar -x -C .deps/ckb-sdk-rust
test "$(git -C "$repo/.deps/cells-contracts" rev-parse HEAD)" = "$(cat upstream.rev)"
mkdir .deps/cells-contracts
git -C "$repo/.deps/cells-contracts" archive "$(cat upstream.rev)" | tar -x -C .deps/cells-contracts
git apply --unidiff-zero --whitespace=error-all "$lab/driver.patch"
cp "$lab/compiler.rev" "$driver/compiler.rev"
cp "$lab/compiler.rev" compiler.rev
cp "$lab/signed.json" "$driver/"
cp "$lab"/{price,hold,sale,accounts}.lock "$driver/package/"
cp "$base/source/src/contracts.cell" src/
export SDK_CLI="$CELLC" CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/dual-sdk-cargo"}
export REVIEW_DIR="$stage/target/cells-review"
unset CELLS_FRESH
cargo build --locked --bins --manifest-path "$driver/Cargo.toml"
bin="$CARGO_TARGET_DIR/debug"
"$bin/cells-signed" --profiles
"$bin/stage"
"$bin/cells-admission"
node "$driver/check.mjs"
node "$lab/binding.mjs"
cmp "$lab/evidence.json" "$REVIEW_DIR/evidence.json"
