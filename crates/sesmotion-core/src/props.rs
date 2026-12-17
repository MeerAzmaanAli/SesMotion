//! Typed property model, unit/color/anchor parsing, defaults, and item type registry.

use crate::schema::{Anchor, ItemType};
use indexmap::IndexMap;
use serde_json::Value;
use std::fmt;

/// Errors returned when parsing or validating item properties.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropError {
    /// Property is not valid for this item type.
    UnknownProp {
        /// Item type name.
        item_type: ItemType,
        /// Property name.
        prop: String,
    },
    /// Invalid unit value (expected number or `"<num>%"`).
    InvalidUnit {
        /// Property name.
        prop: String,
        /// Raw value string.
        value: String,
    },
    /// Invalid color value (expected `#RRGGBB`, `#RRGGBBAA`, or `$token`).
    InvalidColor {
        /// Property name.
        prop: String,
        /// Raw value string.
        value: String,
    },
    /// Invalid anchor value.
    InvalidAnchor {
        /// Property name.
        prop: String,
        /// Raw value string.
        value: String,
    },
    /// Property has an unexpected JSON type.
    TypeMismatch {
        /// Property name.
        prop: String,
        /// Expected kind.
        expected: &'static str,
        /// Actual JSON value.
        actual: String,
    },
}

impl fmt::Display for PropError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownProp { item_type, prop } => {
                write!(f, "unknown property '{prop}' for item type '{item_type:?}'")
            }
            Self::InvalidUnit { prop, value } => {
                write!(
                    f,
                    "invalid unit for '{prop}': '{value}' (expected number or '<num>%')"
                )
            }
            Self::InvalidColor { prop, value } => {
                write!(
                    f,
                    "invalid color for '{prop}': '{value}' (expected #RRGGBB, #RRGGBBAA, or $token)"
                )
            }
            Self::InvalidAnchor { prop, value } => {
                write!(f, "invalid anchor for '{prop}': '{value}'")
            }
            Self::TypeMismatch {
                prop,
                expected,
                actual,
            } => {
                write!(f, "property '{prop}' expected {expected}, got {actual}")
            }
        }
    }
}

impl std::error::Error for PropError {}

/// Position or size unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Unit {
    /// Absolute pixels on the canvas.
    Px(f64),
    /// Percentage relative to the parent box (e.g. `50.0` for `"50%"`).
    Percent(f64),
}

impl Unit {
    /// Resolves this unit against `parent_px`.
    #[must_use]
    pub fn resolve(self, parent_px: f64) -> f64 {
        match self {
            Self::Px(px) => px,
            Self::Percent(pct) => parent_px * (pct / 100.0),
        }
    }

    /// Parses a JSON value as a [`Unit`].
    ///
    /// # Errors
    /// Returns [`PropError::InvalidUnit`] if the value is not a finite number or valid percentage string.
    pub fn parse(prop: &str, value: &Value) -> Result<Self, PropError> {
        match value {
            Value::Number(n) => {
                let f = n.as_f64().ok_or_else(|| PropError::InvalidUnit {
                    prop: prop.to_owned(),
                    value: value.to_string(),
                })?;
                if !f.is_finite() {
                    return Err(PropError::InvalidUnit {
                        prop: prop.to_owned(),
                        value: value.to_string(),
                    });
                }
                Ok(Self::Px(f))
            }
            Value::String(s) => {
                let trimmed = s.trim();
                if let Some(pct_str) = trimmed.strip_suffix('%') {
                    let pct: f64 = pct_str.trim().parse().map_err(|_| PropError::InvalidUnit {
                        prop: prop.to_owned(),
                        value: s.clone(),
                    })?;
                    if !pct.is_finite() {
                        return Err(PropError::InvalidUnit {
                            prop: prop.to_owned(),
                            value: s.clone(),
                        });
                    }
                    Ok(Self::Percent(pct))
                } else {
                    let px_str = trimmed.strip_suffix("px").unwrap_or(trimmed).trim();
                    let px: f64 = px_str.parse().map_err(|_| PropError::InvalidUnit {
                        prop: prop.to_owned(),
                        value: s.clone(),
                    })?;
                    if !px.is_finite() {
                        return Err(PropError::InvalidUnit {
                            prop: prop.to_owned(),
                            value: s.clone(),
                        });
                    }
                    Ok(Self::Px(px))
                }
            }
            _ => Err(PropError::InvalidUnit {
                prop: prop.to_owned(),
                value: value.to_string(),
            }),
        }
    }
}

