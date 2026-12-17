#![allow(missing_docs, clippy::expect_used)]

use serde_json::{json, Value};
use sesmotion_mcp::{tool_definitions, McpServer};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

fn estimate_tokens(text: &str) -> usize {
    // Conservative token estimate: max of (chars / 3.2) and split-on-punctuation/whitespace count.
    let char_est = (text.len() as f64 / 3.2).ceil() as usize;
    let mut tok_count = 0usize;
    let mut in_word = false;
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            if !in_word {
                tok_count += 1;
                in_word = true;
            }
        } else {
            in_word = false;
            if !ch.is_whitespace() {
                tok_count += 1;
            }
        }
    }
    char_est.max(tok_count)
}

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

#[test]
fn p19_t8_tool_definitions_stay_under_2000_tokens_for_9_tools() {
    let defs = tool_definitions();
    let arr = defs.as_array().expect("tool definitions must be an array");
    assert_eq!(arr.len(), 10, "expected exactly 10 MCP tools");

    let names: Vec<&str> = arr
        .iter()
        .map(|t| t["name"].as_str().expect("tool must have name"))
        .collect();
    assert_eq!(
        names,
        vec![
            "spec", "apply", "get", "validate", "preview", "export", "history", "extend",
            "inspect", "measure"
        ]
    );

    let serialized = serde_json::to_string(&defs).expect("serialize tool definitions");
    let estimated = estimate_tokens(&serialized);
    assert!(
        estimated < 2000,
        "tool definitions exceeded 2,000 tokens: estimated {estimated} tokens ({} bytes)",
        serialized.len()
    );
}

