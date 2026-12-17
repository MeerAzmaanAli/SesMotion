//! Flat display list of draw operations built from a resolved scene tree.

use crate::charts::{lower_chart_ops, resolve_chart_data};
use crate::effects::{GlowSpec, LayerEffects, ShadowSpec};
use crate::map::parse_geojson_to_ops;
use crate::renderer::RenderError;
use crate::svg::parse_svg_to_ops;
use indexmap::IndexMap;
use sesmotion_anim::CompiledPath;
use sesmotion_core::{
    Color, ItemRegistry, ItemType, PathAsset, PropError, PropValue, SceneTree, Unit,
};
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

/// Radial gradient paint (normalized to target bounding box `0..1`).
#[derive(Debug, Clone, PartialEq)]
pub struct RadialGradient {
    /// Normalized center X (`0.5` = center).
    pub cx: f64,
    /// Normalized center Y (`0.5` = center).
    pub cy: f64,
    /// Normalized radius (`0.5` = half width/height).
    pub r: f64,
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
    /// Radial gradient.
    RadialGradient(RadialGradient),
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
    /// Arbitrary closed polygon or open/closed multi-subpath polyline (`P30-T1`..`T3`).
    Polygon {
        /// Subpaths of `[x, y]` vertices in canvas pixels.
        subpaths: Vec<Vec<[f64; 2]>>,
        /// Whether subpaths are closed.
        closed: bool,
        /// Whether to use even-odd fill rule (`true`) or nonzero winding (`false`).
        even_odd: bool,
        /// Optional fill paint.
        fill: Option<Paint>,
        /// Optional stroke style.
        stroke: Option<Stroke>,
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
    /// Offscreen-composited group subtree with optional clip rectangle (`P45`).
    Group {
        /// Child draw operations rendered into the group's offscreen buffer.
        ops: Vec<DrawOp>,
        /// Optional clip rectangle in canvas pixels.
        clip_rect: Option<RectPx>,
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
    let empty_paths = IndexMap::new();
    build_display_list_with_paths(
        tree,
        registry,
        width,
        height,
        background,
        theme,
        &empty_paths,
    )
}

/// Builds a [`DisplayList`] from a [`SceneTree`] with access to project [`PathAsset`]s (`P20-T4`).
///
/// # Errors
/// Returns [`PropError`] if any item's properties fail validation.
pub fn build_display_list_with_paths(
    tree: &SceneTree,
    registry: &ItemRegistry,
    width: u32,
    height: u32,
    background: Rgba8,
    theme: &IndexMap<String, Rgba8>,
    paths: &IndexMap<String, PathAsset>,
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

        let mut effects = resolve_effects(&props, theme);
        let mask_path_name = get_text(&props, "mask_path", "");
        if !mask_path_name.is_empty() {
            if let Some(asset) = paths.get(&mask_path_name) {
                if let Ok(compiled) = CompiledPath::compile(asset) {
                    effects.mask_polygon = Some(compiled.sample_evenly(64));
                }
            }
        }
        match node.item_type {
            ItemType::Rect => {
                let fill = resolve_fill_paint(&props, theme);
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
                let fill = resolve_fill_paint(&props, theme);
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
                let path_name = get_text(&props, "path", "");
                let trim_start = get_number(&props, "trim_start", 0.0).clamp(0.0, 1.0);
                let trim_end = get_number(&props, "trim_end", 1.0).clamp(0.0, 1.0);
                let stroke = Stroke {
                    paint: Paint::Solid(stroke_color),
                    width: stroke_width,
                };

                if !path_name.is_empty() {
                    if let Some(asset) = paths.get(&path_name) {
                        if let Ok(compiled) = CompiledPath::compile(asset) {
                            if trim_end > trim_start + 1e-4 {
                                const STEPS: usize = 48;
                                let mut prev = compiled.sample_by_arc_length(trim_start);
                                for s in 1..=STEPS {
                                    let u = trim_start
                                        + (trim_end - trim_start) * ((s as f64) / (STEPS as f64));
                                    let cur = compiled.sample_by_arc_length(u);
                                    ops.push(DrawOp {
                                        item_id: node.id.clone(),
                                        transform: lbox.transform,
                                        effects: effects.clone(),
                                        shape: DrawShape::Line {
                                            x1: prev.0,
                                            y1: prev.1,
                                            x2: cur.0,
                                            y2: cur.1,
                                            stroke: stroke.clone(),
                                        },
                                    });
                                    prev = cur;
                                }
                            }
                            continue;
                        }
                    }
                }

                let pts_str = get_text(&props, "points", "");
                if !pts_str.trim().is_empty() {
                    let pts: Vec<[f64; 2]> = pts_str
                        .split_whitespace()
                        .filter_map(|tok| {
                            let (xs, ys) = tok.split_once(',')?;
                            Some([xs.trim().parse().ok()?, ys.trim().parse().ok()?])
                        })
                        .collect();
                    if pts.len() >= 2 {
                        ops.push(DrawOp {
                            item_id: node.id.clone(),
                            transform: lbox.transform,
                            effects,
                            shape: DrawShape::Polygon {
                                subpaths: vec![pts],
                                closed: false,
                                even_odd: false,
                                fill: None,
                                stroke: Some(stroke),
                            },
                        });
                        continue;
                    }
                }

                let raw_x2 = match props.get("x2") {
                    Some(PropValue::Unit(u)) => lbox.transform.x + u.resolve(f64::from(width)),
                    _ => lbox.transform.x + Unit::Px(100.0).resolve(f64::from(width)),
                };
                let raw_y2 = match props.get("y2") {
                    Some(PropValue::Unit(u)) => lbox.transform.y + u.resolve(f64::from(height)),
                    _ => lbox.transform.y,
                };
                if trim_end > trim_start + 1e-4 {
                    let x1 = lbox.transform.x + (raw_x2 - lbox.transform.x) * trim_start;
                    let y1 = lbox.transform.y + (raw_y2 - lbox.transform.y) * trim_start;
                    let x2 = lbox.transform.x + (raw_x2 - lbox.transform.x) * trim_end;
                    let y2 = lbox.transform.y + (raw_y2 - lbox.transform.y) * trim_end;
                    ops.push(DrawOp {
                        item_id: node.id.clone(),
                        transform: lbox.transform,
                        effects,
                        shape: DrawShape::Line {
                            x1,
                            y1,
                            x2,
                            y2,
                            stroke,
                        },
                    });
                }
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
                let text_path_name = get_text(&props, "path", "");
                let path_offset = get_number(&props, "path_offset", 0.0);
                if !text_path_name.is_empty() {
                    if let Some(asset) = paths.get(&text_path_name) {
                        if let Ok(compiled) = CompiledPath::compile(asset) {
                            let total_len = compiled.length().max(1.0);
                            let mut glyph_idx = 0usize;
                            for line in &layout.lines {
                                for g in &line.glyphs {
                                    let u = ((path_offset + g.x + g.advance * 0.5) / total_len)
                                        .clamp(0.0, 1.0);
                                    let ((px, py), (tx, ty)) = compiled.sample_with_tangent(u);
                                    let mut ch_transform = lbox.transform;
                                    ch_transform.x = px;
                                    ch_transform.y = py;
                                    ch_transform.rotation_deg =
                                        lbox.transform.rotation_deg + ty.atan2(tx).to_degrees();
                                    let single_style = TextStyle {
                                        size,
                                        weight,
                                        letter_spacing: 0.0,
                                        line_height,
                                        align: TextAlign::Center,
                                        max_width: g.advance.max(size),
                                        max_height: size * line_height,
                                        auto_fit: false,
                                        min_size: size,
                                        max_size: size,
                                        highlight: None,
                                    };
                                    let ch_str = g.ch.to_string();
                                    let ch_layout = if let Some(ref f) = ttf {
                                        let metrics = crate::fonts::TrueTypeFontMetrics {
                                            font: std::sync::Arc::clone(f),
                                        };
                                        layout_text(&ch_str, &single_style, &metrics)
                                    } else {
                                        layout_text(&ch_str, &single_style, &BuiltinFont)
                                    };
                                    let ch_rect = RectPx {
                                        x: px - g.advance * 0.5,
                                        y: py - size * 0.5,
                                        width: g.advance.max(size),
                                        height: size * line_height,
                                    };
                                    ops.push(DrawOp {
                                        item_id: format!("{}_g{}", node.id, glyph_idx),
                                        transform: ch_transform,
                                        effects: effects.clone(),
                                        shape: DrawShape::Text {
                                            rect: ch_rect,
                                            layout: ch_layout,
                                            color,
                                            highlight_color,
                                            weight,
                                            font_name: font_opt.clone(),
                                        },
                                    });
                                    glyph_idx += 1;
                                }
                            }
                            continue;
                        }
                    }
                }
                let mut text_rect = lbox.rect;
                let mut text_layout = layout;
                if !node.props.contains_key("width") && !node.props.contains_key("anchor") {
                    let tw = text_layout.total_width.max(1.0);
                    match align {
                        TextAlign::Left => {
                            text_rect.x = lbox.transform.x;
                            text_rect.width = tw;
                            for ln in &mut text_layout.lines {
                                for g in &mut ln.glyphs {
                                    g.x -= ln.x_offset;
                                }
                                ln.x_offset = 0.0;
                            }
                        }
                        TextAlign::Right => {
                            text_rect.x = lbox.transform.x - tw;
                            text_rect.width = tw;
                            for ln in &mut text_layout.lines {
                                let new_off = tw - ln.width;
                                let delta = new_off - ln.x_offset;
                                for g in &mut ln.glyphs {
                                    g.x += delta;
                                }
                                ln.x_offset = new_off;
                            }
                        }
                        TextAlign::Center => {}
                    }
                }
                ops.push(DrawOp {
                    item_id: node.id.clone(),
                    transform: lbox.transform,
                    effects,
                    shape: DrawShape::Text {
                        rect: text_rect,
                        layout: text_layout,
                        color,
                        highlight_color,
                        weight,
                        font_name: font_opt,
                    },
                });
            }
            ItemType::Path => {
                let pts_str = get_text(&props, "points", "");
                let pts: Vec<[f64; 2]> = pts_str
                    .split_whitespace()
                    .filter_map(|tok| {
                        let (xs, ys) = tok.split_once(',')?;
                        Some([xs.trim().parse().ok()?, ys.trim().parse().ok()?])
                    })
                    .collect();
                if pts.len() >= 2 {
                    let closed = get_bool(&props, "closed", true);
                    let fill = resolve_fill_paint(&props, theme);
                    let stroke = resolve_stroke(&props, theme);
                    ops.push(DrawOp {
                        item_id: node.id.clone(),
                        transform: lbox.transform,
                        effects,
                        shape: DrawShape::Polygon {
                            subpaths: vec![pts],
                            closed,
                            even_odd: false,
                            fill,
                            stroke,
                        },
                    });
                }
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
                    if let Ok(mut svg_ops) =
                        parse_svg_to_ops(&xml, &node.id, lbox.rect, lbox.transform)
                    {
                        for sop in &mut svg_ops {
                            if sop.effects.blur_radius == 0.0 {
                                sop.effects.blur_radius = effects.blur_radius;
                            }
                            if sop.effects.shadow.is_none() {
                                sop.effects.shadow = effects.shadow;
                            }
                            if sop.effects.glow.is_none() {
                                sop.effects.glow = effects.glow;
                            }
                            if sop.effects.mask_polygon.is_none() {
                                sop.effects.mask_polygon = effects.mask_polygon.clone();
                            }
                            if sop.effects.blend_mode == crate::effects::BlendMode::Normal {
                                sop.effects.blend_mode = effects.blend_mode;
                            }
                        }
                        ops.extend(svg_ops);
                    }
                }
            }
            ItemType::Group => {
                let p_count = get_number(&props, "particle_count", 0.0) as usize;
                if p_count > 0 {
                    let lifetime_s = get_number(&props, "particle_lifetime", 2.0) as f32;
                    let emitter = crate::custom_effects::ParticleEmitter {
                        kind: crate::custom_effects::ParticleEmitterKind::Shape {
                            radius: (lbox.rect.width.min(lbox.rect.height) * 0.5) as f32,
                        },
                        origin: [lbox.transform.x as f32, lbox.transform.y as f32],
                        count: p_count,
                        lifetime_s,
                        gravity: [0.0, get_number(&props, "particle_gravity", 0.0) as f32],
                    };
                    let raw_t_s = get_number(&props, "particle_time", 0.5) as f32;
                    let particle_loop = get_bool(&props, "particle_loop", false);
                    let t_s = if particle_loop && lifetime_s > 0.0 {
                        raw_t_s.rem_euclid(lifetime_s)
                    } else {
                        raw_t_s
                    };
                    let cycle = if particle_loop && lifetime_s > 0.0 {
                        (raw_t_s / lifetime_s).floor().max(0.0) as u64
                    } else {
                        0
                    };
                    let seed = node
                        .id
                        .bytes()
                        .fold(0x9E37_79B9_7F4A_7C15_u64, |acc, b| {
                            acc.wrapping_mul(31).wrapping_add(u64::from(b))
                        })
                        .wrapping_add(cycle.wrapping_mul(0x517C_C1B7_2722_0A95));
                    let p_color = resolve_color(&props, "fill", theme).unwrap_or(Rgba8::WHITE);
                    let p_radius = get_number(&props, "particle_size", 6.0);
                    for (idx, p) in crate::custom_effects::simulate_particles(&emitter, t_s, seed)
                        .into_iter()
                        .enumerate()
                    {
                        let alpha = (1.0 - p.age).clamp(0.0, 1.0);
                        let r = p_radius;
                        ops.push(DrawOp {
                            item_id: format!("{}_p{idx}", node.id),
                            transform: Transform2D {
                                x: f64::from(p.pos[0]),
                                y: f64::from(p.pos[1]),
                                rotation_deg: 0.0,
                                scale: 1.0,
                                opacity: lbox.transform.opacity * f64::from(alpha),
                            },
                            effects: LayerEffects::default(),
                            shape: DrawShape::Ellipse {
                                rect: RectPx {
                                    x: f64::from(p.pos[0]) - r,
                                    y: f64::from(p.pos[1]) - r,
                                    width: r * 2.0,
                                    height: r * 2.0,
                                },
                                fill: Some(Paint::Solid(p_color)),
                                stroke: None,
                            },
                        });
                    }
                }
            }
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
                    let mut map_ops = parse_geojson_to_ops(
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
                    );
                    for mop in &mut map_ops {
                        mop.effects = effects.clone();
                    }
                    ops.extend(map_ops);
                } else if !svg_src.trim().is_empty() {
                    if let Ok(xml) = std::fs::read_to_string(Path::new(&svg_src)) {
                        if let Ok(mut svg_ops) =
                            parse_svg_to_ops(&xml, &node.id, lbox.rect, lbox.transform)
                        {
                            for sop in &mut svg_ops {
                                sop.effects = effects.clone();
                            }
                            ops.extend(svg_ops);
                        }
                    }
                }
            }
            ItemType::Precomp => {}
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

