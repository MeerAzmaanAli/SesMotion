//! Ten built-in v1 animation presets (`fade_in`, `fade_out`, `slide_*`, `scale_pop`, `wipe`, `draw_on`, `bounce`).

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

/// Applies a named animation preset at eased progress `t` (`0.0..=1.0`).
///
/// # Errors
/// Returns [`AnimError::UnknownPreset`] if `name` is not one of the ten v1 presets.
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
            if resolved.contains_key("x2") {
                scale_unit(resolved, raw, "x2", t);
            } else {
                let target = get_number(resolved, "opacity", 1.0);
                set_prop(resolved, raw, "opacity", PropValue::Number(target * t));
            }
        }
        "bounce" => {
            let factor = -(t * 3.0 * PI).sin().abs() * (1.0 - t);
            offset_unit(resolved, raw, "y", factor, 5.0, 40.0);
        }
        _ => return Err(AnimError::UnknownPreset(name.to_owned())),
    }
    Ok(())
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
