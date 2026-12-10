#![allow(missing_docs, clippy::expect_used)]

//! P10-T1: Agent evaluation suite of ten reel briefs (two requiring custom tools via `extend`),
//! collecting per-brief execution metrics (tool calls, errors, validation issues, export bytes, ms).

use serde_json::{json, Value};
use sesmotion_mcp::McpServer;
use std::fs;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn call_tool(server: &mut McpServer, id: u64, name: &str, args: Value) -> Value {
    let req = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {
            "name": name,
            "arguments": args
        }
    });
    let raw = server
        .handle_line(&req.to_string())
        .expect("tools/call must return a JSON-RPC response");
    serde_json::from_str(&raw).expect("response must be valid JSON")
}

struct EvalMetrics {
    brief: &'static str,
    passed: bool,
    tool_calls: usize,
    validation_errors: usize,
    elapsed_ms: u128,
    export_bytes: u64,
}

fn run_brief(
    brief: &'static str,
    custom_tool: Option<(&str, &str, Value, &str)>,
    commands: Value,
    out_name: &str,
) -> EvalMetrics {
    let start = Instant::now();
    let mut server = McpServer::new();
    let mut tool_calls = 0usize;
    let mut rpc_id = 1u64;

    // 1. spec
    let spec_resp = call_tool(&mut server, rpc_id, "spec", json!({}));
    rpc_id += 1;
    tool_calls += 1;
    if spec_resp["result"]["isError"] != false {
        return EvalMetrics {
            brief,
            passed: false,
            tool_calls,
            validation_errors: 0,
            elapsed_ms: start.elapsed().as_millis(),
            export_bytes: 0,
        };
    }

    // 2. optional custom tool via extend define + test
    if let Some((t_name, t_desc, t_example, t_script)) = custom_tool {
        let def_resp = call_tool(
            &mut server,
            rpc_id,
            "extend",
            json!({
                "action": "define",
                "manifest": {
                    "name": t_name,
                    "description": t_desc,
                    "params": { "type": "object" },
                    "example": t_example,
                    "version": "0.1.0"
                },
                "script": t_script,
                "scope": "project"
            }),
        );
        rpc_id += 1;
        tool_calls += 1;
        if def_resp["result"]["isError"] != false {
            return EvalMetrics {
                brief,
                passed: false,
                tool_calls,
                validation_errors: 0,
                elapsed_ms: start.elapsed().as_millis(),
                export_bytes: 0,
            };
        }

        let test_resp = call_tool(
            &mut server,
            rpc_id,
            "extend",
            json!({ "action": "test", "name": t_name, "scope": "project" }),
        );
        rpc_id += 1;
        tool_calls += 1;
        if test_resp["result"]["isError"] != false {
            return EvalMetrics {
                brief,
                passed: false,
                tool_calls,
                validation_errors: 0,
                elapsed_ms: start.elapsed().as_millis(),
                export_bytes: 0,
            };
        }
    }

    // 3. apply
    let apply_resp = call_tool(
        &mut server,
        rpc_id,
        "apply",
        json!({ "commands": commands }),
    );
    rpc_id += 1;
    tool_calls += 1;
    if apply_resp["result"]["isError"] != false {
        return EvalMetrics {
            brief,
            passed: false,
            tool_calls,
            validation_errors: 0,
            elapsed_ms: start.elapsed().as_millis(),
            export_bytes: 0,
        };
    }

    // 4. validate
    let val_resp = call_tool(&mut server, rpc_id, "validate", json!({}));
    rpc_id += 1;
    tool_calls += 1;
    let issues = val_resp["result"]["structuredContent"]["issues"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let validation_errors = issues.iter().filter(|i| i["severity"] == "error").count();

    // 5. preview
    let prev_resp = call_tool(
        &mut server,
        rpc_id,
        "preview",
        json!({ "times_s": [0.1, 1.0], "width": 160 }),
    );
    rpc_id += 1;
    tool_calls += 1;

    // 6. export png_sequence on representative briefs (01, 09, 10) to keep debug test fast
    let mut export_ok = true;
    let mut export_bytes = 0u64;
    if out_name == "01" || out_name == "09" || out_name == "10" {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let out_dir = std::env::temp_dir().join(format!("sesmotion_eval_{out_name}_{stamp}"));
        let _ = fs::create_dir_all(&out_dir);
        let exp_resp = call_tool(
            &mut server,
            rpc_id,
            "export",
            json!({
                "output": out_dir.to_string_lossy(),
                "format": "png_sequence",
                "quality": "draft"
            }),
        );
        tool_calls += 1;
        export_bytes = fs::read_dir(&out_dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|e| e.metadata().ok().map(|m| m.len()))
                    .sum()
            })
            .unwrap_or(0);
        let _ = fs::remove_dir_all(&out_dir);
        export_ok = exp_resp["result"]["isError"] == false && export_bytes > 0;
    }

    let passed = val_resp["result"]["isError"] == false
        && validation_errors == 0
        && prev_resp["result"]["isError"] == false
        && export_ok;

    EvalMetrics {
        brief,
        passed,
        tool_calls,
        validation_errors,
        elapsed_ms: start.elapsed().as_millis(),
        export_bytes,
    }
}

