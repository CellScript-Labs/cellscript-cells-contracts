# Mixed deployment at a signed name purchase

Use [CellScript 246a0694](compiler.rev), [CKB SDK 5.1.0](sdk.rev), [CKB 0.207.0](../../node/ckb.rev), Rust 1.97.1 and Node.js 22.18.0 or later. From the repository root run

```sh
./research/admission/replay.sh
CKB_BIN=/path/to/ckb ./research/admission/replay.sh --fresh
```

The first command rebuilds the exact deployment, checks the [archived transactions](signed.json), generates both TypeScript SDKs per artifact and reproduces the [portable evidence](evidence.json). The optional second command then creates its own integration node, prepares new network-specific package locks and signs a new history. It leaves the archive intact. The [earlier paired experiment](../../docs/SIGNED.md) uses different deployment identities.

## What the node confirmed

One deployment and seven signed transactions committed. Six rejection controls failed at the intended Lock or Type. The context, active script groups and economics follow the baseline. Both histories preserve the original raw empty positions, V3 actions, record data, commitment openings and secp signatures.

The initial deployment publishes a Type-ID-bound listing program. The next transaction initializes the price and creates a **separate** 200 CKB admission Cell. Its Type ID derives from input 0 and output 4. Its data commits the sequence-zero sale handle for the actual listing arguments, pinned code outpoint and network. This is a local fixture for one listing. A different seller or asking price changes the exact Script. No general listing registry or upgrade process is asserted.

The purchase uses direct code and admission dependencies 3 and 4. The [replay](src/main.rs) checks the admission transition, exact handle and both live Cell contents against those produced in the history. The sale requires its original Type-hash identity on chain. The line evidence adds an SDK constraint. The underlying sale logic does not enforce the presence of that new admission dependency.

## What the SDK checked

| Step | Matched entries in both modes | Additional Architect check |
| --- | --- | --- |
| Prepare fee singleton | price Type | Admission Cell creation transition |
| Seed | accounts Type | |
| Register, list, edit, renew | accounts Type and hold Lock | |
| Purchase | accounts Type and hold Lock | Sale alone and all three programs together with exact line evidence |

The [staging program](src/bin/stage.rs) uses the [package locks](package) and generated source, records zero strict issues across 398 ProofPlan records and checks the artifacts independently. The [SDK checks](check.mjs) compare ProofPlan and EffectFacts, empty native argument encodings, the three WitnessArgs fields and exact dependency positions. The driver binds explicit input and output roles using Recipe. An account can have its Type and Lock on the same physical input through `slot_action`. Outgoing Locks are dormant. System secp and CKB Type ID execution remain in the separate signed VM tests.

Seven Data2 projections per mode plus the sale-only and mixed Architect projections give **16 materializations of seven transactions**. Each verifies the original signed bytes. Negative tests cover stale signature commitments, swapped dependencies, misplaced Recipe entries and mixed assurance. The [node verifier](../../node/src/receipts.rs) executes the signed programs separately.

## Check the combined purchase

Architect accepts the account Type and uniform Lock under Data2 together with the Type-ID-bound sale Lock. The deployment line must be verified. Missing and stale admission data are rejected. Developer checks the Data2 groups and rejects the Type-hash sale as an internal artifact.

```sh
target/admission/debug/examples/cellc protocol bundle check \
  target/cells-review/purchase-mixed.json --artifact-assurance independent \
  --output target/mixed.json
```

The [feedback register](../../CELLSCRIPT_FEEDBACK.md) records the earlier PB209 conflict and its resolution. These checks do not establish production equivalence.
