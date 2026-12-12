// SPDX-License-Identifier: MIT
// Match by group and case so adding probes never changes a cost denominator.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const read = file => JSON.parse(readFileSync(file, 'utf8'))
const prior = read(new URL('../interop/measurements.json', import.meta.url))
const pin = readFileSync(new URL('compiler.rev', import.meta.url), 'utf8').trim()
const control = read(process.argv[2])
const current = read(process.argv[3])
assert.deepEqual(control, { ...prior, compiler: pin })
assert.equal(current.compiler, pin)
assert.equal(current.upstream, prior.upstream)
const key = x => x.entry + '/' + x.case
const rows = new Map(current.cases.map(x => [key(x), x]))
assert.equal(rows.size, 96)
assert.equal(rows.size, current.cases.length)
for (const row of rows.values()) {
  assert.equal(row.cellscript.exit, row.rust.exit, key(row))
  assert.equal(row.cellscript.whole_cycles !== null, row.rust.exit === 0)
}

const costs = { accepted: [], rejected: [] }
let restored = 0
for (const old of control.cases) {
  const id = key(old)
  const row = rows.get(id)
  assert.deepEqual(row.rust, old.rust, id)
  const a = old.cellscript
  const b = row.cellscript
  assert.equal(a.exit === 0, b.exit === 0, id)
  if (row.entry !== 'sale-lock') {
    assert.deepEqual(b, a, id)
  } else {
    if (a.exit !== b.exit) restored++
    for (const field of ['elf_bytes', 'stack_bytes', 'touched_bytes', 'code_cell_shannons', 'tx_sha256']) {
      assert.equal(a[field], b[field], id + '/' + field)
    }
    costs[b.exit === 0 ? 'accepted' : 'rejected'].push(b.cycles - a.cycles)
  }
  rows.delete(id)
}
assert.equal(restored, 8)
assert.deepEqual(costs.accepted.sort((a, b) => a - b), [2, 2, 14, 14, 14, 14, 14])
assert.deepEqual(costs.rejected.sort((a, b) => a - b), [-24, -18, -15, -15, -15, -15, -9, -9])
assert.deepEqual([...rows.values()].map(x => [x.entry, x.case, x.cellscript.exit]), [
  ['sale-lock', 'both-short', 3],
  ['sale-lock', 'cancel-wrong-args', 2],
  ['sale-lock', 'data-buy', 5],
  ['sale-lock', 'cancel-data', 0]
])
console.log('96 exact group exits, 92 matched controls, 8 restored sale exits', costs)
