# Type ID purchase under both SDK modes

The [signed run](signed.json) deployed four programs on a fresh
CKB 0.207.0 integration node. It includes eight committed transactions
and six refusals. Independent sale admission uses a second Type ID.
The [entry inventory](entries.json) binds the source with that network's
treasury, sale and price identities. Rebuilding each program from those
identities must reproduce its deployment digest.

The [reports](evidence.json) cover seven transactions after deployment.
Both assurance modes reconstruct those seven. Two additional independent
checks reconstruct the purchase with sale alone and with all three
active groups. The mixed purchase binds the Data2 accounts and hold
programs and the Type ID sale program. Both additional checks require
two deployment-line Cells. Developer mode keeps sale external.
Removing admission evidence or changing its commitment must fail.

## Reproduce

Use Node 22.18 or newer and the pinned Rust toolchain. Prepare the
[upstream source](../../upstream.rev) under `.deps/cells-contracts`
with `./scripts/prepare.sh --node`. Set `CELLC` to the absolute path
built at [compiler.rev](compiler.rev). Pass Git clones with that commit
and [the SDK revision](../admission/sdk.rev).

```sh
research/dual-sdk/replay.sh /path/to/CellScript /path/to/ckb-sdk-rust
```

The script extracts [source.rev](source.rev), verifies the saved receipt,
rebuilds the signed profiles, checks the package locks and reproduces
all sixteen projections. The [driver change](driver.patch) applies the
[earlier mixed-profile acceptance](../current/) to the original harness.
The generated builder tests run against the TypeScript sources. The
replay neither signs nor submits new transactions.

To repeat the node experiment with fresh test identities, use the
same staging through the locked build. With the pinned CKB checkout at
`.deps/ckb`, set `CKB_BIN` to the pinned executable and `RUN_DIR` to a
new empty absolute directory. Run `"$bin/cells-signed"`, set
`CELLS_FRESH="$RUN_DIR"` and run the stage, admission and witness
checks. A new deployment requires new profile digests and package locks.
