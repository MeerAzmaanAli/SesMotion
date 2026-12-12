//! Style system, theme tokens, bundled font licence check, and parameterized components (`P7-T1`..`P7-T5`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sesmotion_core::{Animation, ItemType, StructuredError, TimingOffset};
use sesmotion_render::Rgba8;

use crate::commands::Command;

/// Font family tokens for a theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeFonts {
    /// Display/heading font family.
    pub heading: String,
    /// Body copy font family.
    pub body: String,
    /// Monospace/numeric font family.
    pub mono: String,
}

/// Type scale tokens in pixels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeSizes {
    /// Primary title size.
    pub title_px: f64,
    /// Secondary subtitle size.
    pub subtitle_px: f64,
    /// Body text size.
    pub body_px: f64,
    /// Small caption size.
    pub caption_px: f64,
}

/// Default motion timing and easing tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeMotion {
    /// Default easing name.
    pub default_ease: String,
    /// Fast micro-interaction duration in seconds.
    pub fast_dur: f64,
    /// Standard transition/entrance duration in seconds.
    pub normal_dur: f64,
    /// Slow emphasis duration in seconds.
    pub slow_dur: f64,
}

/// Complete theme specification (`P7-T1`, `P7-T5`).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSpec {
    /// Theme identifier.
    pub name: String,
    /// Color palette tokens (`$bg`, `$surface`, `$fg`, `$text`, `$muted`, `$accent`, `$accent_fg`).
    pub palette: IndexMap<String, Rgba8>,
    /// Font family tokens.
    pub fonts: ThemeFonts,
    /// Type scale tokens.
    pub sizes: ThemeSizes,
    /// Motion timing tokens.
    pub motion: ThemeMotion,
}

/// Metadata and licence verification record for a bundled font (`P7-T4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundledFontInfo {
    /// Font family name.
    pub family: String,
    /// Weight/style description.
    pub style: String,
    /// SPDX or standard licence identifier.
    pub licence: String,
    /// Whether the licence is approved for redistribution.
    pub verified: bool,
}

const APPROVED_LICENCES: &[&str] = &["SIL-OFL-1.1", "Apache-2.0", "MIT"];

/// Returns the built-in bundled font set with licence metadata (`P7-T4`).
#[must_use]
pub fn bundled_fonts() -> Vec<BundledFontInfo> {
    vec![
        BundledFontInfo {
            family: "SesMotion Sans".to_owned(),
            style: "Regular 400".to_owned(),
            licence: "Apache-2.0".to_owned(),
            verified: true,
        },
        BundledFontInfo {
            family: "SesMotion Sans".to_owned(),
            style: "Bold 700".to_owned(),
            licence: "Apache-2.0".to_owned(),
            verified: true,
        },
        BundledFontInfo {
            family: "SesMotion Mono".to_owned(),
            style: "Regular 400".to_owned(),
            licence: "SIL-OFL-1.1".to_owned(),
            verified: true,
        },
    ]
}

/// Verifies that every bundled font carries an approved open-source licence (`P7-T4`).
///
/// # Errors
/// Returns [`StructuredError`] with code `E_UNVERIFIED_FONT_LICENCE` if any font fails verification.
pub fn verify_bundled_font_licences() -> Result<(), StructuredError> {
    for font in bundled_fonts() {
        if !font.verified || !APPROVED_LICENCES.contains(&font.licence.as_str()) {
            return Err(StructuredError::new(
                "E_UNVERIFIED_FONT_LICENCE",
                format!("fonts.{}", font.family),
                format!(
                    "bundled font '{}' ({}) has unapproved licence '{}'",
                    font.family, font.style, font.licence
                ),
                "Use only fonts licensed under SIL-OFL-1.1, Apache-2.0, or MIT.",
            ));
        }
    }
    Ok(())
}

