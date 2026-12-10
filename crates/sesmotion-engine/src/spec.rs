//! Compact `spec` output: schema, command grammar, presets, easings, theme tokens, and examples (`P5-T4`).

use crate::style::{component_specs, ComponentSpec};
use serde::{Deserialize, Serialize};
use sesmotion_anim::PRESET_NAMES;
use sesmotion_script::ToolRegistry;

/// Compact engine specification returned by `spec`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecOutput {
    /// Engine version.
    pub version: u32,
    /// Supported item types.
    pub item_types: Vec<&'static str>,
    /// Supported command names.
    pub commands: Vec<&'static str>,
    /// Supported animation presets.
    pub presets: Vec<&'static str>,
    /// Supported text reveal presets.
    pub text_reveals: Vec<&'static str>,
    /// Supported easing curves.
    pub easings: Vec<&'static str>,
    /// Built-in theme names and tokens.
    pub themes: Vec<&'static str>,
    /// Theme color tokens.
    pub theme_tokens: Vec<&'static str>,
    /// Built-in parameterized components (`P7-T3`).
    pub components: Vec<ComponentSpec>,
    /// Registered extension tools as one-line summaries (`P9-T6`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    /// Minimal command example.
    pub example: &'static str,
}

/// Builds the compact [`SpecOutput`].
#[must_use]
pub fn build_spec() -> SpecOutput {
    build_spec_with_tools(&ToolRegistry::in_memory())
}

/// Builds [`SpecOutput`] including one-line summaries of registered extension tools (`P9-T6`).
#[must_use]
pub fn build_spec_with_tools(registry: &ToolRegistry) -> SpecOutput {
    let tools = registry
        .list()
        .into_iter()
        .map(|t| {
            format!(
                "{} (v{}): {}",
                t.manifest.name, t.manifest.version, t.manifest.description
            )
        })
        .collect();
    SpecOutput {
        version: 1,
        item_types: vec!["text", "rect", "ellipse", "line", "image", "svg", "group"],
        commands: vec![
            "add",
            "set",
            "remove",
            "move",
            "group",
            "animate",
            "scene_add",
            "theme_set",
        ],
        presets: PRESET_NAMES.to_vec(),
        text_reveals: vec!["per_word", "per_letter", "typewriter", "count_up"],
        easings: vec![
            "linear",
            "in_quad",
            "out_quad",
            "in_out_quad",
            "in_cubic",
            "out_cubic",
            "in_out_cubic",
            "in_expo",
            "out_expo",
            "in_out_expo",
            "in_back",
            "out_back",
            "spring",
            "cubic_bezier(x1,y1,x2,y2)",
        ],
        themes: vec!["default_dark", "default_light", "sample_brand"],
        theme_tokens: vec![
            "$bg",
            "$surface",
            "$fg",
            "$text",
            "$muted",
            "$accent",
            "$accent_fg",
        ],
        components: component_specs(),
        tools,
        example: r#"[{"cmd":"add","id":"title","type":"text","props":{"text":"Hello","x":"50%","y":"40%","size":72}}]"#,
    }
}
