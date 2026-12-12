//! Data-driven Motion Library, loader, validation, and built-in motion evaluators (`P21-T1`–`P21-T3`).

use crate::easing::Easing;
use crate::eval::prop_value_to_json;
use crate::keyframes::AnimError;
use crate::presets::apply_preset;
use crate::rigging::boil_offset;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sesmotion_core::{is_valid_snake_case, PropValue, Unit};
use std::collections::HashSet;
use std::f64::consts::{PI, TAU};

const BUILTIN_LIBRARY_JSON: &str = include_str!("motion_library.json");

/// Motion category in the data-driven motion library (`P21-T1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionCategory {
    /// Item enters the frame.
    Entrance,
    /// Continuous/living motion while visible.
    Ambient,
    /// Item leaves the frame.
    Exit,
}

/// Parameter specification for a [`MotionEntry`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionParamSpec {
    /// Parameter name (`snake_case`).
    pub name: String,
    /// Parameter type (`"number"`, `"side"`, `"string"`).
    pub kind: String,
    /// Default JSON value.
    pub default: Value,
    /// Short human/agent description.
    pub description: String,
}

/// Data-driven motion library entry (`P21-T1`, D-019).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionEntry {
    /// Unique `snake_case` motion name.
    pub name: String,
    /// Category (`entrance`, `ambient`, `exit`).
    pub category: MotionCategory,
    /// Default duration in seconds (`> 0.0`).
    pub default_dur: f64,
    /// Default easing curve name.
    pub easing: String,
    /// Overridable parameters with defaults.
    #[serde(default)]
    pub params: Vec<MotionParamSpec>,
    /// Mood/vocabulary tags (e.g. `"punchy"`, `"floaty"`, `"crisp"`).
    #[serde(default)]
    pub mood_tags: Vec<String>,
    /// Detailed description.
    pub description: String,
    /// Compact one-line summary for `spec`.
    pub spec_line: String,
}

/// Validated catalog of data-driven [`MotionEntry`] definitions (`P21-T1`).
#[derive(Debug, Clone, PartialEq)]
pub struct MotionLibrary {
    entries: IndexMap<String, MotionEntry>,
}

impl MotionLibrary {
    /// Loads and validates the built-in data-driven motion library (`motion_library.json`).
    #[must_use]
    pub fn builtin() -> Self {
        match Self::from_json_str(BUILTIN_LIBRARY_JSON) {
            Ok(lib) => lib,
            Err(_) => Self {
                entries: IndexMap::new(),
            },
        }
    }

    /// Parses and validates a JSON array of [`MotionEntry`] items.
    ///
    /// # Errors
    /// Returns an error string if JSON parsing or entry validation fails.
    pub fn from_json_str(json: &str) -> Result<Self, String> {
        let list: Vec<MotionEntry> =
            serde_json::from_str(json).map_err(|e| format!("invalid motion library JSON: {e}"))?;
        let mut entries = IndexMap::with_capacity(list.len());
        for entry in list {
            if entries.contains_key(&entry.name) {
                return Err(format!("duplicate motion library entry '{}'", entry.name));
            }
            entries.insert(entry.name.clone(), entry);
        }
        let lib = Self { entries };
        if let Err(errs) = lib.validate() {
            return Err(errs.join("; "));
        }
        Ok(lib)
    }

