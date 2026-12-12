// SPDX-License-Identifier: MIT
//! Offline signed receipt verification with the original genesis system scripts.
use super::*;
use ckb_testtool::{ckb_chain_spec::ChainSpec, context::Context as Vm};
use ckb_types::core::{BlockBuilder, HeaderView, TransactionView};

const LIMIT: u64 = 100_000_000;

fn genesis(root: &Path, network: &Value, run: &Value) -> Result<Vm> {
    let path = root.join(".deps/ckb/test/template/specs/integration.toml");
    let resource = serde_json::from_value(json!({"file":path}))?;
    let genesis = ChainSpec::load_from(&resource)
        .and_then(|spec| spec.build_genesis())
        .map_err(|e| anyhow::anyhow!(e.to_string()))?;
    ensure!(network == &json!({"chain_id":"ckb_integration_test","genesis_hash":hex0x(genesis.hash().as_slice())}));
    let mut vm = Vm::new_with_deterministic_rng();
    let transactions = genesis.transactions();
    ensure!(transactions.len() == 2);
    for (i, tx) in transactions.iter().enumerate() {
        let hash = hex0x(tx.hash().as_slice());
        ensure!(run[["genesis_cellbase", "genesis_dep_groups"][i]] == hash);
        for (index, (cell, bytes)) in tx.outputs_with_data_iter().enumerate() {
            vm.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), index as u32), cell, bytes);
        }
    }
    Ok(vm)
}

fn block(receipt: &Value, tx: &TransactionView) -> Result<HeaderView> {
    let status = &receipt["status"];
    let raw = &receipt["header"];
    let header: HeaderView = serde_json::from_value::<ckb_jsonrpc_types::HeaderView>(raw.clone())?.into();
    ensure!(raw["hash"] == hex0x(header.hash().as_slice()));
    ensure!(status["block_hash"] == raw["hash"] && status["block_number"] == raw["number"]);
    ensure!(status["status"] == "committed" && status["tx_index"] == "0x1");
    let rpc: ckb_jsonrpc_types::TransactionView = serde_json::from_value(receipt["cellbase"].clone())?;
    let cellbase: packed::Transaction = rpc.inner.into();
    ensure!(receipt["cellbase"]["hash"] == hex0x(cellbase.calc_tx_hash().as_slice()));
    let cellbase = cellbase.into_view();
    ensure!(cellbase.is_cellbase() && receipt["cellbase"]["inputs"][0]["since"] == raw["number"]);
    let block = BlockBuilder::default().transaction(cellbase).transaction(tx.clone()).build();
    ensure!(block.transactions_root() == header.transactions_root());
    Ok(header)
}
fn unpack(v: &Value) -> Result<TransactionView> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(v.clone())?;
    let tx: packed::Transaction = rpc.into();
    Ok(tx.into_view())
}

fn insert(vm: &mut Vm, tx: &TransactionView, header: &HeaderView) {
    vm.insert_header(header.clone());
    for (i, (cell, data)) in tx.outputs_with_data_iter().enumerate() {
        let op = packed::OutPoint::new(tx.hash(), i as u32);
        vm.create_cell_with_out_point(op.clone(), cell, data);
        vm.link_cell_with_block(op, header.hash(), 1);
    }
}

// Check each rejected transaction differs from its accepted counterpart only
// at the stated business field and the corresponding secp signature.
fn mutation(arm: &Value, raw: &Value, index: usize) -> Result<()> {
    let (step, signer) =
        [("seed", 0usize), ("register", 0), ("register", 0), ("purchase", 2), ("purchase", 2), ("edit", 1)][index];
    let mut expected = arm[step]["tx"].clone();
    match index {
        0 => expected["outputs_data"][0] = json!(super::root([1; 20])),
        1 | 3 | 4 => {
            let pos = if index == 3 { 1 } else { 2 };
            let amount = scalar(&expected["outputs"][pos]["capacity"])?;
            expected["outputs"][pos]["capacity"] = json!(format!("0x{:x}", amount - 1));
        }
        2 => expected["witnesses"][1] = json!(payload(Some(&[0; 32]), DATA)),
        5 => (),
        _ => unreachable!(),
    }
    let args = |tx: &Value| -> Result<packed::WitnessArgs> {
        let value = tx["witnesses"][signer].as_str().context("signature witness")?;
        Ok(packed::WitnessArgs::from_slice(&decode_hex(value)?)?)
    };
    let before = args(&expected)?;
    let after = args(raw)?;
    ensure!(before.lock() != after.lock() && after.lock().to_opt().context("signature")?.raw_data().len() == 65);
    ensure!(before.input_type() == after.input_type() && before.output_type() == after.output_type());
    expected["witnesses"][signer] = raw["witnesses"][signer].clone();
    ensure!(expected == *raw);
    Ok(())
}

