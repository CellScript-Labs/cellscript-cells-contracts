// SPDX-License-Identifier: MIT
//! Measure a selected Lock or Type group and independently verify all scripts in the transaction.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;

use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_hash::blake2b_256,
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{Capacity, HeaderBuilder, HeaderView, ScriptHashType, TransactionBuilder, TransactionView},
        packed,
        prelude::*,
    },
    context::Context,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs};

const MAX_CYCLES: u64 = 100_000_000;
use cells_core::{SECONDS_PER_YEAR as YEAR, account_id, build_account_data, commitment, price_data};
use ckb_testtool::ckb_chain_spec::consensus::TYPE_ID_CODE_HASH;

const CKB: u64 = 100_000_000;
const GRACE: u64 = 2_592_000;
const PRICE: &str = "price-cell-type";
const SALE: &str = "sale-lock";
const ACCOUNT: &str = "account-cell-type";
const HOLD: &str = "account-lock";
const EMPTY: [u8; 20] = [0; 20];
const NOW: u64 = 1_700_000_000;
const REL: u64 = 0xc0 << 56;
const ABS: u64 = 0x40 << 56;
const NAME_CAP: u64 = 240 * CKB;
const RECS: &[u8] = b"records";

fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
fn hash20(s: &packed::Script) -> [u8; 20] {
    s.calc_script_hash().as_slice()[..20].try_into().unwrap()
}
fn price(factor: u32) -> Vec<u8> {
    price_data(factor).to_vec()
}
fn args(s: &packed::Script, raw: impl Into<Vec<u8>>) -> packed::Script {
    s.clone().as_builder().args(Bytes::from(raw.into()).pack()).build()
}
fn cell(lock: &packed::Script, ty: Option<&packed::Script>, amount: u64) -> packed::CellOutput {
    packed::CellOutput::new_builder().lock(lock.clone()).type_(ty.cloned().pack()).capacity(amount).build()
}
fn point(index: usize) -> packed::OutPoint {
    packed::OutPoint::new_builder().tx_hash([0x11; 32].pack()).index(index as u32).build()
}
fn code(ctx: &mut Context, elf: &[u8], kind: ScriptHashType) -> packed::Script {
    let op = ctx.deploy_cell(Bytes::copy_from_slice(elf));
    ctx.build_script_with_hash_type(&op, kind, Bytes::new()).unwrap()
}
fn sale_script(ctx: &mut Context, elf: &[u8]) -> packed::Script {
    // The upstream test Type ID. Real sales insist on hash_type=type.
    let id = packed::Script::new_builder()
        .code_hash(TYPE_ID_CODE_HASH.pack())
        .hash_type(ScriptHashType::Type)
        .args(Bytes::from_static(b"cells harness: sale-lock type id").pack())
        .build();
    let op = point(900);
    ctx.create_cell_with_out_point(
        op.clone(),
        cell(&packed::Script::default(), Some(&id), 100_000 * CKB),
        Bytes::copy_from_slice(elf),
    );
    let script = ctx.build_script(&op, Bytes::new()).unwrap();
    assert_eq!(
        hex::encode(script.code_hash().as_slice()),
        "56bf07204de3b4de1ea0ec672f79a3a2d4c2116df33c6c52aa5bcf2685d93348"
    );
    script
}
fn data(label: &[u8], owner: [u8; 20], manager: [u8; 20], expiry: u64, next: [u8; 20], payload: &[u8]) -> Vec<u8> {
    build_account_data(&blake2b_256(payload), &next, expiry, &owner, &manager, label)
}
fn root(next: [u8; 20]) -> Vec<u8> {
    data(b"", EMPTY, EMPTY, 0, next, b"")
}
fn witness(op: Option<&[u8]>, payload: &[u8]) -> Vec<u8> {
    packed::WitnessArgs::new_builder()
        .input_type(op.map(Bytes::copy_from_slice).pack())
        .output_type(Some(Bytes::copy_from_slice(payload)).pack())
        .build()
        .as_slice()
        .to_vec()
}
struct Programs {
    price: Vec<u8>,
    sale: Vec<u8>,
    account: Vec<u8>,
    hold: Vec<u8>,
}
impl Programs {
    fn load(path: &str) -> Self {
        let read = |s| fs::read(format!("{path}/{s}")).unwrap();
        Self { price: read(PRICE), sale: read(SALE), account: read(ACCOUNT), hold: read(HOLD) }
    }
    fn get(&self, entry: &str) -> &[u8] {
        match entry {
            PRICE => &self.price,
            SALE => &self.sale,
            ACCOUNT => &self.account,
            HOLD => &self.hold,
            _ => unreachable!(),
        }
    }
}

