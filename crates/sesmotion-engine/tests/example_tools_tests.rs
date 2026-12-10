#![allow(clippy::expect_used, missing_docs)]

//! P9-T7: Five example extension tools kept as tests and documentation:
//! `particles`, `radial_layout`, `data_driven_bar_chart`, `grid`, `staggered_text_wall`.

use serde_json::{json, Value};
use sesmotion_core::AspectRatio;
use sesmotion_engine::{Command, ExtendAction, Session};
use sesmotion_script::{ToolManifest, ToolScope};

fn example_tools() -> Vec<(&'static str, &'static str, Value, &'static str)> {
    vec![
        (
            "particles",
            "Generates a deterministic seeded particle field inside the safe zone",
            json!({ "count": 6, "radius": 18 }),
            r##"
            function build(args, scene) {
                const count = args.count || 6;
                const r = args.radius || 18;
                const cmds = [];
                for (let i = 0; i < count; i++) {
                    const col = i % 3;
                    const row = Math.floor(i / 3);
                    const x = Math.round(420 + col * 480 + (rand() - 0.5) * 60);
                    const y = Math.round(320 + row * 380 + (rand() - 0.5) * 60);
                    cmds.push(cmd.add("particle_" + i, "ellipse", {
                        x: x, y: y, width: r * 2, height: r * 2, fill: "#38BDF8"
                    }));
                }
                return cmds;
            }
            "##,
        ),
        (
            "radial_layout",
            "Arranges N nodes evenly around a circle centered on the canvas",
            json!({ "count": 5, "ring_radius": 260 }),
            r##"
            function build(args, scene) {
                const count = args.count || 5;
                const radius = args.ring_radius || 260;
                const cx = scene.canvas.width / 2;
                const cy = scene.canvas.height / 2;
                const cmds = [];
                for (let i = 0; i < count; i++) {
                    const angle = (i / count) * Math.TAU;
                    const x = Math.round(cx + Math.cos(angle) * radius);
                    const y = Math.round(cy + Math.sin(angle) * radius);
                    cmds.push(cmd.add("radial_" + i, "ellipse", {
                        x: x, y: y, width: 64, height: 64, fill: "#3B82F6"
                    }));
                }
                return cmds;
            }
            "##,
        ),
        (
            "data_driven_bar_chart",
            "Builds a vertical bar chart with labels from an array of values",
            json!({ "values": [40, 75, 55, 90] }),
            r##"
            function build(args, scene) {
                const vals = args.values || [40, 75, 55, 90];
                const cmds = [];
                const base_y = 780;
                const max_h = 360;
                const step_x = 240;
                const start_x = 480;
                for (let i = 0; i < vals.length; i++) {
                    const v = vals[i];
                    const h = Math.round((v / 100) * max_h);
                    const x = start_x + i * step_x;
                    const y = Math.round(base_y - h / 2);
                    cmds.push(cmd.add("bar_" + i, "rect", {
                        x: x, y: y, width: 100, height: h, fill: "#3B82F6", corner_radius: 6
                    }));
                    cmds.push(cmd.add("bar_lbl_" + i, "text", {
                        x: x, y: base_y + 60, text: "" + v, size: 28, fill: "#F8FAFC"
                    }));
                }
                return cmds;
            }
            "##,
        ),
        (
            "grid",
            "Creates a uniform rows x cols grid of cards inside the safe zone",
            json!({ "rows": 2, "cols": 3 }),
            r##"
            function build(args, scene) {
                const rows = args.rows || 2;
                const cols = args.cols || 3;
                const cmds = [];
                for (let r = 0; r < rows; r++) {
                    for (let c = 0; c < cols; c++) {
                        const x = 460 + c * 460;
                        const y = 360 + r * 340;
                        cmds.push(cmd.add("cell_" + r + "_" + c, "rect", {
                            x: x, y: y, width: 260, height: 180, fill: "#1E293B", corner_radius: 12
                        }));
                    }
                }
                return cmds;
            }
            "##,
        ),
        (
            "staggered_text_wall",
            "Stacks lines of text with staggered fade_in animations",
            json!({ "lines": ["First line", "Second line", "Third line"] }),
            r##"
            function build(args, scene) {
                const lines = args.lines || ["First line", "Second line"];
                const cmds = [];
                for (let i = 0; i < lines.length; i++) {
                    cmds.push(cmd.add("line_" + i, "text", {
                        x: "50%",
                        y: 300 + i * 110,
                        text: lines[i],
                        size: 40,
                        fill: "#F8FAFC"
                    }));
                }
                return cmds;
            }
            "##,
        ),
    ]
}

#[test]
fn p9_t7_five_example_tools_define_test_spec_and_run() {
    let mut session = Session::new(AspectRatio::R16x9, 30, "default_dark");
    let tools = example_tools();
    assert_eq!(tools.len(), 5);

    for (name, desc, example, script) in &tools {
        let manifest = ToolManifest {
            name: (*name).to_owned(),
            description: (*desc).to_owned(),
            params: json!({ "type": "object" }),
            example: example.clone(),
            version: "0.1.0".to_owned(),
        };

        session
            .extend(ExtendAction::Define {
                manifest: manifest.clone(),
                script: (*script).to_owned(),
                scope: ToolScope::Project,
            })
            .expect("define example tool");

        let test_res = session
            .extend(ExtendAction::Test {
                name: Some((*name).to_owned()),
                manifest: None,
                script: None,
                scope: Some(ToolScope::Project),
            })
            .expect("example tool must pass scratch test and validation");
        assert_eq!(test_res["status"], "registered");
    }

    // P9-T6: Verify all 5 tools appear as one-line summaries in spec().tools
    let spec = session.spec();
    assert_eq!(spec.tools.len(), 5);
    for (name, desc, _, _) in &tools {
        assert!(
            spec.tools
                .iter()
                .any(|line| line.contains(name) && line.contains(desc) && !line.contains('\n')),
            "spec.tools missing one-line summary for {name}"
        );
    }

    // Run one of the tools in the real session and verify project tool version is recorded.
    session
        .apply(
            None,
            &[Command::Tool {
                name: "radial_layout".to_owned(),
                args: json!({ "count": 4, "ring_radius": 240 }),
            }],
        )
        .expect("run radial_layout tool");

    let saved = serde_json::to_value(session.project()).expect("serialize project");
    assert_eq!(saved["tools"]["radial_layout"], "0.1.0");
}