    let mut expanded_ops = Vec::with_capacity(ops.len());
    let mut op_idx = 0;
    while op_idx < ops.len() {
        let owner_idx = find_repeat_owner(tree, &ops[op_idx].item_id);
        let Some(owner_node_idx) = owner_idx else {
            expanded_ops.push(ops[op_idx].clone());
            op_idx += 1;
            continue;
        };
        let Some(owner_node) = tree.node(owner_node_idx) else {
            expanded_ops.push(ops[op_idx].clone());
            op_idx += 1;
            continue;
        };
        let repeat_count = owner_node
            .props
            .get("repeat_count")
            .and_then(|v| v.as_f64().or_else(|| v.as_u64().map(|u| u as f64)))
            .unwrap_or(0.0)
            .max(0.0)
            .round() as usize;
        let cols = owner_node
            .props
            .get("repeat_cols")
            .and_then(|v| v.as_f64().or_else(|| v.as_u64().map(|u| u as f64)))
            .unwrap_or(10.0)
            .max(1.0)
            .round() as usize;
        let sx = owner_node
            .props
            .get("repeat_spacing_x")
            .and_then(|v| v.as_f64())
            .unwrap_or(40.0);
        let sy = owner_node
            .props
            .get("repeat_spacing_y")
            .and_then(|v| v.as_f64())
            .unwrap_or(40.0);
        let hl_idx = owner_node
            .props
            .get("repeat_highlight_idx")
            .and_then(|v| v.as_f64().map(|f| f.round() as i64).or_else(|| v.as_i64()))
            .unwrap_or(-1);
        let hl_color = owner_node
            .props
            .get("repeat_highlight_color")
            .and_then(|v| Color::parse("repeat_highlight_color", v).ok())
            .map(|c| Rgba8::from_color(&c, theme));

        let start = op_idx;
        while op_idx < ops.len()
            && find_repeat_owner(tree, &ops[op_idx].item_id) == Some(owner_node_idx)
        {
            op_idx += 1;
        }
        let group_slice = &ops[start..op_idx];

        if repeat_count <= 1 {
            expanded_ops.extend_from_slice(group_slice);
            continue;
        }

        let rot_rad = group_slice
            .first()
            .map_or(0.0, |o| o.transform.rotation_deg)
            .to_radians();
        let (sin_r, cos_r) = rot_rad.sin_cos();
        for i in 0..repeat_count {
            let raw_dx = (i % cols) as f64 * sx;
            let raw_dy = (i / cols) as f64 * sy;
            let dx = raw_dx * cos_r - raw_dy * sin_r;
            let dy = raw_dx * sin_r + raw_dy * cos_r;
            for src_op in group_slice {
                let mut inst = src_op.clone();
                inst.item_id = format!("{}_inst_{i}", src_op.item_id);
                inst.transform.x += dx;
                inst.transform.y += dy;
                match &mut inst.shape {
                    DrawShape::Rect { rect, .. }
                    | DrawShape::Ellipse { rect, .. }
                    | DrawShape::Text { rect, .. }
                    | DrawShape::Image { rect, .. } => {
                        rect.x += dx;
                        rect.y += dy;
                    }
                    DrawShape::Line { x1, y1, x2, y2, .. } => {
                        *x1 += dx;
                        *y1 += dy;
                        *x2 += dx;
                        *y2 += dy;
                    }
                    DrawShape::Polygon { subpaths, .. } => {
                        for sp in subpaths {
                            for pt in sp {
                                pt[0] += dx;
                                pt[1] += dy;
                            }
                        }
                    }
                    DrawShape::Group { .. } => {}
                }
                if i as i64 == hl_idx {
                    if let Some(hc) = hl_color {
                        match &mut inst.shape {
                            DrawShape::Rect { fill, .. }
                            | DrawShape::Ellipse { fill, .. }
                            | DrawShape::Polygon { fill, .. } => {
                                *fill = Some(Paint::Solid(hc));
                            }
                            _ => {}
                        }
                    }
                }
                expanded_ops.push(inst);
            }
        }
    }