/// Returns the full [`ThemeSpec`] for `theme` (`default_dark`, `default_light`, or `sample_brand`).
#[must_use]
pub fn theme_spec(theme: &str) -> ThemeSpec {
    let mut palette = IndexMap::new();
    match theme {
        "default_light" => {
            palette.insert("bg".to_owned(), rgba(248, 250, 252));
            palette.insert("surface".to_owned(), rgba(226, 232, 240));
            palette.insert("fg".to_owned(), rgba(15, 23, 42));
            palette.insert("text".to_owned(), rgba(15, 23, 42));
            palette.insert("muted".to_owned(), rgba(71, 85, 105));
            palette.insert("accent".to_owned(), rgba(37, 99, 235));
            palette.insert("accent_fg".to_owned(), rgba(255, 255, 255));
            ThemeSpec {
                name: "default_light".to_owned(),
                palette,
                fonts: default_fonts(),
                sizes: default_sizes(),
                motion: default_motion(),
            }
        }
        "sample_brand" => {
            // P7-T5: Sample brand kit ("SesMotion Studio")
            palette.insert("bg".to_owned(), rgba(18, 16, 28));
            palette.insert("surface".to_owned(), rgba(34, 30, 52));
            palette.insert("fg".to_owned(), rgba(250, 248, 255));
            palette.insert("text".to_owned(), rgba(250, 248, 255));
            palette.insert("muted".to_owned(), rgba(180, 174, 204));
            palette.insert("accent".to_owned(), rgba(244, 114, 182));
            palette.insert("accent_fg".to_owned(), rgba(18, 16, 28));
            ThemeSpec {
                name: "sample_brand".to_owned(),
                palette,
                fonts: default_fonts(),
                sizes: ThemeSizes {
                    title_px: 58.0,
                    subtitle_px: 32.0,
                    body_px: 26.0,
                    caption_px: 20.0,
                },
                motion: ThemeMotion {
                    default_ease: "out_cubic".to_owned(),
                    fast_dur: 0.25,
                    normal_dur: 0.45,
                    slow_dur: 0.85,
                },
            }
        }
        _ => {
            palette.insert("bg".to_owned(), rgba(15, 23, 42));
            palette.insert("surface".to_owned(), rgba(30, 41, 59));
            palette.insert("fg".to_owned(), rgba(248, 250, 252));
            palette.insert("text".to_owned(), rgba(248, 250, 252));
            palette.insert("muted".to_owned(), rgba(148, 163, 184));
            palette.insert("accent".to_owned(), rgba(56, 189, 248));
            palette.insert("accent_fg".to_owned(), rgba(15, 23, 42));
            ThemeSpec {
                name: "default_dark".to_owned(),
                palette,
                fonts: default_fonts(),
                sizes: default_sizes(),
                motion: default_motion(),
            }
        }
    }
}

const fn rgba(r: u8, g: u8, b: u8) -> Rgba8 {
    Rgba8 { r, g, b, a: 255 }
}

fn default_fonts() -> ThemeFonts {
    ThemeFonts {
        heading: "SesMotion Sans".to_owned(),
        body: "SesMotion Sans".to_owned(),
        mono: "SesMotion Mono".to_owned(),
    }
}

const fn default_sizes() -> ThemeSizes {
    ThemeSizes {
        title_px: 56.0,
        subtitle_px: 30.0,
        body_px: 24.0,
        caption_px: 18.0,
    }
}

fn default_motion() -> ThemeMotion {
    ThemeMotion {
        default_ease: "out_cubic".to_owned(),
        fast_dur: 0.2,
        normal_dur: 0.45,
        slow_dur: 0.8,
    }
}

/// Built-in parameterized component kinds (`P7-T3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    /// Centered title + subtitle + accent bar.
    TitleCard,
    /// Lower-third speaker/topic bar.
    LowerThird,
    /// Metric/stat card with value and label.
    StatCard,
    /// Highlighted callout box.
    Callout,
}

/// Compact component description for `spec` output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentSpec {
    /// Component name.
    pub name: &'static str,
    /// Required/optional parameter keys.
    pub params: Vec<&'static str>,
    /// Short summary.
    pub summary: &'static str,
}

/// Returns all built-in component specs for `spec` output (`P7-T3`).
#[must_use]
pub fn component_specs() -> Vec<ComponentSpec> {
    vec![
        ComponentSpec {
            name: "title_card",
            params: vec!["title", "subtitle"],
            summary: "Centered title, subtitle, and accent bar.",
        },
        ComponentSpec {
            name: "lower_third",
            params: vec!["title", "subtitle"],
            summary: "Lower-third name/topic overlay.",
        },
        ComponentSpec {
            name: "stat_card",
            params: vec!["value", "label"],
            summary: "Metric card with accent value and label.",
        },
        ComponentSpec {
            name: "callout",
            params: vec!["label", "body"],
            summary: "Highlighted callout card with accent bar.",
        },
    ]
}

