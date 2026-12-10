//! Flat display list of draw operations built from a resolved scene tree.

use crate::charts::{lower_chart_ops, resolve_chart_data};
use crate::effects::{GlowSpec, LayerEffects, ShadowSpec};
use crate::map::parse_geojson_to_ops;
use crate::renderer::RenderError;
use crate::svg::parse_svg_to_ops;
use indexmap::IndexMap;
use sesmotion_core::{Color, ItemRegistry, ItemType, PropError, PropValue, SceneTree, Unit};
use sesmotion_layout::{
    layout_text, resolve_tree_layout, BuiltinFont, HighlightRange, RectPx, TextAlign, TextLayout,
    TextStyle, Transform2D,
};
use std::path::Path;

/// Concrete 8-bit RGBA color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba8 {
    /// Red channel (0–255).
    pub r: u8,
    /// Green channel (0–255).
    pub g: u8,
    /// Blue channel (0–255).
    pub b: u8,
    /// Alpha channel (0–255).
    pub a: u8,
}

impl Rgba8 {
    /// Transparent black.
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    /// Opaque white.
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    /// Opaque black.
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };

    /// Resolves a [`Color`] against a theme token map.
    #[must_use]
    pub fn from_color(color: &Color, theme: &IndexMap<String, Self>) -> Self {
        match color {
            Color::Rgba { r, g, b, a } => Self {
                r: *r,
                g: *g,
                b: *b,
                a: *a,
            },
            Color::Token(name) => theme.get(name).copied().unwrap_or(Self::WHITE),
        }
    }
}

/// Color stop in a linear gradient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    /// Normalized stop position in `0.0..=1.0`.
    pub offset: f64,
    /// Color at this stop.
    pub color: Rgba8,
}

/// Linear gradient paint.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    /// Gradient angle in degrees (0 = left-to-right, 90 = top-to-bottom).
    pub angle_deg: f64,
    /// Ordered color stops.
    pub stops: Vec<GradientStop>,
}

/// Fill or stroke paint.
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    /// Solid RGBA color.
    Solid(Rgba8),
    /// Linear gradient.
    LinearGradient(LinearGradient),
}

/// Stroke style.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// Stroke paint.
    pub paint: Paint,
    /// Stroke width in pixels.
    pub width: f64,
}

/// Image fit mode within its target box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFit {
    /// Scale to fit inside the box while preserving aspect ratio.
    Contain,
    /// Scale to cover the entire box while preserving aspect ratio.
    Cover,
    /// Stretch to fill the box.
    Fill,
}

impl ImageFit {
    /// Parses a `fit` property string.
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cover" => Self::Cover,
            "fill" => Self::Fill,
            _ => Self::Contain,
        }
    }
}

/// Decoded RGBA8 image asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageData {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Straight RGBA8 pixel bytes.
    pub rgba: Vec<u8>,
}

/// Decodes an image from encoded bytes (PNG, JPEG, WebP).
///
/// # Errors
/// Returns [`RenderError::Unsupported`] if decoding fails.
pub fn decode_image_bytes(bytes: &[u8]) -> Result<ImageData, RenderError> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| RenderError::Unsupported(format!("image decode failed: {e}")))?;
    let rgba8 = img.to_rgba8();
    Ok(ImageData {
        width: rgba8.width(),
        height: rgba8.height(),
        rgba: rgba8.into_raw(),
    })
}

/// Loads and decodes an image file from disk.
///
/// # Errors
/// Returns [`RenderError::Unsupported`] if reading or decoding fails.
pub fn load_image_file(path: &Path) -> Result<ImageData, RenderError> {
    let bytes = std::fs::read(path).map_err(|e| {
        RenderError::Unsupported(format!("failed to read image '{}': {e}", path.display()))
    })?;
    decode_image_bytes(&bytes)
}

/// Primitive draw shape in a [`DisplayList`].
#[derive(Debug, Clone, PartialEq)]
pub enum DrawShape {
    /// Rectangle or rounded rectangle.
    Rect {
        /// Bounding box in pixels.
        rect: RectPx,
        /// Corner radius in pixels.
        corner_radius: f64,
        /// Optional fill paint.
        fill: Option<Paint>,
        /// Optional stroke style.
        stroke: Option<Stroke>,
    },
    /// Ellipse inscribed in `rect`.
    Ellipse {
        /// Bounding box in pixels.
        rect: RectPx,
        /// Optional fill paint.
        fill: Option<Paint>,
        /// Optional stroke style.
        stroke: Option<Stroke>,
    },
    /// Line segment from `(x1, y1)` to `(x2, y2)`.
    Line {
        /// Start X in pixels.
        x1: f64,
        /// Start Y in pixels.
        y1: f64,
        /// End X in pixels.
        x2: f64,
        /// End Y in pixels.
        y2: f64,
        /// Stroke style.
        stroke: Stroke,
    },
    /// Laid-out text block.
    Text {
        /// Bounding box in pixels.
        rect: RectPx,
        /// Laid-out lines and glyphs.
        layout: TextLayout,
        /// Text fill color.
        color: Rgba8,
        /// Optional highlight background color.
        highlight_color: Option<Rgba8>,
        /// Font weight.
        weight: i64,
        /// Optional selected font family/file name.
        font_name: Option<String>,
    },
    /// Decoded raster image.
    Image {
        /// Bounding box in pixels.
        rect: RectPx,
        /// Decoded image data.
        image: ImageData,
        /// Fit mode.
        fit: ImageFit,
    },
}

