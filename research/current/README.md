# Cells V3 on one 0.40 development revision

[CellScript b52e7e278](https://github.com/CellScript-Labs/CellScript/commit/b52e7e27804424cbd42f3ed31f51051c5a4ad73a) runs all four entries, both SDK paths and the independent checker. The Rust reference remains [6d29dab2](https://github.com/LusoCryptoLabs/cells-contracts/tree/6d29dab2770fa0980e13b9cbeefff0c844ef4101). The compiler package still identifies as 0.33.0-alpha.2. Use the Git pin to select this experiment.

From a full clone with the [root prerequisites](../../README.md#reproduce), GNU patch and Node.js 22.18 or later, run

```sh
./research/current/replay.sh
CKB_BIN=/absolute/path/to/ckb ./research/current/replay.sh --fresh
```

The first command rebuilds the upstream binaries and replays both signed archives offline after dependency setup. The second adds a local [CKB 0.207.0](../../node/ckb.rev) deployment with fresh keys. Set `CELLSCRIPT_REPO` to a local Git repository containing the compiler pin to skip the compiler fetch. Both build under a unique directory in `target`. The resulting `cells/src/contracts.cell` is the full standalone source for this experiment.

## What changed

1. Extract [the pinned translation](../interop/translation.rev) and apply [the exact-header change](../interop/exact.patch). Match the commitment input to the creating header by hash, including when two candidates share all DAO bytes. Preserve the empty raw witnesses in signed transactions. Recompile the boolean sale Lock as a control. [The comparison](compare.mjs) requires the 92 control rows to equal the [earlier ledger](../interop/measurements.json) on every field except the compiler revision.
2. Apply [typed sale failures](failure.patch) while retaining the boolean Lock. Each guard names the failure at its original decision point. The seller can cancel a zero-price or Data2 listing. The argument size check precedes cancellation. A buyer needs a Type-ID listing. Seller payment precedes treasury payment.
3. Run the unchanged upstream integration tests against the new artifacts. All **191 executed tests pass** with their original assertions, compared with 176 previously. Three upstream ignores remain. The separate Rust build runs 227 tests and checks four published binary identities. The tests overlap.
4. Compare [96 VM pairs](measurements.json) with exact group exits, including 31 successes and 65 refusals. The four new cases cover simultaneous payment shortages (3), cancellation with short arguments (2), a Data2 purchase (5) and Data2 cancellation (0). The original 92 cases retain all verdicts. Eight sale exits change to match Rust. The two counts of corrected assertions and corrected group exits come from different suites.

## Cost on the original 15 sale cases

| Observation | Rust | Boolean control | Typed failures |
| --- | ---: | ---: | ---: |
| Total sale group cycles | 867,881 | 781,099 | 781,053 |
| ELF bytes | 18,632 | 18,056 | 18,056 |
| Code Cell capacity in CKB | 18,758 | 18,182 | 18,182 |
| Peak observed guest stack bytes | 1,696 | 3,200 | 3,200 |
| Maximum touched guest page bytes | 565,248 | 28,672 | 28,672 |

The two CellScript builds share a compiler, harness, chain identities and transaction bytes in these rows. Their sale binaries differ. Seven successes cost 2 or 14 more cycles each. Eight refusals save 9 to 24 cycles each. The net reduction of 46 cycles depends on the case mix. All 77 other paired observations match the boolean control exactly. See [the measurement conventions](../../docs/VERIFICATION.md) for the limits of group and memory measurements.

## Witness and deployment evidence

[The signed run](signed.json) includes deployment, preparation, seeding, registration after maturity, listing, purchase, record edit and renewal. Six negative transactions include separately signed shortages of one shannon at the seller and treasury. The node located both at input 1 Lock with exits 3 and 4 respectively. The original Rust-side signed reference remains in [the earlier paired study](../../docs/SIGNED.md). This run deployed the CellScript side only.

The V3 client supplies its own witness fields. All four generated entries have zero extra arguments. Registration slot 2 and purchase slot 1 remain zero bytes. The 65-byte standard signature is in the funding Lock's WitnessArgs. [Recipe evidence](evidence.json) covers seven transactions in each mode plus two independent purchase checks. All 16 projections reproduce complete signed bytes. The mixed purchase authenticates accounts and hold under Data2 and sale under Type ID in one bundle with two deployment-line expectations. The second check isolates sale. Developer mode keeps the Type-ID sale external. Missing or stale admission state, altered signature bytes, swapped dependencies and incorrect Recipe identities are refusal controls.

[Compiler evidence](compiler.json) records 397 ProofPlan records across the four entries, zero strict issues, independent artifact checks and the inferred effects. Generated SDK checks compare both modes' plans and the recorded effects. The bundle checks reconstruct transactions. The local node supplies execution evidence. The new deployment has its own code and admission identities. These tests establish neither universal equivalence nor authorization to upgrade existing assets.

## Independent deployment on b52e7e278

The [second signed history](repeat/signed.json) has its own [source locks](repeat/package/) for the deployment-specific profiles. The [second ledger](repeat/evidence.json) reproduces the seven steps, including the separate purchase checks. The two runs have different transaction hashes and signed bytes at every step. They agree on transaction length, signature slot, per-entry effects, ELF size and ProofPlan counts. Both cover six negative transactions each. The two histories exercise the same scenarios and contribute no additional cases to the 96 paired observations.