    let mut final_ops = expanded_ops;
    for idx in tree.z_order_dfs().into_iter().rev() {
        let Some(node) = tree.node(idx) else {
            continue;
        };
        if node.item_type != ItemType::Group {
            continue;
        }
        let Ok(props) = registry.resolve_props(node.item_type, &node.props) else {
            continue;
        };
        let clip = get_bool(&props, "clip", false);
        let mut effects = resolve_effects(&props, theme);
        let mask_path_name = get_text(&props, "mask_path", "");
        if !mask_path_name.is_empty() {
            if let Some(asset) = paths.get(&mask_path_name) {
                if let Ok(compiled) = CompiledPath::compile(asset) {
                    effects.mask_polygon = Some(compiled.sample_evenly(64));
                }
            }
        }
        if !clip && effects.is_empty() {
            continue;
        }
        let Some(lbox) = layout.get(&node.id) else {
            continue;
        };
        let clip_rect = if clip { Some(lbox.rect) } else { None };
        let mut first_pos = None;
        let mut child_ops = Vec::new();
        let mut remaining = Vec::with_capacity(final_ops.len());
        for op in final_ops {
            if is_descendant_of(tree, &op.item_id, idx) {
                if first_pos.is_none() {
                    first_pos = Some(remaining.len());
                }
                child_ops.push(op);
            } else {
                remaining.push(op);
            }
        }
        if !child_ops.is_empty() {
            let insert_at = first_pos.unwrap_or(remaining.len());
            remaining.insert(
                insert_at,
                DrawOp {
                    item_id: node.id.clone(),
                    transform: Transform2D {
                        x: 0.0,
                        y: 0.0,
                        rotation_deg: 0.0,
                        scale: 1.0,
                        opacity: 1.0,
                    },
                    effects,
                    shape: DrawShape::Group {
                        ops: child_ops,
                        clip_rect,
                    },
                },
            );
        }
        final_ops = remaining;
    }

