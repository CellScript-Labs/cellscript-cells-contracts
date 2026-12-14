// SPDX-License-Identifier: MIT
//! Rebuild and admit real signed histories. ProtocolBundle evidence alone never executes a group.
use cells_admission::{deployment, line, write};
use cellscript::{
    deployment_line_handle::{
        DEPLOYMENT_LINE_ADMISSION_EVIDENCE_SCHEMA, DEPLOYMENT_LINE_ADMISSION_TRANSITION_SCHEMA,
        validate_deployment_line_admission_transition,
    },
    package::frozen_interface::{EntrySelection, FrozenCompiledModule, compile_ordinary_module},
    protocol_bundle::{
        ProtocolBundleVerifier, check_compiled_protocol_bundle,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::{materialize_compiled_protocol_bundle_report, materialize_protocol_bundle_report};
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
fn hash(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(cellscript::ckb_blake2b256(bytes)))
}
fn decode(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
fn number(x: &Value) -> u64 {
    u64::from_str_radix(x.as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap()
}
fn point(x: &Value) -> Value {
    json!({"index":number(&x["index"]),"tx_hash":x["tx_hash"]})
}
fn cell(tx: &Value, i: usize) -> Value {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput =
        serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone()).unwrap().into();
    let commitment = hash(&[packed.as_slice(), &decode(data)].concat());
    json!({"cell_commitment":commitment,"capacity":number(&out["capacity"]),"lock":out["lock"],"type":out["type"],"data":data})
}
fn bytes(v: &[u8]) -> String {
    format!("0x{}", hex::encode(v))
}
fn sha(v: &[u8]) -> String {
    bytes(&Sha256::digest(v))
}
fn unpack(tx: &Value) -> packed::Transaction {
    serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone()).unwrap().into()
}
fn script_hash(script: &Value) -> String {
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(script.clone()).unwrap().into();
    bytes(script.calc_script_hash().as_slice())
}
struct Artifact {
    module: FrozenCompiledModule,
    name: &'static str,
    role: &'static str,
    script: Value,
    descriptors: [Value; 2],
    summary: Value,
}
fn compile(work: &Path, network: &Value, point: &Value, name: &'static str, script: &Value) -> Artifact {
    let info: Value = serde_json::from_slice(&fs::read(work.join(format!("{name}.json"))).unwrap()).unwrap();
    assert_eq!(info["network"], *network);
    let lock = info["lock"].as_bool().unwrap();
    let path = work.join(info["package"].as_str().unwrap()).canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&path).unwrap();
    let entry = if lock { EntrySelection::Lock(name.into()) } else { EntrySelection::Action(name.into()) };
    let module = compile_ordinary_module(root, "dev", Default::default(), entry).unwrap();
    let bin = format!("{name}.elf");
    let elf = module.artifact();
    assert!(fs::read(work.join(&bin)).unwrap() == elf);
    assert_eq!(info["package_coordinate"], module.package_coordinate());
    assert_eq!(info["lock_node_id"], module.lock_node_identity());
    let deploy = deployment(&module, script, point);
    assert_eq!(deploy["network"], *network);
    if name != "sale" {
        assert_eq!(script["code_hash"], hash(elf));
        assert_eq!(script["hash_type"], "data2");
    }
    let profile = &module.metadata().target_profile;
    assert_eq!(profile.minimum_vm_version, 2);
    assert_eq!(profile.deployment_hash_types, [script["hash_type"].as_str().unwrap()]);
    let kind = if lock { "lock" } else { "action" };
    let role = if lock { "lock" } else { "type" };
    let facts = serde_json::to_value(module.metadata()).unwrap();
    let entry = &facts[if lock { "locks" } else { "actions" }][0];
    assert_eq!(entry["name"], name);
    assert_eq!(entry["params"], json!([]));
    assert_eq!(
        entry["effects"],
        facts["typed_semantics"]["entries"].as_array().unwrap().iter().find(|v| v["name"] == name).unwrap()["effects"]
    );
    let descriptors=["developer","architect"].map(|mode| {
        let mut item=json!({"id":name,"package_coordinate":info["package_coordinate"],"lock_node_id":info["lock_node_id"],
            "entry":{"kind":kind,"name":name},"script_role":role,"deployment":deploy,
            "files":{"artifact":bin,"metadata":format!("{name}-{mode}.json"),
                "builder_manifest":format!("{name}-{mode}-sdk/cellscript-builder-manifest.json")}});
        if mode=="developer"{
            item["compiled_source"]=json!({"package":info["package"],"environment":"dev"});
        } else {
            item["files"]["lowering_record"]=json!(format!("{name}-lowering.json"));
            item["files"]["source_map"]=json!(format!("{name}-map.json"));
        }
        item
    });
    let summary = json!({"name":name,"elf_bytes":elf.len(),"elf_sha256":sha(elf),"script_hash":script_hash(script),
        "code_cell_dep":deploy["code_cell_dep"],"profile":profile.name,"strict_issues":info["strict_issues"],
        "proof_records":info["proof_records"],"effects":entry["effects"]});
    Artifact { module, name, role, script: script.clone(), descriptors, summary }
}
fn line_cell(receipt: &Value, index: usize) -> Value {
    let c = &receipt["tx"]["outputs"][index];
    json!({"out_point":{"tx_hash":receipt["tx_hash"],"index":index},"lock":c["lock"],"type_script":c["type"],
        "data_hash":&hash(&decode(&receipt["tx"]["outputs_data"][index]))[2..]})
}
fn main() {
    let work = PathBuf::from(std::env::var_os("REVIEW_DIR").unwrap());
    let archive =
        std::env::var_os("CELLS_FRESH").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("research/admission"));
    let input = fs::read(archive.join("signed.json")).unwrap();
    let mut data: Value = serde_json::from_slice(&input).unwrap();
    let network = &data["network"].clone();
    let arm = &mut data["cellscript"];
    let scripts = [
        arm["listing"]["tx"]["outputs"][1]["lock"].clone(),
        arm["prepare"]["tx"]["outputs"][1]["type"].clone(),
        arm["seed"]["tx"]["outputs"][0]["lock"].clone(),
        arm["seed"]["tx"]["outputs"][0]["type"].clone(),
    ];
    let mut artifacts = vec![];
    for (i, name) in ["sale", "price", "hold", "accounts"].into_iter().enumerate() {
        let (post, index) = if i == 3 { ("prepare", 0) } else { ("deployment", i) };
        let point = json!({"tx_hash":arm[post]["tx_hash"],"index":index});
        let a = compile(&work, network, &point, name, &scripts[i]);
        assert_eq!(arm["code_sha256"][i], a.summary["elf_sha256"]);
        let output = &mut arm[post]["tx"]["outputs_data"][index];
        assert!(output.is_null());
        *output = json!(bytes(a.module.artifact()));
        artifacts.push(a);
    }
    for step in ["deployment", "prepare"] {
        assert_eq!(arm[step]["tx_hash"], bytes(unpack(&arm[step]["tx"]).calc_tx_hash().as_slice()));
    }
    let code = line_cell(&arm["deployment"], 0);
    let admission = line_cell(&arm["prepare"], 4);
    assert_eq!(script_hash(&code["type_script"]), scripts[0]["code_hash"]);
    let state = line(
        &work,
        &artifacts[0].module,
        &artifacts[0].descriptors[1]["deployment"],
        &script_hash(&admission["type_script"]),
    );
    assert_eq!(arm["prepare"]["tx"]["outputs_data"][4], state["commitment"]);
    let evidence = json!({"schema":DEPLOYMENT_LINE_ADMISSION_EVIDENCE_SCHEMA,"version":1,"artifact":"sale",
        "receipt":state["receipt"],"handle":state["handle"],"admission_cell":admission,
        "admission_cell_data":state["commitment"],"admission_cell_dep_index":4,"code_cell":code,"code_cell_dep_index":3});
    let mut report = json!({"compiler":include_str!("../compiler.rev").trim(),"sdk":include_str!("../sdk.rev").trim(),
        "source_sha256":sha(&fs::read("src/contracts.cell").unwrap()),"receipt_sha256":sha(&input),"network":network,
        "deployment_line":{"sequence":state["receipt"]["sequence"],"line_id":state["receipt"]["line_id"],
            "commitment":state["commitment"],"code":code,"admission":admission},
        "artifacts":artifacts.iter().map(|a|&a.summary).collect::<Vec<_>>()});
    let mut verifier = ProtocolBundleVerifier::default();
    report["steps"] =
        json!(["prepare", "seed", "register", "listing", "purchase", "edit", "renew"].map(|step| review(
            &work,
            arm,
            network,
            &artifacts,
            step,
            &evidence,
            &mut verifier
        )));
    write(&work.join("evidence.json"), &report);
}
fn slots(tx: &packed::Transaction) -> (Vec<Value>, usize, Vec<Value>) {
    let mut signed = None;
    let mut slots = vec![];
    let mut reads = vec![];
    for (index, raw) in tx.witnesses().into_iter().enumerate() {
        if raw.raw_data().is_empty() {
            slots.push(json!({"raw":{"schema_hash":hash(b"cells-v3-empty"), "commitment":hash(b""),"bytes":"0x"}}));
            continue;
        }
        let parsed = packed::WitnessArgs::from_slice(&raw.raw_data()).unwrap();
        let mut slot = json!({});
        for (field, value) in
            [("input_type", parsed.input_type()), ("output_type", parsed.output_type()), ("lock", parsed.lock())]
        {
            if let Some(v) = value.to_opt() {
                let raw = v.raw_data();
                let h = hash(&raw);
                slot[field] = json!(h);
                slot[format!("{field}_bytes")] = json!(bytes(&raw));
                if field == "lock" {
                    assert_eq!(raw.len(), 65);
                    assert!(signed.replace(index).is_none());
                } else {
                    reads.push(json!({"artifact":"accounts","name":format!("records-{index}-{field}"),"index":index,
                        "field":field,"ownership":"shared-read","abi":"cells-v3","value_commitment":h}));
                }
            }
        }
        slots.push(slot)
    }
    (slots, signed.unwrap(), reads)
}