/// Single draw operation in z-order.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawOp {
    /// Source item ID.
    pub item_id: String,
    /// Resolved transform and opacity.
    pub transform: Transform2D,
    /// Primitive shape to draw.
    pub shape: DrawShape,
    /// Optional offscreen layer effects (shadow, blur, glow).
    pub effects: LayerEffects,
}

/// Flat, ordered list of draw operations for one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayList {
    /// Target canvas width in pixels.
    pub width: u32,
    /// Target canvas height in pixels.
    pub height: u32,
    /// Canvas background color.
    pub background: Rgba8,
    /// Ordered draw operations (back-to-front).
    pub ops: Vec<DrawOp>,
}

/// Builds a [`DisplayList`] from a [`SceneTree`] in deterministic back-to-front z-order.
///
/// # Errors
/// Returns [`PropError`] if any item's properties fail validation.
pub fn build_display_list(
    tree: &SceneTree,
    registry: &ItemRegistry,
    width: u32,
    height: u32,
    background: Rgba8,
    theme: &IndexMap<String, Rgba8>,
) -> Result<DisplayList, PropError> {
    let layout = resolve_tree_layout(tree, registry, width, height)?;
    let mut ops = Vec::new();

    for idx in tree.z_order_dfs() {
        let Some(node) = tree.node(idx) else {
            continue;
        };
        let Some(lbox) = layout.get(&node.id) else {
            continue;
        };
        let props = registry.resolve_props(node.item_type, &node.props)?;

        let effects = resolve_effects(&props, theme);
        match node.item_type {
            ItemType::Rect => {
                let fill = resolve_color(&props, "fill", theme).map(Paint::Solid);
                let stroke = resolve_stroke(&props, theme);
                let corner_radius = get_number(&props, "corner_radius", 0.0);
                ops.push(DrawOp {
                    item_id: node.id.clone(),
                    transform: lbox.transform,
                    effects,
                    shape: DrawShape::Rect {
                        rect: lbox.rect,
                        corner_radius,
                        fill,
                        stroke,
                    },
                });
            }
            ItemType::Ellipse => {
                let fill = resolve_color(&props, "fill", theme).map(Paint::Solid);
                let stroke = resolve_stroke(&props, theme);
                ops.push(DrawOp {
                    item_id: node.id.clone(),
                    transform: lbox.transform,
                    effects,
                    shape: DrawShape::Ellipse {
                        rect: lbox.rect,
                        fill,
                        stroke,
                    },
                });
            }
            ItemType::Line => {
                let stroke_color = resolve_color(&props, "stroke", theme).unwrap_or(Rgba8::WHITE);
                let stroke_width = get_number(&props, "stroke_width", 4.0);
                let x2 = match props.get("x2") {
                    Some(PropValue::Unit(u)) => lbox.transform.x + u.resolve(f64::from(width)),
                    _ => lbox.transform.x + Unit::Px(100.0).resolve(f64::from(width)),
                };
                let y2 = match props.get("y2") {
                    Some(PropValue::Unit(u)) => lbox.transform.y + u.resolve(f64::from(height)),
                    _ => lbox.transform.y,
                };
                ops.push(DrawOp {
                    item_id: node.id.clone(),
                    transform: lbox.transform,
                    effects,
                    shape: DrawShape::Line {
                        x1: lbox.transform.x,
                        y1: lbox.transform.y,
                        x2,
                        y2,
                        stroke: Stroke {
                            paint: Paint::Solid(stroke_color),
                            width: stroke_width,
                        },
                    },
                });
            }
            ItemType::Text => {
                let text = get_text(&props, "text", "");
                let size = get_number(&props, "size", 48.0);
                let weight = get_integer(&props, "weight", 400);
                let letter_spacing = get_number(&props, "letter_spacing", 0.0);
                let line_height = get_number(&props, "line_height", 1.2);
                let align = TextAlign::parse(&get_text(&props, "align", "center"));
                let auto_fit = get_bool(&props, "auto_fit", false);
                let min_size = get_number(&props, "min_size", 16.0);
                let max_size = get_number(&props, "max_size", 120.0);
                let hl_start = get_integer(&props, "highlight_start", 0).max(0) as usize;
                let hl_end = get_integer(&props, "highlight_end", 0).max(0) as usize;
                let highlight = if hl_end > hl_start {
                    Some(HighlightRange {
                        start: hl_start,
                        end: hl_end,
                    })
                } else {
                    None
                };
                let style = TextStyle {
                    size,
                    weight,
                    letter_spacing,
                    line_height,
                    align,
                    max_width: lbox.rect.width,
                    max_height: lbox.rect.height,
                    auto_fit,
                    min_size,
                    max_size,
                    highlight,
                };
                let font_name = get_text(&props, "font", "");
                let font_opt = if font_name.trim().is_empty() {
                    None
                } else {
                    Some(font_name.clone())
                };
                let ttf = font_opt
                    .as_deref()
                    .and_then(|name| crate::fonts::resolve_font(name, weight));
                let layout = if let Some(ref f) = ttf {
                    let metrics = crate::fonts::TrueTypeFontMetrics {
                        font: std::sync::Arc::clone(f),
                    };
                    layout_text(&text, &style, &metrics)
                } else {
                    layout_text(&text, &style, &BuiltinFont)
                };
                let color = resolve_color(&props, "fill", theme).unwrap_or(Rgba8::WHITE);
                let highlight_color = resolve_color(&props, "highlight_color", theme);
                ops.push(DrawOp {
                    item_id: node.id.clone(),
                    transform: lbox.transform,
                    effects,
                    shape: DrawShape::Text {
                        rect: lbox.rect,
                        layout,
                        color,
                        highlight_color,
                        weight,
                        font_name: font_opt,
                    },
                });
            }
            ItemType::Image => {
                let src = get_text(&props, "src", "");
                if !src.is_empty() {
                    if let Ok(image) = load_image_file(Path::new(&src)) {
                        let fit = ImageFit::parse(&get_text(&props, "fit", "contain"));
                        ops.push(DrawOp {
                            item_id: node.id.clone(),
                            transform: lbox.transform,
                            effects,
                            shape: DrawShape::Image {
                                rect: lbox.rect,
                                image,
                                fit,
                            },
                        });
                    }
                }
            }
            ItemType::Svg => {
                let src = get_text(&props, "src", "");
                let svg_xml = if src.trim_start().starts_with('<') {
                    Some(src)
                } else if !src.is_empty() {
                    std::fs::read_to_string(Path::new(&src)).ok()
                } else {
                    None
                };
                if let Some(xml) = svg_xml {
                    if let Ok(svg_ops) = parse_svg_to_ops(&xml, &node.id, lbox.rect, lbox.transform)
                    {
                        ops.extend(svg_ops);
                    }
                }
            }
            ItemType::Group => {}
            ItemType::Chart => {
                let chart_type = get_text(&props, "chart_type", "bar");
                let data = resolve_chart_data(&props);
                let fill = resolve_color(&props, "fill", theme).unwrap_or(Rgba8::WHITE);
                let label_color =
                    resolve_color(&props, "label_color", theme).unwrap_or(Rgba8::WHITE);
                let label_size = get_number(&props, "label_size", 22.0);
                let bar_gap = get_number(&props, "bar_gap", 16.0);
                let progress = get_number(&props, "progress", 1.0);
                ops.extend(lower_chart_ops(
                    &node.id,
                    &chart_type,
                    &data,
                    lbox.rect,
                    lbox.transform,
                    fill,
                    label_color,
                    label_size,
                    bar_gap,
                    progress,
                    &effects,
                ));
            }
            ItemType::Map => {
                let geojson = get_text(&props, "geojson", "");
                let svg_src = get_text(&props, "svg_src", "");
                let highlight = get_text(&props, "highlight", "");
                let fill = resolve_color(&props, "fill", theme).unwrap_or(Rgba8::WHITE);
                let highlight_fill =
                    resolve_color(&props, "highlight_fill", theme).unwrap_or(Rgba8::WHITE);
                let stroke = resolve_color(&props, "stroke", theme).unwrap_or(Rgba8::WHITE);
                let zoom = get_number(&props, "zoom", 1.0);
                let pan_x = get_number(&props, "pan_x", 0.0);
                let pan_y = get_number(&props, "pan_y", 0.0);
                let show_labels = get_bool(&props, "labels", true);
                if !geojson.trim().is_empty() {
                    ops.extend(parse_geojson_to_ops(
                        &geojson,
                        &node.id,
                        lbox.rect,
                        lbox.transform,
                        &highlight,
                        fill,
                        highlight_fill,
                        stroke,
                        zoom,
                        pan_x,
                        pan_y,
                        show_labels,
                    ));
                } else if !svg_src.trim().is_empty() {
                    if let Ok(xml) = std::fs::read_to_string(Path::new(&svg_src)) {
                        if let Ok(svg_ops) =
                            parse_svg_to_ops(&xml, &node.id, lbox.rect, lbox.transform)
                        {
                            ops.extend(svg_ops);
                        }
                    }
                }
            }
            ItemType::Video => {
                let src = get_text(&props, "src", "");
                let trim_start = get_number(&props, "trim_start", 0.0);
                let trim_end = get_number(&props, "trim_end", 0.0);
                let speed = get_number(&props, "speed", 1.0);
                let local_time = get_number(&props, "time", 0.0);
                let source_time = crate::video::compute_video_source_time(
                    local_time, trim_start, trim_end, speed,
                );
                let w = lbox.rect.width.round().max(1.0) as u32;
                let h = lbox.rect.height.round().max(1.0) as u32;
                if !src.is_empty() {
                    if let Ok(rgba) =
                        crate::video::decode_video_frame_ffmpeg(Path::new(&src), source_time, w, h)
                    {
                        let fit = ImageFit::parse(&get_text(&props, "fit", "contain"));
                        ops.push(DrawOp {
                            item_id: node.id.clone(),
                            transform: lbox.transform,
                            effects,
                            shape: DrawShape::Image {
                                rect: lbox.rect,
                                image: ImageData {
                                    width: w,
                                    height: h,
                                    rgba,
                                },
                                fit,
                            },
                        });
                    }
                }
            }
        }
    }

    Ok(DisplayList {
        width,
        height,
        background,
        ops,
    })
}

