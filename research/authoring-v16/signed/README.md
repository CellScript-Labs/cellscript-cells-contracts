# Local signing on authoring v16

The private network determines the treasury, listing and price
identities. The node harness rebuilds the Sale Lock and Account Type
from these values. The archived replay rebuilds both implementations
and requires the resulting digests to match the receipt. The static
Price Type and Account Lock are pinned in the program manifest.

The temporary node build uses the compiler checkout for both the Rust
API and the independent checker. The [lockfile patch](checker.patch)
records the checker's dependency on the already locked base64 package.
The account rent-dispatch experiment has a separate source pin.

The [receipt](signed.json) covers 16 unique committed transaction hashes
and 12 matched rejections. Counts include deployment and setup
transactions recorded with a committed status. Each file is counted
separately. Only explicit rejection records with a matching expectation
are included.

## Reproduction

Use a full clone with the [source revision](source.rev) available.
Build `cellc` at [this compiler revision](compiler.rev) in a separate
CellScript checkout. Use the same clean checkout for the compiler library, the artifact
checker, the Rust node utilities and the CLI.

Use Node 22.18 or later and install the reference build prerequisites
from the repository README. Run from the repository root.

```sh
./scripts/prepare.sh --node
./scripts/oracle.sh
export CELLSCRIPT_SOURCE=/absolute/path/to/clean/CellScript
export CELLC=/absolute/path/to/cellc
research/authoring-v16/signed/replay.sh
```

The default mode checks the [receipt hashes](receipts.sha256), rebuilds
the programs, requires independent artifact verification and checks the
[program digests](programs.sha256) in a disposable source tree.
The reference build uses the toolchain installed by the oracle script.

To run a new trial, build CKB at [the node pin](../../../node/ckb.rev)
using the [local driver](../../../scripts/signed.sh) as a reference.
Set `CKB_BIN` to the binary's absolute path and append `--fresh` to the
replay command. It starts an isolated integration chain and checks
the new receipts. The script prints the output directory. Fresh keys,
contracts and transaction hashes may differ.

The archived node was CKB 0.207.0 at `f7fa44367`. The trial covers the
listed paths. Protocol equivalence, a complete SDK migration and
production deployment remain open.
