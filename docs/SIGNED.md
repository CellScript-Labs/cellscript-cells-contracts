# Signed registry and sale transactions

A disposable [CKB 0.207.0 node](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea) committed two deployments and fourteen signed operations. One history uses the original Rust programs. The other uses CellScript [246a0694](../compiler.rev). For each arm the first transaction spends ordinary unlocked development funds, posts the price program, the uniform account Lock and the Type-ID-bound sale code, issues a second Type ID for the namespace, and stores an opening commitment.

| Signed operation | Rust cycles | Native cycles |
| --- | ---: | ---: |
| Post the account program and initialize a 50% price factor | 1,733,244 | 1,719,059 |
| Consume the namespace Type ID to create a sentinel | 2,750,966 | 2,789,957 |
| Register alice.cell for one year | 1,895,940 | 1,922,298 |
| Transfer ownership to a listing | 1,798,643 | 1,792,004 |
| Purchase for 10,000 CKB and pay the sale fee | 1,868,120 | 1,862,138 |
| Buyer changes records | 1,807,950 | 1,782,766 |
| Former owner pays to renew the buyer's registration | 1,830,817 | 1,774,235 |
| **Total** | **13,685,680** | **13,642,457** |

The [history](signed.json) gives whole-transaction dry-run cycles including system programs. The two arms use independent ephemeral keys, profile identities and transaction hashes. The [paired VM measurements](measurements.json) isolate program costs under controlled inputs.

## Identities and signatures

The [driver](../node/src/main.rs) derives real Type IDs from the first input and output index, then computes the listing code identity. The namespace comes from the Type ID that is actually consumed. The active Data2 price script commits to its issuing input and output index. The [profile builder](../node/src/profile.rs) binds each arm to its own treasury, Type ID and exact price script hash through the documented build constants. Rust uses the unchanged upstream build rules. CellScript uses the same three substitutions and checks the emitted artifacts. The listing Lock runs by Type hash. The uniform Lock, account Type and price Type use Data2. The system secp256k1 Lock uses its genesis DepGroup.

The driver waits for the median time to cover 60 seconds after commitment and uses a relative timestamp in the first registration input. It signs the complete secp group with the appropriate key, preserving each V3 witness field. The separate [SDK experiment](../research/admission/README.md) uses a different deployment. This baseline keeps the unoccupied positions in registration and purchase as zero bytes.

The driver uses ordinary transaction submission for each accepted operation. It checks the committed witnesses, confirms that spent inputs leave the live set and compares output contents. It also dry-runs six controls per arm. The account program rejects a nonzero sentinel link (25), short registration payment (42) and incorrect commitment opening (36). A short seller payout or treasury payment fails the sale Lock with 3 or 4 respectively in both programs. A record update signed by the former owner fails the system Lock with −31. No failed control is submitted for inclusion.

## Verify or run again

```sh
./scripts/signed.sh
CKB_BIN=/path/to/ckb ./scripts/signed.sh --fresh
```

The first command restores the four elided code payloads by digest, rebuilds the pinned genesis, checks retained block transaction roots and validates the state transitions. The [offline verifier](../node/src/receipts.rs) runs every signed transaction and rejected control on the original genesis scripts. It compares accepted cycles, failing code identities, exit values and the exact fields changed in each negative case. The archive does not prove consensus finality, validation of the initial funding inputs or the passage of time independently of the node.

The second command additionally starts a fresh node from the [CKB pin](../node/ckb.rev). With CKB's build prerequisites installed, one way to build the executable in that checkout is `cargo +1.95.0 build --locked --bin ckb`. The driver accepts no RPC URL or private key. It retains only public receipts, code, signatures and normal commitment openings in its report. Fresh runs produce different receipts under `target/devnet.*/signed.json`.
