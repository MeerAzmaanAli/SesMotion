//! Ten built-in v1 animation presets (`fade_in`, `fade_out`, `slide_*`, `scale_pop`, `wipe`, `draw_on`, `bounce`)
//! plus text reveal presets (`per_word`, `per_letter`, `typewriter`, `count_up`).

use crate::eval::prop_value_to_json;
use crate::keyframes::AnimError;
use indexmap::IndexMap;
use serde_json::Value;
use sesmotion_core::{PropValue, Unit};
use std::f64::consts::PI;

/// All ten built-in v1 preset names.
pub const PRESET_NAMES: [&str; 10] = [
    "fade_in",
    "fade_out",
    "slide_up",
    "slide_down",
    "slide_left",
    "slide_right",
    "scale_pop",
    "wipe",
    "draw_on",
    "bounce",
];

/// Kinetic marker-driven text presets (`P11-T4`).
pub const KINETIC_PRESET_NAMES: [&str; 3] = ["pop_on_beat", "word_highlight", "scale_on_stress"];

/// Chart animation presets (`P12-T3`).
pub const CHART_PRESET_NAMES: [&str; 2] = ["grow", "stagger_by_category"];

/// Applies a named animation preset at eased progress `t` (`0.0..=1.0`).
///
/// # Errors
/// Returns [`AnimError::UnknownPreset`] if `name` is not recognized.
pub fn apply_preset(
    name: &str,
    t: f64,
    resolved: &mut IndexMap<String, PropValue>,
    raw: &mut IndexMap<String, Value>,
) -> Result<(), AnimError> {
    match name {
        "fade_in" => {
            let target = get_number(resolved, "opacity", 1.0);
            set_prop(resolved, raw, "opacity", PropValue::Number(target * t));
        }
        "fade_out" => {
            let target = get_number(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number(target * (1.0 - t)),
            );
        }
        "slide_up" => {
            offset_unit(resolved, raw, "y", 1.0 - t, 10.0, 100.0);
            let target = get_number(resolved, "opacity", 1.0);
            set_prop(resolved, raw, "opacity", PropValue::Number(target * t));
        }
        "slide_down" => {
            offset_unit(resolved, raw, "y", -(1.0 - t), 10.0, 100.0);
            let target = get_number(resolved, "opacity", 1.0);
            set_prop(resolved, raw, "opacity", PropValue::Number(target * t));
        }
        "slide_left" => {
            offset_unit(resolved, raw, "x", 1.0 - t, 10.0, 100.0);
            let target = get_number(resolved, "opacity", 1.0);
            set_prop(resolved, raw, "opacity", PropValue::Number(target * t));
        }
        "slide_right" => {
            offset_unit(resolved, raw, "x", -(1.0 - t), 10.0, 100.0);
            let target = get_number(resolved, "opacity", 1.0);
            set_prop(resolved, raw, "opacity", PropValue::Number(target * t));
        }
        "scale_pop" => {
            let target_scale = get_number(resolved, "scale", 1.0);
            set_prop(resolved, raw, "scale", PropValue::Number(target_scale * t));
            let target_op = get_number(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number((target_op * t * 2.0).min(target_op)),
            );
        }
        "wipe" => {
            scale_unit(resolved, raw, "width", t);
        }
        "draw_on" => {
            let has_path =
                matches!(resolved.get("path"), Some(PropValue::Text(s)) if !s.is_empty());
            if has_path {
                set_prop(
                    resolved,
                    raw,
                    "trim_end",
                    PropValue::Number(t.clamp(0.0, 1.0)),
                );
            } else if resolved.contains_key("x2") {
                scale_unit(resolved, raw, "x2", t);
                if resolved.contains_key("trim_end") {
                    set_prop(
                        resolved,
                        raw,
                        "trim_end",
                        PropValue::Number(t.clamp(0.0, 1.0)),
                    );
                }
            } else {
                let target = get_number(resolved, "opacity", 1.0);
                set_prop(resolved, raw, "opacity", PropValue::Number(target * t));
            }
        }
        "bounce" => {
            let factor = -(t * 3.0 * PI).sin().abs() * (1.0 - t);
            offset_unit(resolved, raw, "y", factor, 5.0, 40.0);
        }
        "per_word" => {
            let full = get_text(resolved, "text");
            let out = reveal_per_word(&full, t);
            set_prop(resolved, raw, "text", PropValue::Text(out));
        }
        "per_letter" => {
            let full = get_text(resolved, "text");
            let out = reveal_per_letter(&full, t);
            set_prop(resolved, raw, "text", PropValue::Text(out));
        }
        "typewriter" => {
            let full = get_text(resolved, "text");
            let out = reveal_typewriter(&full, t);
            set_prop(resolved, raw, "text", PropValue::Text(out));
        }
        "count_up" => {
            let full = get_text(resolved, "text");
            let out = reveal_count_up(&full, t);
            set_prop(resolved, raw, "text", PropValue::Text(out));
        }
        "pop_on_beat" => {
            let base_scale = get_number(resolved, "scale", 1.0);
            let pulse = 1.0 + 0.28 * (1.0 - t) * (t * PI).sin();
            set_prop(
                resolved,
                raw,
                "scale",
                PropValue::Number(base_scale * pulse),
            );
            let base_op = get_number(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number((base_op * t * 3.0).min(base_op)),
            );
        }
        "word_highlight" => {
            let base_scale = get_number(resolved, "scale", 1.0);
            let pulse = 1.0 + 0.12 * (t * PI).sin();
            set_prop(
                resolved,
                raw,
                "scale",
                PropValue::Number(base_scale * pulse),
            );
            let base_op = get_number(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number(if t <= 0.0 || t >= 1.0 { 0.0 } else { base_op }),
            );
        }
        "scale_on_stress" => {
            let base_scale = get_number(resolved, "scale", 1.0);
            let pulse = 1.0 + 0.35 * (t * PI).sin();
            set_prop(
                resolved,
                raw,
                "scale",
                PropValue::Number(base_scale * pulse),
            );
            let base_op = get_number(resolved, "opacity", 1.0);
            set_prop(
                resolved,
                raw,
                "opacity",
                PropValue::Number(if t <= 0.0 || t >= 1.0 { 0.0 } else { base_op }),
            );
        }
        "grow" | "stagger_by_category" => {
            set_prop(
                resolved,
                raw,
                "progress",
                PropValue::Number(t.clamp(0.0, 1.0)),
            );
        }
        "anticipation" => {
            let e = crate::easing::Easing::InBack.sample(t);
            let base_scale = get_number(resolved, "scale", 1.0);
            set_prop(
                resolved,
                raw,
                "scale",
                PropValue::Number(base_scale * (0.2 + 0.8 * e)),
            );
        }
        "overshoot" => {
            let e = crate::easing::Easing::OutBack.sample(t);
            let base_scale = get_number(resolved, "scale", 1.0);
            set_prop(resolved, raw, "scale", PropValue::Number(base_scale * e));
        }
        "squash_stretch" => {
            let stretch = 1.0 + 0.25 * (t * PI * 2.0).sin() * (1.0 - t);
            scale_unit(resolved, raw, "width", stretch);
            scale_unit(resolved, raw, "height", 1.0 / stretch);
        }
        _ => return Err(AnimError::UnknownPreset(name.to_owned())),
    }
    Ok(())
}

