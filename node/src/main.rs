// SPDX-License-Identifier: MIT
//! Disposable, local-only replay. Never opens a wallet or a remote RPC endpoint.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};
mod profile;

// Both manifests build the same transaction driver. Only the admission
// manifest links the compiler that implements both ProtocolBundle modes.
fn review() -> bool {
    env!("CARGO_PKG_NAME") == "cells-admission"
}
fn receipt_paths() -> (&'static str, &'static str) {
    if review() { ("research/admission", "target/signed-review") } else { ("docs", "target/signed-profiles") }
}
fn spacer() -> String {
    if review() { hex0x(packed::WitnessArgs::default().as_slice()) } else { "0x".into() }
}

fn user(secp_hash: &Value) -> Result<(SecretKey, Value)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    let key = SecretKey::from_byte_array(&bytes)?;
    let pk = key.public_key(&Secp256k1::new()).serialize();
    let lock = json!({"code_hash":secp_hash,"hash_type":"data","args":hex0x(&ckb_hash(&pk)[..20])});
    Ok((key, lock))
}

// Sign the exact secp input group and any extra witness positions.
fn sign(tx: &mut Value, key: &SecretKey, indexes: &[usize]) -> Result<()> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    ensure!(!rpc.inputs.is_empty() && rpc.witnesses.len() >= rpc.inputs.len());
    let packed: packed::Transaction = rpc.into();
    let first = indexes[0];
    let raw = packed.witnesses().get(first).context("first witness")?.raw_data();
    let args = if raw.is_empty() { packed::WitnessArgs::default() } else { packed::WitnessArgs::from_slice(&raw)? };
    let sealed =
        |bytes: &[u8]| args.clone().as_builder().lock(Some(Bytes::copy_from_slice(bytes)).pack()).build().as_bytes();
    let mut preimage = packed.calc_tx_hash().as_slice().to_vec();
    for (i, w) in packed.witnesses().into_iter().enumerate() {
        if i < packed.raw().inputs().len() && !indexes.contains(&i) {
            continue;
        }
        let field = if i == first { sealed(&[0; 65]) } else { w.raw_data() };
        preimage.extend((field.len() as u64).to_le_bytes());
        preimage.extend(field);
    }
    let message = Message::from_digest(ckb_hash(&preimage));
    let (id, bytes) = Secp256k1::new().sign_ecdsa_recoverable(&message, key).serialize_compact();
    let mut sig = bytes.to_vec();
    sig.push(i32::from(id) as u8);
    tx["witnesses"][first] = json!(hex0x(&sealed(&sig)));
    Ok(())
}

fn output(capacity: u64, lock: &Value) -> Value {
    json!({"capacity":format!("0x{capacity:x}"), "lock":lock,"type":null})
}

fn input(tx: &Value, index: u64) -> Value {
    json!({"tx_hash":tx["tx_hash"],"index":index})
}

fn commit(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let dry = net.dry_run(tx).with_context(|| format!("dry run {label}"))?;
    ensure!(dry["cycles"].is_string(), "missing cycles {dry}");
    net.wait_tx_pool_tip(label)?;
    let hash = net.rpc("send_transaction", vec![tx.clone()]).with_context(|| format!("submit {label}"))?;
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(hash == hex0x(packed.calc_tx_hash().as_slice()), "transaction hash mismatch");
    for _ in 0..80 {
        let status = net.rpc("get_transaction", vec![hash.clone()])?;
        let state = &status["tx_status"];
        ensure!(state["status"] != "rejected", "{label}: {state}");
        if state["status"] == "committed" {
            net.wait_tx_pool_tip(label)?;
            ensure!(status["transaction"]["witnesses"] == tx["witnesses"], "committed witnesses differ");
            let hash = hash.as_str().context("transaction hash")?;
            for (i, expected) in tx["outputs"].as_array().context("outputs")?.iter().enumerate() {
                let live = net.wait_live_cell(hash, i as u64)?;
                ensure!(live["cell"]["output"] == *expected);
                ensure!(live["cell"]["data"]["content"] == tx["outputs_data"][i]);
            }
            for inp in tx["inputs"].as_array().context("inputs")? {
                let prev = net.rpc("get_live_cell", vec![inp["previous_output"].clone(), json!(false)])?;
                ensure!(prev["status"] != "live");
            }
            eprintln!("{label}: {hash} {}", dry["cycles"]);
            return Ok(json!({"tx_hash":hash, "status":state, "cycles":dry["cycles"], "tx":tx}));
        }
        net.rpc("generate_block", vec![])?;
        thread::sleep(Duration::from_millis(60));
    }
    bail!("{label} did not commit")
}

