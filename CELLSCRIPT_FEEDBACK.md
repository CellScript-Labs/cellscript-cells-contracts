# CellScript feedback register

## Default deployment at [246a0694](compiler.rev)

CELLS-01, 02 and 03 now pass [96 exact exit checks](docs/VERIFICATION.md) with a typed commitment input and explicit sale errors. CELLS-06 and 07 pass [combined admission](research/admission/README.md) with the existing raw empty slots. Keep tracking CELLS-04. The account ELF and observed stack still exceed the Rust reference. The following entries describe the pins where each issue was recorded.

## Authoring v16 · Migration evidence

All 4 selected entries retained their ELF and EffectFacts digests. Rebuild the package interface, typed evidence and scheduling sidecars together. See the [pinned comparison and reproduction](research/authoring-v16/README.md). The scheduler now requires instance binding. Preserve the historical compiler pin when replaying earlier evidence.

The original baseline was [1f465296](https://github.com/CellScript-Labs/CellScript/commit/1f465296582894c0269e890a6fd05c8f9fc1e1b8). The [second pin](research/header/compiler.rev) is a public development build. These findings come from real registry and sale programs, with the specific limitations below.

## CELLS-01 · High · Committed input timestamp

A registration must enforce its prepaid term against the timestamp of the block that created the commitment. The public baseline exposes typed HeaderDep timestamps and the input's DAO field through `dao::input_accumulated_rate` and `dao::require_header_dep_for_input`. A field match does not authenticate the chosen timestamp when two headers share that field.

After `./scripts/check.sh`, inspect `register`, `two-headers` and `ambiguous-time` in [the pair ledger](docs/measurements.json). The first two succeed in both builds. The last exits 0 in Rust and 4 in CellScript. The implementation refuses different seconds at the same accumulated rate, then verifies all 32 DAO bytes against the first candidate. It can also refuse a same-rate candidate with different DAO bytes. The input-header syscall itself can fail before a business error is returned. These are explicit compatibility limits of the conservative fallback.

Prefer a verified input header timestamp or the exact packed header hash followed by a checked HeaderDep lookup. Keep the collision and missing-dependency cases permanently. The newer compiler exposes the hash, with an independent checker blocker below.

## CELLS-02 · High · Checker rejection combining header identity and transaction gather

Run [the small reproducer](research/header/gather/src/main.cell) with `./research/header/replay.sh`. It compiles a Type action that reads a committed header hash and gathers transaction bytes. Compiler `1fa187210bfbf84f3fd559cad11b5bdc9a1d02dc` reports E2400 / V2420 in `__ckb_transaction_blake2b_gather`, specifically a write without private stack provenance. A full account build selecting the creation header by hash also fails, at offset `0x194f8`. The same combination was rejected by `fa36f7cd0` and the development CLI `c4a998a8`. Gathering alone compiles.

Expected behavior is independently validated descriptor stores bounded by the helper's private frame. Examine the emitted checks on the descriptor index and multiplication by 24, with a 128-byte header and at most 258 descriptors. Reject any mutation invalidating those bounds. The reproducer exercises compilation only. It has no deployment role. Neither checkout disables the checker.

## CELLS-03 · Medium · Boolean Lock failures

The upstream sale program distinguishes invalid arguments (2), missing seller payment (3), missing treasury funds (4) and a non-Type listing (5). `sale_status()` retains each identity internally. At the Lock boundary all four become `false`, producing assertion exit 5. This affects 15 exact test assertions under the [unchanged suite](scripts/replay.sh) and eight independent VM rows. See [the generic Failure ABI discussion](https://github.com/CellScript-Labs/CellScript/issues/143). Preserve default authorization behavior and permit explicit nonzero mappings without changing the script group.

## CELLS-04 · Medium · Code size and stack cost

[The corpus](docs/VERIFICATION.md) records 60,632 versus 44,072 ELF bytes and 17,840 versus 2,272 bytes of observed stack in the account group. The three-listing sale path costs 134,502 versus 110,740 cycles. Dynamic commitments require only four transaction spans here, while the gather helper reserves 6,320 bytes for the general case. This is a candidate for size specialization where cardinality is statically known. Preserve independent validation and compare actual CKB-VM observations, including both successful and rejected cases.

## CELLS-05 · Low · Temporal migration and diagnostics

The action must inspect exact `since` flag bits before accepting a delay. Raw `ckb::input_since_at` remains supported in the selected source but emits W3012. Its suggested typed replacement requires a typed input projection and careful retention of malformed-flag behavior. Keep the absolute and relative time controls when changing this interface. The standalone CLI also reports only the number of diagnostics in some multi-error runs. The Rust driver emits the full structured diagnostics to help reproduce failures.
## CELLS-06 · High · Mixed Data2 and Type-hash composition

The 1fa18721 [signed purchase](research/admission/signed.json) consumes an account under a Data2 Type and Lock together with the mandatory Type-ID-bound sale Lock. Its independent sale receipt and separate Type ID admission Cell are both verified. The exact combined [Architect replay](research/admission/README.md) returns only PB209. The compiler compares complete target profile digests in `src/protocol_bundle.rs`. The two targets differ in name and deployment hash types, with identical chain, VM, ISA, syscall, serialization and ABI fields.

Check deployment evidence independently for every artifact, then test compatibility of the actual shared execution requirements. Keep exact artifact and profile identities. The current tests require rejection of missing or changed admission commitments. They also require identical packed bytes in the independent sale and account projections. Developer mode requires a data-hash deployment, so the Type-ID-bound seller remains external there.

## CELLS-07 · Medium · Empty positions beside signed V3 witnesses

The [paired history](docs/signed.json) uses zero bytes at registration index 2 and purchase index 1. The selected public SDK revision models WitnessArgs fields only. The [SDK cohort](research/admission/evidence.json) constructs canonical empty WitnessArgs at these positions before signing and executes a separate real transaction lifecycle. This is a deliberate producer choice. It cannot reconstruct the original zero-byte witness without a raw transport representation. Preserve all V3 fields and avoid rewriting an existing signed transaction. The generated entry-contract encoders report no extra payload on each of the four entries.
## Development replay for CELLS-01, 02, 06 and 07

The [optional local replay](research/interop/README.md) uses `2d386722` to compile the exact creating-header lookup under independent checking. This brings the paired verdicts to 92/92 and preserves the signed raw zero-byte positions. A second CLI at `7278fd75` accepts the previously conflicting combined purchase while preserving deployment-line checks and all signed bytes. These observations are scoped to the specific development pins. The unchanged public compiler boundaries above still apply.

## Unified replay at 6e4438686

Run [the current replay](research/current/README.md) to check CELLS-01, 02, 03, 06 and 07 together. The exact header selection, typed sale guards, mixed independent purchase and raw zero-byte witnesses all pass on this pin. All 191 executed upstream assertions pass without projecting expected codes. The full sale path still requires independent Type-ID admission. Developer mode keeps that Lock external.

CELLS-04 remains open. On the same compiler, typed guards add 2 to 14 cycles to successful sales and save 9 to 24 on refusals, with equal ELF length and observed stack. The account Type uses 53,648 ELF bytes and 13,312 guest stack bytes versus 44,072 and 2,272 for Rust. The older 60,632 and 17,840 measurements use a different compiler and header implementation. A single optimization cannot be credited for the difference. CELLS-05 remains outside this experiment.

## 0.40 revalidation at b52e7e278

The [same-source comparison](research/current/) retains all 96 group exits, 191 passing upstream tests and the measured sale guard costs. The [second signed deployment](research/current/repeat/) requires four new package locks for the generated profiles. The checker accepts both sets with zero strict issues. Retain each deployment's own locks and identity records. Entry encoding is unchanged. CELLS-04 remains open.

## Account rent dispatch with integer patterns

The [rate dispatch replay](research/rate-dispatch/README.md) at compiler
8abf1936b replaced the ordered length checks with integer patterns. All 57
account cases and 35 controls preserved the observed verdicts and costs.
The account ELF changed. Its transactions and one lock control need fresh
signatures for a new deployment. The signed reference stays at its own pin.

## Compiler 6c5ba6294 · checked branch fusion

The static accounts entry shrinks by 40 ELF bytes. Runtime profiles still bind the deployment-specific hashes.
The [new signed study](research/fused-conditions/) reproduces the
earlier proof and effect digests, with 16 commits including setup and
12 matching refusals. Changed ELFs require fresh deployment identities
and signatures. Retain the separate program and receipt manifests.

## Heterogeneous profiles at 48f9aa41b

An older driver expected PB209 for a verified Type ID sale beside
two Data2 programs. The [new replay](research/dual-sdk/) requires
the full signed purchase and both deployment-line commitments.
It reuses the mixed-profile assertion from the current study and
retains the missing and stale admission checks. The original PB209
measurement remains available under its own revision.