/// Expands a parameterized component into [`Command`]s using theme tokens and responsive `%` layout (`P7-T3`).
///
/// # Errors
/// Returns [`StructuredError`] if `id_prefix` is empty.
pub fn build_component_commands(
    kind: ComponentKind,
    id_prefix: &str,
    params: &Value,
) -> Result<Vec<Command>, StructuredError> {
    if id_prefix.trim().is_empty() {
        return Err(StructuredError::new(
            "E_INVALID_COMPONENT_ID",
            "component.id_prefix",
            "component id_prefix must not be empty",
            "Provide a non-empty snake_case id_prefix such as 'hero'.",
        ));
    }
    let group_id = format!("{id_prefix}_group");
    let mut cmds = Vec::new();

    let (group_y, group_w, group_h) = match kind {
        ComponentKind::TitleCard => ("50%", "84%", "36%"),
        ComponentKind::LowerThird => ("76%", "80%", "18%"),
        ComponentKind::StatCard => ("50%", "76%", "30%"),
        ComponentKind::Callout => ("50%", "82%", "24%"),
    };

    let mut group_props = IndexMap::new();
    group_props.insert("x".to_owned(), json!("50%"));
    group_props.insert("y".to_owned(), json!(group_y));
    group_props.insert("width".to_owned(), json!(group_w));
    group_props.insert("height".to_owned(), json!(group_h));
    cmds.push(Command::Add {
        id: group_id.clone(),
        item_type: ItemType::Group,
        parent: None,
        z_index: None,
        props: group_props,
        z: None,
        pivot: None,
        anims: vec![Animation {
            preset: Some("fade_in".to_owned()),
            track: None,
            at: Some(TimingOffset::Seconds(0.0)),
            dur: Some(0.45),
            ease: Some("out_cubic".to_owned()),
            stagger: None,
            follow_path: None,
            motion: None,
        }],
    });

    match kind {
        ComponentKind::TitleCard => {
            let title = params
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Title");
            let subtitle = params
                .get("subtitle")
                .and_then(Value::as_str)
                .unwrap_or("Subtitle");
            cmds.push(rect_cmd(
                &format!("{id_prefix}_bar"),
                &group_id,
                "50%",
                "22%",
                "24%",
                "8",
                "$accent",
                4,
            ));
            cmds.push(text_cmd(
                &format!("{id_prefix}_title"),
                &group_id,
                title,
                "50%",
                "48%",
                52,
                "$fg",
            ));
            cmds.push(text_cmd(
                &format!("{id_prefix}_subtitle"),
                &group_id,
                subtitle,
                "50%",
                "74%",
                28,
                "$muted",
            ));
        }
        ComponentKind::LowerThird => {
            let title = params
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Speaker Name");
            let subtitle = params
                .get("subtitle")
                .and_then(Value::as_str)
                .unwrap_or("Role or Topic");
            cmds.push(rect_cmd(
                &format!("{id_prefix}_bg"),
                &group_id,
                "50%",
                "50%",
                "100%",
                "100%",
                "$surface",
                16,
            ));
            cmds.push(text_cmd(
                &format!("{id_prefix}_title"),
                &group_id,
                title,
                "50%",
                "36%",
                34,
                "$fg",
            ));
            cmds.push(text_cmd(
                &format!("{id_prefix}_subtitle"),
                &group_id,
                subtitle,
                "50%",
                "68%",
                22,
                "$accent",
            ));
        }
        ComponentKind::StatCard => {
            let value = params
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or("99.9%");
            let label = params
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("Key Metric");
            cmds.push(rect_cmd(
                &format!("{id_prefix}_card"),
                &group_id,
                "50%",
                "50%",
                "100%",
                "100%",
                "$surface",
                24,
            ));
            cmds.push(text_cmd(
                &format!("{id_prefix}_value"),
                &group_id,
                value,
                "50%",
                "38%",
                64,
                "$accent",
            ));
            cmds.push(text_cmd(
                &format!("{id_prefix}_label"),
                &group_id,
                label,
                "50%",
                "70%",
                28,
                "$fg",
            ));
        }
        ComponentKind::Callout => {
            let label = params
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("NOTE");
            let body = params
                .get("body")
                .and_then(Value::as_str)
                .unwrap_or("Key takeaway");
            cmds.push(rect_cmd(
                &format!("{id_prefix}_box"),
                &group_id,
                "50%",
                "50%",
                "100%",
                "100%",
                "$surface",
                18,
            ));
            cmds.push(text_cmd(
                &format!("{id_prefix}_label"),
                &group_id,
                label,
                "50%",
                "32%",
                24,
                "$accent",
            ));
            cmds.push(text_cmd(
                &format!("{id_prefix}_body"),
                &group_id,
                body,
                "50%",
                "64%",
                30,
                "$fg",
            ));
        }
    }

    Ok(cmds)
}

#[allow(clippy::too_many_arguments)]
fn rect_cmd(
    id: &str,
    parent: &str,
    x: &str,
    y: &str,
    w: &str,
    h: &str,
    fill: &str,
    radius: u32,
) -> Command {
    let mut props = IndexMap::new();
    props.insert("x".to_owned(), json!(x));
    props.insert("y".to_owned(), json!(y));
    props.insert("width".to_owned(), json!(w));
    props.insert("height".to_owned(), json!(h));
    props.insert("fill".to_owned(), json!(fill));
    props.insert("corner_radius".to_owned(), json!(radius));
    Command::Add {
        id: id.to_owned(),
        item_type: ItemType::Rect,
        parent: Some(parent.to_owned()),
        z_index: None,
        props,
        z: None,
        pivot: None,
        anims: Vec::new(),
    }
}

fn text_cmd(
    id: &str,
    parent: &str,
    text: &str,
    x: &str,
    y: &str,
    size: u32,
    fill: &str,
) -> Command {
    let mut props = IndexMap::new();
    props.insert("text".to_owned(), json!(text));
    props.insert("x".to_owned(), json!(x));
    props.insert("y".to_owned(), json!(y));
    props.insert("size".to_owned(), json!(size));
    props.insert("fill".to_owned(), json!(fill));
    Command::Add {
        id: id.to_owned(),
        item_type: ItemType::Text,
        parent: Some(parent.to_owned()),
        z_index: None,
        props,
        z: None,
        pivot: None,
        anims: Vec::new(),
    }
}