/// Color value (`#RRGGBB`, `#RRGGBBAA`, or theme token `$name`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Color {
    /// Concrete RGBA color.
    Rgba {
        /// Red channel (0–255).
        r: u8,
        /// Green channel (0–255).
        g: u8,
        /// Blue channel (0–255).
        b: u8,
        /// Alpha channel (0–255).
        a: u8,
    },
    /// Theme token name (without leading `$`).
    Token(String),
}

impl Color {
    /// Parses a JSON value as a [`Color`].
    ///
    /// # Errors
    /// Returns [`PropError::InvalidColor`] if the string is not `#RRGGBB`, `#RRGGBBAA`, or `$token`.
    pub fn parse(prop: &str, value: &Value) -> Result<Self, PropError> {
        let s = value.as_str().ok_or_else(|| PropError::InvalidColor {
            prop: prop.to_owned(),
            value: value.to_string(),
        })?;
        Self::parse_str(prop, s)
    }

    /// Parses a color string (`#RRGGBB`, `#RRGGBBAA`, or `$token`).
    ///
    /// # Errors
    /// Returns [`PropError::InvalidColor`] if malformed.
    pub fn parse_str(prop: &str, s: &str) -> Result<Self, PropError> {
        let trimmed = s.trim();
        if let Some(token) = trimmed.strip_prefix('$') {
            if token.is_empty()
                || !token
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            {
                return Err(PropError::InvalidColor {
                    prop: prop.to_owned(),
                    value: s.to_owned(),
                });
            }
            return Ok(Self::Token(token.to_owned()));
        }

        let hex = trimmed
            .strip_prefix('#')
            .ok_or_else(|| PropError::InvalidColor {
                prop: prop.to_owned(),
                value: s.to_owned(),
            })?;

        let parse_byte = |slice: &str| -> Result<u8, PropError> {
            u8::from_str_radix(slice, 16).map_err(|_| PropError::InvalidColor {
                prop: prop.to_owned(),
                value: s.to_owned(),
            })
        };

        match hex.len() {
            6 => Ok(Self::Rgba {
                r: parse_byte(&hex[0..2])?,
                g: parse_byte(&hex[2..4])?,
                b: parse_byte(&hex[4..6])?,
                a: 255,
            }),
            8 => Ok(Self::Rgba {
                r: parse_byte(&hex[0..2])?,
                g: parse_byte(&hex[2..4])?,
                b: parse_byte(&hex[4..6])?,
                a: parse_byte(&hex[6..8])?,
            }),
            _ => Err(PropError::InvalidColor {
                prop: prop.to_owned(),
                value: s.to_owned(),
            }),
        }
    }
}

/// Parses an [`Anchor`] from a JSON value.
///
/// # Errors
/// Returns [`PropError::InvalidAnchor`] if the value is not a recognized anchor string.
pub fn parse_anchor(prop: &str, value: &Value) -> Result<Anchor, PropError> {
    let s = value.as_str().ok_or_else(|| PropError::InvalidAnchor {
        prop: prop.to_owned(),
        value: value.to_string(),
    })?;
    match s.trim() {
        "top_left" => Ok(Anchor::TopLeft),
        "top" => Ok(Anchor::Top),
        "top_right" => Ok(Anchor::TopRight),
        "left" => Ok(Anchor::Left),
        "center" => Ok(Anchor::Center),
        "right" => Ok(Anchor::Right),
        "bottom_left" => Ok(Anchor::BottomLeft),
        "bottom" => Ok(Anchor::Bottom),
        "bottom_right" => Ok(Anchor::BottomRight),
        _ => Err(PropError::InvalidAnchor {
            prop: prop.to_owned(),
            value: s.to_owned(),
        }),
    }
}

/// Expected type of a registered property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    /// Pixel or percentage unit.
    Unit,
    /// Hex color or `$token`.
    Color,
    /// Layout anchor.
    Anchor,
    /// Finite floating-point number.
    Number,
    /// Signed integer.
    Integer,
    /// UTF-8 text string.
    Text,
    /// Boolean flag.
    Bool,
}