#[test]
fn mcp_client_completes_three_scene_reel_and_errors_have_code_and_hint() {
    let mut server = McpServer::new();

    // 1. Initialize & notifications/initialized
    let init_resp = server
        .handle_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": { "name": "test-agent", "version": "0.1" }
                }
            })
            .to_string(),
        )
        .expect("initialize response");
    let init_json: Value = serde_json::from_str(&init_resp).expect("valid json");
    assert_eq!(init_json["result"]["serverInfo"]["name"], "sesmotion-mcp");

    assert!(server
        .handle_line(
            &json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized"
            })
            .to_string()
        )
        .is_none());

    // 2. tools/list
    let list_resp = server
        .handle_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/list"
            })
            .to_string(),
        )
        .expect("tools/list response");
    let list_json: Value = serde_json::from_str(&list_resp).expect("valid json");
    assert_eq!(
        list_json["result"]["tools"]
            .as_array()
            .expect("tools array")
            .len(),
        10
    );

    // 3. spec
    let spec_resp = call_tool(&mut server, 3, "spec", json!({}));
    assert_eq!(spec_resp["result"]["isError"], false);
    assert!(spec_resp["result"]["structuredContent"]["easings"]
        .as_array()
        .is_some_and(|a| !a.is_empty()));

    // 4. Build a 3-scene reel via apply calls only (using initial scene + 2 scene_add calls)
    let init_get = call_tool(&mut server, 40, "get", json!({}));
    assert_eq!(init_get["result"]["isError"], false);
    let scene1_id = init_get["result"]["structuredContent"]["scenes"][0]["id"]
        .as_str()
        .expect("initial scene id")
        .to_owned();

    let s1 = call_tool(
        &mut server,
        4,
        "apply",
        json!({
            "scene_id": scene1_id,
            "commands": [
                {
                    "cmd": "add",
                    "id": "hook_title",
                    "type": "text",
                    "props": {
                        "text": "Three Scenes, Zero Code",
                        "size": 56,
                        "fill": "$fg",
                        "x": "50%",
                        "y": "45%"
                    }
                },
                {
                    "cmd": "animate",
                    "id": "hook_title",
                    "anim": { "preset": "fade_in", "at": 0.0, "dur": 0.5 }
                }
            ]
        }),
    );
    assert_eq!(s1["result"]["isError"], false, "s1 failed: {s1}");

    let s2_add = call_tool(
        &mut server,
        5,
        "apply",
        json!({
            "commands": [
                { "cmd": "scene_add", "id": "stat_scene", "duration": 2.0 }
            ]
        }),
    );
    assert_eq!(
        s2_add["result"]["isError"], false,
        "s2_add failed: {s2_add}"
    );

    let s2 = call_tool(
        &mut server,
        51,
        "apply",
        json!({
            "scene_id": "stat_scene",
            "commands": [
                {
                    "cmd": "add",
                    "id": "stat_card",
                    "type": "rect",
                    "props": {
                        "x": "50%",
                        "y": "50%",
                        "width": 640,
                        "height": 320,
                        "fill": "$surface",
                        "corner_radius": 24
                    }
                },
                {
                    "cmd": "add",
                    "id": "stat_text",
                    "type": "text",
                    "props": {
                        "text": "60 FPS Deterministic",
                        "size": 44,
                        "fill": "$accent",
                        "x": "50%",
                        "y": "50%"
                    }
                }
            ]
        }),
    );
    assert_eq!(s2["result"]["isError"], false, "s2 failed: {s2}");

    let s3_add = call_tool(
        &mut server,
        6,
        "apply",
        json!({
            "commands": [
                { "cmd": "scene_add", "id": "cta_scene", "duration": 2.0 }
            ]
        }),
    );
    assert_eq!(
        s3_add["result"]["isError"], false,
        "s3_add failed: {s3_add}"
    );

    let s3 = call_tool(
        &mut server,
        61,
        "apply",
        json!({
            "scene_id": "cta_scene",
            "commands": [
                {
                    "cmd": "add",
                    "id": "cta_text",
                    "type": "text",
                    "props": {
                        "text": "Build with SesMotion",
                        "size": 52,
                        "fill": "$fg",
                        "x": "50%",
                        "y": "50%"
                    }
                }
            ]
        }),
    );
    assert_eq!(s3["result"]["isError"], false, "s3 failed: {s3}");

    // 5. get & validate
    let get_resp = call_tool(&mut server, 7, "get", json!({}));
    assert_eq!(get_resp["result"]["isError"], false);
    assert_eq!(
        get_resp["result"]["structuredContent"]["scenes"]
            .as_array()
            .expect("scenes")
            .len(),
        3
    );

    let val_resp = call_tool(&mut server, 8, "validate", json!({}));
    assert_eq!(val_resp["result"]["isError"], false);
    assert_eq!(val_resp["result"]["structuredContent"]["valid"], true);

    // 6. preview with contact sheet across all 3 scenes
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let sheet_path = std::env::temp_dir().join(format!("sesmotion_mcp_sheet_{nanos}.png"));
    let prev_resp = call_tool(
        &mut server,
        9,
        "preview",
        json!({
            "times_s": [0.3, 2.5, 4.5],
            "contact_sheet": sheet_path.to_string_lossy(),
            "width": 270
        }),
    );
    assert_eq!(prev_resp["result"]["isError"], false);
    assert_eq!(
        prev_resp["result"]["structuredContent"]["frames"]
            .as_array()
            .expect("frames")
            .len(),
        3
    );
    assert!(sheet_path.exists(), "contact sheet PNG should be written");
    let _ = fs::remove_file(&sheet_path);

    // 7. history undo / redo / list
    let hist_list = call_tool(&mut server, 10, "history", json!({ "action": "list" }));
    assert_eq!(hist_list["result"]["isError"], false);
    let undo_resp = call_tool(&mut server, 11, "history", json!({ "action": "undo" }));
    assert_eq!(undo_resp["result"]["isError"], false);
    let redo_resp = call_tool(&mut server, 12, "history", json!({ "action": "redo" }));
    assert_eq!(redo_resp["result"]["isError"], false);

    // 8. Every error carries code and hint
    let err_unknown = call_tool(&mut server, 13, "nonexistent_tool", json!({}));
    assert_eq!(err_unknown["result"]["isError"], true);
    assert!(err_unknown["result"]["structuredContent"]["code"]
        .as_str()
        .is_some_and(|s| !s.is_empty()));
    assert!(err_unknown["result"]["structuredContent"]["hint"]
        .as_str()
        .is_some_and(|s| !s.is_empty()));

    let err_bad_cmd = call_tool(
        &mut server,
        14,
        "apply",
        json!({ "commands": [{ "cmd": "bad_op" }] }),
    );
    assert_eq!(err_bad_cmd["result"]["isError"], true);
    assert!(err_bad_cmd["result"]["structuredContent"]["code"]
        .as_str()
        .is_some_and(|s| !s.is_empty()));
    assert!(err_bad_cmd["result"]["structuredContent"]["hint"]
        .as_str()
        .is_some_and(|s| !s.is_empty()));
}