    /// Validates all entries in the library.
    ///
    /// # Errors
    /// Returns a list of validation error messages if any entry is invalid.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errs = Vec::new();
        for (key, entry) in &self.entries {
            if key != &entry.name {
                errs.push(format!(
                    "key '{key}' does not match entry name '{}'",
                    entry.name
                ));
            }
            if !is_valid_snake_case(&entry.name) {
                errs.push(format!("motion '{}' name must be snake_case", entry.name));
            }
            if !entry.default_dur.is_finite() || entry.default_dur <= 0.0 {
                errs.push(format!(
                    "motion '{}' default_dur must be finite and > 0",
                    entry.name
                ));
            }
            if Easing::parse(&entry.easing).is_err() {
                errs.push(format!(
                    "motion '{}' has unknown default easing '{}'",
                    entry.name, entry.easing
                ));
            }
            if entry.description.trim().is_empty() || entry.spec_line.trim().is_empty() {
                errs.push(format!(
                    "motion '{}' must have non-empty description and spec_line",
                    entry.name
                ));
            }
            let mut seen_params = HashSet::new();
            for p in &entry.params {
                if !is_valid_snake_case(&p.name) {
                    errs.push(format!(
                        "motion '{}' param '{}' must be snake_case",
                        entry.name, p.name
                    ));
                }
                if !seen_params.insert(p.name.as_str()) {
                    errs.push(format!(
                        "motion '{}' has duplicate param '{}'",
                        entry.name, p.name
                    ));
                }
                match p.kind.as_str() {
                    "number" => {
                        if p.default.as_f64().is_none() {
                            errs.push(format!(
                                "motion '{}' number param '{}' default must be a number",
                                entry.name, p.name
                            ));
                        }
                    }
                    "side" => {
                        let valid = matches!(
                            p.default.as_str(),
                            Some("left" | "right" | "top" | "bottom")
                        );
                        if !valid {
                            errs.push(format!(
                                "motion '{}' side param '{}' default must be left|right|top|bottom",
                                entry.name, p.name
                            ));
                        }
                    }
                    "string" => {
                        if p.default.as_str().is_none() {
                            errs.push(format!(
                                "motion '{}' string param '{}' default must be a string",
                                entry.name, p.name
                            ));
                        }
                    }
                    other => {
                        errs.push(format!(
                            "motion '{}' param '{}' has unsupported kind '{other}'",
                            entry.name, p.name
                        ));
                    }
                }
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs)
        }
    }

    /// Looks up a motion entry by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&MotionEntry> {
        self.entries.get(name)
    }

    /// Returns all entries in deterministic catalog order.
    #[must_use]
    pub fn list(&self) -> Vec<&MotionEntry> {
        self.entries.values().collect()
    }
}

