// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
const read = path => JSON.parse(readFileSync(path,'utf8'));
const {compiler,cases} = read('target/measurements.json');
assert.equal(compiler,process.env.COMPILER_REV);
assert.equal(cases.length,92);
const accounts=cases.filter(row=>row.entry==='account-cell-type');
assert.equal(accounts.length,57);
assert.equal(accounts.filter(x=>x.after.exit===0).length,17);
for(const {entry,case:name,before,after} of cases) {
  for (const key of ['exit','cycles','instructions','stack_bytes','touched_bytes','tx_bytes','elf_bytes','code_cell_shannons','whole_cycles']) {
    assert(Object.hasOwn(before,key)&&Object.hasOwn(after,key),key);
    assert.equal(before[key],after[key],entry+" "+key);
  }
  if(entry!=="account-cell-type") {
    if (name==="lock-control") assert.deepEqual({...before,tx_sha256:after.tx_sha256},after);
    else assert.deepEqual(before,after);
  }
  assert.equal(before.tx_sha256!==after.tx_sha256,entry==="account-cell-type" || name==="lock-control");
}
for (const [label,sha] of [
  ['before','603918d44a3682768be328d8a313746a3b0842e7993711eb2661cf525c955926'],
  ['after','47638440795596275257c1129c49b1f741f841efc820668e6d6fc40b26374d19'],
]) {
  for (const row of accounts) assert.equal(row[label].elf_sha256.replace(/^0x/,''),sha);
  const meta=read('target/'+label+'/account-cell-type.meta.json');
  assert.equal(meta.runtime.proof_plan.length,313);
  assert.equal(meta.runtime.proof_plan_soundness.issue_count,0);
  assert.deepEqual(meta.actions[0].effects,read('target/before/account-cell-type.meta.json').actions[0].effects);
}
console.log('All 92 pairs matched the verdict and resource contract.');