fn script(s: &Value) -> Result<packed::Script> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Script>(s.clone())?.into())
}

fn creation_id(tx_hash: &str, previous_index: u64, output_index: u64) -> Result<[u8; 32]> {
    let prev: packed::OutPoint =
        serde_json::from_value::<ckb_jsonrpc_types::OutPoint>(out_point(tx_hash, previous_index))?.into();
    let first = packed::CellInput::new_builder().previous_output(prev).build();
    Ok(ckb_hash(&[first.as_slice(), &output_index.to_le_bytes()].concat()))
}

fn record(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let mut receipt = commit(net, tx, label)?;
    let block = net.get_block(receipt["status"]["block_hash"].as_str().context("block hash")?)?;
    let txs = block["transactions"].as_array().context("block transactions")?;
    ensure!(txs.len() == 2 && txs[1]["hash"] == receipt["tx_hash"]);
    receipt["header"] = block["header"].clone();
    receipt["cellbase"] = txs[0].clone();
    Ok(receipt)
}

fn typed(capacity: u64, lock: &Value, ty: &Value) -> Value {
    let mut out = output(capacity, lock);
    out["type"] = ty.clone();
    out
}

const ACCOUNT_CAP: u64 = 240 * SHANNONS;
const SALE_CAP: u64 = 100 * SHANNONS;
const RENT: u64 = 2500 * SHANNONS;
const LABEL: &[u8] = b"alice";
const DATA: &[u8] = b"records";

fn scalar(x: &Value) -> Result<u64> {
    Ok(u64::from_str_radix(x.as_str().context("hex scalar")?.trim_start_matches("0x"), 16)?)
}

fn owner(s: &Value) -> Result<[u8; 20]> {
    Ok(script(s)?.calc_script_hash().as_slice()[..20].try_into()?)
}
fn hash(s: &Value) -> Result<String> {
    Ok(hex0x(script(s)?.calc_script_hash().as_slice()))
}
fn direct(hash: &str, args: &[u8]) -> Value {
    json!({"hash_type":"data2","code_hash":hash,"args":hex0x(args)})
}
fn type_id(parent: &str, index: u64, pos: u64) -> Result<Value> {
    let mut code = [0u8; 32];
    code[25..].copy_from_slice(b"TYPE_ID");
    Ok(json!({"hash_type":"type","code_hash":hex0x(&code),"args":hex0x(&creation_id(parent,index,pos)?)}))
}
fn payload(tag: Option<&[u8]>, records: &[u8]) -> String {
    let fields = packed::WitnessArgs::new_builder()
        .input_type(tag.map(Bytes::copy_from_slice).pack())
        .output_type(Some(Bytes::copy_from_slice(records)).pack())
        .build();
    hex0x(fields.as_slice())
}
fn root(next: [u8; 20]) -> String {
    hex0x(&cells_core::build_account_data(&ckb_hash(b""), &next, 0, &[0; 20], &[0; 20], b""))
}
fn name(holder: &Value, expiry: u64, records: &[u8]) -> Result<String> {
    let who = owner(holder)?;
    Ok(hex0x(&cells_core::build_account_data(&ckb_hash(records), &[0; 20], expiry, &who, &who, LABEL)))
}
fn dep(parent: &Value, index: u64) -> Result<Value> {
    Ok(json!({"out_point":out_point(committed_transaction_hash(parent)?,index),"dep_type":"code"}))
}

fn wait_delay(net: &CkbDevnet, created: u64) -> Result<u64> {
    // Mine honest empty blocks until the real median timestamp covers the
    // relative delay. Do not override the clock or use a bypass RPC.
    let deadline = created + 60_000;
    for _ in 0..180 {
        let median = scalar(&net.rpc("get_blockchain_info", vec![])?["median_time"])?;
        if median >= deadline {
            return Ok(median);
        }
        let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64;
        if elapsed < deadline {
            thread::sleep(Duration::from_millis(500));
        } else {
            net.rpc("generate_block", vec![])?;
            thread::sleep(Duration::from_millis(40));
        }
    }
    bail!("commit delay has not matured")
}

