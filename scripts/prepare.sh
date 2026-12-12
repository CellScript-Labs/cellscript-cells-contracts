#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."

checkout() {
  local path=$1 repository=$2 rev=$3
  if [[ ! -e "$path" ]]; then
    local tmp
    tmp=$(mktemp -d "$path.XXXXXXXX")
    git clone -q --no-checkout --filter=blob:none "$repository" "$tmp"
    git -C "$tmp" checkout -q --detach "$rev"
    mv -T "$tmp" "$path"
  fi
  [[ "$(git -C "$path" rev-parse HEAD)" == "$rev" && -z "$(git -C "$path" status --porcelain)" ]] ||
    { echo "Unexpected revision or local changes in $path" >&2; exit 1; }
}

mkdir -p .deps
checkout .deps/cells-contracts https://github.com/LusoCryptoLabs/cells-contracts.git "$(cat upstream.rev)"
if [[ ${1:-} == --current ]]; then
  checkout .deps/ckb https://github.com/nervosnetwork/ckb.git "$(cat node/ckb.rev)"
  checkout .deps/ckb-sdk-rust https://github.com/nervosnetwork/ckb-sdk-rust.git "$(cat research/admission/sdk.rev)"
  exit 0
fi
checkout .deps/cellscript https://github.com/CellScript-Labs/CellScript.git "$(cat compiler.rev)"
if [[ ${1:-} == --header ]]; then
  checkout .deps/roadmap https://github.com/CellScript-Labs/CellScript.git "$(cat research/header/compiler.rev)"
fi
if [[ ${1:-} == --node ]]; then
  checkout .deps/ckb https://github.com/nervosnetwork/ckb.git "$(cat node/ckb.rev)"
fi
if [[ ${1:-} == --admission ]]; then
  checkout .deps/roadmap https://github.com/CellScript-Labs/CellScript.git "$(cat research/admission/compiler.rev)"
  checkout .deps/ckb-sdk-rust https://github.com/nervosnetwork/ckb-sdk-rust.git "$(cat research/admission/sdk.rev)"
fi
