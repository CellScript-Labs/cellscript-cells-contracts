#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/environment.sh
base="$PWD"
mkdir -p .deps/riscv target/{archives,rustup,cargo}
while read -r digest path; do
  file="target/archives/${path##*/}"
  if [[ ! -f "$file" ]]; then
    curl -fsSL --retry 3 --max-time 180 "https://archive.ubuntu.com/ubuntu/$path" -o "$file.part"
    mv "$file.part" "$file"
  fi
  echo "$digest  $file" | sha256sum -c -
  bsdtar -xOf "$file" 'data.tar.*' | bsdtar -xf - -C .deps/riscv
done < scripts/toolchain.sha256
[[ $(riscv64-unknown-elf-gcc -dumpfullversion) == 13.2.0 ]]
if ! rustup run 1.96.0 rustc --version >/dev/null 2>&1; then
  rustup toolchain install 1.96.0 --profile minimal --target riscv64imac-unknown-none-elf --no-self-update
elif ! rustup target list --installed --toolchain 1.96.0 | grep -Fxq riscv64imac-unknown-none-elf; then
  rustup target add --toolchain 1.96.0 riscv64imac-unknown-none-elf
fi
cd .deps/cells-contracts
export CARGO_TARGET_DIR="$base/target/mainnet"
CELLS_TREASURY_LOCK_HASH=57d926a44d83fc13b21ce037b1e31f4223e3c867cfa3f60e1324d5bfd5cd742d \
CELLS_SALE_LOCK_CODE_HASH=086c8f4e9d4272e3dfbaca399792f730e6604591e87931ee6d67047a3c900879 \
CELLS_PRICE_CELL_TYPE_HASH=3f1c9a47d666bd0b5f9a4b2b3afd7c20216280dbcfaddd13748780cdfcbb7586 \
  make build CARGO='cargo --locked'
unset CARGO_TARGET_DIR CELLS_TREASURY_LOCK_HASH CELLS_SALE_LOCK_CODE_HASH CELLS_PRICE_CELL_TYPE_HASH CELLS_PRICE_DIR CELLS_CONTRACTS_DIR
make test CARGO='cargo --locked' 2>&1 | tee "$base/target/upstream.log"
[[ $(grep -c '^test .* \.\.\. ok$' "$base/target/upstream.log") == 227 ]]
[[ $(grep -c '^test .* \.\.\. ignored' "$base/target/upstream.log") == 3 ]]
git diff --exit-code