/// Typed, validated property value.
#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    /// Pixel or percentage unit.
    Unit(Unit),
    /// Hex color or `$token`.
    Color(Color),
    /// Layout anchor.
    Anchor(Anchor),
    /// Finite floating-point number.
    Number(f64),
    /// Signed integer.
    Integer(i64),
    /// UTF-8 text string.
    Text(String),
    /// Boolean flag.
    Bool(bool),
}

impl PropValue {
    /// Parses a raw JSON value according to `kind`.
    ///
    /// # Errors
    /// Returns [`PropError`] if parsing fails.
    pub fn parse(prop: &str, kind: PropKind, value: &Value) -> Result<Self, PropError> {
        match kind {
            PropKind::Unit => Ok(Self::Unit(Unit::parse(prop, value)?)),
            PropKind::Color => Ok(Self::Color(Color::parse(prop, value)?)),
            PropKind::Anchor => Ok(Self::Anchor(parse_anchor(prop, value)?)),
            PropKind::Number => {
                let n = value.as_f64().ok_or_else(|| PropError::TypeMismatch {
                    prop: prop.to_owned(),
                    expected: "number",
                    actual: value.to_string(),
                })?;
                if !n.is_finite() {
                    return Err(PropError::TypeMismatch {
                        prop: prop.to_owned(),
                        expected: "finite number",
                        actual: value.to_string(),
                    });
                }
                if matches!(prop, "bend_amount" | "bend_s") && !(-1.0..=1.0).contains(&n) {
                    return Err(PropError::TypeMismatch {
                        prop: prop.to_owned(),
                        expected: "number in -1.0..=1.0",
                        actual: value.to_string(),
                    });
                }
                if matches!(prop, "skew_x" | "skew_y") && !(-85.0..=85.0).contains(&n) {
                    return Err(PropError::TypeMismatch {
                        prop: prop.to_owned(),
                        expected: "number in -85.0..=85.0",
                        actual: value.to_string(),
                    });
                }
                Ok(Self::Number(n))
            }
            PropKind::Integer => {
                let i = value.as_i64().ok_or_else(|| PropError::TypeMismatch {
                    prop: prop.to_owned(),
                    expected: "integer",
                    actual: value.to_string(),
                })?;
                Ok(Self::Integer(i))
            }
            PropKind::Text => {
                let s = value.as_str().ok_or_else(|| PropError::TypeMismatch {
                    prop: prop.to_owned(),
                    expected: "string",
                    actual: value.to_string(),
                })?;
                if prop == "blend_mode"
                    && !s.is_empty()
                    && !matches!(
                        s.to_ascii_lowercase().as_str(),
                        "normal"
                            | "multiply"
                            | "screen"
                            | "overlay"
                            | "add"
                            | "linear_dodge"
                            | "darken"
                            | "lighten"
                            | "difference"
                            | "soft_light"
                            | "hard_light"
                    )
                {
                    return Err(PropError::TypeMismatch {
                        prop: prop.to_owned(),
                        expected: "normal|multiply|screen|overlay|add|linear_dodge|darken|lighten|difference|soft_light|hard_light",
                        actual: s.to_owned(),
                    });
                }
                Ok(Self::Text(s.to_owned()))
            }
            PropKind::Bool => {
                let b = value.as_bool().ok_or_else(|| PropError::TypeMismatch {
                    prop: prop.to_owned(),
                    expected: "boolean",
                    actual: value.to_string(),
                })?;
                Ok(Self::Bool(b))
            }
        }
    }
}

/// Definition of a single property on an item type.
#[derive(Debug, Clone, PartialEq)]
pub struct PropSpec {
    /// Property name (`snake_case`).
    pub name: &'static str,
    /// Expected property kind.
    pub kind: PropKind,
    /// Default value when omitted.
    pub default: PropValue,
}

