// SPDX-License-Identifier: MIT
use ckb_testtool::ckb_hash::blake2b_256;
use std::fs;

// The published data hashes at upstream.rev. This verifies the build against
// the authors' manifest without a mainnet RPC dependency.
#[test]
fn published_binaries() {
    for (name, bytes, digest) in [
        ("account-cell-type", 44072, "e44bd56626ef4d17d8a62c6819924f213e5151836a60fdbc630645cdd37c7d98"),
        ("account-lock", 1152, "a46c19f2262abc0d0db0de3952b7477792b36b392645e0f60e74637ae3e3f13b"),
        ("sale-lock", 18632, "00744b0fbf48cf261c0263843f38099ce0d66c57695f9e7330b80299fe20be61"),
        ("price-cell-type", 22984, "238e74e1d2d5bf8f06f9f4b0bb352c2addd531351a45cfeddf3ff5f6f5662342"),
    ] {
        let elf = fs::read(format!("target/mainnet/riscv64imac-unknown-none-elf/release/{name}")).unwrap();
        assert_eq!(elf.len(), bytes, "{name}");
        assert_eq!(hex::encode(blake2b_256(&elf)), digest, "{name}");
    }
}