#[test]
fn p9_t5_extend_mcp_lifecycle_gates_registration_on_test() {
    let mut server = McpServer::new();

    // 1. Broken tool (off-canvas / invalid command) fails `test` and is NOT registered.
    let bad_def = call_tool(
        &mut server,
        1,
        "extend",
        json!({
            "action": "define",
            "manifest": {
                "name": "bad_tool",
                "description": "Emits an invalid command",
                "params": { "type": "object", "properties": {} },
                "example": {},
                "version": "0.1.0"
            },
            "script": "return [{ cmd: 'not_a_real_cmd' }];"
        }),
    );
    assert_eq!(bad_def["result"]["isError"], false);
    assert_eq!(bad_def["result"]["structuredContent"]["status"], "staged");

    let bad_test = call_tool(
        &mut server,
        2,
        "extend",
        json!({ "action": "test", "name": "bad_tool" }),
    );
    assert_eq!(bad_test["result"]["isError"], true);

    let list_after_bad = call_tool(&mut server, 3, "extend", json!({ "action": "list" }));
    assert!(
        !list_after_bad["result"]["structuredContent"]["tools"]
            .as_array()
            .expect("tools array")
            .iter()
            .any(|t| t["name"] == "bad_tool"),
        "broken tool must not be registered"
    );

    // 2. Valid tool passes `define` -> `test`, registers, runs via `apply`, and can be removed.
    let good_def = call_tool(
        &mut server,
        4,
        "extend",
        json!({
            "action": "define",
            "manifest": {
                "name": "accent_bar",
                "description": "Adds a centered accent bar",
                "params": { "type": "object", "properties": { "color": { "type": "string" } } },
                "example": { "color": "#3B82F6" },
                "version": "0.1.0"
            },
            "script": r##"
                const color = params.color || "#3B82F6";
                return [cmd.add("bar_rect", "rect", { x: "50%", y: "50%", width: "40%", height: "4%", fill: color })];
            "##
        }),
    );
    assert_eq!(good_def["result"]["isError"], false);

    let good_test = call_tool(
        &mut server,
        5,
        "extend",
        json!({ "action": "test", "name": "accent_bar" }),
    );
    assert_eq!(good_test["result"]["isError"], false);
    assert_eq!(
        good_test["result"]["structuredContent"]["status"],
        "registered"
    );

    let list_after_good = call_tool(&mut server, 6, "extend", json!({ "action": "list" }));
    assert!(list_after_good["result"]["structuredContent"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .any(|t| t["name"] == "accent_bar"));

    let apply_tool = call_tool(
        &mut server,
        7,
        "apply",
        json!({
            "commands": [{ "cmd": "tool", "name": "accent_bar", "args": { "color": "#22C55E" } }]
        }),
    );
    assert_eq!(apply_tool["result"]["isError"], false);

    let rm = call_tool(
        &mut server,
        8,
        "extend",
        json!({ "action": "remove", "name": "accent_bar" }),
    );
    assert_eq!(rm["result"]["isError"], false);
    assert_eq!(rm["result"]["structuredContent"]["removed"], true);
}