fn replay(root: &Path, network: &Value, arm: &Value, folder: &Path, native: bool) -> Result<()> {
    let mut vm = genesis(root, network, arm)?;
    let static_dir = if native {
        "target/artifacts"
    } else {
        ".deps/cells-contracts/target/test-treasury/riscv64imac-unknown-none-elf/release"
    };
    let posted = &arm["deployment"];
    let mut deployment = posted["tx"].clone();
    let mut prepare = arm["prepare"]["tx"].clone();
    let mut hashes = vec![];
    for (i, name) in ["sale-lock", "price-cell-type", "account-lock", "account-cell-type"].iter().enumerate() {
        let path = if review() || i == 0 || i == 3 { folder.join(name) } else { root.join(static_dir).join(name) };
        let bytes = fs::read(path)?;
        ensure!(arm["code_sha256"][i] == sha256_hex(&bytes));
        let (tx, index) = if i == 3 { (&mut prepare, 0) } else { (&mut deployment, i) };
        ensure!(tx["outputs_data"][index].is_null());
        tx["outputs_data"][index] = json!(hex0x(&bytes));
        hashes.push(ckb_hash_hex(&bytes));
    }
    let deploy = unpack(&deployment)?;
    ensure!(posted["tx_hash"] == hex0x(deploy.hash().as_slice()));
    let h = block(posted, &deploy)?;
    let mut height = h.number();
    insert(&mut vm, &deploy, &h);
    let median = arm["mature_median"].as_u64().context("median")?;
    ensure!(median >= h.timestamp() + 60_000);
    let prev = &deployment["inputs"][0]["previous_output"];
    let chainpoint = prev["tx_hash"].as_str().context("funding")?;
    let index = scalar(&prev["index"])?;
    let id = type_id(chainpoint, index, 0)?;
    let seed = type_id(chainpoint, index, 3)?;
    ensure!(deployment["outputs"][0]["type"] == id && deployment["outputs"][3]["type"] == seed);
    let account = direct(&hashes[3], &owner(&seed)?);
    let price = direct(&hashes[1], &creation_id(committed_transaction_hash(posted)?, 4, 1)?);
    let sale_code = hash(&id)?;
    ensure!(arm["profiles"] == json!({"sale":sale_code,"price":hash(&price)?,"treasury":hash(&arm["treasury"])?}));
    let hold = direct(&hashes[2], &[]);
    let name_cell = typed(ACCOUNT_CAP, &hold, &account);
    let alice = &deployment["outputs"][5]["lock"];
    let bob = &prepare["outputs"][3]["lock"];
    let secp = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";
    ensure!(alice != bob && alice["code_hash"] == secp && bob["code_hash"] == secp);
    ensure!(prepare["outputs"][1]["type"] == price);
    if review() {
        let expected = type_id(committed_transaction_hash(posted)?, 4, 4)?;
        ensure!(prepare["outputs"][4] == typed(200 * SHANNONS, alice, &expected));
        ensure!(arm["purchase"]["tx"]["cell_deps"][4] == dep(&arm["prepare"], 4)?);
    }
    let expiry = h.timestamp() / 1000 + cells_core::SECONDS_PER_YEAR;
    let listing = &arm["listing"]["tx"]["outputs"][1]["lock"];
    ensure!(listing["code_hash"] == sale_code && listing["hash_type"] == "type");
    let list_args = [script(alice)?.calc_script_hash().as_slice(), &(10_000 * SHANNONS).to_le_bytes()].concat();
    ensure!(listing["args"] == hex0x(&list_args));
    let mut spent = std::collections::HashSet::new();
    for (step, inputs) in [
        ("prepare", vec![("deployment", 4)]),
        ("seed", vec![("deployment", 3)]),
        ("register", vec![("deployment", 5), ("prepare", 2), ("seed", 0)]),
        ("listing", vec![("register", 1), ("register", 3)]),
        ("purchase", vec![("listing", 0), ("listing", 1), ("prepare", 3)]),
        ("edit", vec![("purchase", 0), ("purchase", 3)]),
        ("renew", vec![("edit", 0), ("listing", 2)]),
    ] {
        let receipt = &arm[step];
        let raw = if step == "prepare" { &prepare } else { &receipt["tx"] };
        let tx = unpack(raw)?;
        ensure!(receipt["tx_hash"] == hex0x(tx.hash().as_slice()));
        ensure!(tx.inputs().len() == inputs.len() && tx.witnesses().len() == inputs.len());
        for (i, (parent, pos)) in inputs.iter().enumerate() {
            let op = out_point(committed_transaction_hash(&arm[*parent])?, *pos);
            ensure!(raw["inputs"][i]["previous_output"] == op && spent.insert(op.to_string()));
        }
        if step != "prepare" {
            ensure!(raw["outputs"][0] == name_cell);
        }
        match step {
            "seed" => ensure!(raw["outputs_data"][0] == super::root([0; 20])),
            "register" => {
                ensure!(raw["inputs"][0]["since"] == "0xc00000000000003c");
                ensure!(raw["header_deps"] == json!([hex0x(h.hash().as_slice())]));
                ensure!(raw["outputs_data"][0] == super::root(cells_core::account_id(LABEL)));
                ensure!(raw["outputs"][1] == name_cell && raw["outputs_data"][1] == name(alice, expiry, DATA)?);
                ensure!(raw["outputs"][2] == output(RENT, &arm["treasury"]));
            }
            "listing" => {
                ensure!(raw["outputs_data"][0] == name(listing, expiry, DATA)?);
                ensure!(raw["outputs"][1] == output(SALE_CAP, listing));
            }
            "purchase" => {
                ensure!(raw["outputs_data"][0] == name(bob, expiry, DATA)?);
                ensure!(
                    raw["outputs"][1] == output(10_000 * SHANNONS, alice)
                        && raw["outputs"][2] == output(SALE_CAP, &arm["treasury"])
                );
            }
            "edit" => ensure!(raw["outputs_data"][0] == name(bob, expiry, b"updated")?),
            "renew" => {
                ensure!(raw["outputs_data"][0] == name(bob, expiry + cells_core::SECONDS_PER_YEAR, b"updated")?);
                ensure!(raw["outputs"][1] == output(RENT, &arm["treasury"]));
            }
            _ => {}
        }
        let header = block(receipt, &tx)?;
        ensure!(header.number() > height);
        height = header.number();
        let total = vm.verify_tx(&tx, LIMIT)?;
        ensure!(receipt["cycles"] == format!("0x{total:x}"), "cycle mismatch for {step}: {total}");
        insert(&mut vm, &tx, &header);
    }
    ensure!(arm["rejected"].as_array().context("controls")?.len() == 6);
    for (i, (source, code, exit)) in [
        ("Outputs[0].Type", hashes[3].as_str(), 25),
        ("Inputs[2].Type", &hashes[3], 42),
        ("Inputs[2].Type", &hashes[3], 36),
        ("Inputs[1].Lock", &sale_code, if native { 5 } else { 3 }),
        ("Inputs[1].Lock", &sale_code, if native { 5 } else { 4 }),
        ("Inputs[1].Lock", secp, -31),
    ]
    .into_iter()
    .enumerate()
    {
        let control = &arm["rejected"][i];
        ensure!(control["matched_expected"] == true && control["status"] == "rejected");
        mutation(arm, &control["tx"], i)?;
        ensure!(control["expected"] == json!({"source":source,"data_hash":code,"error_code":exit}));
        let tx = unpack(&control["tx"])?;
        let error = vm.verify_tx(&tx, LIMIT).unwrap_err().to_string();
        ensure!(
            error.contains(source) && error.contains(&code[2..]) && error.contains(&format!("error code {exit} ")),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn history() -> Result<()> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.ancestors().nth(if review() { 2 } else { 1 }).unwrap();
    let (archive, build) = receipt_paths();
    let path = std::env::var_os("CELLS_FRESH").map(std::path::PathBuf::from);
    let profiles = path.clone().unwrap_or_else(|| root.join(build));
    let report: Value =
        serde_json::from_slice(&fs::read(path.unwrap_or_else(|| root.join(archive)).join("signed.json"))?)?;
    ensure!(report["revision"] == include_str!("../ckb.rev").trim());
    for (id, native) in [("original", false), ("cellscript", true)] {
        if review() && !native {
            ensure!(report[id].is_null());
            continue;
        }
        replay(root, &report["network"], &report[id], &profiles.join(id), native)?;
    }
    Ok(())
}