fn run(net: &mut CkbDevnet, genesis: &Value, folder: &Path, native: bool) -> Result<Value> {
    let base = &genesis["transactions"][0];
    let first = base["hash"].as_str().context("genesis cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("system groups")?;
    let secp = ckb_hash_hex(&decode_hex(base["outputs_data"][1].as_str().context("secp")?)?);
    let (alice_key, alice) = user(&json!(secp))?;
    let (bob_key, bob) = user(&json!(secp))?;
    let (_, treasury) = user(&json!(secp))?;
    ensure!(alice != bob && bob != treasury && alice != treasury);
    let recipient = hash(&treasury)?;
    let funds = net.collect_spendable(180_000 * SHANNONS)?;
    let start = &funding_cells(&funds)[0];
    let base_hash = start["tx_hash"].as_str().context("funding tx")?;
    let index = start["index"].as_u64().context("funding index")?;
    let listing_id = type_id(base_hash, index, 0)?;
    let sale_code = hash(&listing_id)?;
    let token = type_id(base_hash, index, 3)?;
    let ns = owner(&token)?;
    let reference = if native {
        "target/artifacts"
    } else {
        ".deps/cells-contracts/target/test-treasury/riscv64imac-unknown-none-elf/release"
    };
    let sale = profile::build(folder, native, "sale-lock", &recipient, &sale_code, &hex0x(&[0; 32]))?;
    let static_elf = |name: &str| -> Result<Vec<u8>> {
        if review() {
            profile::build(folder, native, name, &recipient, &sale_code, &hex0x(&[0; 32]))
        } else {
            Ok(fs::read(format!("{reference}/{name}"))?)
        }
    };
    let price = static_elf("price-cell-type")?;
    let uniform = static_elf("account-lock")?;
    let hold = direct(&ckb_hash_hex(&uniform), &[]);
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret)?;
    let opening = cells_core::commitment(&ns, LABEL, &owner(&alice)?, &secret);
    let code_caps = [&sale, &price, &uniform].map(|v| (v.len() as u64 + 180) * SHANNONS);
    let token_cap = 350 * SHANNONS;
    let deposit_cap = 200 * SHANNONS;
    let remaining =
        funds["total_capacity"].as_u64().context("funding")? - code_caps.iter().sum::<u64>() - token_cap - deposit_cap;
    let setup = transaction(
        funding_cells(&funds),
        vec![
            typed(code_caps[0], &alice, &listing_id),
            output(code_caps[1], &alice),
            output(code_caps[2], &alice),
            typed(token_cap, &alice, &token),
            output(remaining, &alice),
            output(deposit_cap, &alice),
        ],
        vec![hex0x(&sale), hex0x(&price), hex0x(&uniform), "0x".into(), "0x".into(), hex0x(&opening)],
        vec![always_success_dep(first)],
        vec!["0x".into(); funding_cells(&funds).len()],
        vec![],
    )?;
    let mut deployment = record(net, &setup, "deploy Type ID sale, price, account Lock, seed and commitment")?;
    for i in 0..3 {
        deployment["tx"]["outputs_data"][i] = Value::Null;
    }
    let created = scalar(&deployment["header"]["timestamp"])?;
    let expiry = created / 1000 + cells_core::SECONDS_PER_YEAR;
    let setup_hash = committed_transaction_hash(&deployment)?;
    let price_type = direct(&ckb_hash_hex(&price), &creation_id(setup_hash, 4, 1)?);
    let oracle = hash(&price_type)?;
    let account = profile::build(folder, native, "account-cell-type", &recipient, &sale_code, &oracle)?;
    let code_hash = ckb_hash_hex(&account);
    let account_type = direct(&code_hash, &ns);
    let code_cap = (account.len() as u64 + 100) * SHANNONS;
    let price_cap = 200 * SHANNONS;
    let bob_cap = 20_000 * SHANNONS;
    let amount = 10_000 * SHANNONS;
    let a = [script(&alice)?.calc_script_hash().as_slice(), &amount.to_le_bytes()].concat();
    let sale_lock = json!({"code_hash":sale_code,"hash_type":"type","args":hex0x(&a)});
    let line_cap = if review() { 200 * SHANNONS } else { 0 };
    let budget = remaining - code_cap - price_cap - bob_cap - line_cap;
    let secp_group = json!({"out_point":out_point(groups,0),"dep_type":"dep_group"});
    let mut provision = transaction(
        &[input(&deployment, 4)],
        vec![
            output(code_cap, &alice),
            typed(price_cap, &alice, &price_type),
            output(budget, &alice),
            output(bob_cap, &bob),
        ],
        vec![hex0x(&account), hex0x(&cells_core::price_data(5000)), "0x".into(), "0x".into()],
        vec![secp_group.clone(), dep(&deployment, 1)?],
        vec!["0x".into()],
        vec![],
    )?;
    if review() {
        // The code Type ID is committed already. Bind its exact version
        // under a distinct admission Type ID, before anyone signs.
        let admission = type_id(setup_hash, 4, 4)?;
        let request = json!({"network":{"chain_id":"ckb_integration_test","genesis_hash":genesis["header"]["hash"]},
            "script":sale_lock,"point":{"tx_hash":setup_hash,"index":0},"admission_type_hash":hash(&admission)?});
        fs::write(folder.join("line-request.json"), serde_json::to_vec(&request)?)?;
        let helper = std::env::current_exe()?.with_file_name("sale-line");
        ensure!(Command::new(helper).arg(folder).status()?.success(), "sale admission failed");
        let line: Value = serde_json::from_slice(&fs::read(folder.join("line.json"))?)?;
        ensure!(line["commitment"].is_string());
        provision["outputs"].as_array_mut().unwrap().push(typed(line_cap, &alice, &admission));
        provision["outputs_data"].as_array_mut().unwrap().push(line["commitment"].clone());
    }
    let mut rejected = vec![];
    let reject = |tx: Value, label: &str, source: &str, code: &str, exit: i64| -> Result<Value> {
        let mut reason = net.dry_run_rejects(&tx, label, Some(source), Some(code), Some(exit))?;
        reason["tx"] = tx;
        Ok(reason)
    };
    sign(&mut provision, &alice_key, &[0])?;
    let mut prepare = record(net, &provision, "post account Type and create the fee singleton")?;
    prepare["tx"]["outputs_data"][0] = Value::Null;
    let name_cell = typed(ACCOUNT_CAP, &hold, &account_type);
    let mut initial = transaction(
        &[input(&deployment, 3)],
        vec![name_cell.clone(), output(token_cap - ACCOUNT_CAP, &alice)],
        vec![root([0; 20]), "0x".into()],
        vec![secp_group.clone(), dep(&prepare, 0)?],
        vec![payload(None, b"")],
        vec![],
    )?;
    let mut wrong = initial.clone();
    wrong["outputs_data"][0] = json!(root([1; 20]));
    sign(&mut wrong, &alice_key, &[0])?;
    rejected.push(reject(wrong, "seed with a nonzero successor", "Outputs[0].Type", &code_hash, 25)?);
    sign(&mut initial, &alice_key, &[0])?;
    let seed = record(net, &initial, "consume namespace Type ID and create the sentinel")?;
    let median = wait_delay(net, created)?;
    let normal = vec![secp_group.clone(), dep(&prepare, 0)?, dep(&deployment, 2)?];
    let mut with_price = normal.clone();
    with_price.push(dep(&prepare, 1)?);
    let change = deposit_cap + budget - ACCOUNT_CAP - RENT;
    let mut register = transaction(
        &[input(&deployment, 5), input(&prepare, 2), input(&seed, 0)],
        vec![name_cell.clone(), name_cell.clone(), output(RENT, &treasury), output(change, &alice)],
        vec![root(cells_core::account_id(LABEL)), name(&alice, expiry, DATA)?, "0x".into(), "0x".into()],
        with_price.clone(),
        vec![payload(Some(b"register"), b""), payload(Some(&secret), DATA), spacer()],
        vec![deployment["header"]["hash"].as_str().context("commit block")?.to_owned()],
    )?;
    register["inputs"][0]["since"] = json!("0xc00000000000003c");
    let mut short = register.clone();
    short["outputs"][2] = output(RENT - 1, &treasury);
    sign(&mut short, &alice_key, &[0, 1])?;
    rejected.push(reject(short, "registration short by one shannon", "Inputs[2].Type", &code_hash, 42)?);
    let mut wrong = register.clone();
    wrong["witnesses"][1] = json!(payload(Some(&[0; 32]), DATA));
    sign(&mut wrong, &alice_key, &[0, 1])?;
    rejected.push(reject(wrong, "different commitment secret", "Inputs[2].Type", &code_hash, 36)?);
    sign(&mut register, &alice_key, &[0, 1])?;
    let register = record(net, &register, "register alice.cell")?;
    let mut listing = transaction(
        &[input(&register, 1), input(&register, 3)],
        vec![name_cell.clone(), output(SALE_CAP, &sale_lock), output(change - SALE_CAP, &alice)],
        vec![name(&sale_lock, expiry, DATA)?, "0x".into(), "0x".into()],
        normal.clone(),
        vec![payload(Some(b"transfer"), DATA), "0x".into()],
        vec![],
    )?;
    sign(&mut listing, &alice_key, &[1])?;
    let listing = record(net, &listing, "transfer name ownership to a listing")?;
    let mut buy_deps = normal.clone();
    buy_deps.push(dep(&deployment, 0)?);
    if review() {
        buy_deps.push(dep(&prepare, 4)?);
    }
    let mut purchase = transaction(
        &[input(&listing, 0), input(&listing, 1), input(&prepare, 3)],
        vec![name_cell.clone(), output(amount, &alice), output(SALE_CAP, &treasury), output(bob_cap - amount, &bob)],
        vec![name(&bob, expiry, DATA)?, "0x".into(), "0x".into(), "0x".into()],
        buy_deps,
        vec![payload(Some(b"transfer"), DATA), spacer(), "0x".into()],
        vec![],
    )?;
    let mut short = purchase.clone();
    short["outputs"][1] = output(amount - 1, &alice);
    sign(&mut short, &bob_key, &[2])?;
    rejected.push(reject(
        short,
        "seller payout short by one shannon",
        "Inputs[1].Lock",
        &sale_code,
        if native { 5 } else { 3 },
    )?);
    let mut short = purchase.clone();
    short["outputs"][2] = output(SALE_CAP - 1, &treasury);
    sign(&mut short, &bob_key, &[2])?;
    rejected.push(reject(
        short,
        "sale treasury short by one shannon",
        "Inputs[1].Lock",
        &sale_code,
        if native { 5 } else { 4 },
    )?);
    sign(&mut purchase, &bob_key, &[2])?;
    let purchase = record(net, &purchase, "buy via Type ID listing and recover seller deposit")?;
    let updated = b"updated";
    let mut edit = transaction(
        &[input(&purchase, 0), input(&purchase, 3)],
        vec![name_cell.clone(), output(bob_cap - amount, &bob)],
        vec![name(&bob, expiry, updated)?, "0x".into()],
        normal,
        vec![payload(Some(b"edit_records"), updated), "0x".into()],
        vec![],
    )?;
    sign(&mut edit, &alice_key, &[1])?;
    rejected.push(reject(edit.clone(), "former owner signs for buyer", "Inputs[1].Lock", &secp, -31)?);
    sign(&mut edit, &bob_key, &[1])?;
    let edit = record(net, &edit, "buyer updates records")?;
    let mut renew = transaction(
        &[input(&edit, 0), input(&listing, 2)],
        vec![name_cell.clone(), output(RENT, &treasury), output(change - SALE_CAP - RENT, &alice)],
        vec![name(&bob, expiry + cells_core::SECONDS_PER_YEAR, updated)?, "0x".into(), "0x".into()],
        with_price,
        vec![payload(Some(b"renew"), updated), "0x".into()],
        vec![],
    )?;
    sign(&mut renew, &alice_key, &[1])?;
    let renew = record(net, &renew, "former owner funds a renewal for buyer")?;
    Ok(json!({"genesis_cellbase":first,"genesis_dep_groups":groups,"treasury":treasury,
        "profiles":{"treasury":recipient,"sale":sale_code,"price":oracle},"mature_median":median,
        "code_sha256":([&sale,&price,&uniform,&account].map(|v|sha256_hex(v))),
        "deployment":deployment,"prepare":prepare,"seed":seed,"register":register,"listing":listing,
        "purchase":purchase,"edit":edit,"renew":renew,"rejected":rejected}))
}
fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--profiles") {
        return profile::rebuild();
    }
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = Command::new(&binary).arg("--version").output()?;
    let version = String::from_utf8(version.stdout)?;
    let pin = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &pin[..7])), "unexpected CKB version {version}");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let network = json!({"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]});
    let original = if review() { Value::Null } else { run(&mut net, &genesis, &dir.join("original"), false)? };
    let cellscript = run(&mut net, &genesis, &dir.join("cellscript"), true)?;
    net.stop();
    let report = json!({"ckb":version.trim(),"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),
        "network":network,"original":original,"cellscript":cellscript});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod receipts;
