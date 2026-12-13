#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=${SOURCE_REPO:-$(cd "$lab/../.." && pwd)}
: "${CELLC:?use an absolute path to cellc built at compiler.rev}"
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/discriminants.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
git apply --unidiff-zero --whitespace=error-all "$lab/dispatch.patch"
cp "$lab/rate.cell" tests/
ln -s "$repo/.deps" .deps
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/dispatch-build"}
COMPILER_REV=$(cat "$lab/compiler.rev")
export COMPILER_REV
cargo test --locked --test paired -- rate_dispatch --exact --nocapture | tee test.log
grep -Fq 'test result: ok. 1 passed' test.log
node "$lab/check.mjs"
cmp target/measurements.json "$lab/measurements.json"
