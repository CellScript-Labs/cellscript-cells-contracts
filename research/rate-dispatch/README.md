# Integer patterns in the account rent schedule

The [annual rate](rate.cell) uses five integer patterns and a wildcard.
The control is the ordered conditional sequence in
[the v16 source](../authoring-v16/source/src/contracts.cell).
Both compile with the release under study at [compiler.rev](compiler.rev).
The fixture uses the original treasury, listing Type ID and price binding
procedure for test deployments. The price identity derives from the
freshly compiled test binary.

## Replay

Prepare the [repository](../../README.md) and its pinned dependencies.
Keep the node and wallet offline. Set `CELLC` to an absolute path to the
compiler at the stated pin, select Node 22 and run `./replay.sh`.
The script extracts [source.rev](source.rev) into a temporary tree,
applies [the measurement patch](dispatch.patch) there and runs the two
CellScript builds against every existing transaction builder. Each side
uses the CellScript exit expectation for that case. The original Rust
comparison and its separate failure mappings stay at their recorded pin.

All 92 pairs matched exits, CKB-VM group cycles, executed instructions,
observed stack, touched pages, transaction size, ELF length, code capacity
and available whole-transaction cycles. Of these, 57 exercise the account
Type directly. The remaining groups control for unrelated behavior.
The Type artifact passed independent checking on both sides with 313
ProofPlan records, zero strict issues and identical selected EffectFacts.

| Account Type measurement | Ordered comparisons | Integer patterns |
| --- | ---: | ---: |
| Successful / rejected | 17 / 40 | 17 / 40 |
| Group cycles, sum | 5,726,655 | 5,726,655 |
| Instructions, sum | 1,596,622 | 1,596,622 |
| Peak measured stack, bytes | 13,072 | 13,072 |
| ELF bytes | 53,224 | 53,224 |

The [per-case records](measurements.json) preserve the code and transaction
hashes. The account ELF digest changed. All 57 account transactions and
the lock control carrying that Type have new transaction digests. The
other 34 transactions are byte-identical. New code would need a reviewed
deployment and fresh signatures. This experiment covers VM behavior and
cost on these fixtures only.
