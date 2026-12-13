# Transaction operations in the generated builders

[CellScript 4b653752c](https://github.com/CellScript-Labs/CellScript/commit/4b653752c8dafea7e0f4ea74c067bb3c1440216a)
compiled the [authoring v16 sources](../authoring-v16/) twice. Each
Developer build and its independently checked Architect counterpart
produced identical ELF bytes. Each mode passed 26 generated tests
and skipped 22 conditional tests.

| Entry | ELF bytes | Versus migration ELF | ProofPlan rows | Operations | Pass per mode | Skip per mode |
| --- | ---: | --- | ---: | --- | ---: | ---: |
| `src_contracts.cell-price` | 14656 | same | 26 | none | 10 | 2 |
| `src_contracts.cell-hold` | 656 | same | 0 | none | 3 | 9 |
| `src_contracts.cell-sale` | 18056 | same | 53 | none | 3 | 9 |
| `src_contracts.cell-accounts` | 53184 | -40 bytes | 313 | packed | 10 | 2 |

The account gather computes the commitment over namespace, label, owner and secret. It gives no wallet permission. Each argument still has to be read from the correct output or witness.

The [records](records.json) bind both program digests, plan digests
and the exact ordered operations. The [check](verify.mjs) verifies
the previous entry EffectFacts and all pre-existing plans. It compares
the two interfaces, typed semantics, runtime ABI, codecs, handles,
witness contracts, domains and operation lists. Only the independent
builder carries a verified bundle ID. Matching ELFs establish equal
guest code for these two build modes. A changed ELF needs its own
deployment review even when the size stays the same.

See [the SDK and transaction comparison](../dual-sdk/) and
[earlier signed receipts](../authoring-v16/signed/) for their exact
fixture and compiler revisions. This check adds no signed transactions,
deployment claims or execution measurements.

## Reproduce

Use a clean checkout with Node 22.23.2, npm 10.9.8 and TypeScript 5.9.3
on PATH. Build a separate native compiler at [compiler.rev](compiler.rev).
Run from the repository root.

```sh
CELLC=/absolute/path/to/cellc node research/operation-review/verify.mjs
```

The script builds under a temporary directory in `target/`, checks
the complete records and removes only that temporary directory.