struct Fixture {
    ctx: Context,
    owner: packed::Script,
    other: packed::Script,
    treasury: packed::Script,
    price: packed::Script,
    account: packed::Script,
    sale: packed::Script,
    hold: packed::Script,
    seed: packed::Script,
    inputs: Vec<(packed::CellOutput, Vec<u8>, u64)>,
    outputs: Vec<(packed::CellOutput, Vec<u8>)>,
    deps: Vec<packed::CellDep>,
    headers: Vec<HeaderView>,
    commit: Option<(usize, usize)>,
    witnesses: Vec<Vec<u8>>,
}
impl Fixture {
    fn new(programs: &Programs) -> Self {
        let mut ctx = Context::new_with_deterministic_rng();
        let base = code(&mut ctx, &ALWAYS_SUCCESS, ScriptHashType::Data2);
        let owner = args(&base, b"owner");
        let other = args(&base, b"buyer");
        let treasury = args(&code(&mut ctx, &ALWAYS_SUCCESS, ScriptHashType::Data1), b"treasury");
        assert_eq!(
            hex::encode(treasury.calc_script_hash().as_slice()),
            "f1946bca77c23e44075fc63db2ffb5a171a990eba8426c7e4d868a64fbd9ca00"
        );
        let seed = args(&base, b"seed");
        let price = code(&mut ctx, &programs.price, ScriptHashType::Data2);
        let account = args(&code(&mut ctx, &programs.account, ScriptHashType::Data2), hash20(&seed));
        let hold = code(&mut ctx, &programs.hold, ScriptHashType::Data2);
        let sale = sale_script(&mut ctx, &programs.sale);
        Self {
            ctx,
            owner,
            other,
            treasury,
            price,
            account,
            sale,
            hold,
            seed,
            inputs: vec![],
            outputs: vec![],
            deps: vec![],
            headers: vec![],
            commit: None,
            witnesses: vec![],
        }
    }
    fn dep(&mut self, ty: &packed::Script, bytes: Vec<u8>) {
        let op = point(100 + self.deps.len());
        self.ctx.create_cell_with_out_point(op.clone(), cell(&self.owner, Some(ty), 500 * CKB), bytes.into());
        self.deps.push(packed::CellDep::new_builder().out_point(op).build());
    }
    fn fund(&mut self, lock: &packed::Script) {
        self.inputs.push((cell(lock, None, 1_000_000 * CKB), vec![], 0));
    }
    fn pay(&mut self, lock: &packed::Script, value: u64) {
        self.outputs.push((cell(lock, None, value), vec![]));
    }
    fn old(&mut self, record: Vec<u8>, since: u64) {
        self.inputs.push((cell(&self.hold, Some(&self.account), NAME_CAP), record, since));
    }
    fn new_name(&mut self, record: Vec<u8>) {
        self.outputs.push((cell(&self.hold, Some(&self.account), NAME_CAP), record));
    }
    fn finish(mut self) -> (Context, TransactionView) {
        let mut builder = TransactionBuilder::default().cell_deps(self.deps);
        for (i, (cell, bytes, since)) in self.inputs.into_iter().enumerate() {
            self.ctx.create_cell_with_out_point(point(i), cell, bytes.into());
            builder = builder.input(packed::CellInput::new_builder().previous_output(point(i)).since(since).build());
        }
        for h in &self.headers {
            self.ctx.insert_header(h.clone());
            builder = builder.header_dep(h.hash());
        }
        if let Some((cell, header)) = self.commit {
            self.ctx.link_cell_with_block(point(cell), self.headers[header].hash(), 0);
        }
        for (cell, bytes) in self.outputs {
            builder = builder.output(cell).output_data(Bytes::from(bytes).pack());
        }
        let tx =
            self.ctx.complete_tx(builder.witnesses(self.witnesses.into_iter().map(|w| Bytes::from(w).pack())).build());
        (self.ctx, tx)
    }
}

