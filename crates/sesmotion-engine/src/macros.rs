//! Named, parameterized command-batch macros for SesMotion.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use sesmotion_core::StructuredError;

use crate::commands::Command;

/// A parameter declaration for a [`MacroDef`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroParam {
    /// Parameter name used in `{{name}}` placeholders.
    pub name: String,
    /// Optional default value when the caller omits this parameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
}

/// A named, parameterized command batch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroDef {
    /// Unique `snake_case` macro name.
    pub name: String,
    /// Human-readable description of what the macro creates.
    pub description: String,
    /// Declared parameters.
    #[serde(default)]
    pub params: Vec<MacroParam>,
    /// Parameterized command JSON templates.
    pub commands: Vec<Value>,
}

/// In-memory store of named macros.
#[derive(Debug, Clone, Default)]
pub struct MacroStore {
    macros: BTreeMap<String, MacroDef>,
}

impl MacroStore {
    /// Creates an empty macro store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a macro store pre-populated with the four built-in component macros.
    #[must_use]
    pub fn with_builtin_components() -> Self {
        let mut store = Self::new();
        for def in builtin_component_macros() {
            store.macros.insert(def.name.clone(), def);
        }
        store
    }

    /// Defines or replaces a macro in the store.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if `def.name` is empty or `def.commands` is empty.
    pub fn define(&mut self, def: MacroDef) -> Result<(), StructuredError> {
        if def.name.trim().is_empty() {
            return Err(StructuredError::new(
                "E_INVALID_MACRO_NAME",
                "macro.name",
                "macro name must not be empty",
                "Provide a non-empty snake_case macro name.",
            ));
        }
        if def.commands.is_empty() {
            return Err(StructuredError::new(
                "E_EMPTY_MACRO",
                "macro.commands",
                format!("macro '{}' must contain at least one command", def.name),
                "Add one or more command templates to the macro.",
            ));
        }
        self.macros.insert(def.name.clone(), def);
        Ok(())
    }

    /// Looks up a macro by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&MacroDef> {
        self.macros.get(name)
    }

    /// Lists all macros sorted by name.
    #[must_use]
    pub fn list(&self) -> Vec<&MacroDef> {
        self.macros.values().collect()
    }

    /// Removes a macro by name, returning `true` if it existed.
    pub fn remove(&mut self, name: &str) -> bool {
        self.macros.remove(name).is_some()
    }

    /// Expands a named macro with `args` into concrete [`Command`]s.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if the macro is not found, a required parameter
    /// is missing, or a command template fails to deserialize.
    pub fn expand(
        &self,
        name: &str,
        args: &Map<String, Value>,
    ) -> Result<Vec<Command>, StructuredError> {
        let def = self.macros.get(name).ok_or_else(|| {
            StructuredError::new(
                "E_MACRO_NOT_FOUND",
                "macro.name",
                format!("macro '{name}' is not defined"),
                "Check the macro name or define it before running.",
            )
        })?;

        let mut resolved = Map::new();
        for param in &def.params {
            if let Some(val) = args.get(&param.name) {
                resolved.insert(param.name.clone(), val.clone());
            } else if let Some(default) = &param.default {
                resolved.insert(param.name.clone(), default.clone());
            } else {
                return Err(StructuredError::new(
                    "E_MISSING_MACRO_PARAM",
                    format!("macro.params.{}", param.name),
                    format!(
                        "missing required parameter '{}' for macro '{name}'",
                        param.name
                    ),
                    format!("Provide '{}' in the macro arguments.", param.name),
                ));
            }
        }
        for (k, v) in args {
            resolved.entry(k.clone()).or_insert_with(|| v.clone());
        }

        let mut commands = Vec::with_capacity(def.commands.len());
        for (idx, template) in def.commands.iter().enumerate() {
            let substituted = substitute_value(template, &resolved);
            let cmd: Command = serde_json::from_value(substituted).map_err(|err| {
                StructuredError::new(
                    "E_MACRO_COMMAND_INVALID",
                    format!("macro.commands[{idx}]"),
                    format!("failed to parse expanded command {idx} in macro '{name}': {err}"),
                    "Check the macro command template and parameter types.",
                )
            })?;
            commands.push(cmd);
        }
        Ok(commands)
    }
}

