// SPDX-License-Identifier: MIT
// Inspect the generated SDK, the signed WitnessArgs and the checked role maps.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { pathToFileURL } from 'node:url'

const base = process.env.REVIEW_DIR
const path = (process.env.CELLS_FRESH ?? 'research/admission') + '/signed.json'
const json = file => JSON.parse(readFileSync(file, 'utf8'))
const sha = file => '0x' + createHash('sha256').update(readFileSync(file)).digest('hex')
const ledger = json(base + '/evidence.json')
const arm = json(path).cellscript
assert.equal(ledger.receipt_sha256, sha(path))
assert.equal(ledger.source_sha256, sha('src/contracts.cell'))
assert.deepEqual(ledger.artifacts.map(a => a.name), ['sale', 'price', 'hold', 'accounts'])
assert.deepEqual(ledger.steps.map(a => a.step), ['prepare', 'seed', 'register', 'listing', 'purchase', 'edit', 'renew'])

const profiles = {}
for (const [index, artifact] of ledger.artifacts.entries()) {
  const name = artifact.name
  const kind = name === 'sale' || name === 'hold' ? 'lock' : 'action'
  assert.equal(artifact.elf_sha256, arm.code_sha256[index])
  assert.equal(artifact.elf_sha256, sha(base + '/' + name + '.elf'))
  assert.equal(artifact.strict_issues, 0)
  const dev = json(base + '/' + name + '-developer.json')
  const arch = json(base + '/' + name + '-architect.json')
  assert.deepEqual(dev.runtime.proof_plan, arch.runtime.proof_plan)
  assert.equal((dev.runtime.proof_plan ?? []).length, artifact.proof_records)
  assert.deepEqual(arch[kind + 's'][0].effects, artifact.effects)
  profiles[name] = arch.target_profile
  for (const mode of ['developer', 'architect']) {
    const sdk = await import(pathToFileURL(base + '/' + name + '-' + mode + '-sdk/src/index.ts'))
    assert.deepEqual(sdk.entryWitnessContracts.entries, [{ kind, name, params: [] }])
    assert.equal(sdk.encodeEntryWitness(kind, name, []).length, 0)
    assert.throws(() => sdk.encodeEntryWitness(kind === 'action' ? 'lock' : 'action', name, []), /no declared entry/)
  }
}
assert.deepEqual(profiles.accounts, profiles.hold)
assert.deepEqual(profiles.accounts, profiles.price)
assert.deepEqual(profiles.sale, { ...profiles.accounts, name: 'ckb-type-hash', deployment_hash_types: ['type'] })

// Empty Bytes and an absent BytesOpt field must stay distinct.
function inspect(raw, slot) {
  if (raw === "0x") { assert.equal(slot.raw.bytes,"0x"); return }
  const b = Buffer.from(raw.slice(2), 'hex')
  assert.equal(b.readUInt32LE(), b.length)
  const offsets = [4, 8, 12].map(i => b.readUInt32LE(i)).concat(b.length)
  assert.equal(offsets[0], 16)
  for (const [i, field] of ['lock', 'input_type', 'output_type'].entries()) {
    const v = b.subarray(offsets[i], offsets[i + 1])
    if (v.length === 0) {
      assert.equal(slot[field + '_bytes'], undefined)
    } else {
      assert.equal(v.readUInt32LE(), v.length - 4)
      assert.equal(slot[field + '_bytes'], '0x' + v.subarray(4).toString('hex'))
    }
  }
}
let seen = 0
for (const item of ledger.steps) {
  const {step} = item
  const tx = arm[step].tx
  assert.equal(arm[step].tx_hash, item.tx_hash)
  assert.deepEqual(item.developer.groups, item.architect.groups)
  const modes = ['developer', 'architect']
  const expected = step === 'prepare' ? ['price'] : step === 'seed' ? ['accounts'] : ['accounts', 'hold']
  if (step === 'purchase') {
    assert.equal(item.mixed.assurance, 'independent')
    assert.match(item.external_sale_in_developer, /data-hash deployment/)
    modes.push('sale-only', 'mixed')
  }
  for (const mode of modes) {
    const review = item[mode]
    assert.deepEqual(review.groups.map(g => g.artifact), mode === 'sale-only' ? ['sale'] : mode === 'mixed' ? [...expected, 'sale'] : expected)
    assert.equal(review.fee_shannons, 0)
    assert.equal(review.line_expectations.length, ['mixed', 'sale-only'].includes(mode) ? 2 : 0)
    const input = json(base + '/' + step + '-' + mode + '.json')
    assert.equal(input.transaction.witnesses.length, tx.witnesses.length)
    tx.witnesses.forEach((w, i) => inspect(w, input.transaction.witnesses[i]))
    assert.equal(input.transaction.witnesses[item.signature_slot].lock_bytes.length, 132)
    for (const group of review.groups) {
      assert.equal(group.execution, 'not-executed')
      const a = ledger.artifacts.find(a => a.name === group.artifact)
      assert.equal(a.script_hash, group.script_hash)
      const ref = a.code_cell_dep.out_point
      assert.deepEqual(tx.cell_deps[group.code_cell_dep_index].out_point, {
        tx_hash: ref.tx_hash, index: '0x' + ref.index.toString(16)
      })
    }
    seen++
  }
}
assert.equal(seen, 16)
