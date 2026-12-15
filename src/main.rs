// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript::CompileOptions;
use cellscript_artifact_checker::{CheckerBudgets, check_bundle};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
// Keep source identities explicit. Only the three documented 32-byte
// deployment constants may differ in the harness edition.
fn bind(source: &str, deployed: &str, replacement: &str) -> String {
    fn literal(hex: &str) -> String {
        let raw = hex::decode(hex.trim()).unwrap();
        assert_eq!(raw.len(), 32);
        raw.into_iter().map(|b| format!("\\x{b:02x}")).collect()
    }
    let old = literal(deployed);
    assert_eq!(source.matches(&old).count(), 1);
    source.replace(&old, &literal(replacement))
}

fn identity(name: &str) -> String {
    let output = std::process::Command::new(format!(".deps/cells-contracts/tests/target/debug/{name}"))
        .env("CELLS_PRICE_DIR", "target/artifacts")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn source(entry: &str) -> String {
    let original = fs::read_to_string("src/common.cell").unwrap();
    let source =
        bind(&original, "57d926a44d83fc13b21ce037b1e31f4223e3c867cfa3f60e1324d5bfd5cd742d", &identity("treasury-hash"));
    let source =
        bind(&source, "086c8f4e9d4272e3dfbaca399792f730e6604591e87931ee6d67047a3c900879", &identity("sale-code-hash"));
    if entry == "accounts" {
        return bind(
            &source,
            "3f1c9a47d666bd0b5f9a4b2b3afd7c20216280dbcfaddd13748780cdfcbb7586",
            &identity("price-hash"),
        );
    }
    source
}

fn main() {
    fs::create_dir_all("target/artifacts").unwrap();
    fs::create_dir_all("target/source").unwrap();
    let mut summary = vec![];
    for (name, entry, lock) in [
        ("price-cell-type", "price", false),
        ("sale-lock", "sale", true),
        ("account-lock", "hold", true),
        ("account-cell-type", "accounts", false),
    ] {
        let module = match entry {
            "price" => "price",
            "accounts" => "contracts",
            "hold" | "sale" => "locks",
            _ => unreachable!(),
        };
        let folder = Utf8Path::new("target/source").join(entry);
        fs::create_dir_all(&folder).unwrap();
        let src = folder.join(format!("{module}.cell"));
        fs::write(folder.join("common.cell"), source(entry)).unwrap();
        fs::copy(format!("src/{module}.cell"), &src).unwrap();
        let file = Utf8Path::new("target/artifacts").join(name);
        let opts = CompileOptions {
            target: Some("riscv64-elf".into()),
            target_profile: Some("ckb".into()),
            ..Default::default()
        };
        let program = cellscript::compile_path_with_executable_surface_policy(
            src.as_str(),
            opts,
            Some(if lock {
                cellscript::CompileEntryScope::Lock(entry.into())
            } else {
                cellscript::CompileEntryScope::Action(entry.into())
            }),
            cellscript::ExecutableSurfacePolicy::DenyFailClosed,
        )
        .unwrap_or_else(|e| panic!("{src}: {e:?}"));
        program.validate().unwrap();
        program.write_to_path(&file).unwrap();
        let meta = program.default_metadata_path(&file);
        program.write_metadata_to_path(&meta).unwrap();
        let (record, map) = program.write_verified_artifact_sidecars(&file).unwrap().unwrap();
        let metadata = fs::read(&meta).unwrap();
        let report = check_bundle(
            &fs::read(&file).unwrap(),
            &metadata,
            &fs::read(record).unwrap(),
            &fs::read(map).unwrap(),
            &CheckerBudgets::default(),
        )
        .unwrap();
        assert!(!report.semantic_equivalence_claimed);
        let strict = cellscript::proof_plan::soundness::check_metadata(&program.metadata, true);
        println!(
            "{name}   bytes={}   sha256={}   proof_records={}   strict_issues={}",
            program.artifact_bytes.len(),
            hex::encode(Sha256::digest(&program.artifact_bytes)),
            program.metadata.runtime.proof_plan.len(),
            strict.issue_count
        );
        assert_eq!(strict.issue_count, 0, "{name}: {:?}", strict.issues);
        let data: Value = serde_json::from_slice(&metadata).unwrap();
        let [action] = data[if lock { "locks" } else { "actions" }].as_array().unwrap().as_slice() else {
            panic!("expected a single entry")
        };
        assert_eq!(action["name"], entry);
        assert_eq!(action["ckb_script_group"]["group_kind"], if lock { "lock" } else { "type" });
        assert_eq!(action["params"], json!([]));
        assert_eq!(action["fail_closed_runtime_features"], json!([]));
        let effects = &action["effects"];
        let typed = data["typed_semantics"]["entries"].as_array().unwrap().iter().find(|r| r["name"] == entry).unwrap();
        assert_eq!(typed["name"], entry);
        assert_eq!(effects, &typed["effects"]);
        assert_eq!(effects["lifecycle_ops"], json!([]));
        assert_eq!(effects["process_ops"], json!([]));
        let reads = effects["context_reads"].as_array().unwrap();
        let reads_field =
            |source: &str, field: &str| reads.iter().any(|r| r["source"]["kind"] == source && r["access"] == field);
        assert_eq!(reads.is_empty(), entry == "hold");
        assert_eq!(reads_field("input", "witness"), entry == "accounts");
        assert_eq!(reads_field("input", "header"), entry == "accounts");
        assert_eq!(reads_field("header-dep", "header"), entry == "accounts");
        assert_eq!(reads_field("cell-dep", "type-script"), entry == "accounts");
        assert_eq!(reads_field("group-input", "since"), entry == "price" || entry == "accounts");
        assert_eq!(reads_field("input", "lock-script"), entry == "sale" || entry == "accounts");
        summary.push(json!({"entry":name,"compiler":include_str!("../compiler.rev").trim(),"artifact_metadata_schema":data["artifact_metadata_schema_version"],
            "elf_sha256":hex::encode(Sha256::digest(&program.artifact_bytes)),"elf_bytes":program.artifact_bytes.len(),
            "strict_issues":strict.issue_count,"proof_records":program.metadata.runtime.proof_plan.len(),
            "checker_passed":true,"semantic_equivalence_claimed":report.semantic_equivalence_claimed,
            "effects":effects,"direct_group":action["ckb_script_group"]}));
    }
    fs::write("target/compiler.json", serde_json::to_string_pretty(&summary).unwrap() + "\n").unwrap();
}