fn substitute_value(val: &Value, resolved: &Map<String, Value>) -> Value {
    match val {
        Value::String(s) => {
            if let Some(key) = s
                .strip_prefix("{{")
                .and_then(|rest| rest.strip_suffix("}}"))
            {
                if !key.contains("{{") {
                    if let Some(replacement) = resolved.get(key) {
                        return replacement.clone();
                    }
                }
            }
            let mut out = s.clone();
            for (k, v) in resolved {
                let placeholder = format!("{{{{{k}}}}}");
                if out.contains(&placeholder) {
                    let text = match v {
                        Value::String(inner) => inner.clone(),
                        other => other.to_string(),
                    };
                    out = out.replace(&placeholder, &text);
                }
            }
            Value::String(out)
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| substitute_value(item, resolved))
                .collect(),
        ),
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                out.insert(k.clone(), substitute_value(v, resolved));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// Returns the four built-in component definitions expressed as parameterized macros.
#[must_use]
pub fn builtin_component_macros() -> Vec<MacroDef> {
    vec![
        MacroDef {
            name: "title_card".to_owned(),
            description: "Centered title card with accent bar, headline, and subtitle".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("title_card")),
                },
                MacroParam {
                    name: "title".to_owned(),
                    default: Some(json!("Title")),
                },
                MacroParam {
                    name: "subtitle".to_owned(),
                    default: Some(json!("Subtitle")),
                },
            ],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_group",
                    "type": "group",
                    "props": { "x": "50%", "y": "50%", "width": "84%", "height": "36%" },
                    "anims": [{ "preset": "fade_in", "at": "0s", "dur": 0.45, "ease": "out_cubic" }]
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_bar",
                    "type": "rect",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "14%", "width": "18%", "height": "3%", "fill": "#3B82F6", "corner_radius": 4.0 }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_title",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "44%", "text": "{{title}}", "size": 56.0, "fill": "#F8FAFC" }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_subtitle",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "76%", "text": "{{subtitle}}", "size": 28.0, "fill": "#94A3B8" }
                }),
            ],
        },
        MacroDef {
            name: "lower_third".to_owned(),
            description: "Lower-third speaker/topic badge with name and role".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("lower_third")),
                },
                MacroParam {
                    name: "name".to_owned(),
                    default: Some(json!("Speaker")),
                },
                MacroParam {
                    name: "role".to_owned(),
                    default: Some(json!("Presenter")),
                },
            ],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_group",
                    "type": "group",
                    "props": { "x": "50%", "y": "76%", "width": "80%", "height": "18%" },
                    "anims": [{ "preset": "fade_in", "at": "0s", "dur": 0.45, "ease": "out_cubic" }]
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_bg",
                    "type": "rect",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": "#1E293B", "corner_radius": 10.0 }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_name",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "35%", "text": "{{name}}", "size": 34.0, "fill": "#F8FAFC" }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_role",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "70%", "text": "{{role}}", "size": 22.0, "fill": "#94A3B8" }
                }),
            ],
        },
        MacroDef {
            name: "stat_card".to_owned(),
            description: "Metric highlight card with large value and label".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("stat_card")),
                },
                MacroParam {
                    name: "value".to_owned(),
                    default: Some(json!("99%")),
                },
                MacroParam {
                    name: "label".to_owned(),
                    default: Some(json!("Metric")),
                },
            ],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_group",
                    "type": "group",
                    "props": { "x": "50%", "y": "50%", "width": "76%", "height": "30%" },
                    "anims": [{ "preset": "fade_in", "at": "0s", "dur": 0.45, "ease": "out_cubic" }]
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_bg",
                    "type": "rect",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": "#1E293B", "corner_radius": 14.0 }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_value",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "40%", "text": "{{value}}", "size": 64.0, "fill": "#3B82F6" }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_label",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "75%", "text": "{{label}}", "size": 24.0, "fill": "#94A3B8" }
                }),
            ],
        },
        MacroDef {
            name: "callout".to_owned(),
            description: "Highlighted callout banner with note text".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("callout")),
                },
                MacroParam {
                    name: "text".to_owned(),
                    default: Some(json!("Key takeaway")),
                },
            ],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_group",
                    "type": "group",
                    "props": { "x": "50%", "y": "50%", "width": "82%", "height": "24%" },
                    "anims": [{ "preset": "fade_in", "at": "0s", "dur": 0.45, "ease": "out_cubic" }]
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_bg",
                    "type": "rect",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": "#1E293B", "corner_radius": 12.0 }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_text",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "50%", "text": "{{text}}", "size": 30.0, "fill": "#F8FAFC" }
                }),
            ],
        },
        MacroDef {
            name: "scoreboard".to_owned(),
            description: "Two-team scoreboard card with scores and title".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("score")),
                },
                MacroParam {
                    name: "team_a".to_owned(),
                    default: Some(json!("HOME")),
                },
                MacroParam {
                    name: "score_a".to_owned(),
                    default: Some(json!("3")),
                },
                MacroParam {
                    name: "team_b".to_owned(),
                    default: Some(json!("AWAY")),
                },
                MacroParam {
                    name: "score_b".to_owned(),
                    default: Some(json!("2")),
                },
            ],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_group",
                    "type": "group",
                    "props": { "x": "50%", "y": "20%", "width": "70%", "height": "18%" }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_bg",
                    "type": "rect",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": "$surface", "corner_radius": 12.0 }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_a",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "28%", "y": "50%", "width": "40%", "height": 56.0, "text": "{{team_a}} {{score_a}}", "size": 32.0, "fill": "$fg" }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_b",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "72%", "y": "50%", "width": "40%", "height": 56.0, "text": "{{team_b}} {{score_b}}", "size": 32.0, "fill": "$accent" }
                }),
            ],
        },
        MacroDef {
            name: "ranking_race".to_owned(),
            description: "Data-driven horizontal/vertical ranking race chart".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("race")),
                },
                MacroParam {
                    name: "data_src".to_owned(),
                    default: Some(json!("")),
                },
            ],
            commands: vec![json!({
                "cmd": "add",
                "id": "{{id_prefix}}_chart",
                "type": "chart",
                "props": { "x": "50%", "y": "50%", "width": "78%", "height": "60%", "chart_type": "bar", "data_src": "{{data_src}}" },
                "anims": [{ "preset": "grow", "at": 0.0, "dur": 1.0, "ease": "out_cubic" }]
            })],
        },
        MacroDef {
            name: "timeline".to_owned(),
            description: "Horizontal milestone timeline with start and end labels".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("tl")),
                },
                MacroParam {
                    name: "start_label".to_owned(),
                    default: Some(json!("2024")),
                },
                MacroParam {
                    name: "end_label".to_owned(),
                    default: Some(json!("2026")),
                },
            ],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_line",
                    "type": "line",
                    "props": { "x": "18%", "y": "50%", "x2": "64%", "y2": "0%", "stroke": "$accent", "stroke_width": 6.0 },
                    "anims": [{ "preset": "draw_on", "at": 0.0, "dur": 0.8, "ease": "out_cubic" }]
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_start",
                    "type": "text",
                    "props": { "x": "18%", "y": "62%", "width": "20%", "height": 48.0, "text": "{{start_label}}", "size": 26.0, "fill": "$fg" }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_end",
                    "type": "text",
                    "props": { "x": "82%", "y": "62%", "width": "20%", "height": 48.0, "text": "{{end_label}}", "size": 26.0, "fill": "$accent" }
                }),
            ],
        },
        MacroDef {
            name: "button_press".to_owned(),
            description: "UI button with scale-down press and rebound animation".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("btn")),
                },
                MacroParam {
                    name: "label".to_owned(),
                    default: Some(json!("Continue")),
                },
            ],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_group",
                    "type": "group",
                    "props": { "x": "50%", "y": "50%", "width": "36%", "height": "10%" },
                    "anims": [{ "preset": "scale_pop", "at": 0.0, "dur": 0.35, "ease": "out_back" }]
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_bg",
                    "type": "rect",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": "$accent", "corner_radius": 16.0 }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_label",
                    "type": "text",
                    "parent": "{{id_prefix}}_group",
                    "props": { "x": "50%", "y": "50%", "width": "90%", "height": "70%", "text": "{{label}}", "size": 28.0, "fill": "$bg", "align": "center" }
                }),
            ],
        },
        MacroDef {
            name: "toggle".to_owned(),
            description: "Animated UI toggle switch track and knob".to_owned(),
            params: vec![MacroParam {
                name: "id_prefix".to_owned(),
                default: Some(json!("toggle")),
            }],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_track",
                    "type": "rect",
                    "props": { "x": "50%", "y": "50%", "width": "14%", "height": "8%", "fill": "$accent", "corner_radius": 999.0 }
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_knob",
                    "type": "ellipse",
                    "props": { "x": "53%", "y": "50%", "width": "6%", "height": "6%", "fill": "$bg" },
                    "anims": [{ "preset": "slide_right", "at": 0.0, "dur": 0.3, "ease": "out_cubic" }]
                }),
            ],
        },
        MacroDef {
            name: "loading_spinner".to_owned(),
            description: "Looping UI loading spinner ring".to_owned(),
            params: vec![MacroParam {
                name: "id_prefix".to_owned(),
                default: Some(json!("spinner")),
            }],
            commands: vec![json!({
                "cmd": "add",
                "id": "{{id_prefix}}_ring",
                "type": "ellipse",
                "props": { "x": "50%", "y": "50%", "width": "12%", "height": "12%", "stroke": "$accent", "stroke_width": 6.0 },
                "anims": [{ "preset": "draw_on", "at": 0.0, "dur": 1.0, "ease": "linear" }]
            })],
        },
        MacroDef {
            name: "screen_transition".to_owned(),
            description: "Full-screen UI panel slide transition".to_owned(),
            params: vec![MacroParam {
                name: "id_prefix".to_owned(),
                default: Some(json!("screen")),
            }],
            commands: vec![json!({
                "cmd": "add",
                "id": "{{id_prefix}}_panel",
                "type": "rect",
                "props": { "x": "50%", "y": "50%", "width": "100%", "height": "100%", "fill": "$surface" },
                "anims": [{ "preset": "slide_left", "at": 0.0, "dur": 0.45, "ease": "out_cubic" }]
            })],
        },
        MacroDef {
            name: "list_stagger".to_owned(),
            description: "Staggered UI list rows".to_owned(),
            params: vec![
                MacroParam {
                    name: "id_prefix".to_owned(),
                    default: Some(json!("list")),
                },
                MacroParam {
                    name: "item1".to_owned(),
                    default: Some(json!("First item")),
                },
                MacroParam {
                    name: "item2".to_owned(),
                    default: Some(json!("Second item")),
                },
                MacroParam {
                    name: "item3".to_owned(),
                    default: Some(json!("Third item")),
                },
            ],
            commands: vec![
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_row1",
                    "type": "rect",
                    "props": { "x": "50%", "y": "35%", "width": "72%", "height": "10%", "fill": "$surface", "corner_radius": 12.0 },
                    "anims": [{ "preset": "slide_up", "at": 0.0, "dur": 0.35, "ease": "out_cubic" }]
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_row2",
                    "type": "rect",
                    "props": { "x": "50%", "y": "50%", "width": "72%", "height": "10%", "fill": "$surface", "corner_radius": 12.0 },
                    "anims": [{ "preset": "slide_up", "at": 0.1, "dur": 0.35, "ease": "out_cubic" }]
                }),
                json!({
                    "cmd": "add",
                    "id": "{{id_prefix}}_row3",
                    "type": "rect",
                    "props": { "x": "50%", "y": "65%", "width": "72%", "height": "10%", "fill": "$surface", "corner_radius": 12.0 },
                    "anims": [{ "preset": "slide_up", "at": 0.2, "dur": 0.35, "ease": "out_cubic" }]
                }),
            ],
        },
    ]
}
