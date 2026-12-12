# Cells names in CellScript

An independent implementation of [LusoCryptoLabs’ Cells contracts](https://github.com/LusoCryptoLabs/cells-contracts/tree/6d29dab2770fa0980e13b9cbeefff0c844ef4101) by tecmeup123, LCL and contributors. The Rust reference is `6d29dab2`. Both the [original](licenses/LusoCryptoLabs-MIT) and [new contributions](LICENSE) use MIT.

**[Current 0.40 replay](research/current/README.md)** reproduces 96/96 exact VM exits, 191/191 executed upstream integration tests and a signed Data2 and Type-ID purchase. Run `./research/current/replay.sh` from a full clone. The root sources and historical ledgers preserve the initial experiment.

The [CellScript module](src/contracts.cell) implements the four on-chain programs for the version 3 name registry. At the original pin, **91 of 92** independently constructed CKB-VM pairs agree on acceptance. A synthetic pair of headers sharing their DAO fields exposes a registration restriction. The [report](docs/VERIFICATION.md) separates that case from the aggregate measurements. This project has no production or formal equivalence claim.

## Maintainer Invitation

We warmly invite the original authors and maintainers to claim this implementation, contribute to its development, or take over its long-term maintenance. Should the original team wish to adopt the project, we would be happy to arrange maintainer access, hand over maintenance responsibilities and, where mutually agreed, transfer the repository to their preferred GitHub organisation.

We would also be happy to continue supporting the implementation through improvements to CellScript, its compiler and associated developer tools.

Until such an arrangement is established, this repository remains an independent research implementation. It does not imply endorsement by or affiliation with the original protocol team.

## Deployment and use

| Entry | Role | Rules |
| --- | --- | --- |
| `accounts` | Type | Seed the circular registry, register, update records or manager, transfer, renew and recycle. |
| `hold` | Lock | Permit registry inputs. Account Type validation is mandatory for asset safety. Never use this standalone Lock for plain funds. |
| `price` | Type | Bind creation to the first input and output index. Preserve the keeper and capacity. Enforce bounded price steps and cooldown. |
| `sale` | Lock | Authorize seller cancellation or require aggregate seller proceeds, returned deposits and treasury fees in plain CKB. |

Each entry compiles separately. Clients retain the upstream V3 data, script arguments, named actions in `WitnessArgs.input_type`, commitment secret at the registered output position, and record payloads in `output_type`. The public action declarations have no additional parameters. Existing spending Locks own their own witness fields.

A sale purchased by a third party requires the listing code under a Type ID. Other programs can run under Data2. Code, namespace, owner, fee recipient and discount identities must be checked together before constructing transactions. This research does not authorize any on-chain upgrade. See [attribution](NOTICE.md) and [feedback](CELLSCRIPT_FEEDBACK.md).

## Reproduce

Use x86-64 Linux, Rustup, Git, Bash, GNU coreutils, curl, tar, bsdtar, make and a C/C++ host toolchain. The workflow uses Ubuntu 24.04 with `libarchive-tools`, `libisl23` and `libmpc3`. The scripts download and verify the pinned GNU RISC-V tools locally. Rust 1.96.0 and its RISC-V target are installed under `target/rustup`.

```sh
rustup toolchain install 1.97.1 --profile minimal --component rustfmt,clippy
./scripts/check.sh
CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --locked --all-targets -- -D warnings
```

The check script reproduces the [compiler records](docs/compiler.json), the unchanged test results, the explicitly projected sale exits and the [per-transaction measurements](docs/measurements.json). A separate [checker reproducer](research/header/replay.sh) uses a newer public compiler.

## Working with existing CKB scripts

[The local-node history](docs/SIGNED.md) covers two deployments and fourteen signed operations, including a purchase under a genuine Type ID and a registration with a real 60-second maturity delay. Run `./scripts/signed.sh` to verify it.

[The independent SDK history](research/admission/README.md) exercises seven signed transactions in Developer and Architect modes. It requires Node 22.18.0 or newer. A separate admission Cell authenticates the Type-ID-bound sale version. The mixed Data2 and Type-hash bundle still produces PB209 on that compiler. Both projections reconstruct the same purchase. Run `./research/admission/replay.sh` to reproduce the boundary.
