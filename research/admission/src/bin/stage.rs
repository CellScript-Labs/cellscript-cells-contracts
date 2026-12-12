// SPDX-License-Identifier: MIT
//! Freeze the network-specific sources and generate both SDKs per entry.
use cells_admission::{freeze, write};
use std::{path::PathBuf, process::Command};

fn main() {
    let fresh = std::env::var_os("CELLS_FRESH").map(PathBuf::from);
    let work = PathBuf::from(std::env::var_os("REVIEW_DIR").unwrap());
    let source = fresh.clone().unwrap_or_else(|| PathBuf::from("target/signed-review")).join("cellscript");
    for name in ["price", "hold", "sale", "accounts"] {
        let item = freeze(&work, &source, name, fresh.is_some());
        let module = &item.module;
        let strict = cellscript::proof_plan::soundness::check_metadata(module.metadata(), true);
        assert_eq!(strict.issue_count, 0);
        let (chain, genesis) = module.deployment_network();
        let info = serde_json::json!({"binary":item.binary,"lock":item.lock,"package":item.package,"name":name,
            "strict_issues":strict.issue_count,"proof_records":module.metadata().runtime.proof_plan.len(),
            "package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
            "network":{"chain_id":chain,"genesis_hash":genesis}});
        write(&work.join(format!("{name}.json")), &info);
        for mode in ["developer", "architect"] {
            let file = format!("{name}-{mode}.json");
            let sdk = format!("{name}-{mode}-sdk");
            let status = Command::new(std::env::var("SDK_CLI").unwrap())
                .current_dir(&work)
                .args(["gen-builder", "--metadata", &file, "--target", "typescript", "--output", &sdk])
                .status()
                .unwrap();
            assert!(status.success());
        }
    }
}
