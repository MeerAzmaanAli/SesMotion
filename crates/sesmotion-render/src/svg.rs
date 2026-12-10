//! Lightweight SVG subset parser lowering basic SVG shapes into [`DrawOp`]s.

use crate::display_list::{DrawOp, DrawShape, Paint, Rgba8, Stroke};
use crate::effects::LayerEffects;
use crate::renderer::RenderError;
use sesmotion_core::Color;
use sesmotion_layout::{RectPx, Transform2D};

/// Parses an SVG XML string and lowers supported primitives into [`DrawOp`]s mapped to `target`.
///
/// # Errors
/// Returns [`RenderError::Unsupported`] if `<svg` is missing or malformed.
pub fn parse_svg_to_ops(
    svg_xml: &str,
    item_id: &str,
    target: RectPx,
    transform: Transform2D,
) -> Result<Vec<DrawOp>, RenderError> {
    if !svg_xml.contains("<svg") {
        return Err(RenderError::Unsupported(
            "missing <svg> root element".to_owned(),
        ));
    }

    let (vb_x, vb_y, vb_w, vb_h) =
        parse_viewbox(svg_xml).unwrap_or((0.0, 0.0, target.width, target.height));
    let sx = if vb_w > 0.0 { target.width / vb_w } else { 1.0 };
    let sy = if vb_h > 0.0 {
        target.height / vb_h
    } else {
        1.0
    };

    let mut ops = Vec::new();
    let mut rest = svg_xml;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else {
            break;
        };
        let tag = after[..end].trim();
        rest = &after[end + 1..];

        if tag.starts_with('/')
            || tag.starts_with('?')
            || tag.starts_with('!')
            || tag.starts_with("svg")
        {
            continue;
        }

        if let Some(attrs) = tag.strip_prefix("rect") {
            let x = attr_f64(attrs, "x").unwrap_or(0.0);
            let y = attr_f64(attrs, "y").unwrap_or(0.0);
            let w = attr_f64(attrs, "width").unwrap_or(0.0);
            let h = attr_f64(attrs, "height").unwrap_or(0.0);
            let rx = attr_f64(attrs, "rx").unwrap_or(0.0) * sx.min(sy);
            let fill = parse_fill(attrs);
            let stroke = parse_stroke(attrs, sx.min(sy));
            ops.push(DrawOp {
                item_id: item_id.to_owned(),
                transform,
                effects: LayerEffects::default(),
                shape: DrawShape::Rect {
                    rect: RectPx {
                        x: target.x + (x - vb_x) * sx,
                        y: target.y + (y - vb_y) * sy,
                        width: w * sx,
                        height: h * sy,
                    },
                    corner_radius: rx,
                    fill,
                    stroke,
                },
            });
        } else if let Some(attrs) = tag.strip_prefix("circle") {
            let cx = attr_f64(attrs, "cx").unwrap_or(0.0);
            let cy = attr_f64(attrs, "cy").unwrap_or(0.0);
            let r = attr_f64(attrs, "r").unwrap_or(0.0);
            let fill = parse_fill(attrs);
            let stroke = parse_stroke(attrs, sx.min(sy));
            ops.push(DrawOp {
                item_id: item_id.to_owned(),
                transform,
                effects: LayerEffects::default(),
                shape: DrawShape::Ellipse {
                    rect: RectPx {
                        x: target.x + (cx - r - vb_x) * sx,
                        y: target.y + (cy - r - vb_y) * sy,
                        width: (r * 2.0) * sx,
                        height: (r * 2.0) * sy,
                    },
                    fill,
                    stroke,
                },
            });
        } else if let Some(attrs) = tag.strip_prefix("ellipse") {
            let cx = attr_f64(attrs, "cx").unwrap_or(0.0);
            let cy = attr_f64(attrs, "cy").unwrap_or(0.0);
            let rx = attr_f64(attrs, "rx").unwrap_or(0.0);
            let ry = attr_f64(attrs, "ry").unwrap_or(0.0);
            let fill = parse_fill(attrs);
            let stroke = parse_stroke(attrs, sx.min(sy));
            ops.push(DrawOp {
                item_id: item_id.to_owned(),
                transform,
                effects: LayerEffects::default(),
                shape: DrawShape::Ellipse {
                    rect: RectPx {
                        x: target.x + (cx - rx - vb_x) * sx,
                        y: target.y + (cy - ry - vb_y) * sy,
                        width: (rx * 2.0) * sx,
                        height: (ry * 2.0) * sy,
                    },
                    fill,
                    stroke,
                },
            });
        } else if let Some(attrs) = tag.strip_prefix("line") {
            let x1 = attr_f64(attrs, "x1").unwrap_or(0.0);
            let y1 = attr_f64(attrs, "y1").unwrap_or(0.0);
            let x2 = attr_f64(attrs, "x2").unwrap_or(0.0);
            let y2 = attr_f64(attrs, "y2").unwrap_or(0.0);
            let stroke = parse_stroke(attrs, sx.min(sy)).unwrap_or(Stroke {
                paint: Paint::Solid(Rgba8::WHITE),
                width: 2.0 * sx.min(sy),
            });
            ops.push(DrawOp {
                item_id: item_id.to_owned(),
                transform,
                effects: LayerEffects::default(),
                shape: DrawShape::Line {
                    x1: target.x + (x1 - vb_x) * sx,
                    y1: target.y + (y1 - vb_y) * sy,
                    x2: target.x + (x2 - vb_x) * sx,
                    y2: target.y + (y2 - vb_y) * sy,
                    stroke,
                },
            });
        }
    }

    Ok(ops)
}

fn parse_viewbox(svg_xml: &str) -> Option<(f64, f64, f64, f64)> {
    let raw = attr_str(svg_xml, "viewBox")?;
    let nums: Vec<f64> = raw
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    if nums.len() == 4 {
        Some((nums[0], nums[1], nums[2], nums[3]))
    } else {
        None
    }
}

fn attr_str<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let pos = tag.find(&needle)?;
    let rest = &tag[pos + needle.len()..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn attr_f64(tag: &str, name: &str) -> Option<f64> {
    attr_str(tag, name)?
        .trim()
        .strip_suffix("px")
        .unwrap_or_else(|| attr_str(tag, name).unwrap_or(""))
        .trim()
        .parse::<f64>()
        .ok()
}

fn parse_fill(attrs: &str) -> Option<Paint> {
    match attr_str(attrs, "fill") {
        Some("none") => None,
        Some(val) => parse_svg_color(val).map(Paint::Solid),
        None => Some(Paint::Solid(Rgba8::BLACK)),
    }
}

fn parse_stroke(attrs: &str, scale: f64) -> Option<Stroke> {
    let val = attr_str(attrs, "stroke")?;
    if val == "none" {
        return None;
    }
    let color = parse_svg_color(val)?;
    let width = attr_f64(attrs, "stroke-width").unwrap_or(1.0) * scale;
    Some(Stroke {
        paint: Paint::Solid(color),
        width,
    })
}

fn parse_svg_color(raw: &str) -> Option<Rgba8> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "black" => Some(Rgba8::BLACK),
        "white" => Some(Rgba8::WHITE),
        "red" => Some(Rgba8 {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        }),
        "green" => Some(Rgba8 {
            r: 0,
            g: 128,
            b: 0,
            a: 255,
        }),
        "blue" => Some(Rgba8 {
            r: 0,
            g: 0,
            b: 255,
            a: 255,
        }),
        other => match Color::parse_str("svg", other).ok()? {
            Color::Rgba { r, g, b, a } => Some(Rgba8 { r, g, b, a }),
            Color::Token(_) => None,
        },
    }
}