#[test]
fn p10_t1_ten_reel_briefs_evaluation_suite() {
    let briefs: Vec<EvalMetrics> = vec![
        run_brief(
            "01_product_launch_title",
            None,
            json!([
                { "cmd": "add", "id": "bg_card", "type": "rect", "props": { "x": "50%", "y": "50%", "width": "80%", "height": "40%", "fill": "$surface", "corner_radius": 16 } },
                { "cmd": "add", "id": "headline", "type": "text", "props": { "x": "50%", "y": "46%", "text": "SesMotion 1.0", "size": 64, "fill": "$fg" }, "anims": [{ "preset": "fade_in", "at": 0.0, "dur": 0.5 }] }
            ]),
            "01",
        ),
        run_brief(
            "02_speaker_lower_third",
            None,
            json!([
                { "cmd": "add", "id": "bar", "type": "rect", "props": { "x": "50%", "y": "76%", "width": "78%", "height": "14%", "fill": "$surface", "corner_radius": 12 } },
                { "cmd": "add", "id": "speaker", "type": "text", "props": { "x": "50%", "y": "76%", "text": "Ada Lovelace — Keynote", "size": 36, "fill": "$fg" }, "anims": [{ "preset": "slide_up", "at": 0.1, "dur": 0.4 }] }
            ]),
            "02",
        ),
        run_brief(
            "03_metric_callout",
            None,
            json!([
                { "cmd": "add", "id": "metric", "type": "text", "props": { "x": "50%", "y": "42%", "text": "99.9%", "size": 96, "fill": "$accent" }, "anims": [{ "preset": "scale_pop", "at": 0.0, "dur": 0.4 }] },
                { "cmd": "add", "id": "caption", "type": "text", "props": { "x": "50%", "y": "60%", "text": "Deterministic frames", "size": 32, "fill": "$fg" } }
            ]),
            "03",
        ),
        run_brief(
            "04_two_scene_explainer",
            None,
            json!([
                { "cmd": "add", "id": "s1_t", "type": "text", "props": { "x": "50%", "y": "50%", "text": "Step 1: Define", "size": 56, "fill": "$fg" } },
                { "cmd": "scene_add", "id": "scene_2", "duration": 2.0 },
                { "cmd": "add", "id": "s2_t", "type": "text", "props": { "x": "50%", "y": "50%", "text": "Step 2: Export", "size": 56, "fill": "$accent" } }
            ]),
            "04",
        ),
        run_brief(
            "05_quote_card",
            None,
            json!([
                { "cmd": "theme_set", "theme": "default_light" },
                { "cmd": "add", "id": "quote", "type": "text", "props": { "x": "50%", "y": "50%", "text": "Motion as code.", "size": 48, "fill": "$fg" }, "anims": [{ "preset": "typewriter", "at": 0.0, "dur": 1.2 }] }
            ]),
            "05",
        ),
        run_brief(
            "06_divider_and_badge",
            None,
            json!([
                { "cmd": "add", "id": "accent_line", "type": "line", "props": { "x": "25%", "y": "44%", "x2": "75%", "y2": "44%", "stroke": "$accent", "stroke_width": 6 } },
                { "cmd": "add", "id": "badge_txt", "type": "text", "props": { "x": "50%", "y": "55%", "text": "RELEASE v0.1", "size": 40, "fill": "$fg" } }
            ]),
            "06",
        ),
        run_brief(
            "07_circle_spotlight",
            None,
            json!([
                { "cmd": "add", "id": "orb", "type": "ellipse", "props": { "x": "50%", "y": "42%", "width": 160, "height": 160, "fill": "$accent" }, "anims": [{ "preset": "bounce", "at": 0.0, "dur": 0.8 }] },
                { "cmd": "add", "id": "label", "type": "text", "props": { "x": "50%", "y": "64%", "text": "Spotlight", "size": 38, "fill": "$fg" } }
            ]),
            "07",
        ),
        run_brief(
            "08_grouped_banner",
            None,
            json!([
                { "cmd": "add", "id": "banner", "type": "group", "props": { "x": "50%", "y": "50%", "width": "70%", "height": "25%" }, "anims": [{ "preset": "fade_in", "at": 0.0, "dur": 0.5 }] },
                { "cmd": "add", "id": "banner_txt", "type": "text", "parent": "banner", "props": { "x": "50%", "y": "50%", "text": "Grouped Banner", "size": 44, "fill": "$fg" } }
            ]),
            "08",
        ),
        run_brief(
            "09_custom_radial_diagram",
            Some((
                "radial_nodes",
                "Places N nodes evenly on a circle",
                json!({ "count": 4 }),
                r##"
                function build(args, scene) {
                    const n = args.count || 4;
                    const cx = scene.canvas.width / 2;
                    const cy = scene.canvas.height / 2;
                    const cmds = [];
                    for (let i = 0; i < n; i++) {
                        const a = (i / n) * Math.TAU;
                        cmds.push(cmd.add("node_" + i, "ellipse", {
                            x: Math.round(cx + Math.cos(a) * 220),
                            y: Math.round(cy + Math.sin(a) * 220),
                            width: 56, height: 56, fill: "#3B82F6"
                        }));
                    }
                    return cmds;
                }
                "##,
            )),
            json!([{ "cmd": "tool", "name": "radial_nodes", "args": { "count": 5 } }]),
            "09",
        ),
        run_brief(
            "10_custom_bar_chart",
            Some((
                "mini_bars",
                "Generates non-overlapping vertical bars",
                json!({ "values": [30, 60, 90] }),
                r##"
                function build(args, scene) {
                    const vals = args.values || [30, 60, 90];
                    const cmds = [];
                    for (let i = 0; i < vals.length; i++) {
                        const h = vals[i] * 4;
                        cmds.push(cmd.add("b_" + i, "rect", {
                            x: 340 + i * 200,
                            y: Math.round(1300 - h / 2),
                            width: 90,
                            height: h,
                            fill: "#3B82F6",
                            corner_radius: 8
                        }));
                    }
                    return cmds;
                }
                "##,
            )),
            json!([{ "cmd": "tool", "name": "mini_bars", "args": { "values": [45, 80, 65] } }]),
            "10",
        ),
    ];

    assert_eq!(briefs.len(), 10);
    let passed_count = briefs.iter().filter(|m| m.passed).count();
    for m in &briefs {
        assert!(
            m.passed,
            "brief {} failed (tool_calls={}, validation_errors={}, elapsed_ms={}, export_bytes={})",
            m.brief, m.tool_calls, m.validation_errors, m.elapsed_ms, m.export_bytes
        );
    }
    assert!(
        passed_count >= 8,
        "expected at least 8/10 briefs to pass, got {passed_count}/10"
    );
}