/// Applies a built-in library motion (`P21-T2` entrances, `P21-T3` ambient/exits) at progress `(raw_t, eased_t)`.
///
/// # Errors
/// Returns [`AnimError`] if `name` is unknown.
pub fn apply_library_motion(
    name: &str,
    raw_t: f64,
    eased_t: f64,
    params: &IndexMap<String, Value>,
    resolved: &mut IndexMap<String, PropValue>,
    raw: &mut IndexMap<String, Value>,
) -> Result<(), AnimError> {
    let u_raw = raw_t.clamp(0.0, 1.0);
    let u = eased_t;
    match name {
        // --- P21-T2: Entrances ---
        "pop" => {
            let from_scale = param_f64(params, "from_scale", 0.0);
            let target_scale = get_num(resolved, "scale", 1.0);
            let cur_scale = from_scale + (target_scale - from_scale) * u;
            set_prop(resolved, raw, "scale", PropValue::Number(cur_scale));
            let target_op = get_num(resolved, "opacity", 1.0);
            let op = target_op * (u_raw * 4.0).clamp(0.0, 1.0);
            set_prop(resolved, raw, "opacity", PropValue::Number(op));
        }
        "slide" => {
            let side = param_str(params, "side", "left");
            let dist = param_f64(params, "distance", 160.0);
            let rem = 1.0 - u;
            match side {
                "right" => add_unit_px(resolved, raw, "x", dist * rem),
                "top" => add_unit_px(resolved, raw, "y", -dist * rem),
                "bottom" => add_unit_px(resolved, raw, "y", dist * rem),
                _ => add_unit_px(resolved, raw, "x", -dist * rem),
            }
            let target_op = get_num(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number(target_op * (u_raw * 3.0).clamp(0.0, 1.0)),
            );
        }
        "drop" => {
            let dist = param_f64(params, "distance", 180.0);
            add_unit_px(resolved, raw, "y", -dist * (1.0 - u));
            let target_scale = get_num(resolved, "scale", 1.0);
            set_prop(
                resolved,
                raw,
                "scale",
                PropValue::Number(target_scale * (0.95 + 0.05 * u)),
            );
            let target_op = get_num(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number(target_op * (u_raw * 3.0).clamp(0.0, 1.0)),
            );
        }
        "stamp" => {
            let from_scale = param_f64(params, "from_scale", 2.0);
            let target_scale = get_num(resolved, "scale", 1.0);
            let cur_scale = target_scale * (from_scale + (1.0 - from_scale) * u);
            set_prop(resolved, raw, "scale", PropValue::Number(cur_scale));
            let target_op = get_num(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number(target_op * (u_raw * 4.0).clamp(0.0, 1.0)),
            );
        }
        "draw_on" => {
            apply_preset("draw_on", u, resolved, raw)?;
        }
        "hilite" => {
            if let Some(PropValue::Text(txt)) = resolved.get("text").cloned() {
                let len = txt.chars().count();
                let end = ((len as f64) * u.clamp(0.0, 1.0)).round() as i64;
                set_prop(resolved, raw, "highlight_end", PropValue::Integer(end));
            } else {
                scale_unit(resolved, raw, "width", u.clamp(0.0, 1.0));
            }
        }
        "type" => {
            if resolved.contains_key("text") {
                apply_preset("per_letter", u_raw, resolved, raw)?;
            } else {
                let target_op = get_num(resolved, "opacity", 1.0);
                set_prop(
                    resolved,
                    raw,
                    "opacity",
                    PropValue::Number(target_op * u_raw),
                );
            }
        }
        "wipe" => {
            let side = param_str(params, "side", "left");
            match side {
                "top" | "bottom" => scale_unit(resolved, raw, "height", u.clamp(0.0, 1.0)),
                _ => scale_unit(resolved, raw, "width", u.clamp(0.0, 1.0)),
            }
        }
        "bounce_in" => {
            let bounces = param_f64(params, "bounces", 2.0).max(1.0);
            let target_scale = get_num(resolved, "scale", 1.0);
            let env = (1.0 - u_raw).powi(2);
            let bounce_wave = (u_raw * bounces * PI).sin().abs();
            let s = (u + env * bounce_wave * 0.25).clamp(0.0, 1.35);
            set_prop(resolved, raw, "scale", PropValue::Number(target_scale * s));
            add_unit_px(resolved, raw, "y", -env * bounce_wave * 32.0);
            let target_op = get_num(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number(target_op * (u_raw * 4.0).clamp(0.0, 1.0)),
            );
        }
        "spin_in" => {
            let start_angle = param_f64(params, "angle", -180.0);
            let target_rot = get_num(resolved, "rotation", 0.0);
            set_prop(
                resolved,
                raw,
                "rotation",
                PropValue::Number(target_rot + start_angle * (1.0 - u)),
            );
            let target_scale = get_num(resolved, "scale", 1.0);
            set_prop(
                resolved,
                raw,
                "scale",
                PropValue::Number(target_scale * (0.2 + 0.8 * u)),
            );
            let target_op = get_num(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number(target_op * (u_raw * 3.0).clamp(0.0, 1.0)),
            );
        }

        // --- P21-T3: Ambient & Exits ---
        "bob" => {
            let amp = param_f64(params, "amplitude", 12.0);
            let cycles = param_f64(params, "cycles", 1.0);
            let dy = amp * (u_raw * cycles * TAU).sin();
            add_unit_px(resolved, raw, "y", dy);
        }
        "drift" => {
            let dx = param_f64(params, "dx", 24.0);
            let dy = param_f64(params, "dy", -10.0);
            add_unit_px(resolved, raw, "x", dx * u);
            add_unit_px(resolved, raw, "y", dy * u);
        }
        "sway" => {
            let angle = param_f64(params, "angle", 4.0);
            let cycles = param_f64(params, "cycles", 1.0);
            let cur_rot = get_num(resolved, "rotation", 0.0);
            set_prop(
                resolved,
                raw,
                "rotation",
                PropValue::Number(cur_rot + angle * (u_raw * cycles * TAU).sin()),
            );
        }
        "shake" => {
            let amp = param_f64(params, "amplitude", 10.0);
            let freq = param_f64(params, "freq", 6.0);
            let env = 1.0 - u_raw;
            let dx = amp * env * (u_raw * freq * TAU).sin();
            let dy = amp * 0.7 * env * (u_raw * freq * 1.37 * TAU).cos();
            add_unit_px(resolved, raw, "x", dx);
            add_unit_px(resolved, raw, "y", dy);
        }
        "boil" => {
            let amp = param_f64(params, "amplitude", 2.0);
            let boil_fps = param_f64(params, "fps", 10.0).max(1.0);
            let step = (u_raw * boil_fps).floor() as u64;
            let (dx, dy) = boil_offset("boil", step, 1, amp);
            add_unit_px(resolved, raw, "x", dx);
            add_unit_px(resolved, raw, "y", dy);
        }
        "camera_push" => {
            let zoom_delta = param_f64(params, "zoom_delta", 0.06);
            let target_scale = get_num(resolved, "scale", 1.0);
            set_prop(
                resolved,
                raw,
                "scale",
                PropValue::Number(target_scale * (1.0 + zoom_delta * u)),
            );
        }
        "pull_off" => {
            let side = param_str(params, "side", "right");
            let dist = param_f64(params, "distance", 420.0);
            match side {
                "left" => add_unit_px(resolved, raw, "x", -dist * u),
                "top" => add_unit_px(resolved, raw, "y", -dist * u),
                "bottom" => add_unit_px(resolved, raw, "y", dist * u),
                _ => add_unit_px(resolved, raw, "x", dist * u),
            }
        }
        "shrink_out" => {
            let target_scale = get_num(resolved, "scale", 1.0);
            set_prop(
                resolved,
                raw,
                "scale",
                PropValue::Number(target_scale * (1.0 - u).max(0.0)),
            );
        }
        other => {
            return Err(AnimError::IncompatibleInterpolation {
                prop: "motion".to_owned(),
                detail: format!("unknown motion library entry '{other}'"),
            });
        }
    }
    Ok(())
}

