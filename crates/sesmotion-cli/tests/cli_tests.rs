//! Integration tests for `sesmotion` CLI subcommands (P5-T2).

use std::process::Command;

#[test]
fn cli_spec_doctor_new_apply_get_validate_preview() -> Result<(), Box<dyn std::error::Error>> {
    let bin = env!("CARGO_BIN_EXE_sesmotion");
    let proj_path = std::env::temp_dir().join("sesmotion_p5_cli_test.json");
    let sheet_path = std::env::temp_dir().join("sesmotion_p5_cli_sheet.png");
    let _ = std::fs::remove_file(&proj_path);
    let _ = std::fs::remove_file(&sheet_path);

    let spec_out = Command::new(bin).arg("spec").output()?;
    assert!(spec_out.status.success());

    let doc_out = Command::new(bin).arg("doctor").output()?;
    assert!(doc_out.status.success());

    let new_out = Command::new(bin)
        .args(["new", proj_path.to_str().unwrap_or("")])
        .output()?;
    assert!(new_out.status.success());

    let apply_out = Command::new(bin)
        .args([
            "apply",
            proj_path.to_str().unwrap_or(""),
            "--commands",
            r#"[{"cmd":"add","id":"title","type":"text","props":{"text":"CLI Test"}}]"#,
        ])
        .output()?;
    assert!(apply_out.status.success());

    let get_out = Command::new(bin)
        .args(["get", proj_path.to_str().unwrap_or(""), "--item", "title"])
        .output()?;
    assert!(get_out.status.success());
    assert!(String::from_utf8_lossy(&get_out.stdout).contains("CLI Test"));

    let val_out = Command::new(bin)
        .args(["validate", proj_path.to_str().unwrap_or("")])
        .output()?;
    assert!(val_out.status.success());

    let prev_out = Command::new(bin)
        .args([
            "preview",
            proj_path.to_str().unwrap_or(""),
            "--times",
            "0.0,1.0",
            "--sheet",
            sheet_path.to_str().unwrap_or(""),
        ])
        .output()?;
    assert!(prev_out.status.success());
    assert!(sheet_path.exists());

    let _ = std::fs::remove_file(&proj_path);
    let _ = std::fs::remove_file(&sheet_path);
    Ok(())
}

#[test]
fn cli_extend_define_test_list_remove_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
    let bin = env!("CARGO_BIN_EXE_sesmotion");
    let dir = std::env::temp_dir().join("sesmotion_p9_cli_extend_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let proj_path = dir.join("proj.json");
    let manifest_path = dir.join("manifest.json");
    let script_path = dir.join("tool.js");

    std::fs::write(
        &manifest_path,
        r#"{
            "name": "cli_bar",
            "description": "Adds a centered bar",
            "params": { "type": "object", "properties": {} },
            "example": {},
            "version": "0.1.0"
        }"#,
    )?;
    std::fs::write(
        &script_path,
        r##"return [cmd.add("cli_bar_rect", "rect", { x: "50%", y: "50%", width: "30%", height: "4%", fill: "#3B82F6" })];"##,
    )?;

    assert!(Command::new(bin)
        .args(["new", proj_path.to_str().unwrap_or("")])
        .output()?
        .status
        .success());

    let def_out = Command::new(bin)
        .args([
            "extend",
            "define",
            proj_path.to_str().unwrap_or(""),
            "--manifest",
            &format!("@{}", manifest_path.display()),
            "--script",
            &format!("@{}", script_path.display()),
        ])
        .output()?;
    assert!(def_out.status.success());

    let test_out = Command::new(bin)
        .args([
            "extend",
            "test",
            proj_path.to_str().unwrap_or(""),
            "--name",
            "cli_bar",
        ])
        .output()?;
    assert!(test_out.status.success());

    let list_out = Command::new(bin)
        .args(["extend", "list", proj_path.to_str().unwrap_or("")])
        .output()?;
    assert!(list_out.status.success());
    assert!(String::from_utf8_lossy(&list_out.stdout).contains("cli_bar"));

    let rm_out = Command::new(bin)
        .args([
            "extend",
            "remove",
            proj_path.to_str().unwrap_or(""),
            "--name",
            "cli_bar",
        ])
        .output()?;
    assert!(rm_out.status.success());

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
