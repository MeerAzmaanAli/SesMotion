#![allow(clippy::expect_used, missing_docs)]

use serde_json::json;
use sesmotion_script::{run_script, SandboxLimits, SceneView};

#[test]
fn script_generates_commands_with_math_and_scene_view() {
    let src = r##"
        const count = params.count || 3;
        const cmds = [];
        for (let i = 0; i < count; i++) {
            const angle = (i / count) * Math.TAU;
            const x = Math.round(scene.canvas.width / 2 + Math.cos(angle) * 100);
            const y = Math.round(scene.canvas.height / 2 + Math.sin(angle) * 100);
            cmds.push(cmd.add("dot_" + i, "circle", { x: x, y: y, r: 10, fill: "#3B82F6" }));
        }
        return cmds;
    "##;
    let cmds = run_script(
        src,
        &json!({ "count": 4 }),
        &SceneView::default(),
        SandboxLimits::default(),
    )
    .expect("script should succeed");
    assert_eq!(cmds.len(), 4);
    assert_eq!(cmds[0]["cmd"], "add");
    assert_eq!(cmds[0]["id"], "dot_0");
}

#[test]
fn seeded_rand_is_deterministic() {
    let src = r#"
        return [cmd.add("r", "rect", { x: rand(), y: Math.random() })];
    "#;
    let limits = SandboxLimits {
        seed: 42,
        ..SandboxLimits::default()
    };
    let a = run_script(src, &json!({}), &SceneView::default(), limits).expect("run a");
    let b = run_script(src, &json!({}), &SceneView::default(), limits).expect("run b");
    assert_eq!(a, b);
}

#[test]
fn forbidden_globals_are_blocked() {
    for global in ["Date", "fetch", "fs", "eval"] {
        let src = format!("const x = {global}; return [];");
        let err = run_script(
            &src,
            &json!({}),
            &SceneView::default(),
            SandboxLimits::default(),
        )
        .expect_err("forbidden global must fail");
        assert_eq!(err.code, "E_SCRIPT_FORBIDDEN");
    }
}

#[test]
fn instruction_limit_aborts_infinite_loop() {
    let src = "while (true) {} return [];";
    let limits = SandboxLimits {
        max_instructions: 500,
        ..SandboxLimits::default()
    };
    let err = run_script(src, &json!({}), &SceneView::default(), limits)
        .expect_err("infinite loop must abort");
    assert_eq!(err.code, "E_SCRIPT_LIMIT_INSTRUCTIONS");
}