fn get_text(resolved: &IndexMap<String, PropValue>, key: &str) -> String {
    match resolved.get(key) {
        Some(PropValue::Text(s)) => s.clone(),
        _ => String::new(),
    }
}

fn reveal_per_word(full: &str, t: f64) -> String {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return String::new();
    }
    if t >= 1.0 {
        return full.to_owned();
    }
    let words: Vec<&str> = full.split_whitespace().collect();
    let count = ((words.len() as f64) * t).ceil() as usize;
    words[..count.min(words.len())].join(" ")
}

fn reveal_per_letter(full: &str, t: f64) -> String {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return String::new();
    }
    if t >= 1.0 {
        return full.to_owned();
    }
    let total = full.chars().count();
    let count = ((total as f64) * t).ceil() as usize;
    full.chars().take(count.min(total)).collect()
}

fn reveal_typewriter(full: &str, t: f64) -> String {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return String::new();
    }
    if t >= 1.0 {
        return full.to_owned();
    }
    let total = full.chars().count();
    let count = ((total as f64) * t).floor() as usize;
    let mut out: String = full.chars().take(count.min(total)).collect();
    out.push('_');
    out
}

fn reveal_count_up(full: &str, t: f64) -> String {
    let t = t.clamp(0.0, 1.0);
    let Some(start) = full.find(|c: char| c.is_ascii_digit() || c == '-') else {
        return full.to_owned();
    };
    let mut end = start;
    let bytes = full.as_bytes();
    while end < bytes.len()
        && (bytes[end].is_ascii_digit()
            || bytes[end] == b'.'
            || (end == start && bytes[end] == b'-'))
    {
        end += 1;
    }
    let num_str = &full[start..end];
    let Ok(target) = num_str.parse::<f64>() else {
        return full.to_owned();
    };
    let current = target * t;
    let decimals = num_str.split_once('.').map_or(0, |(_, frac)| frac.len());
    let formatted = if decimals == 0 {
        format!("{}", current.round() as i64)
    } else {
        format!("{current:.decimals$}")
    };
    format!("{}{formatted}{}", &full[..start], &full[end..])
}

fn get_number(resolved: &IndexMap<String, PropValue>, key: &str, default: f64) -> f64 {
    match resolved.get(key) {
        Some(PropValue::Number(n)) => *n,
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

fn offset_unit(
    resolved: &mut IndexMap<String, PropValue>,
    raw: &mut IndexMap<String, Value>,
    key: &str,
    factor: f64,
    pct_amp: f64,
    px_amp: f64,
) {
    let base = match resolved.get(key) {
        Some(PropValue::Unit(u)) => *u,
        _ => Unit::Percent(50.0),
    };
    let next = match base {
        Unit::Px(px) => Unit::Px(px + factor * px_amp),
        Unit::Percent(pct) => Unit::Percent(pct + factor * pct_amp),
    };
    set_prop(resolved, raw, key, PropValue::Unit(next));
}

fn scale_unit(
    resolved: &mut IndexMap<String, PropValue>,
    raw: &mut IndexMap<String, Value>,
    key: &str,
    factor: f64,
) {
    let base = match resolved.get(key) {
        Some(PropValue::Unit(u)) => *u,
        _ => Unit::Px(100.0),
    };
    let next = match base {
        Unit::Px(px) => Unit::Px(px * factor),
        Unit::Percent(pct) => Unit::Percent(pct * factor),
    };
    set_prop(resolved, raw, key, PropValue::Unit(next));
}
