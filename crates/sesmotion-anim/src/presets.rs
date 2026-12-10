//! Built-in animation presets (P3-T5).

use crate::keyframes::AnimError;
use indexmap::IndexMap;
use serde_json::Value;
use sesmotion_core::PropValue;

/// Placeholder preset dispatcher (expanded in P3-T5).
///
/// # Errors
/// Returns [`AnimError::UnknownPreset`] if `name` is not recognized.
pub fn apply_preset(
    name: &str,
    _t: f64,
    _resolved: &mut IndexMap<String, PropValue>,
    _raw: &mut IndexMap<String, Value>,
) -> Result<(), AnimError> {
    Err(AnimError::UnknownPreset(name.to_owned()))
}
