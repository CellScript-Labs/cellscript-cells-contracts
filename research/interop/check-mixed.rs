// SPDX-License-Identifier: MIT
//! Independent offline check of a candidate report with the previous, unmodified adapter.
use cellscript::protocol_bundle::{ProtocolBundleReport, recipe::Recipe};
use cellscript_ckb_adapter::materialize_protocol_bundle_report;
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use std::{fs, path::Path};
fn main() {
    let root = "research/admission";
    let root = Path::new(root);
    let ledger: Value =
        serde_json::from_slice(&fs::read(Path::new("target/cells-review/evidence.json")).unwrap()).unwrap();
    let purchase = ledger["steps"].as_array().unwrap().iter().find(|r| r["step"] == "purchase").unwrap();
    assert_eq!(purchase["mixed"]["conflicts"][0]["code"], "PB209");
    let signed: Value = serde_json::from_slice(&fs::read(root.join("signed.json")).unwrap()).unwrap();
    let tx: packed::Transaction =
        serde_json::from_value::<ckb_jsonrpc_types::Transaction>(signed["cellscript"]["purchase"]["tx"].clone())
            .unwrap()
            .into();
    assert!(tx.witnesses().get(1).unwrap().raw_data().is_empty());
    let bytes = fs::read("target/candidate.json").unwrap();
    let report: ProtocolBundleReport = serde_json::from_slice(&bytes).unwrap();
    let prior: ProtocolBundleReport = serde_json::from_slice(&fs::read("target/prior.json").unwrap()).unwrap();
    assert_eq!(prior.status, "failed");
    assert_eq!(prior.conflicts.len(), 1);
    assert_eq!(prior.conflicts[0].code, "PB209");
    assert_eq!(prior.bundle_hash, report.bundle_hash);
    assert_eq!(json!(prior.bundle), json!(report.bundle));
    assert_eq!(report.status, "ok");
    let mut recipe = purchase["architect"]["recipe"].clone();
    recipe["roots"].as_array_mut().unwrap().push(json!("sale"));
    let mut entry = purchase["sale-only"]["recipe"]["actions"]["sale"]["entry"].clone();
    entry["slot_action"] = json!("accounts");
    recipe["actions"]["sale"] = json!({"entry":entry});
    let plan = serde_json::from_value::<Recipe>(recipe).unwrap().plan().unwrap();
    plan.check_bundle(&report.bundle).unwrap();
    let (built, ev) = materialize_protocol_bundle_report(&bytes).unwrap();
    assert!(built.data().as_slice() == tx.as_slice());
    assert_eq!(ev.script_groups.len(), 3);
    assert_eq!(ev.deployment_line_cell_expectations.len(), 2);
    let mut expected = purchase["architect"]["groups"].as_array().unwrap().clone();
    expected.extend(purchase["sale-only"]["groups"].as_array().unwrap().clone());
    assert_eq!(json!(ev.script_groups), json!(expected));
    assert_eq!(ev.fee_shannons, 0);
    println!(
        "{} bytes, 3 groups, 2 deployment line cells, raw empty slot retained, same transaction archive {}",
        tx.as_slice().len(),
        ev.raw_transaction_hash
    );
}
