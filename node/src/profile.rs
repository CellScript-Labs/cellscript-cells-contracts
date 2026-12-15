// SPDX-License-Identifier: MIT
//! Recompile and independently check entries with network-dependent constants.
use super::*;
use camino::Utf8Path;
use cellscript::{CompileEntryScope, CompileOptions, ExecutableSurfacePolicy};
use cellscript_artifact_checker::{CheckerBudgets, check_bundle};

pub fn build(folder: &Path, native: bool, name: &str, treasury: &str, sale: &str, price: &str) -> Result<Vec<u8>> {
    ensure!(matches!(name, "sale-lock" | "account-cell-type") || (native && review()));
    fs::create_dir_all(folder)?;
    let binary = folder.join(name);
    let entries = [treasury, sale, price];
    for item in entries {
        ensure!(item.starts_with("0x") && decode_hex(item)?.len() == 32);
    }
    if !native {
        let status = Command::new("bash")
            .arg("node/upstream.sh")
            .args(entries.map(|s| &s[2..]))
            .arg(name)
            .arg(folder)
            .status()?;
        ensure!(status.success(), "reference build failed");
        return Ok(fs::read(binary)?);
    }
    let mut source = fs::read_to_string("src/common.cell")?;
    let literal =
        |hex: &str| -> Result<String> { Ok(decode_hex(hex)?.iter().map(|b| format!("\\x{b:02x}")).collect()) };
    for (old, next) in [
        "0x57d926a44d83fc13b21ce037b1e31f4223e3c867cfa3f60e1324d5bfd5cd742d",
        "0x086c8f4e9d4272e3dfbaca399792f730e6604591e87931ee6d67047a3c900879",
        "0x3f1c9a47d666bd0b5f9a4b2b3afd7c20216280dbcfaddd13748780cdfcbb7586",
    ]
    .iter()
    .zip(entries)
    {
        let old = literal(old)?;
        ensure!(source.matches(&old).count() == 1);
        source = source.replace(&old, &literal(next)?);
    }
    let src = folder.join(format!("src-{name}"));
    fs::create_dir_all(&src)?;
    let module = match name {
        "sale-lock" | "account-lock" => "locks",
        "price-cell-type" => "price",
        "account-cell-type" => "contracts",
        _ => bail!("unknown entry"),
    };
    let path = src.join(format!("{module}.cell"));
    fs::write(src.join("common.cell"), source)?;
    fs::copy(format!("src/{module}.cell"), &path)?;
    let opts = CompileOptions {
        target: Some("riscv64-elf".into()),
        target_profile: Some(if name == "sale-lock" { "ckb-type-hash" } else { "ckb" }.into()),
        ..Default::default()
    };
    let scope = match name {
        "sale-lock" => CompileEntryScope::Lock("sale".into()),
        "account-lock" => CompileEntryScope::Lock("hold".into()),
        "price-cell-type" => CompileEntryScope::Action("price".into()),
        "account-cell-type" => CompileEntryScope::Action("accounts".into()),
        _ => bail!("unknown entry"),
    };
    let program = cellscript::compile_path_with_executable_surface_policy(
        path.to_str().context("source path")?,
        opts,
        Some(scope),
        ExecutableSurfacePolicy::DenyFailClosed,
    )?;
    program.validate()?;
    let binary = Utf8Path::from_path(&binary).context("binary path")?;
    program.write_to_path(binary)?;
    let meta = program.default_metadata_path(binary);
    program.write_metadata_to_path(&meta)?;
    let (record, map) = program.write_verified_artifact_sidecars(binary)?.context("verified artifacts")?;
    let report = check_bundle(
        &fs::read(binary)?,
        &fs::read(meta)?,
        &fs::read(record)?,
        &fs::read(map)?,
        &CheckerBudgets::default(),
    )?;
    ensure!(!report.semantic_equivalence_claimed);
    let strict = cellscript::proof_plan::soundness::check_metadata(&program.metadata, true);
    ensure!(strict.issue_count == 0);
    Ok(program.artifact_bytes)
}
pub fn rebuild() -> Result<()> {
    let (receipt, profiles) = receipt_paths();
    let report: Value = serde_json::from_slice(&fs::read(Path::new(receipt).join("signed.json"))?)?;
    for (id, native) in [("original", false), ("cellscript", true)] {
        if review() && !native {
            continue;
        }
        let p = &report[id]["profiles"];
        let folder = Path::new(profiles).join(id);
        fs::create_dir_all(&folder)?;
        for (name, index) in [("sale-lock", 0), ("price-cell-type", 1), ("account-lock", 2), ("account-cell-type", 3)] {
            if index != 0 && index != 3 && !review() {
                continue;
            }
            let price =
                if index != 3 { hex0x(&[0; 32]) } else { p["price"].as_str().context("price identity")?.to_owned() };
            let built = build(
                &folder.canonicalize()?,
                native,
                name,
                p["treasury"].as_str().context("treasury")?,
                p["sale"].as_str().context("sale identity")?,
                &price,
            )?;
            ensure!(
                report[id]["code_sha256"][index] == sha256_hex(&built),
                "deployment code digest mismatch for {id} {name}"
            );
        }
    }
    Ok(())
}
