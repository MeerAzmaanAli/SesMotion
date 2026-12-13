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
    /// Data-driven Motion Library entries as one-line summaries (`P21-T9`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motion_library: Vec<String>,
    /// Built-in style packs as one-line summaries (`P22-T9`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packs: Vec<String>,
    /// Golden example command snippets per pack (`P22-T9`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pack_examples: Vec<String>,
    /// Registered extension tools as one-line summaries (`P9-T6`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    /// Known unsupported features and their fallback codes (`P35-T2`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known_unsupported: Vec<&'static str>,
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
    let motion_library = sesmotion_anim::MotionLibrary::builtin()
        .list()
        .into_iter()
        .map(|e| e.spec_line.clone())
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
        motion_library,
        packs: crate::packs::PackRegistry::builtin()
            .list()
            .into_iter()
            .map(|p| p.spec_line.clone())
            .collect(),
        pack_examples: vec![
            r#"paper_collage: {"op":"pack_set","pack":"pack:paper_collage"} -> scene_add(1.8s, transition:"paper_swipe") + recipe:hook(seed:42)"#.to_owned(),
            r#"kinetic_type: {"op":"pack_set","pack":"pack:kinetic_type"} -> scene_add(1.2s, transition:"flash_cut") + recipe:stat_reveal(seed:7)"#.to_owned(),
            r#"flat_explainer: {"op":"pack_set","pack":"pack:flat_explainer"} -> scene_add(2.4s, transition:"zoom_through") + recipe:timeline(seed:11)"#.to_owned(),
        ],
        tools,
        known_unsupported: vec![
            "svg.filter -> W_FALLBACK_RASTER (render subtree as PNG image)",
            "svg.pattern -> W_FALLBACK_RASTER (render subtree as PNG image)",
            "svg.use -> W_FALLBACK_RASTER (inline or rasterize symbol)",
            "expr.cycle -> E_EXPR_CYCLE (acyclic property link required)",
            "item.3d -> E_UNSUPPORTED (3D layer projection not yet wired to SceneItem)",
            "item.rigging -> E_UNSUPPORTED (FK/IK rigging not yet wired to SceneItem)",
            "item.precomp -> E_UNSUPPORTED (precomps not yet wired to SceneItem)",
            "item.matte -> E_UNSUPPORTED (general track mattes not yet wired to SceneItem; use mask_path)",
            "item.repeat -> E_UNSUPPORTED (instancing/repeat items not yet wired to SceneItem)",
            "import.srt -> E_UNSUPPORTED (SRT subtitle import not yet exposed in CLI)",
        ],
        example: r#"[{"cmd":"add","id":"title","type":"text","props":{"text":"Hello","x":"50%","y":"40%","size":72}}]"#,
    }
}

/// Returns a tiered specification view (`tier`: 1 = curated presets/packs/inspect,
/// 2 = commands/item props/paths/easings, 3 = expressions/scripts/tools) (`D-018`, `P19-T8`).
#[must_use]
pub fn spec_for_tier(tier: u8, registry: &ToolRegistry) -> serde_json::Value {
    let full = build_spec_with_tools(registry);
    match tier {
        1 => serde_json::json!({
            "tier": 1,
            "presets": full.presets,
            "text_reveals": full.text_reveals,
            "themes": full.themes,
            "components": full.components,
            "inspect_kinds": ["trace", "onion", "timeline", "curves", "energy", "grid", "filmstrip", "compare"],
            "packs": ["pack:paper_collage", "pack:kinetic_type", "pack:flat_explainer"],
            "hint": "Call spec(tier=2) for properties/commands/easings or spec(tier=3) for expressions/tools."
        }),
        2 => serde_json::json!({
            "tier": 2,
            "item_types": ["text", "rect", "ellipse", "line", "image", "svg", "group", "chart", "map", "video"],
            "commands": full.commands,
            "easings": full.easings,
            "theme_tokens": full.theme_tokens,
            "example": full.example,
        }),
        _ => serde_json::json!({
            "tier": 3,
            "tools": full.tools,
            "expressions": ["time", "frame", "value", "index", "wiggle", "loopOut", "linear", "ease", "clamp", "noise"],
            "extend_actions": ["define", "test", "list", "remove"],
            "full_spec": full,
        }),
    }
}