fn measure(
    ctx: &Context,
    tx: &TransactionView,
    script: &packed::Script,
    entry: &str,
    elf: &[u8],
    expected: i8,
) -> Value {
    let kind = if matches!(entry, SALE | HOLD) { ScriptGroupType::Lock } else { ScriptGroupType::Type };
    let obs = cost_trace::measure(ctx, tx, script, kind, MAX_CYCLES);
    assert_eq!(obs.status, "measured", "{:?}", obs.unavailable_reason);
    assert_eq!(obs.exit_code, Some(expected));
    let [vm] = obs.vms.as_slice() else { panic!("single group expected") };
    assert_eq!(vm.program_sha256, sha(elf));
    assert_eq!(vm.vm_version, 2);
    let checked = ctx.verify_tx(tx, MAX_CYCLES);
    assert_eq!(checked.is_ok(), expected == 0, "{checked:?}");
    let overhead = if entry == SALE { 61 + 65 } else { 61 };
    let lock = args(&packed::Script::default(), vec![0; 20]);
    let id = args(&packed::Script::default(), vec![0; 32]);
    let output = cell(&lock, (entry == SALE).then_some(&id), 0);
    let occupied = output.occupied_capacity(Capacity::bytes(elf.len()).unwrap()).unwrap().as_u64();
    assert_eq!(occupied, (elf.len() as u64 + overhead) * CKB);
    json!({"exit":obs.exit_code,"cycles":obs.authoritative_cycles.unwrap(),"stack_bytes":vm.observed_stack_bytes,
        "touched_bytes":vm.touched_guest_page_bytes,"tx_bytes":tx.data().as_slice().len(),"tx_sha256":sha(tx.data().as_slice()),
        "whole_cycles":checked.ok(),"script_hash":hex::encode(script.calc_script_hash().as_slice()),
        "elf_bytes":elf.len(),"elf_sha256":sha(elf),"code_cell_shannons":occupied})
}
struct Suite {
    original: Programs,
    native: Programs,
    rows: Vec<Value>,
    names: BTreeSet<String>,
}
impl Suite {
    fn run(&mut self, entry: &str, name: &str, expected: (i8, i8), build: impl Fn(&mut Fixture) -> packed::Script) {
        eprintln!("{entry}/{name}");
        assert!(self.names.insert(format!("{entry}/{name}")));
        let one = |programs: &Programs, exit: i8| {
            let mut f = Fixture::new(programs);
            let target = build(&mut f);
            let (ctx, tx) = f.finish();
            measure(&ctx, &tx, &target, entry, programs.get(entry), exit)
        };
        self.rows.push(json!({"entry":entry,"case":name,"rust":one(&self.original,expected.0),"cellscript":one(&self.native,expected.1)}));
    }
    fn pair(&mut self, entry: &str, name: &str, exit: i8, build: impl Fn(&mut Fixture) -> packed::Script) {
        self.run(entry, name, (exit, exit), build)
    }
    fn prices(&mut self) {
        for (name, pos, factor, exit) in [
            ("create", 0, 10000, 0),
            ("create-after-change", 1, 126, 0),
            ("wrong-id", 1, 900, 2),
            ("second-price", 0, 1000, 3),
            ("below-min", 0, 125, 6),
            ("above-max", 0, 10001, 6),
            ("short", 0, 500, 6),
            ("version", 0, 800, 6),
        ] {
            self.pair(PRICE, name, exit, |f| {
                f.fund(&f.owner.clone());
                for _ in 0..pos {
                    f.pay(&f.owner.clone(), CKB * 80);
                }
                let first = packed::CellInput::new_builder().previous_output(point(0)).build();
                let mut id = blake2b_256([first.as_slice(), &u64::to_le_bytes(pos)].concat());
                if name == "wrong-id" {
                    id[31] ^= 1;
                }
                let s = args(&f.price, id);
                let mut data = price(factor);
                if name == "version" {
                    data[0] = 2;
                }
                if name == "short" {
                    data.pop();
                }
                let output = cell(&f.owner, Some(&s), CKB * 200);
                f.outputs.push((output.clone(), data.clone()));
                if name == "second-price" {
                    f.outputs.push((output, data));
                }
                s
            });
        }
        for (name, new, since, exit) in [
            ("rise-boundary", 8500, REL + 21600, 0),
            ("fall-boundary", 7500, REL + 21600, 0),
            ("over-step", 8501, REL + 21600, 7),
            ("under-step", 7499, REL + 21600, 7),
            ("too-soon", 8000, REL + 21599, 8),
            ("absolute", 8000, ABS + 21600, 8),
            ("wrong-lock", 8000, REL + 21600, 4),
            ("reduced", 8000, REL + 21600, 5),
            ("two-inputs", 8000, REL + 21600, 3),
            ("invalid-prior", 8000, REL + 21600, 6),
            ("burn", 8000, REL + 21600, 3),
        ] {
            self.pair(PRICE, name, exit, |f| {
                let s = args(&f.price, [1; 32]);
                f.fund(&f.other.clone());
                let before = cell(&f.owner, Some(&s), CKB * 200);
                f.inputs.push((before.clone(), price(if name == "invalid-prior" { 0 } else { 8000 }), since));
                if name == "two-inputs" {
                    f.inputs.push((before, price(8000), since));
                }
                let lock = if name == "wrong-lock" { &f.other } else { &f.owner };
                let out = cell(lock, (name != "burn").then_some(&s), CKB * 200 - u64::from(name == "reduced"));
                f.outputs.push((out, price(new)));
                s
            });
        }
    }
    fn sales(&mut self) {
        for (name, amount, count, exit) in [
            ("buy", 10_000 * CKB, 1, 0),
            ("floor", 630 * CKB, 1, 0),
            ("below-floor", 630 * CKB - 1, 1, 0),
            ("one-percent", 6300 * CKB, 1, 0),
            ("cancel", 10_000 * CKB, 1, 0),
            ("cancel-free", 0, 1, 0),
            ("zero", 0, 1, 2),
            ("wrong-args", 1000 * CKB, 1, 2),
            ("fee-short", 10_000 * CKB, 1, 4),
            ("seller-short", 10_000 * CKB, 1, 3),
            ("typed-payout", 10_000 * CKB, 1, 3),
            ("data-fee", 10_000 * CKB, 1, 4),
            ("batch", 10_000 * CKB, 3, 0),
            ("batch-partial", 10_000 * CKB, 3, 3),
            ("deposit-missing", 10_000 * CKB, 1, 3),
            ("both-short", 10_000 * CKB, 1, 3),
            ("cancel-wrong-args", 10_000 * CKB, 1, 2),
            ("data-buy", 10_000 * CKB, 1, 5),
            ("cancel-data", 10_000 * CKB, 1, 0),
        ] {
            self.pair(SALE, name, exit, |f| {
                let mut a = [f.owner.calc_script_hash().as_slice(), &amount.to_le_bytes()].concat();
                if matches!(name, "wrong-args" | "cancel-wrong-args") {
                    a.pop();
                }
                let listing = if matches!(name, "data-buy" | "cancel-data") {
                    f.ctx.build_script_with_hash_type(&point(900), ScriptHashType::Data2, Bytes::new()).unwrap()
                } else {
                    f.sale.clone()
                };
                let offer = args(&listing, a);
                for _ in 0..count {
                    f.inputs.push((cell(&offer, None, 100 * CKB), vec![], 0));
                }
                if name.starts_with("cancel") {
                    f.fund(&f.owner.clone());
                    f.pay(&f.owner.clone(), 100 * CKB);
                } else {
                    f.fund(&f.other.clone());
                    let fee = cells_core::sale_fee(amount);
                    let payout = amount - fee + 100 * CKB;
                    let value = match name {
                        "deposit-missing" => payout - 100 * CKB,
                        "batch-partial" => payout,
                        _ => count * payout - u64::from(matches!(name, "seller-short" | "both-short")),
                    };
                    f.outputs.push((cell(&f.owner, (name == "typed-payout").then_some(&f.seed), value), vec![]));
                    if fee > 0 {
                        f.outputs.push((
                            cell(
                                &f.treasury,
                                None,
                                count * fee - u64::from(matches!(name, "fee-short" | "both-short")),
                            ),
                            if name == "data-fee" { vec![1] } else { vec![] },
                        ));
                    }
                }
                offer
            });
        }
    }
    fn genesis(&mut self) {
        for (name, exit) in [
            ("genesis", 0),
            ("no-seed", 34),
            ("nonzero-next", 25),
            ("nonzero-owner", 20),
            ("unknown-version", 20),
            ("wrong-payload", 21),
            ("bad-optional-lock", 21),
        ] {
            self.pair(ACCOUNT, name, exit, |f| {
                f.inputs.push((cell(&f.owner, (name != "no-seed").then_some(&f.seed), 1000 * CKB), vec![], 0));
                let mut d = root(EMPTY);
                match name {
                    "nonzero-next" => d[33] = 1,
                    "nonzero-owner" => d[58] = 1,
                    "unknown-version" => d[0] = 4,
                    "wrong-payload" => d[9] ^= 1,
                    _ => {}
                }
                f.new_name(d);
                let mut w = witness(None, b"");
                if name == "bad-optional-lock" {
                    w[8] = 17;
                }
                f.witnesses.push(w);
                f.account.clone()
            });
        }
    }

