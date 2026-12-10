#![allow(clippy::expect_used, missing_docs)]

use serde_json::json;
use sesmotion_engine::{AspectRatio, Command, Session, ToolDefinition, ToolManifest, ToolScope};
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn applying_tool_command_records_version_in_project_and_persists_across_reload() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("sesmotion_p9_t4_engine_{nanos}"));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let project_path = dir.join("reel.sesmotion.json");

    let mut session = Session::new(AspectRatio::R16x9, 30, "default_dark");
    session
        .tool_registry_mut()
        .set_project_dir(Some(sesmotion_engine::project_tools_dir(&project_path)))
        .expect("set project dir");

    session
        .tool_registry_mut()
        .register(
            ToolDefinition {
                manifest: ToolManifest {
                    name: "ring_dots".to_owned(),
                    description: "Places dots in a ring".to_owned(),
                    params: json!({
                        "type": "object",
                        "properties": { "count": { "type": "integer" } }
                    }),
                    example: json!({ "count": 3 }),
                    version: "1.2.3".to_owned(),
                },
                script: r##"
                    const n = params.count || 3;
                    const cmds = [];
                    for (let i = 0; i < n; i++) {
                        cmds.push(cmd.add("ring_" + i, "ellipse", { x: 400 + i * 80, y: 540, width: 40, height: 40, fill: "#3B82F6" }));
                    }
                    return cmds;
                "##
                .to_owned(),
                scope: ToolScope::Project,
            },
            ToolScope::Project,
        )
        .expect("register ring_dots");

    let res = session
        .apply(
            None,
            &[Command::Tool {
                name: "ring_dots".to_owned(),
                args: json!({ "count": 4 }),
            }],
        )
        .expect("apply tool command");

    assert_eq!(res.summary.scenes[0].item_ids.len(), 4);
    assert_eq!(
        session.project().tools.get("ring_dots").map(String::as_str),
        Some("1.2.3")
    );

    session.save(&project_path).expect("save project");
    let loaded = Session::load(&project_path).expect("load project");
    assert_eq!(
        loaded.project().tools.get("ring_dots").map(String::as_str),
        Some("1.2.3")
    );
    assert!(loaded.tool_registry().get("ring_dots").is_some());

    let _ = std::fs::remove_dir_all(&dir);
}
