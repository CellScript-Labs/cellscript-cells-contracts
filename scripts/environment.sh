#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Run from the repository root, only in an upstream-build subshell.
export PATH="$PWD/.deps/riscv/usr/bin:$PATH"
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
export CARGO_HOME="$PWD/target/cargo"
export RUSTUP_HOME="$PWD/target/rustup" RUSTUP_TOOLCHAIN=1.96.0
export CC_riscv64imac_unknown_none_elf=riscv64-unknown-elf-gcc
export AR_riscv64imac_unknown_none_elf=riscv64-unknown-elf-ar
unset CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
