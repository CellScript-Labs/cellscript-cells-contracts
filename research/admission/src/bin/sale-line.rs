// SPDX-License-Identifier: MIT
//! Run before signing the price and sale-admission creation transaction.
use cells_admission::{deployment, freeze, line, write};
use std::{fs, path::PathBuf};

fn main() {
    let source = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let work = source.join("sale-line");
    let req: serde_json::Value = serde_json::from_slice(&fs::read(source.join("line-request.json")).unwrap()).unwrap();
    let frozen = freeze(&work, &source, "sale", true);
    let d = deployment(&frozen.module, &req["script"], &req["point"]);
    assert_eq!(d["network"], req["network"]);
    let data = line(&work, &frozen.module, &d, req["admission_type_hash"].as_str().unwrap());
    write(&source.join("line.json"), &data)
}
