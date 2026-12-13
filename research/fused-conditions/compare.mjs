// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';

const read = (dir, name) => JSON.parse(readFileSync(new URL(dir + name, import.meta.url)));
function summarize(report) {
  const commits = new Set(), refusals = [];
  function visit(row) {
    if (!row || typeof row !== 'object') return;
    if (row.status?.status === 'committed' && row.tx?.inputs) {
      assert.match(row.tx_hash, /^0x[0-9a-f]{64}$/);
      assert(Number(row.cycles) > 0);
      commits.add(row.tx_hash);
    }
    if (row.status === 'rejected') {
      const {source, data_hash, error_code} = row.expected;
      assert.equal(row.matched_expected, true);
      assert.match(data_hash, /^0x[0-9a-f]{64}$/);
      assert(row.reason.includes('source: ' + source + ','));
      assert(row.reason.includes('error code ' + error_code + ' on page'));
      const lookup = row.reason.match(/\/(by-data-hash|by-type-hash)\/([a-f0-9]{64})\.html#(-?\d+)/);
      assert(lookup);
      assert.equal('0x' + lookup[2], data_hash);
      assert.equal(Number(lookup[3]), error_code);
      refusals.push([row.label, source, lookup[1], error_code]);
    }
    for (const [key, value] of Object.entries(row)) if (key !== 'tx') visit(value);
  }
  visit(report);
  return {revision: report.revision, node: report.binary_sha256, commits: commits.size, refusals};
}

const original = read('../authoring-v16/', 'entries.json');
const entries = read('./', 'entries.json');
assert.equal(entries.length, original.length);
for (const [i, {path, kind, name, entry, after}] of entries.entries()) {
  const base = original[i];
  assert.deepEqual([path, kind, name, entry], [base.path, base.kind, base.name, base.entry]);
  for (const key of ['facts', 'plans', 'plan']) assert.equal(after[key], base.after[key]);
  assert(after.bytes <= base.after.bytes);
  console.log(entry, after.bytes - base.after.bytes, 'ELF bytes');
}
for (const [name, commits, controls] of [["signed.json",16,12]]) {
  const before = summarize(read('../authoring-v16/signed/', name));
  const after = summarize(read('./', name));
  assert.deepEqual(after, before);
  assert.equal(after.commits, commits);
  assert.equal(after.refusals.length, controls);
  console.log(name, commits, 'committed,', controls, 'matched refusals');
}
