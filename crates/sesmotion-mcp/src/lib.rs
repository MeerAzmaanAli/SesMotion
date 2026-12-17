//! MCP stdio server for SesMotion exposing the eight minimal agent tools.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{json, Value};
use sesmotion_engine::{
    project_tools_dir, AspectRatio, Command, ExportFormat, ExtendAction, HistoryAction,
    QualityPreset, Session, StructuredError,
};

const PROTOCOL_VERSION: &str = "2025-03-26";

/// Returns the eight minimal MCP tool definitions for `tools/list`.
#[must_use]
pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "spec",
            "description": "Get tiered engine spec (tier 1 presets/packs, 2 props/cmds, 3 scripts/tools).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tier": { "type": "integer", "enum": [1, 2, 3] }
                }
            }
        },
        {
            "name": "apply",
            "description": "Apply commands atomically to a project or scene.",
            "inputSchema": {
                "type": "object",
                "required": ["commands"],
                "properties": {
                    "project": { "type": "string" },
                    "scene_id": { "type": "string" },
                    "commands": { "type": "array", "items": { "type": "object" } }
                }
            }
        },
        {
            "name": "get",
            "description": "Read project summary, scene, or item by id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": { "type": "string" },
                    "item_id": { "type": "string" }
                }
            }
        },
        {
            "name": "validate",
            "description": "Run layout, timing, and contrast checks.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project": { "type": "string" }
                }
            }
        },
        {
            "name": "preview",
            "description": "Render frames at times_s and optionally save a contact sheet.",
            "inputSchema": {
                "type": "object",
                "required": ["times_s"],
                "properties": {
                    "project": { "type": "string" },
                    "times_s": { "type": "array", "items": { "type": "number" } },
                    "contact_sheet": { "type": "string" },
                    "width": { "type": "integer" }
                }
            }
        },
        {
            "name": "export",
            "description": "Export project to mp4, gif, or png_sequence.",
            "inputSchema": {
                "type": "object",
                "required": ["output"],
                "properties": {
                    "project": { "type": "string" },
                    "output": { "type": "string" },
                    "format": { "type": "string" },
                    "quality": { "type": "string" }
                }
            }
        },
        {
            "name": "history",
            "description": "Undo, redo, or list history.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "project": { "type": "string" },
                    "action": { "type": "string", "enum": ["undo", "redo", "list"] }
                }
            }
        },
        {
            "name": "extend",
            "description": "Define, test, list, or remove custom tools.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "project": { "type": "string" },
                    "action": { "type": "string", "enum": ["define", "test", "list", "remove"] },
                    "name": { "type": "string" },
                    "manifest": { "type": "object" },
                    "script": { "type": "string" },
                    "scope": { "type": "string", "enum": ["project", "personal"] }
                }
            }
        },
        {
            "name": "inspect",
            "description": "Inspect motion as trace, onion, timeline, curves, energy, grid, filmstrip, or compare.",
            "inputSchema": {
                "type": "object",
                "required": ["kind"],
                "properties": {
                    "project": { "type": "string" },
                    "kind": { "type": "string", "enum": ["trace", "onion", "timeline", "curves", "energy", "grid", "filmstrip", "compare"] },
                    "target": { "type": "string" },
                    "range": { "type": "string" },
                    "out": { "type": "string" },
                    "reference": { "type": "string" }
                }
            }
        },
        {
            "name": "measure",
            "description": "Measure the exact rendered pixel bounding box of an item at time_s.",
            "inputSchema": {
                "type": "object",
                "required": ["item_id"],
                "properties": {
                    "project": { "type": "string" },
                    "item_id": { "type": "string" },
                    "time_s": { "type": "number" }
                }
            }
        }
    ])
}

