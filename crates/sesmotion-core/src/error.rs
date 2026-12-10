//! Structured errors with machine-readable code, item/property path, message, and fix hint.

use crate::props::PropError;
use crate::tree::TreeError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Structured error returned across SesMotion APIs and tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredError {
    /// Machine-readable error code (`E_SCREAMING_SNAKE`) or warning (`W_SCREAMING_SNAKE`).
    pub code: String,
    /// Path to the offending item, property, or scene element.
    pub path: String,
    /// Human-readable description of the problem.
    pub message: String,
    /// Actionable hint on how to fix it.
    pub hint: String,
}

impl StructuredError {
    /// Creates a new [`StructuredError`].
    #[must_use]
    pub fn new(
        code: impl Into<String>,
        path: impl Into<String>,
        message: impl Into<String>,
        hint: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            path: path.into(),
            message: message.into(),
            hint: hint.into(),
        }
    }
}

impl fmt::Display for StructuredError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {}: {} (hint: {})",
            self.code, self.path, self.message, self.hint
        )
    }
}

impl std::error::Error for StructuredError {}

impl From<&TreeError> for StructuredError {
    fn from(err: &TreeError) -> Self {
        match err {
            TreeError::InvalidId(id) => Self::new(
                "E_INVALID_ID",
                format!("items.{id}"),
                err.to_string(),
                "Use non-empty lowercase snake_case (letters, digits, underscores, not starting/ending with '_').",
            ),
            TreeError::DuplicateId(id) => Self::new(
                "E_DUPLICATE_ID",
                format!("items.{id}"),
                err.to_string(),
                "Choose a unique id or remove/update the existing item first.",
            ),
            TreeError::UnknownItem(id) => Self::new(
                "E_UNKNOWN_ITEM",
                format!("items.{id}"),
                err.to_string(),
                "Verify the item id with `get` or add the item before referencing it.",
            ),
            TreeError::NotAGroup(id) => Self::new(
                "E_NOT_A_GROUP",
                format!("items.{id}"),
                err.to_string(),
                "Use a `group` item as parent, or wrap items with the `group` command.",
            ),
            TreeError::CycleDetected {
                item,
                target_parent,
            } => Self::new(
                "E_CYCLE_DETECTED",
                format!("items.{item}"),
                err.to_string(),
                format!("Move '{item}' to a parent that is not '{item}' or a descendant of '{target_parent}'."),
            ),
            TreeError::InvalidZOrder { index, len } => Self::new(
                "E_INVALID_Z_ORDER",
                "z_index",
                err.to_string(),
                format!("Provide a z_index in 0..={len} (got {index})."),
            ),
        }
    }
}

impl PropError {
    /// Converts this [`PropError`] into a [`StructuredError`] scoped to `item_id`.
    #[must_use]
    pub fn to_structured(&self, item_id: &str) -> StructuredError {
        match self {
            Self::UnknownProp { item_type, prop } => StructuredError::new(
                "E_UNKNOWN_PROP",
                format!("items.{item_id}.props.{prop}"),
                self.to_string(),
                format!("Check `spec` for valid properties on '{item_type:?}' items."),
            ),
            Self::InvalidUnit { prop, .. } => StructuredError::new(
                "E_INVALID_UNIT",
                format!("items.{item_id}.props.{prop}"),
                self.to_string(),
                "Pass a finite number in pixels (e.g. 120) or a percentage string (e.g. \"50%\").",
            ),
            Self::InvalidColor { prop, .. } => StructuredError::new(
                "E_INVALID_COLOR",
                format!("items.{item_id}.props.{prop}"),
                self.to_string(),
                "Use #RRGGBB, #RRGGBBAA, or a theme token like \"$accent\".",
            ),
            Self::InvalidAnchor { prop, .. } => StructuredError::new(
                "E_INVALID_ANCHOR",
                format!("items.{item_id}.props.{prop}"),
                self.to_string(),
                "Use one of: top_left, top, top_right, left, center, right, bottom_left, bottom, bottom_right.",
            ),
            Self::TypeMismatch { prop, expected, .. } => StructuredError::new(
                "E_TYPE_MISMATCH",
                format!("items.{item_id}.props.{prop}"),
                self.to_string(),
                format!("Provide a valid {expected} value for '{prop}'."),
            ),
        }
    }
}