/// Registry of supported [`ItemType`]s and their property schemas.
#[derive(Debug, Clone)]
pub struct ItemRegistry {
    specs: IndexMap<ItemTypeKey, Vec<PropSpec>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ItemTypeKey(ItemType);

impl ItemRegistry {
    /// Creates the built-in v1 item type registry.
    #[must_use]
    pub fn v1() -> Self {
        let mut specs = IndexMap::new();
        specs.insert(ItemTypeKey(ItemType::Text), text_props());
        specs.insert(ItemTypeKey(ItemType::Rect), rect_props());
        specs.insert(ItemTypeKey(ItemType::Ellipse), ellipse_props());
        specs.insert(ItemTypeKey(ItemType::Line), line_props());
        specs.insert(ItemTypeKey(ItemType::Path), path_props());
        specs.insert(ItemTypeKey(ItemType::Image), image_props());
        specs.insert(ItemTypeKey(ItemType::Svg), svg_props());
        specs.insert(ItemTypeKey(ItemType::Group), group_props());
        specs.insert(ItemTypeKey(ItemType::Chart), chart_props());
        specs.insert(ItemTypeKey(ItemType::Map), map_props());
        specs.insert(ItemTypeKey(ItemType::Video), video_props());
        specs.insert(ItemTypeKey(ItemType::Precomp), precomp_props());
        Self { specs }
    }

    /// Returns the registered property specifications for `item_type`.
    #[must_use]
    pub fn props_for(&self, item_type: ItemType) -> &[PropSpec] {
        self.specs
            .get(&ItemTypeKey(item_type))
            .map_or(&[], Vec::as_slice)
    }

    /// Generates a JSON map of item type -> registered property names directly from the live registry.
    #[must_use]
    pub fn props_summary_json(&self) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        for (k, specs) in &self.specs {
            let names: Vec<serde_json::Value> = specs
                .iter()
                .map(|s| serde_json::Value::String(s.name.to_owned()))
                .collect();
            let type_key = match k.0 {
                ItemType::Text => "text",
                ItemType::Rect => "rect",
                ItemType::Ellipse => "ellipse",
                ItemType::Line => "line",
                ItemType::Path => "path",
                ItemType::Image => "image",
                ItemType::Svg => "svg",
                ItemType::Group => "group",
                ItemType::Chart => "chart",
                ItemType::Map => "map",
                ItemType::Video => "video",
                ItemType::Precomp => "precomp",
            };
            map.insert(type_key.to_owned(), serde_json::Value::Array(names));
        }
        serde_json::Value::Object(map)
    }

    /// Validates and resolves raw JSON props into typed [`PropValue`]s with defaults applied.
    ///
    /// # Errors
    /// Returns [`PropError`] if an unknown property is supplied or any value fails parsing.
    pub fn resolve_props(
        &self,
        item_type: ItemType,
        raw: &IndexMap<String, Value>,
    ) -> Result<IndexMap<String, PropValue>, PropError> {
        let specs = self.props_for(item_type);
        let mut resolved = IndexMap::with_capacity(specs.len());

        for spec in specs {
            resolved.insert(spec.name.to_owned(), spec.default.clone());
        }

        for (key, val) in raw {
            let spec = specs
                .iter()
                .find(|s| s.name == key.as_str())
                .ok_or_else(|| PropError::UnknownProp {
                    item_type,
                    prop: key.clone(),
                })?;
            let parsed = PropValue::parse(key, spec.kind, val)?;
            if matches!(key.as_str(), "width" | "height") {
                if let PropValue::Unit(crate::Unit::Px(n) | crate::Unit::Percent(n)) = parsed {
                    if !n.is_finite() || n < 0.0 {
                        return Err(PropError::TypeMismatch {
                            prop: key.clone(),
                            expected: "non-negative finite dimension (>= 0)",
                            actual: val.to_string(),
                        });
                    }
                }
            }
            if matches!(key.as_str(), "ik_l1" | "ik_l2") {
                if let PropValue::Number(n) = parsed {
                    if !n.is_finite() || n <= 0.0 {
                        return Err(PropError::TypeMismatch {
                            prop: key.clone(),
                            expected: "positive finite number (> 0)",
                            actual: val.to_string(),
                        });
                    }
                }
            }
            resolved.insert(key.clone(), parsed);
        }

        Ok(resolved)
    }
}