/// Stateful MCP JSON-RPC 2.0 server holding an in-memory session and optional file-backed sessions.
pub struct McpServer {
    default_session: Session,
    sessions: HashMap<String, Session>,
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl McpServer {
    /// Creates a new MCP server with a default 9:16 30fps `default_dark` session.
    #[must_use]
    pub fn new() -> Self {
        Self {
            default_session: Session::new(AspectRatio::R9x16, 30, "default_dark"),
            sessions: HashMap::new(),
        }
    }

    /// Handles one JSON-RPC line and returns an optional serialized JSON-RPC response.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(err) => {
                let resp = json_rpc_error(
                    Value::Null,
                    -32700,
                    "PARSE_ERROR",
                    &format!("invalid JSON-RPC request: {err}"),
                    "Send a valid single-line JSON-RPC 2.0 object.",
                );
                return serde_json::to_string(&resp).ok();
            }
        };
        self.handle_request(req)
            .and_then(|resp| serde_json::to_string(&resp).ok())
    }

    /// Handles one parsed JSON-RPC 2.0 request object.
    pub fn handle_request(&mut self, req: Value) -> Option<Value> {
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        if method == "notifications/initialized" || method == "notifications/cancelled" {
            return None;
        }

        let req_id = id?;

        let resp = match method {
            "initialize" => json_rpc_ok(
                req_id,
                json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "sesmotion-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ),
            "ping" => json_rpc_ok(req_id, json!({})),
            "tools/list" => json_rpc_ok(req_id, json!({ "tools": tool_definitions() })),
            "tools/call" => self.handle_tool_call(req_id, &params),
            _ => json_rpc_error(
                req_id,
                -32601,
                "METHOD_NOT_FOUND",
                &format!("unknown method '{method}'"),
                "Use initialize, tools/list, tools/call, or ping.",
            ),
        };
        Some(resp)
    }

    fn handle_tool_call(&mut self, req_id: Value, params: &Value) -> Value {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return json_rpc_error(
                req_id,
                -32602,
                "MISSING_TOOL_NAME",
                "tools/call requires params.name",
                "Pass one of: spec, apply, get, validate, preview, export, history, extend.",
            );
        };
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        match self.dispatch_tool(name, &args) {
            Ok(payload) => {
                let text =
                    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
                json_rpc_ok(
                    req_id,
                    json!({
                        "content": [{ "type": "text", "text": text }],
                        "structuredContent": payload,
                        "isError": false
                    }),
                )
            }
            Err(err) => {
                let err_json = serde_json::to_value(&err).unwrap_or_else(|_| {
                    json!({
                        "code": err.code,
                        "message": err.message,
                        "hint": err.hint
                    })
                });
                let text =
                    serde_json::to_string_pretty(&err_json).unwrap_or_else(|_| err.message.clone());
                json_rpc_ok(
                    req_id,
                    json!({
                        "content": [{ "type": "text", "text": text }],
                        "structuredContent": err_json,
                        "isError": true
                    }),
                )
            }
        }
    }

    fn dispatch_tool(&mut self, name: &str, args: &Value) -> Result<Value, StructuredError> {
        let project_key = args
            .get("project")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);

        match name {
            "spec" => {
                if let Some(raw_tier) = args.get("tier") {
                    let Some(t) = raw_tier.as_u64() else {
                        return Err(StructuredError::new(
                            "E_INVALID_TIER",
                            "arguments.tier",
                            format!("invalid tier '{raw_tier}'"),
                            "Pass tier: 1, 2, or 3.",
                        ));
                    };
                    if !(1..=3).contains(&t) {
                        return Err(StructuredError::new(
                            "E_INVALID_TIER",
                            "arguments.tier",
                            format!("unsupported tier {t}"),
                            "Pass tier: 1, 2, or 3.",
                        ));
                    }
                    Ok(self.default_session.spec_tier(t as u8))
                } else {
                    let spec = self.default_session.spec();
                    serde_json::to_value(&spec).map_err(|e| ser_err("SPEC_SERIALIZE", &e.to_string()))
                }
            }
            "apply" => {
                let scene_id = args
                    .get("scene_id")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                let cmds_val = args.get("commands").ok_or_else(|| {
                    StructuredError::new(
                        "E_MISSING_COMMANDS",
                        "arguments.commands",
                        "apply requires a 'commands' array",
                        "Pass commands: [{ \"cmd\": \"scene_add\", ... }]. Call spec for grammar.",
                    )
                })?;
                let commands: Vec<Command> =
                    serde_json::from_value(cmds_val.clone()).map_err(|e| {
                        StructuredError::new(
                            "E_INVALID_COMMANDS",
                            "arguments.commands",
                            format!("invalid command payload: {e}"),
                            "Call spec to inspect the command grammar and required fields.",
                        )
                    })?;

                let create_if_missing = args
                    .get("create")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let result = {
                    let session = self.session_mut(project_key.as_deref(), create_if_missing)?;
                    session.apply(scene_id.as_deref(), &commands)?
                };
                if let Some(path) = project_key.as_deref() {
                    let session = self.session_mut(Some(path), false)?;
                    session.save(Path::new(path))?;
                }
                serde_json::to_value(&result)
                    .map_err(|e| ser_err("APPLY_SERIALIZE", &e.to_string()))
            }
            "get" => {
                let item_id = args.get("item_id").and_then(Value::as_str);
                let session = self.session_mut(project_key.as_deref(), false)?;
                session.get(item_id)
            }
            "validate" => {
                let session = self.session_mut(project_key.as_deref(), false)?;
                let issues = session.validate();
                let has_errors = issues
                    .iter()
                    .any(|i| matches!(i.severity, sesmotion_engine::ValidationSeverity::Error));
                Ok(json!({
                    "valid": !has_errors,
                    "issue_count": issues.len(),
                    "issues": issues
                }))
            }
            "preview" => {
                let times_val = args.get("times_s").ok_or_else(|| {
                    StructuredError::new(
                        "E_MISSING_TIMES",
                        "arguments.times_s",
                        "preview requires 'times_s' array of seconds",
                        "Pass times_s: [0.0, 1.5, 3.0].",
                    )
                })?;
                let times_s: Vec<f64> = serde_json::from_value(times_val.clone()).map_err(|e| {
                    StructuredError::new(
                        "E_INVALID_TIMES",
                        "arguments.times_s",
                        format!("invalid times_s array: {e}"),
                        "Pass an array of non-negative numbers, e.g. [0.0, 1.0].",
                    )
                })?;
                let contact_sheet = args
                    .get("contact_sheet")
                    .and_then(Value::as_str)
                    .map(Path::new);
                let width = args
                    .get("width")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok());

                let session = self.session_mut(project_key.as_deref(), false)?;
                let preview = session.preview(&times_s, contact_sheet, width)?;
                serde_json::to_value(&preview)
                    .map_err(|e| ser_err("PREVIEW_SERIALIZE", &e.to_string()))
            }
            "export" => {
                let output = args.get("output").and_then(Value::as_str).ok_or_else(|| {
                    StructuredError::new(
                        "E_MISSING_OUTPUT",
                        "arguments.output",
                        "export requires 'output' path",
                        "Pass output: \"out.mp4\" (or .gif / directory for png_sequence).",
                    )
                })?;
                let format_str = args.get("format").and_then(Value::as_str).unwrap_or("mp4");
                let format = match format_str {
                    "mp4" => ExportFormat::Mp4,
                    "gif" => ExportFormat::Gif,
                    "png" | "png_sequence" => ExportFormat::PngSequence,
                    _ => {
                        return Err(StructuredError::new(
                            "E_INVALID_FORMAT",
                            "arguments.format",
                            format!("invalid export format '{format_str}'"),
                            "Use one of: mp4, gif, png_sequence.",
                        ));
                    }
                };
                let quality_str = args
                    .get("quality")
                    .and_then(Value::as_str)
                    .unwrap_or("final");
                let quality = match quality_str {
                    "draft" => QualityPreset::Draft,
                    "final" => QualityPreset::Final,
                    _ => {
                        return Err(StructuredError::new(
                            "E_INVALID_QUALITY",
                            "arguments.quality",
                            format!("invalid quality preset '{quality_str}'"),
                            "Use one of: draft, final.",
                        ));
                    }
                };
                let session = self.session_mut(project_key.as_deref(), false)?;
                let stats = session.export(Path::new(output), format, quality)?;
                Ok(json!({
                    "output": output,
                    "total_frames": stats.total_frames,
                    "rendered_frames": stats.rendered_frames,
                    "cache_hits": stats.cache_hits
                }))
            }
            "history" => {
                let action_str = args.get("action").and_then(Value::as_str).ok_or_else(|| {
                    StructuredError::new(
                        "E_MISSING_ACTION",
                        "arguments.action",
                        "history requires 'action'",
                        "Pass action: \"undo\", \"redo\", or \"list\".",
                    )
                })?;
                let action = match action_str {
                    "undo" => HistoryAction::Undo,
                    "redo" => HistoryAction::Redo,
                    "list" => HistoryAction::List,
                    _ => {
                        return Err(StructuredError::new(
                            "E_INVALID_ACTION",
                            "arguments.action",
                            format!("invalid history action '{action_str}'"),
                            "Use one of: undo, redo, list.",
                        ));
                    }
                };
                let should_save = !matches!(action, HistoryAction::List);
                let result = {
                    let session = self.session_mut(project_key.as_deref(), false)?;
                    session.history(action)?
                };
                if let Some(path) = project_key.as_deref() {
                    if should_save {
                        let session = self.session_mut(Some(path), false)?;
                        session.save(Path::new(path))?;
                    }
                }
                Ok(result)
            }
            "extend" => {
                let mut extend_args = args.clone();
                if let Some(obj) = extend_args.as_object_mut() {
                    obj.remove("project");
                }
                let action: ExtendAction = serde_json::from_value(extend_args).map_err(|e| {
                    StructuredError::new(
                        "E_INVALID_EXTEND_ARGS",
                        "arguments",
                        format!("invalid extend arguments: {e}"),
                        "Pass action ('define', 'test', 'list', or 'remove') with required fields.",
                    )
                })?;
                let create_if_missing = matches!(action, ExtendAction::Define { .. });
                let session = self.session_mut(project_key.as_deref(), create_if_missing)?;
                session.extend(action)
            }
            "inspect" => {
                let kind_str = args.get("kind").and_then(Value::as_str).ok_or_else(|| {
                    StructuredError::new(
                        "E_MISSING_INSPECT_KIND",
                        "arguments.kind",
                        "inspect requires a 'kind' string",
                        "Use trace, onion, timeline, curves, energy, grid, filmstrip, or compare.",
                    )
                })?;
                let kind = sesmotion_engine::InspectKind::parse(kind_str)?;
                let target = args.get("target").and_then(Value::as_str);
                let range = match args.get("range").and_then(Value::as_str) {
                    Some(r) => Some(sesmotion_engine::parse_range(r)?),
                    None => None,
                };
                let out_path = args.get("out").and_then(Value::as_str).map(Path::new);
                let reference_path = args
                    .get("reference")
                    .or_else(|| args.get("vs"))
                    .and_then(Value::as_str)
                    .map(Path::new);
                let session = self.session_mut(project_key.as_deref(), false)?;
                let res = session.inspect(&sesmotion_engine::InspectRequest {
                    kind,
                    target,
                    range,
                    out_path,
                    reference_path,
                })?;
                serde_json::to_value(&res).map_err(|e| ser_err("INSPECT_SERIALIZE", &e.to_string()))
            }
            "measure" => {
                let item_id = args
                    .get("item_id")
                    .or_else(|| args.get("item"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        StructuredError::new(
                            "E_MISSING_ITEM",
                            "arguments.item_id",
                            "measure requires 'item_id'",
                            "Pass item_id: \"<id>\".",
                        )
                    })?;
                let time_s = args.get("time_s").and_then(Value::as_f64).unwrap_or(0.0);
                let session = self.session_mut(project_key.as_deref(), false)?;
                session.measure(item_id, time_s)
            }
            _ => Err(StructuredError::new(
                "E_UNKNOWN_TOOL",
                format!("tools.{name}"),
                format!("unknown tool '{name}'"),
                "Use one of: spec, apply, get, validate, preview, export, history, extend, inspect, measure.",
            )),
        }
    }

    fn session_mut(
        &mut self,
        project_key: Option<&str>,
        create_if_missing: bool,
    ) -> Result<&mut Session, StructuredError> {
        let Some(key) = project_key else {
            return Ok(&mut self.default_session);
        };
        if !self.sessions.contains_key(key) {
            let path = Path::new(key);
            let session = if path.exists() {
                Session::load(path)?
            } else if create_if_missing {
                let mut s = Session::new(AspectRatio::R9x16, 30, "default_dark");
                s.tool_registry_mut()
                    .set_project_dir(Some(project_tools_dir(path)))?;
                s
            } else {
                return Err(StructuredError::new(
                    "E_PROJECT_NOT_FOUND",
                    key,
                    format!("project file '{key}' does not exist"),
                    "Omit 'project' to use the in-memory session, or call apply first to create it.",
                ));
            };
            self.sessions.insert(key.to_owned(), session);
        }
        self.sessions.get_mut(key).ok_or_else(|| {
            StructuredError::new(
                "E_SESSION_LOOKUP_FAILED",
                key,
                format!("failed to retrieve session '{key}'"),
                "Retry the tool call or omit 'project'.",
            )
        })
    }
}

fn json_rpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn json_rpc_error(id: Value, rpc_code: i64, code: &str, message: &str, hint: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": rpc_code,
            "message": message,
            "data": {
                "code": code,
                "message": message,
                "hint": hint
            }
        }
    })
}

fn ser_err(code: &str, detail: &str) -> StructuredError {
    StructuredError::new(
        code,
        "mcp.response",
        format!("serialization failure: {detail}"),
        "Check input types and retry.",
    )
}