fn resolve_effects(
    props: &IndexMap<String, PropValue>,
    theme: &IndexMap<String, Rgba8>,
) -> LayerEffects {
    let blur_radius = get_number(props, "blur", 0.0).max(0.0);
    let shadow_blur = get_number(props, "shadow_blur", 0.0).max(0.0);
    let shadow_x = get_number(props, "shadow_x", 0.0);
    let shadow_y = get_number(props, "shadow_y", 0.0);
    let shadow = if shadow_blur > 0.0 || shadow_x != 0.0 || shadow_y != 0.0 {
        resolve_color(props, "shadow_color", theme).map(|color| ShadowSpec {
            offset_x: shadow_x,
            offset_y: shadow_y,
            blur: shadow_blur,
            color,
        })
    } else {
        None
    };

    let glow_blur = get_number(props, "glow_blur", 0.0).max(0.0);
    let glow = if glow_blur > 0.0 {
        resolve_color(props, "glow_color", theme).map(|color| GlowSpec {
            blur: glow_blur,
            color,
        })
    } else {
        None
    };

    LayerEffects {
        blur_radius,
        shadow,
        glow,
    }
}

fn resolve_color(
    props: &IndexMap<String, PropValue>,
    key: &str,
    theme: &IndexMap<String, Rgba8>,
) -> Option<Rgba8> {
    match props.get(key) {
        Some(PropValue::Color(c)) => {
            let rgba = Rgba8::from_color(c, theme);
            if rgba.a == 0 {
                None
            } else {
                Some(rgba)
            }
        }
        _ => None,
    }
}

fn resolve_stroke(
    props: &IndexMap<String, PropValue>,
    theme: &IndexMap<String, Rgba8>,
) -> Option<Stroke> {
    let width = get_number(props, "stroke_width", 0.0);
    if width <= 0.0 {
        return None;
    }
    let color = resolve_color(props, "stroke", theme)?;
    Some(Stroke {
        paint: Paint::Solid(color),
        width,
    })
}

fn get_number(props: &IndexMap<String, PropValue>, key: &str, default: f64) -> f64 {
    match props.get(key) {
        Some(PropValue::Number(n)) => *n,
        _ => default,
    }
}

fn get_integer(props: &IndexMap<String, PropValue>, key: &str, default: i64) -> i64 {
    match props.get(key) {
        Some(PropValue::Integer(i)) => *i,
        _ => default,
    }
}

fn get_text(props: &IndexMap<String, PropValue>, key: &str, default: &str) -> String {
    match props.get(key) {
        Some(PropValue::Text(s)) => s.clone(),
        _ => default.to_owned(),
    }
}

fn get_bool(props: &IndexMap<String, PropValue>, key: &str, default: bool) -> bool {
    match props.get(key) {
        Some(PropValue::Bool(b)) => *b,
        _ => default,
    }
}
