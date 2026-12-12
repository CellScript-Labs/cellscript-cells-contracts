// SPDX-License-Identifier: MIT
//! Frozen packages and the first admission of a sale Lock under its real CKB Type ID.
use camino::Utf8Path;
use cellscript::{
    deployment_line_handle::{begin_deployment_line, deployment_line_commitment_data},
    package::frozen_interface::{EntrySelection, FrozenCompiledModule, compile_module, compile_ordinary_module},
    protocol_bundle::{ProtocolDeploymentIdentity, ProtocolScriptRole},
    script_handle::{ExactScriptHandleReceiptInput, build_exact_script_handle, compile_metadata_abi_hash},
};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

pub fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_string_pretty(data).unwrap() + "\n").unwrap()
}

pub struct Frozen {
    pub module: FrozenCompiledModule,
    pub package: String,
    pub lock: bool,
    pub binary: &'static str,
}

// Fresh deployments have different embedded identities and source hashes.
// The archived run admits only our checked-in dependency-free package locks.
pub fn freeze(work: &Path, source: &Path, name: &str, fresh: bool) -> Frozen {
    let (binary, lock) = match name {
        "sale" => ("sale-lock", true),
        "hold" => ("account-lock", true),
        "accounts" => ("account-cell-type", false),
        "price" => ("price-cell-type", false),
        _ => panic!("unknown entry"),
    };
    let package = format!("package-{name}");
    let path = work.join(&package);
    fs::create_dir_all(path.join("src")).unwrap();
    let template = Path::new("research/admission/package");
    fs::copy(template.join(if name == "sale" { "sale.toml" } else { "Cell.toml" }), path.join("Cell.toml")).unwrap();
    fs::copy(source.join(format!("src-{binary}/contracts.cell")), path.join("src/main.cell")).unwrap();
    if fresh {
        assert!(
            Command::new(std::env::var("SDK_CLI").unwrap()).current_dir(&path).arg("lock").status().unwrap().success()
        );
    } else {
        fs::copy(template.join(format!("{name}.lock")), path.join("Cell.lock")).unwrap();
    }
    let path = path.canonicalize().unwrap();
    let root = Utf8Path::from_path(&path).unwrap();
    let entry = if lock { EntrySelection::Lock(name.into()) } else { EntrySelection::Action(name.into()) };
    let opts = cellscript::CompileOptions {
        target_profile: Some(if name == "sale" { "ckb-type-hash" } else { "ckb" }.into()),
        ..Default::default()
    };
    let module = compile_ordinary_module(root, "dev", opts.clone(), entry.clone()).unwrap();
    let independent = compile_module(root, "dev", opts, entry).unwrap();
    let [elf, metadata, record, map] = independent.bundle();
    assert!(module.artifact() == elf);
    assert!(fs::read(source.join(binary)).unwrap() == elf);
    for (suffix, bytes) in
        [(".elf", elf), ("-architect.json", metadata), ("-lowering.json", record), ("-map.json", map)]
    {
        fs::write(work.join(format!("{name}{suffix}")), bytes).unwrap();
    }
    write(&work.join(format!("{name}-developer.json")), &serde_json::to_value(module.metadata()).unwrap());
    Frozen { module, package, lock, binary }
}

pub fn deployment(module: &FrozenCompiledModule, script: &Value, point: &Value) -> Value {
    let (chain, genesis) = module.deployment_network();
    json!({"network":{"chain_id":chain,"genesis_hash":genesis},
        "artifact_hash":hex::encode(cellscript::ckb_blake2b256(module.artifact())),"script":script,
        "code_cell_dep":{"out_point":point,"dep_type":"code"}})
}

pub fn line(work: &Path, module: &FrozenCompiledModule, deployment: &Value, admission_type_hash: &str) -> Value {
    let deployment: ProtocolDeploymentIdentity = serde_json::from_value(deployment.clone()).unwrap();
    let meta: cellscript::CompileMetadata =
        serde_json::from_slice(&fs::read(work.join("sale-architect.json")).unwrap()).unwrap();
    assert_eq!(meta.target_profile.name, "ckb-type-hash");
    let (exact, _) = build_exact_script_handle(ExactScriptHandleReceiptInput {
        package_coordinate: &module.package_coordinate(),
        lock_node_id: &module.lock_node_identity(),
        entry: &serde_json::from_value(json!({"kind":"lock","name":"sale"})).unwrap(),
        script_role: ProtocolScriptRole::Lock,
        interface_hash: &meta.interface_hash,
        typed_semantics_hash: &meta.typed_semantics_hash,
        artifact_hash: meta.artifact_hash.as_ref().unwrap(),
        target_profile_hash: &cellscript_artifact_checker::canonical_hash(
            "cellscript-target-profile",
            &meta.target_profile,
        )
        .unwrap(),
        runtime_abi_hash: &compile_metadata_abi_hash(&meta).unwrap(),
        verified_bundle_id: meta.verified_artifact.verified_bundle_id.as_ref().unwrap(),
        deployment: &deployment,
    })
    .unwrap();
    let (receipt, handle) = begin_deployment_line(&exact, &meta.public_interface, admission_type_hash).unwrap();
    let commitment = deployment_line_commitment_data(&handle).unwrap();
    json!({"receipt":receipt,"handle":handle,"commitment":commitment})
}