fn common_transform_props() -> Vec<PropSpec> {
    vec![
        PropSpec {
            name: "x",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(50.0)),
        },
        PropSpec {
            name: "y",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(50.0)),
        },
        PropSpec {
            name: "anchor",
            kind: PropKind::Anchor,
            default: PropValue::Anchor(Anchor::Center),
        },
        PropSpec {
            name: "rotation",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "scale",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "scale_x",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "scale_y",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "opacity",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "follow",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "blur",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "shadow_blur",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "shadow_x",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "shadow_y",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "shadow_color",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 160,
            }),
        },
        PropSpec {
            name: "glow_blur",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "glow_color",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("accent".to_owned())),
        },
        PropSpec {
            name: "mask_path",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "blend_mode",
            kind: PropKind::Text,
            default: PropValue::Text("normal".to_owned()),
        },
        PropSpec {
            name: "gradient_from",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            }),
        },
        PropSpec {
            name: "gradient_to",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            }),
        },
        PropSpec {
            name: "gradient_angle",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "bend_amount",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "bend_angle",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "bend_s",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "skew_x",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "skew_y",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "link",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "link_offset",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "link_scale",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "grain_amount",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "grain_scale",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "grain_seed",
            kind: PropKind::Integer,
            default: PropValue::Integer(0),
        },
        PropSpec {
            name: "parallax",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "repeat_count",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "repeat_cols",
            kind: PropKind::Number,
            default: PropValue::Number(10.0),
        },
        PropSpec {
            name: "repeat_spacing_x",
            kind: PropKind::Number,
            default: PropValue::Number(40.0),
        },
        PropSpec {
            name: "repeat_spacing_y",
            kind: PropKind::Number,
            default: PropValue::Number(40.0),
        },
        PropSpec {
            name: "repeat_highlight_idx",
            kind: PropKind::Number,
            default: PropValue::Number(-1.0),
        },
        PropSpec {
            name: "repeat_highlight_color",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            }),
        },
        PropSpec {
            name: "expr_x",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "expr_y",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "expr_rotation",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "expr_scale",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "expr_opacity",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "expr_width",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "expr_height",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
    ]
}

fn text_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "text",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "size",
            kind: PropKind::Number,
            default: PropValue::Number(48.0),
        },
        PropSpec {
            name: "font",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "path",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "path_offset",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "weight",
            kind: PropKind::Integer,
            default: PropValue::Integer(400),
        },
        PropSpec {
            name: "fill",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("text".to_owned())),
        },
        PropSpec {
            name: "align",
            kind: PropKind::Text,
            default: PropValue::Text("center".to_owned()),
        },
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(80.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(200.0)),
        },
        PropSpec {
            name: "line_height",
            kind: PropKind::Number,
            default: PropValue::Number(1.2),
        },
        PropSpec {
            name: "letter_spacing",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "auto_fit",
            kind: PropKind::Bool,
            default: PropValue::Bool(false),
        },
        PropSpec {
            name: "min_size",
            kind: PropKind::Number,
            default: PropValue::Number(16.0),
        },
        PropSpec {
            name: "max_size",
            kind: PropKind::Number,
            default: PropValue::Number(120.0),
        },
        PropSpec {
            name: "highlight_start",
            kind: PropKind::Integer,
            default: PropValue::Integer(0),
        },
        PropSpec {
            name: "highlight_end",
            kind: PropKind::Integer,
            default: PropValue::Integer(0),
        },
        PropSpec {
            name: "highlight_color",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Rgba {
                r: 255,
                g: 230,
                b: 0,
                a: 180,
            }),
        },
    ]);
    props
}

fn path_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "points",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "closed",
            kind: PropKind::Bool,
            default: PropValue::Bool(true),
        },
        PropSpec {
            name: "fill",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("accent".to_owned())),
        },
        PropSpec {
            name: "stroke",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            }),
        },
        PropSpec {
            name: "stroke_width",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
    ]);
    props
}

fn precomp_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(100.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(100.0)),
        },
        PropSpec {
            name: "scene_ref",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "time_offset",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "time_scale",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
    ]);
    props
}

fn rect_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(200.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(200.0)),
        },
        PropSpec {
            name: "fill",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("accent".to_owned())),
        },
        PropSpec {
            name: "stroke",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            }),
        },
        PropSpec {
            name: "stroke_width",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "corner_radius",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
    ]);
    props
}

fn ellipse_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(200.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(200.0)),
        },
        PropSpec {
            name: "fill",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("accent".to_owned())),
        },
        PropSpec {
            name: "stroke",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            }),
        },
        PropSpec {
            name: "stroke_width",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
    ]);
    props
}