fn review(
    work: &Path,
    arm: &Value,
    network: &Value,
    artifacts: &[Artifact],
    step: &str,
    evidence: &Value,
    verifier: &mut ProtocolBundleVerifier,
) -> Value {
    let receipt = &arm[step];
    let tx = &receipt["tx"];
    let original = unpack(tx);
    let tx_hash = bytes(original.calc_tx_hash().as_slice());
    assert_eq!(receipt["status"]["status"], "committed");
    assert_eq!(receipt["tx_hash"], tx_hash);
    let inputs = tx["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let prev = point(&v["previous_output"]);
            let parent = ["deployment", "prepare", "seed", "register", "listing", "purchase", "edit"]
                .iter()
                .find(|key| arm[**key]["tx_hash"] == prev["tx_hash"])
                .unwrap();
            let mut c = cell(&arm[*parent]["tx"], prev["index"].as_u64().unwrap() as usize);
            c["out_point"] = prev;
            c["since"] = json!(number(&v["since"]));
            c
        })
        .collect::<Vec<_>>();
    let outputs = (0..original.raw().outputs().len()).map(|i| cell(tx, i)).collect::<Vec<_>>();
    let deps = tx["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| json!({"out_point":point(&d["out_point"]),"dep_type":d["dep_type"]}))
        .collect::<Vec<_>>();
    let (slots, signer, reads) = slots(&original);
    if step == "register" {
        assert_eq!(tx["header_deps"], json!([arm["deployment"]["header"]["hash"]]));
    } else {
        assert_eq!(tx["header_deps"], json!([]));
    }
    let skeleton = json!({"version":number(&tx["version"]),"inputs":inputs,"outputs":outputs,"cell_deps":deps,
        "header_deps":tx["header_deps"],"witnesses":slots,"fee_policy_hash":hash(b"no-fee"),"change_policy_hash":hash(b"exact-outputs")});
    if step == "prepare" {
        let transition = json!({"schema":DEPLOYMENT_LINE_ADMISSION_TRANSITION_SCHEMA,"version":1,
            "next_receipt":evidence["receipt"],"next_handle":evidence["handle"],"admission_output_index":4});
        validate_deployment_line_admission_transition(
            &serde_json::from_value(transition).unwrap(),
            &serde_json::from_value(skeleton.clone()).unwrap(),
        )
        .unwrap();
    }
    let mut result = json!({"step":step,"tx_hash":tx_hash,"signed_sha256":sha(original.as_slice()),"bytes":original.as_slice().len(),"signature_slot":signer});
    let mut compiled_hash = None;
    let mut modes = vec!["developer", "architect"];
    if step == "purchase" {
        modes.extend(["mixed", "sale-only"]);
    }
    for mode in modes {
        let dev = mode == "developer";
        let mode_index = usize::from(!dev);
        let active: &[usize] = match step {
            "prepare" => &[1],
            "seed" => &[3],
            "purchase" if mode == "mixed" => &[3, 2, 0],
            "purchase" if mode == "sale-only" => &[0],
            _ => &[3, 2],
        };
        let selected = active.iter().map(|i| &artifacts[*i]).collect::<Vec<_>>();
        let first = selected[0].name;
        let port = |loc: &str, i: usize| format!("{loc}-{i}");
        let mut recipe = json!({"roots":selected.iter().map(|a|a.name).collect::<Vec<_>>(),"actions":{(first):{
            "inputs":(0..inputs.len()).map(|i|port("input",i)).collect::<Vec<_>>(),
            "outputs":(0..outputs.len()).map(|i|port("output",i)).collect::<Vec<_>>()}}});
        let mut roles = vec![];
        let mut dep_claims = vec![];
        let mut headers = vec![];
        for a in &selected {
            let (loc, i) = if let Some(index) = inputs.iter().position(|v| v[a.role] == a.script) {
                ("input", index)
            } else {
                assert_eq!(a.role, "type");
                ("output", outputs.iter().position(|v| v["type"] == a.script).unwrap())
            };
            recipe["actions"][a.name]["entry"] = json!({"location":loc,"port":port(loc,i),"slot_action":first,
                "script_role":a.role,"entry":a.descriptors[0]["entry"],"script":a.script});
            for (loc, cells) in [("input", &inputs), ("output", &outputs)] {
                for (i, v) in cells.iter().enumerate() {
                    roles.push(json!({"artifact":a.name,"name":port(loc,i),"location":loc,"index":i,"ownership":"shared-read",
                        "expected_lock":v["lock"],"expected_type":v["type"],"cell_commitment":v["cell_commitment"],"exact_capacity":v["capacity"]}));
                }
            }
            assert!(deps.contains(&a.descriptors[0]["deployment"]["code_cell_dep"]));
            for (i, d) in deps.iter().enumerate() {
                dep_claims.push(json!({"artifact":a.name,"name":format!("dependency-{i}"),"index":i,"cell_dep":d}));
            }
            if step == "register" && a.name == "accounts" {
                headers.push(
                    json!({"artifact":a.name,"name":"commit-block","index":0,"header_hash":tx["header_deps"][0]}),
                );
            }
        }
        let parse = |r: Value| serde_json::from_value::<Recipe>(r).unwrap().plan().unwrap();
        let plan = parse(recipe.clone());
        let bind = |loc: &str, values: &[Value]| {
            values.iter().enumerate().map(|(i, c)| (RecipeRole::new(first, port(loc, i)), c.clone())).collect()
        };
        let mut transaction = skeleton.clone();
        transaction["inputs"] = json!(plan.bind_inputs(bind("input", &inputs)).unwrap());
        transaction["outputs"] = json!(plan.bind_outputs(bind("output", &outputs)).unwrap());
        assert_eq!(transaction, skeleton);
        let mut input = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network,"transaction":transaction,
            "roles":roles,"header_deps":headers,"cell_deps":dep_claims,"witnesses":reads,
            "artifacts":selected.iter().map(|a|&a.descriptors[mode_index]).collect::<Vec<_>>()});
        if mode == "sale-only" {
            input["witnesses"] = json!([]);
        }
        for (index, slot) in slots.iter().enumerate() {
            if let Some(raw) = slot.get("raw") {
                assert_eq!(raw["bytes"], "0x");
                let owner = if step == "register" {
                    "hold"
                } else if active.contains(&0) {
                    "sale"
                } else {
                    "accounts"
                };
                input["witnesses"].as_array_mut().unwrap().push(json!({"artifact":owner,"name":"fixed-empty","index":index,"field":"raw","ownership":"exclusive-write","abi":raw["schema_hash"],"value_commitment":raw["commitment"],"signing_domain":"fixed-empty-outside-secp-group"}));
            }
        }
        let modules = selected.iter().map(|a| (a.name.to_owned(), &a.module)).collect::<BTreeMap<_, _>>();
        if step == "purchase" && mode != "architect" {
            if dev {
                let mut all = modules.clone();
                all.insert("sale".to_string(), &artifacts[0].module);
                let mut full = input.clone();
                full["artifacts"].as_array_mut().unwrap().push(artifacts[0].descriptors[0].clone());
                let error =
                    check_compiled_protocol_bundle(&serde_json::from_value(full).unwrap(), work, &all).unwrap_err();
                assert!(error.message.contains("data-hash deployment"), "{error:?}");
                result["external_sale_in_developer"] = json!(error.message);
            } else {
                let error = verifier.check(&serde_json::from_value(input.clone()).unwrap(), work).unwrap_err();
                assert!(error.message.contains("active deployment-line admission evidence"), "{error:?}");
                input["deployment_lines"] = json!([evidence]);
                let mut stale = input.clone();
                stale["deployment_lines"][0]["admission_cell_data"] = json!("0x00");
                let error = verifier.check(&serde_json::from_value(stale).unwrap(), work).unwrap_err();
                assert!(error.message.contains("does not commit"), "{error:?}");
            }
        }
        let mut check = |v: &Value| {
            let input = serde_json::from_value(v.clone()).unwrap();
            if dev { check_compiled_protocol_bundle(&input, work, &modules) } else { verifier.check(&input, work) }
        };
        eprintln!("checking {step} {mode}");
        write(&work.join(format!("{step}-{mode}.json")), &input);
        let report = check(&input).unwrap();

        for a in &selected {
            let validation = &report.evidence.metadata_transaction_validation[a.name];
            assert_eq!(validation.status, "ok", "{validation:?}");
        }
        if mode == "mixed" {
            assert_eq!(
                serde_json::to_value(&report.evidence.deployment_line_admission).unwrap(),
                json!({"sale":"verified"})
            );
        }
        assert_eq!(report.status, "ok", "{:?}", report.conflicts);
        let mut sig = decode(&input["transaction"]["witnesses"][signer]["lock_bytes"]);
        sig[0] ^= 1;
        let mut stale = input.clone();
        stale["transaction"]["witnesses"][signer]["lock_bytes"] = json!(bytes(&sig));
        let error = check(&stale).unwrap_err();
        assert!(error.message.contains("lock_bytes does not match"), "{error:?}");
        let mut swapped = input.clone();
        swapped["transaction"]["cell_deps"].as_array_mut().unwrap().swap(0, 1);
        assert!(check(&swapped).unwrap().conflicts.iter().any(|c| c.code == "PB203"));
        let mut wrong = recipe.clone();
        wrong["actions"][first]["entry"]["script"]["args"] = json!("0x11");
        let misplaced = parse(wrong);
        let encoded = serde_json::to_vec(&report).unwrap();
        let (built, ev) = if dev {
            plan.check_compiled_projection(&report.bundle).unwrap();
            assert!(misplaced.check_compiled_projection(&report.bundle).is_err());
            assert!(materialize_protocol_bundle_report(&encoded).is_err());
            compiled_hash = Some(report.bundle_hash.clone());
            materialize_compiled_protocol_bundle_report(&encoded, &report.bundle_hash).unwrap()
        } else {
            plan.check_bundle(&report.bundle).unwrap();
            assert!(misplaced.check_bundle(&report.bundle).is_err());
            assert_ne!(compiled_hash.as_ref().unwrap(), &report.bundle_hash);
            assert!(materialize_compiled_protocol_bundle_report(&encoded, compiled_hash.as_ref().unwrap()).is_err());
            materialize_protocol_bundle_report(&encoded).unwrap()
        };
        assert_eq!(ev.artifact_assurance, if dev { "compiled-source" } else { "independent" });
        assert_eq!(ev.script_groups.len(), selected.len());
        assert_eq!(ev.raw_transaction_hash, tx_hash);
        assert!(built.data().as_slice() == original.as_slice());
        assert_eq!(ev.network_chain_id, network["chain_id"]);
        assert_eq!(ev.network_genesis_hash, network["genesis_hash"]);
        assert_eq!(ev.fee_shannons, 0);
        for a in selected {
            let group = ev.script_groups.iter().find(|g| g.script_hash == script_hash(&a.script)).unwrap();
            assert_eq!(group.script_role, a.role);
            let indexes = |cells: &[Value]| {
                cells.iter().enumerate().filter(|(_, v)| v[a.role] == a.script).map(|(i, _)| i).collect::<Vec<_>>()
            };
            assert_eq!(
                group.input_indexes.iter().map(|v| v.global_index as usize).collect::<Vec<_>>(),
                indexes(&inputs)
            );
            assert_eq!(
                group.output_indexes.iter().map(|v| v.global_index as usize).collect::<Vec<_>>(),
                if a.role == "type" { indexes(&outputs) } else { vec![] }
            );
        }
        result[mode] = json!({"recipe":recipe,"groups":ev.script_groups,"assurance":ev.artifact_assurance,
            "line_expectations":ev.deployment_line_cell_expectations,"fee_shannons":ev.fee_shannons});
    }
    result
}
