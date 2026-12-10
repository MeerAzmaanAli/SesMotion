#![allow(clippy::expect_used, missing_docs)]

use serde_json::json;
use sesmotion_script::{
    SandboxLimits, SceneView, ToolDefinition, ToolManifest, ToolRegistry, ToolScope,
};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("sesmotion_p9_t4_{label}_{nanos}"));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn sample_tool(name: &str, version: &str) -> ToolDefinition {
    ToolDefinition {
        manifest: ToolManifest {
            name: name.to_owned(),
            description: "Creates a row of dots".to_owned(),
            params: json!({
                "type": "object",
                "properties": {
                    "count": { "type": "integer" }
                }
            }),
            example: json!({ "count": 3 }),
            version: version.to_owned(),
        },
        script: r##"
            const n = params.count || 2;
            const out = [];
            for (let i = 0; i < n; i++) {
                out.push(cmd.add("dot_" + i, "circle", { x: 100 + i * 60, y: 200, r: 15, fill: "#3B82F6" }));
            }
            return out;
        "##
        .to_owned(),
        scope: ToolScope::Project,
    }
}

#[test]
fn registry_persists_project_and_personal_scopes_with_precedence() {
    let root = temp_dir("scopes");
    let project_dir = root.join("project_tools");
    let personal_dir = root.join("personal_tools");

    let mut reg = ToolRegistry::new(Some(project_dir.clone()), Some(personal_dir.clone()))
        .expect("init registry");

    reg.register(sample_tool("dot_row", "0.1.0"), ToolScope::Personal)
        .expect("register personal");
    assert_eq!(reg.list().len(), 1);
    assert_eq!(reg.get("dot_row").expect("get").manifest.version, "0.1.0");

    // Project scope overrides personal scope for the same tool name.
    reg.register(sample_tool("dot_row", "0.2.0"), ToolScope::Project)
        .expect("register project");
    assert_eq!(reg.list().len(), 1);
    assert_eq!(reg.get("dot_row").expect("get").manifest.version, "0.2.0");

    // Reload from disk in a fresh registry.
    let reloaded = ToolRegistry::new(Some(project_dir), Some(personal_dir)).expect("reload");
    let (manifest, cmds) = reloaded
        .run_tool(
            "dot_row",
            &json!({ "count": 3 }),
            &SceneView::default(),
            SandboxLimits::default(),
        )
        .expect("run reloaded tool");
    assert_eq!(manifest.version, "0.2.0");
    assert_eq!(cmds.len(), 3);

    // Removing project tool falls back to personal tool.
    let mut reg2 = reloaded;
    assert!(reg2
        .remove("dot_row", Some(ToolScope::Project))
        .expect("remove project"));
    assert_eq!(
        reg2.get("dot_row")
            .expect("fallback to personal")
            .manifest
            .version,
        "0.1.0"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn registry_rejects_reserved_and_invalid_tool_names() {
    let mut reg = ToolRegistry::in_memory();

    for bad_name in ["add", "title_card", "fade_in", "tool", "BadName"] {
        let err = reg
            .register(sample_tool(bad_name, "0.1.0"), ToolScope::Project)
            .expect_err("reserved or non-snake_case name must fail");
        assert!(
            err.code == "E_RESERVED_TOOL_NAME" || err.code == "E_INVALID_TOOL_NAME",
            "unexpected error code: {}",
            err.code
        );
    }
}