    Ok(DisplayList {
        width,
        height,
        background,
        ops: final_ops,
    })
}

fn is_descendant_of(
    tree: &SceneTree,
    item_id: &str,
    ancestor_idx: sesmotion_core::ItemIndex,
) -> bool {
    let base_id = item_id.split("_inst_").next().unwrap_or(item_id);
    let mut cur = tree.get(base_id);
    while let Some(idx) = cur {
        if idx == ancestor_idx {
            return true;
        }
        cur = tree.node(idx).and_then(|n| n.parent);
    }
    false
}

fn find_repeat_owner(tree: &SceneTree, item_id: &str) -> Option<sesmotion_core::ItemIndex> {
    let mut cur = tree.get(item_id);
    while let Some(idx) = cur {
        let node = tree.node(idx)?;
        let count = node
            .props
            .get("repeat_count")
            .and_then(|v| v.as_f64().or_else(|| v.as_u64().map(|u| u as f64)))
            .unwrap_or(0.0);
        if count > 1.0 {
            return Some(idx);
        }
        cur = node.parent;
    }
    None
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

    let blend_mode = props
        .get("blend_mode")
        .and_then(|v| match v {
            PropValue::Text(s) => Some(crate::effects::BlendMode::parse(s)),
            _ => None,
        })
        .unwrap_or_default();
    LayerEffects {
        blur_radius,
        shadow,
        glow,
        mask_polygon: None,
        blend_mode,
        skew_x: get_number(props, "skew_x", 0.0),
        skew_y: get_number(props, "skew_y", 0.0),
        bend_amount: get_number(props, "bend_amount", 0.0),
        bend_angle: get_number(props, "bend_angle", 0.0),
        bend_s: get_number(props, "bend_s", 0.0),
        grain_amount: get_number(props, "grain_amount", 0.0).clamp(0.0, 1.0),
        grain_scale: get_number(props, "grain_scale", 1.0).max(1.0),
        grain_seed: get_integer(props, "grain_seed", 0) as u64,
    }
}

fn resolve_fill_paint(
    props: &IndexMap<String, PropValue>,
    theme: &IndexMap<String, Rgba8>,
) -> Option<Paint> {
    if let (Some(from), Some(to)) = (
        resolve_color(props, "gradient_from", theme),
        resolve_color(props, "gradient_to", theme),
    ) {
        let angle_deg = get_number(props, "gradient_angle", 90.0);
        return Some(Paint::LinearGradient(LinearGradient {
            angle_deg,
            stops: vec![
                GradientStop {
                    offset: 0.0,
                    color: from,
                },
                GradientStop {
                    offset: 1.0,
                    color: to,
                },
            ],
        }));
    }
    resolve_color(props, "fill", theme).map(Paint::Solid)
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