    fn registration(&mut self) {
        for (name, exit) in [
            ("register", 0),
            ("nonzero-root-position", 0),
            ("wrong-opening", 36),
            ("holder", 47),
            ("delay", 37),
            ("short-expiry", 39),
            ("ten-years", 0),
            ("eleven-years", 43),
            ("zero-owner", 38),
            ("lock-owner", 44),
            ("bad-link", 25),
            ("short-rent", 35),
            ("bad-fee", 42),
            ("invalid-character", 30),
            ("length-40", 0),
            ("length-41", 31),
            ("triple", 45),
            ("bad-manager", 27),
            ("bad-lock", 48),
            ("referral", 0),
            ("short-referral", 42),
            ("subname", 0),
            ("parent-missing", 40),
            ("parent-expired", 41),
            ("parent-authority", 29),
            ("discount", 0),
            ("bad-discount", 42),
            ("two-headers", 0),
            ("ambiguous-time", 0),
            ("missing-header", 4),
        ] {
            self.pair(ACCOUNT, name, exit, |f| {
                let label: &[u8] = match name {
                    "invalid-character" => b"alice-",
                    "length-40" => &[b'a'; 40],
                    "length-41" => &[b'a'; 41],
                    "triple" => b"a.b.c",
                    "subname" | "parent-missing" | "parent-expired" | "parent-authority" => b"a.alice",
                    _ => b"alice",
                };
                let who = match name {
                    "zero-owner" => EMPTY,
                    "lock-owner" => hash20(&f.hold),
                    _ => hash20(&f.owner),
                };
                let years = match name {
                    "ten-years" => 10,
                    "eleven-years" => 11,
                    _ => 1,
                };
                let expiry = NOW + years * YEAR - u64::from(name == "short-expiry");
                let mut secret = [47; 32];
                let opening = commitment(&hash20(&f.seed), label, &who, &secret);
                if name == "wrong-opening" {
                    secret[31] ^= 1;
                }
                f.old(root(EMPTY), 0);
                let holder = if name == "holder" { &f.other } else { &f.owner };
                f.inputs.push((
                    cell(holder, None, 1_000_000 * CKB),
                    opening.to_vec(),
                    REL + 60 - u64::from(name == "delay"),
                ));
                if name == "missing-header" {
                    let h = HeaderBuilder::default().timestamp(NOW * 1000).build();
                    f.ctx.insert_header(h.clone());
                    f.ctx.link_cell_with_block(point(1), h.hash(), 0);
                }
                if name != "missing-header" {
                    let second = matches!(name, "two-headers" | "ambiguous-time");
                    if second {
                        let mut dao = [0u8; 32];
                        dao[8] = u8::from(name == "two-headers");
                        f.headers.push(HeaderBuilder::default().timestamp((NOW - 100) * 1000).dao(dao.pack()).build());
                    }
                    f.headers.push(HeaderBuilder::default().timestamp(NOW * 1000 + 999).build());
                    f.commit = Some((1, usize::from(second)));
                }
                if name == "nonzero-root-position" {
                    f.pay(&f.owner.clone(), 100 * CKB);
                    f.witnesses.push(witness(Some(b"register"), b""));
                }
                f.new_name(root(if name == "bad-link" { EMPTY } else { account_id(label) }));
                f.new_name(data(label, who, if name == "bad-manager" { EMPTY } else { who }, expiry, EMPTY, RECS));
                if name == "short-rent" || name == "bad-lock" {
                    f.outputs[1].0 =
                        cell(if name == "bad-lock" { &f.other } else { &f.hold }, Some(&f.account), NAME_CAP - 1);
                }
                f.witnesses.push(witness(Some(b"register"), b""));
                f.witnesses.push(witness(Some(&secret), RECS));
                let mut fee = cells_core::registration_fee(label, years);
                if matches!(name, "referral" | "short-referral") {
                    let inviter = hash20(&f.other);
                    f.dep(&f.account.clone(), data(b"inviter", inviter, inviter, expiry, EMPTY, b""));
                    let cut = cells_core::referral_cut(fee);
                    f.pay(&f.other.clone(), cut - u64::from(name == "short-referral"));
                    fee -= cut;
                }
                if matches!(name, "subname" | "parent-expired" | "parent-authority") {
                    let parent = if name == "parent-authority" { hash20(&f.other) } else { who };
                    f.dep(
                        &f.account.clone(),
                        data(b"alice", parent, parent, expiry - u64::from(name == "parent-expired"), EMPTY, b""),
                    );
                }
                if matches!(name, "discount" | "bad-discount") {
                    let quoted = f.price.clone().as_builder().hash_type(ScriptHashType::Data1).build();
                    f.dep(&args(&quoted, b"price"), price(if name == "bad-discount" { 125 } else { 5000 }));
                    fee /= 2;
                }
                f.pay(&f.treasury.clone(), fee - u64::from(name == "bad-fee"));
                f.account.clone()
            });
        }
    }
    fn controls(&mut self) {
        for (name, op, exit) in [
            ("edit", "edit_records", 0),
            ("manager-edit", "edit_records", 0),
            ("owner-missing", "edit_records", 29),
            ("malformed-action", "edit_record", 23),
            ("manager", "edit_manager", 0),
            ("manager-zero", "edit_manager", 38),
            ("manager-owner", "edit_manager", 29),
            ("transfer", "transfer", 0),
            ("manager-drift", "transfer", 27),
            ("changed-records", "transfer", 27),
            ("lost-capacity", "edit_records", 27),
            ("renew", "renew", 0),
            ("renew-one-second", "renew", 0),
            ("no-extension", "renew", 27),
            ("renew-fee-short", "renew", 42),
            ("lock-control", "transfer", 0),
        ] {
            self.pair(if name == "lock-control" { HOLD } else { ACCOUNT }, name, exit, |f| {
                let a = hash20(&f.owner);
                let b = hash20(&f.other);
                let manager = if name == "manager-edit" || name == "manager-owner" { b } else { a };
                f.old(data(b"alice", a, manager, NOW, EMPTY, RECS), 0);
                if matches!(name, "manager-edit" | "manager-owner" | "owner-missing") || op == "renew" {
                    f.fund(&f.other.clone());
                } else {
                    f.fund(&f.owner.clone());
                }
                let who = if op == "transfer" { b } else { a };
                let after = match name {
                    "manager-zero" => EMPTY,
                    "manager-drift" => a,
                    _ if op == "transfer" || op == "edit_manager" => b,
                    _ => manager,
                };
                let records =
                    if op == "edit_records" || name == "changed-records" { b"new records".as_slice() } else { RECS };
                let extension = if op != "renew" || name == "no-extension" {
                    0
                } else if name == "renew-one-second" {
                    1
                } else {
                    YEAR
                };
                f.new_name(data(b"alice", who, after, NOW + extension, EMPTY, records));
                if name == "lost-capacity" {
                    f.outputs[0].0 = cell(&f.hold, Some(&f.account), NAME_CAP - 1);
                }
                if op == "renew" {
                    f.pay(&f.treasury.clone(), 5000 * CKB - u64::from(name == "renew-fee-short"));
                }
                f.witnesses.push(witness(Some(op.as_bytes()), records));
                if name == "lock-control" { f.hold.clone() } else { f.account.clone() }
            });
        }
        for (name, exit) in
            [("recycle", 0), ("reverse-inputs", 0), ("early", 28), ("wrong-time-metric", 28), ("wrong-next", 25)]
        {
            self.pair(ACCOUNT, name, exit, |f| {
                f.old(root(account_id(b"alice")), 0);
                let who = hash20(&f.owner);
                let since = if name == "wrong-time-metric" { REL } else { ABS };
                f.old(data(b"alice", who, who, NOW, EMPTY, RECS), since + NOW + GRACE - u64::from(name == "early"));
                if name == "reverse-inputs" {
                    f.inputs.reverse();
                }
                f.new_name(root(if name == "wrong-next" { account_id(b"alice") } else { EMPTY }));
                f.witnesses.push(witness(Some(b"recycle"), b""));
                f.account.clone()
            });
        }
    }
}
#[test]
fn paired_groups() {
    let mut suite = Suite {
        original: Programs::load(".deps/cells-contracts/target/test-treasury/riscv64imac-unknown-none-elf/release"),
        native: Programs::load("target/artifacts"),
        rows: vec![],
        names: BTreeSet::new(),
    };
    suite.prices();
    suite.sales();
    suite.genesis();
    suite.registration();
    suite.controls();
    assert_eq!(suite.rows.len(), 96);
    let report = json!({"upstream":include_str!("../upstream.rev").trim(),"compiler":include_str!("../compiler.rev").trim(),"cases":suite.rows});
    fs::write("target/measurements.json", serde_json::to_string_pretty(&report).unwrap() + "\n").unwrap();
}