fn line_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "points",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "x2",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(100.0)),
        },
        PropSpec {
            name: "y2",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(0.0)),
        },
        PropSpec {
            name: "stroke",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("accent".to_owned())),
        },
        PropSpec {
            name: "stroke_width",
            kind: PropKind::Number,
            default: PropValue::Number(4.0),
        },
        PropSpec {
            name: "path",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "trim_start",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "trim_end",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
    ]);
    props
}

fn image_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "src",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(100.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(100.0)),
        },
        PropSpec {
            name: "fit",
            kind: PropKind::Text,
            default: PropValue::Text("contain".to_owned()),
        },
    ]);
    props
}

fn video_props() -> Vec<PropSpec> {
    let mut props = image_props();
    props.extend([
        PropSpec {
            name: "trim_start",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "trim_end",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "speed",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "mute",
            kind: PropKind::Bool,
            default: PropValue::Bool(false),
        },
        PropSpec {
            name: "time",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
    ]);
    props
}

fn svg_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "src",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(200.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Px(200.0)),
        },
    ]);
    props
}

fn group_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(100.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(100.0)),
        },
        PropSpec {
            name: "clip",
            kind: PropKind::Bool,
            default: PropValue::Bool(false),
        },
        PropSpec {
            name: "ik_target_x",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "ik_target_y",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "ik_l1",
            kind: PropKind::Number,
            default: PropValue::Number(80.0),
        },
        PropSpec {
            name: "ik_l2",
            kind: PropKind::Number,
            default: PropValue::Number(80.0),
        },
        PropSpec {
            name: "ik_bend",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "ik_upper",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "ik_lower",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "fill",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("accent".to_owned())),
        },
        PropSpec {
            name: "particle_count",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "particle_lifetime",
            kind: PropKind::Number,
            default: PropValue::Number(2.0),
        },
        PropSpec {
            name: "particle_gravity",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "particle_time",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "particle_size",
            kind: PropKind::Number,
            default: PropValue::Number(6.0),
        },
        PropSpec {
            name: "particle_loop",
            kind: PropKind::Bool,
            default: PropValue::Bool(false),
        },
    ]);
    props
}

fn chart_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(60.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(50.0)),
        },
        PropSpec {
            name: "chart_type",
            kind: PropKind::Text,
            default: PropValue::Text("bar".to_owned()),
        },
        PropSpec {
            name: "data_src",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "data",
            kind: PropKind::Text,
            default: PropValue::Text("[]".to_owned()),
        },
        PropSpec {
            name: "fill",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("accent".to_owned())),
        },
        PropSpec {
            name: "label_color",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("fg".to_owned())),
        },
        PropSpec {
            name: "label_size",
            kind: PropKind::Number,
            default: PropValue::Number(22.0),
        },
        PropSpec {
            name: "bar_gap",
            kind: PropKind::Number,
            default: PropValue::Number(16.0),
        },
        PropSpec {
            name: "progress",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
    ]);
    props
}

fn map_props() -> Vec<PropSpec> {
    let mut props = common_transform_props();
    props.extend([
        PropSpec {
            name: "width",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(70.0)),
        },
        PropSpec {
            name: "height",
            kind: PropKind::Unit,
            default: PropValue::Unit(Unit::Percent(70.0)),
        },
        PropSpec {
            name: "geojson",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "svg_src",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "highlight",
            kind: PropKind::Text,
            default: PropValue::Text(String::new()),
        },
        PropSpec {
            name: "fill",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("surface".to_owned())),
        },
        PropSpec {
            name: "highlight_fill",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("accent".to_owned())),
        },
        PropSpec {
            name: "stroke",
            kind: PropKind::Color,
            default: PropValue::Color(Color::Token("fg".to_owned())),
        },
        PropSpec {
            name: "zoom",
            kind: PropKind::Number,
            default: PropValue::Number(1.0),
        },
        PropSpec {
            name: "pan_x",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "pan_y",
            kind: PropKind::Number,
            default: PropValue::Number(0.0),
        },
        PropSpec {
            name: "labels",
            kind: PropKind::Bool,
            default: PropValue::Bool(true),
        },
    ]);
    props
}
