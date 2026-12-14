# Validation at the pinned revisions

## Scope

The original [specification](https://github.com/LusoCryptoLabs/cells-contracts/blob/6d29dab2770fa0980e13b9cbeefff0c844ef4101/docs/SPEC.md) describes a circular list of CKB Cells, where a name is identified by the first 20 bytes of the CKB BLAKE2b digest of its label. Clients resolve .cell names through a registry. The on-chain work here covers list maintenance, ownership, pricing and settlement. Resolver and registrar services remain external.

The [upstream history](https://github.com/LusoCryptoLabs/cells-contracts/commit/6d29dab2770fa0980e13b9cbeefff0c844ef4101) added plain-output payment rules on 2026-11-06. The sale and registration groups count untyped outputs with empty data, preserve sale deposits, and include coexisting sale fees in treasury obligations. Nine ordinary code-hash identities and five OmniLock identities retain the upstream consent rules. New deployments of third-party locks require review. Permissionless renewal, referral exclusions, input-Type proxy delegation up to two levels and owner/manager restrictions follow the selected source. No ignored historical reproduction is enabled.

The account action checks all output record hashes and exact V3 headers, links, authority and capacity. The bounded label grammar allows up to 40 bytes and one dot. Commitments gather the namespace, dynamic label, owner and 32-byte secret at the actual Molecule coordinates. Registration checks relative seconds, the committed input's block time, payment, price, and parent expiry. The timestamp boundary is below. Recycle uses the removed input's absolute time after 30 days of grace. The [single module](../src/contracts.cell) has 817 physical lines. Its four upstream entry files have 1,599 lines, plus shared Rust functions and tests. Differences in comments, schemas, tooling and test scope preclude a direct source-effort ratio.

## Reproduction conditions

[The oracle](../scripts/oracle.sh) runs both Makefile targets on the unmodified revision with locked Cargo inputs. GNU riscv64-unknown-elf GCC 13.2.0 and binutils 2.42 come from Ubuntu noble packages in [the checksum list](../scripts/toolchain.sha256). The Makefile remaps Cargo home for panic locations. `tests/oracle.rs` checks the four CKB data hashes and sizes against the [upstream deployment manifest](https://github.com/LusoCryptoLabs/cells-contracts/tree/6d29dab2770fa0980e13b9cbeefff0c844ef4101#check-that-this-is-what-runs) using its three published constants. This is a build comparison with the authors’ manifest. It does not query current chain state.

The mock harness uses a separate treasury, sale Type ID and Data1 price dependency computed by the three unchanged upstream utilities. The Rust and CellScript account groups each bind the price hash of their corresponding executable. The [compiler driver](../src/main.rs) replaces exactly one occurrence per deployment constant, emits four ELF files and checks their metadata, lowering and source maps. Entry selection uses the default optimizer and denies unsupported executable surfaces. Strict ProofPlan checking reports zero issues across 398 records. EffectFacts agree with typed projections, including transaction reads, input and dependency headers, input witnesses and cross-function script reads. No proof of underlying economic invariants follows from the metadata checks alone.

| Test run | Passed | Notes |
| --- | ---: | --- |
| Rust reference | 227 | 36 shared-crate tests and 191 integration tests, with 3 ignored separately |
| CellScript on unchanged integration suite | 191 / 191 | Original sale errors and script identities checked, 3 ignored separately |

[Replay](../scripts/replay.sh) runs the upstream tests against the rebuilt programs and checks for changes to the reference source. One test can execute several transactions. The measured corpus has a separate denominator.

## Paired CKB-VM execution

The [independent fixtures](../tests/paired.rs) run using ckb-testtool 1.1.1, ckb-vm 0.24.14, VM version 2 and a 100,000,000-cycle ceiling. Funding identities are deterministic fixture scripts. Each observation checks the selected executable digest, a normal group execution and an instruction-stepped replay, then verifies the whole transaction. Group measurements charge only the selected program. The mock VM checks scripts and does not establish consensus validity or actual ownership signatures. The full corpus checks numeric exits, including rejection order.

| Group | Comparable accepts / rejects | Cycles Rust → CellScript | ELF bytes | Peak observed stack bytes | Peak touched guest bytes | Code Cell CKB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Account Type | 18 / 39 | 6,202,052 → 6,034,611 | 44,072 → 53,608 | 2,272 → 13,312 | 589,824 → 69,632 | 44,133 → 53,669 |
| Uniform Lock | 1 / 0 | 636 → 626 | 1,152 → 656 | 0 → 16 | 16,384 → 12,288 | 1,213 → 717 |
| Price Type | 4 / 15 | 359,938 → 237,558 | 22,984 → 14,656 | 1,760 → 2,848 | 569,344 → 24,576 | 23,045 → 14,717 |
| Sale Lock | 8 / 11 | 989,732 → 872,629 | 18,632 → 18,128 | 1,696 → 3,168 | 565,248 → 28,672 | 18,758 → 18,254 |

Total group cycles across 96 pairs are 7,552,358 → 7,145,424. Individual paths can regress. Observed stack displacement and the number of touched guest pages measure different things. Neither supplies a static upper bound. Capacity models a 20-byte-argument funding Lock with 61 bytes of overhead plus 65 for the sale Type ID, excluding margins and miner fees. The [raw report](measurements.json) includes each script and transaction digest.

**Header selection.** Registration binds the commitment Cell to its creating header hash. Both programs accept `ambiguous-time`, which provides synthetic headers with identical DAO fields and different timestamps. Both return 4 when the required header is absent. The synthetic pair tests selection in isolation.