fn param_f64(params: &IndexMap<String, Value>, key: &str, default: f64) -> f64 {
    params.get(key).and_then(Value::as_f64).unwrap_or(default)
}

fn param_str<'a>(params: &'a IndexMap<String, Value>, key: &str, default: &'a str) -> &'a str {
    params.get(key).and_then(Value::as_str).unwrap_or(default)
}

fn get_num(resolved: &IndexMap<String, PropValue>, key: &str, default: f64) -> f64 {
    match resolved.get(key) {
        Some(PropValue::Number(v)) => *v,
        _ => default,
    }
}

fn set_prop(
    resolved: &mut IndexMap<String, PropValue>,
    raw: &mut IndexMap<String, Value>,
    key: &str,
    val: PropValue,
) {
    raw.insert(key.to_owned(), prop_value_to_json(&val));
    resolved.insert(key.to_owned(), val);
}

fn add_unit_px(
    resolved: &mut IndexMap<String, PropValue>,
    raw: &mut IndexMap<String, Value>,
    key: &str,
    delta_px: f64,
) {
    let base = resolved
        .get(key)
        .cloned()
        .unwrap_or(PropValue::Unit(Unit::Px(0.0)));
    let next = match base {
        PropValue::Unit(Unit::Px(v)) => PropValue::Unit(Unit::Px(v + delta_px)),
        PropValue::Unit(Unit::Percent(pct)) => {
            // Convert subtle pixel offset cleanly into a small percent nudge (~1080 reference)
            PropValue::Unit(Unit::Percent(pct + (delta_px / 10.8)))
        }
        _ => PropValue::Unit(Unit::Px(delta_px)),
    };
    set_prop(resolved, raw, key, next);
}

fn scale_unit(
    resolved: &mut IndexMap<String, PropValue>,
    raw: &mut IndexMap<String, Value>,
    key: &str,
    factor: f64,
) {
    let base = resolved
        .get(key)
        .cloned()
        .unwrap_or(PropValue::Unit(Unit::Px(0.0)));
    let next = match base {
        PropValue::Unit(Unit::Px(v)) => PropValue::Unit(Unit::Px(v * factor)),
        PropValue::Unit(Unit::Percent(v)) => PropValue::Unit(Unit::Percent(v * factor)),
        other => other,
    };
    set_prop(resolved, raw, key, next);
}
