# Exact header and mixed-profile regression

This optional replay requires the full translation history, a local CellScript Git repository with both [the compiler pin](compiler.rev) and [the profile fix](candidate.rev), the main build prerequisites, Node 22.18.0 or later, GNU patch and jq. Both compiler pins are public ancestors of the CellScript research branch. The public experiments and CI remain independent.

```sh
git clone --single-branch --branch codex/grand-translation-040 https://github.com/CellScript-Labs/CellScript.git .deps/interop-compiler
./research/interop/replay.sh .deps/interop-compiler
```

It creates a disposable copy of [the translation baseline](translation.rev). The [small source patch](exact.patch) resolves an input's exact creating header and restores the raw zero-byte slots during registration and purchase. It updates the one expected decision for the synthetic equal-DAO case, the host lockfile and the corresponding raw slot declarations. Each projection gives its builder sole authority over each fixed empty position outside the signed secp group.

At `2d386722` all [92 paired VM verdicts](measurements.json) match. The original integration tests still pass 176/191 with exact exits and 191/191 with the explicit sale exit mapping. The [signed history](signed.json) contains eight commitments and six rejection controls with actual Type IDs and real 60-second registration maturity. The [earlier compiler's result for this deployment](evidence.json) retains PB209 on the mixed purchase. Each individual deployment check passes.

The second pass changes only the CLI that admits the full bundle. At `7278fd75` the same manifest admits accounts, hold and sale together. The [independent comparison](check-mixed.rs) requires the same resolved bundle and digest, then reconstructs the complete 1,125-byte signed purchase using the earlier Recipe and adapter. It checks the three script groups, two deployment-line Cells and empty raw witness. The runner also requires missing and stale admission state to fail on the new CLI. Absolute package paths can affect the bundle digest across machines. Both passes use the same directory for their comparison.

The two reports describe the same existing CKB purchase. The compiler change does not itself constitute a second node run or a proof of protocol equivalence.
