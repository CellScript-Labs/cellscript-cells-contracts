#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
: "${CELLC:?use the absolute path to cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
case "${1:-}" in
  '') (cd "$lab" && sha256sum --check receipts.sha256) ;;
  --fresh) : "${CKB_BIN:?supply the absolute path to the local node built at node/ckb.rev}"
    [[ "$CKB_BIN" = /* && -x "$CKB_BIN" ]] ;;
  *) echo 'usage: replay.sh [--fresh]' >&2; exit 2 ;;
esac
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/checked-v17.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
: "${CELLSCRIPT_SOURCE:?set the absolute path to the clean compiler checkout}"
reference=${REFERENCE_ROOT:-$repo}
mkdir .deps
ln -s "$CELLSCRIPT_SOURCE" .deps/cellscript
for name in ckb cells-contracts riscv; do
  ln -s "$reference/.deps/$name" .deps/
done
test "$(git -C .deps/cellscript rev-parse HEAD)" = "$(cat "$lab/host.rev")"
test -z "$(git -C .deps/cellscript status --porcelain)"
test "$(git -C .deps/cells-contracts rev-parse HEAD)" = "$(cat upstream.rev)"
test -z "$(git -C .deps/cells-contracts status --porcelain)"
git apply "$lab/checker.patch"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/checked-v17-cargo"}
export ARTIFACT_DIR="$stage/target/compiled"
mkdir -p target
args=()
mkdir "$stage/application"
git -C "$repo" archive "$(cat "$lab/translation.rev")" | tar -xf - -C "$stage/application"
node "$lab/check.mjs" "$CELLC" "$stage/application" "$ARTIFACT_DIR"
mkdir -p target/artifacts
ln -s "$reference/target/cargo" target/cargo
ln -s "$reference/target/rustup" target/rustup
git -C "$repo" show "$(cat "$lab/translation.rev")":src/contracts.cell > src/contracts.cell
cp "$ARTIFACT_DIR/src_contracts.cell-price.elf" target/artifacts/price-cell-type
cp "$ARTIFACT_DIR/src_contracts.cell-hold.elf" target/artifacts/account-lock
git -C "$repo" archive "$(cat "$lab/translation.rev")" node/src  | tar -xf -
sha256sum --check "$lab/programs.sha256"
if [[ ${1:-} == --fresh ]]; then
  test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)"
  RUN_DIR=$(mktemp -d "$repo/target/v17-receipts.XXXXXXXX")
  export RUN_DIR
  printf 'Disposable private chain and receipts in %s\n' "$RUN_DIR"
  cargo run --locked --manifest-path node/Cargo.toml -- "${args[@]}"
else
  export RUN_DIR="$stage/receipts"
  mkdir "$RUN_DIR"
  cp "$lab/receipts/"*.json "$RUN_DIR/"
fi
CHECK_FRESH_NODE="${1:-}" node --input-type=module <<'JS'
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const read = p => readFileSync(p, 'utf8');
for (const file of ['signed.json']) {
  const report = JSON.parse(read(process.env.RUN_DIR + '/' + file));
  assert.equal(report.revision, read('node/ckb.rev').trim());
  const sha = process.env.CHECK_FRESH_NODE
    ? createHash('sha256').update(readFileSync(process.env.CKB_BIN)).digest('hex')
    : '4920513cd602d55393c860a20502a1b20b472a8d5b81d06f63579933585c21bb';
  assert.equal(report.binary_sha256, '0x' + sha);
}
JS
if [[ ${1:-} == --fresh ]]; then
  export CELLS_FRESH="$RUN_DIR"
else
  cp "$RUN_DIR/signed.json" docs/signed.json
  cargo run --locked --manifest-path node/Cargo.toml -- --profiles
  unset CELLS_FRESH
fi
cargo test --locked --manifest-path node/Cargo.toml receipts::history -- --exact | tee replay.log
grep -Fq 'test result: ok. 1 passed; 0 failed;' replay.log
