//! GeoJSON and SVG region map lowering with highlight, zoom, pan, and labels (`P12-T4`).

use serde_json::Value;
use sesmotion_layout::{layout_text, BuiltinFont, RectPx, TextAlign, TextStyle, Transform2D};

use crate::display_list::{DrawOp, DrawShape, Paint, Rgba8, Stroke};
use crate::effects::LayerEffects;

/// Parses a GeoJSON `FeatureCollection` or `Feature` into [`DrawOp`]s inside `target`.
#[allow(clippy::too_many_arguments)]
pub fn parse_geojson_to_ops(
    geojson_raw: &str,
    item_id: &str,
    target: RectPx,
    transform: Transform2D,
    highlight: &str,
    fill: Rgba8,
    highlight_fill: Rgba8,
    stroke_color: Rgba8,
    zoom: f64,
    pan_x: f64,
    pan_y: f64,
    show_labels: bool,
) -> Vec<DrawOp> {
    let file_content =
        if !geojson_raw.trim_start().starts_with('{') && !geojson_raw.trim().is_empty() {
            std::fs::read_to_string(geojson_raw.trim()).ok()
        } else {
            None
        };
    let effective_json = file_content.as_deref().unwrap_or(geojson_raw);
    let Ok(val) = serde_json::from_str::<Value>(effective_json) else {
        return Vec::new();
    };
    let features: Vec<&Value> = if let Some(arr) = val.get("features").and_then(Value::as_array) {
        arr.iter().collect()
    } else if val.get("type").and_then(Value::as_str) == Some("Feature") {
        vec![&val]
    } else {
        Vec::new()
    };

    // Collect regions (multi-ring polygons, polylines, points) and global bounding box
    enum GeoShape {
        Rings(Vec<Vec<(f64, f64)>>),
        Line(Vec<(f64, f64)>),
        Point(f64, f64),
    }
    let mut regions: Vec<(String, GeoShape)> = Vec::new();
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);

    let parse_ring = |ring: &[Value],
                      min_x: &mut f64,
                      min_y: &mut f64,
                      max_x: &mut f64,
                      max_y: &mut f64|
     -> Vec<(f64, f64)> {
        let mut pts = Vec::with_capacity(ring.len());
        for pt in ring {
            if let Some(arr) = pt.as_array() {
                if let (Some(x), Some(y)) = (
                    arr.first().and_then(Value::as_f64),
                    arr.get(1).and_then(Value::as_f64),
                ) {
                    *min_x = min_x.min(x);
                    *min_y = min_y.min(y);
                    *max_x = max_x.max(x);
                    *max_y = max_y.max(y);
                    pts.push((x, y));
                }
            }
        }
        pts
    };

    for (idx, feat) in features.iter().enumerate() {
        let name = feat
            .get("properties")
            .and_then(|p| p.get("name").or_else(|| p.get("id")))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let label = if name.is_empty() {
            format!("region_{idx}")
        } else {
            name
        };

        let Some(geom) = feat.get("geometry") else {
            continue;
        };
        let Some(coords) = geom.get("coordinates").and_then(Value::as_array) else {
            continue;
        };
        match geom.get("type").and_then(Value::as_str) {
            Some("Polygon") => {
                let rings: Vec<Vec<(f64, f64)>> = coords
                    .iter()
                    .filter_map(Value::as_array)
                    .map(|r| parse_ring(r, &mut min_x, &mut min_y, &mut max_x, &mut max_y))
                    .filter(|pts| pts.len() >= 2)
                    .collect();
                if !rings.is_empty() {
                    regions.push((label, GeoShape::Rings(rings)));
                }
            }
            Some("MultiPolygon") => {
                for poly in coords.iter().filter_map(Value::as_array) {
                    let rings: Vec<Vec<(f64, f64)>> = poly
                        .iter()
                        .filter_map(Value::as_array)
                        .map(|r| parse_ring(r, &mut min_x, &mut min_y, &mut max_x, &mut max_y))
                        .filter(|pts| pts.len() >= 2)
                        .collect();
                    if !rings.is_empty() {
                        regions.push((label.clone(), GeoShape::Rings(rings)));
                    }
                }
            }
            Some("LineString") => {
                let pts = parse_ring(coords, &mut min_x, &mut min_y, &mut max_x, &mut max_y);
                if pts.len() >= 2 {
                    regions.push((label, GeoShape::Line(pts)));
                }
            }
            Some("Point") => {
                if let (Some(x), Some(y)) = (
                    coords.first().and_then(Value::as_f64),
                    coords.get(1).and_then(Value::as_f64),
                ) {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                    regions.push((label, GeoShape::Point(x, y)));
                }
            }
            _ => {}
        }
    }

    if regions.is_empty() || !min_x.is_finite() {
        return Vec::new();
    }

    let span_x = (max_x - min_x).max(1e-6);
    let span_y = (max_y - min_y).max(1e-6);
    let z = zoom.max(0.1);
    let scale = (target.width / span_x).min(target.height / span_y) * z;
    let geo_cx = (min_x + max_x) * 0.5;
    let geo_cy = (min_y + max_y) * 0.5;
    let cx = target.x + target.width * 0.5 + pan_x;
    let cy = target.y + target.height * 0.5 + pan_y;

    let project = |gx: f64, gy: f64| -> (f64, f64) {
        (cx + (gx - geo_cx) * scale, cy - (gy - geo_cy) * scale)
    };

    let mut ops = Vec::new();
    let font = BuiltinFont;

    for (r_idx, (label, shape)) in regions.iter().enumerate() {
        let is_hl = !highlight.is_empty() && label.eq_ignore_ascii_case(highlight);
        let r_fill = if is_hl { highlight_fill } else { fill };

        let (mut r_min_x, mut r_min_y) = (f64::INFINITY, f64::INFINITY);
        let (mut r_max_x, mut r_max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);

        match shape {
            GeoShape::Rings(rings) => {
                let mut subpaths = Vec::with_capacity(rings.len());
                for pts in rings {
                    let mut poly_pts = Vec::with_capacity(pts.len());
                    for &(gx, gy) in pts {
                        let (px, py) = project(gx, gy);
                        r_min_x = r_min_x.min(px);
                        r_min_y = r_min_y.min(py);
                        r_max_x = r_max_x.max(px);
                        r_max_y = r_max_y.max(py);
                        poly_pts.push([px, py]);
                    }
                    subpaths.push(poly_pts);
                }
                let has_holes = subpaths.len() > 1;
                ops.push(DrawOp {
                    item_id: format!("{item_id}_region_{r_idx}"),
                    transform,
                    effects: LayerEffects::default(),
                    shape: DrawShape::Polygon {
                        subpaths,
                        closed: true,
                        even_odd: has_holes,
                        fill: Some(Paint::Solid(r_fill)),
                        stroke: Some(Stroke {
                            paint: Paint::Solid(stroke_color),
                            width: 2.0,
                        }),
                    },
                });
            }
            GeoShape::Line(pts) => {
                let mut line_pts = Vec::with_capacity(pts.len());
                for &(gx, gy) in pts {
                    let (px, py) = project(gx, gy);
                    r_min_x = r_min_x.min(px);
                    r_min_y = r_min_y.min(py);
                    r_max_x = r_max_x.max(px);
                    r_max_y = r_max_y.max(py);
                    line_pts.push([px, py]);
                }
                ops.push(DrawOp {
                    item_id: format!("{item_id}_region_{r_idx}"),
                    transform,
                    effects: LayerEffects::default(),
                    shape: DrawShape::Polygon {
                        subpaths: vec![line_pts],
                        closed: false,
                        even_odd: false,
                        fill: None,
                        stroke: Some(Stroke {
                            paint: Paint::Solid(stroke_color),
                            width: 2.5,
                        }),
                    },
                });
            }
            GeoShape::Point(gx, gy) => {
                let (px, py) = project(*gx, *gy);
                let r = 6.0;
                r_min_x = px - r;
                r_min_y = py - r;
                r_max_x = px + r;
                r_max_y = py + r;
                ops.push(DrawOp {
                    item_id: format!("{item_id}_region_{r_idx}"),
                    transform,
                    effects: LayerEffects::default(),
                    shape: DrawShape::Ellipse {
                        rect: RectPx {
                            x: px - r,
                            y: py - r,
                            width: r * 2.0,
                            height: r * 2.0,
                        },
                        fill: Some(Paint::Solid(r_fill)),
                        stroke: Some(Stroke {
                            paint: Paint::Solid(stroke_color),
                            width: 1.5,
                        }),
                    },
                });
            }
        }

        if show_labels {
            let lbl_rect = RectPx {
                x: r_min_x,
                y: (r_min_y + r_max_y) * 0.5 - 12.0,
                width: (r_max_x - r_min_x).max(40.0),
                height: 24.0,
            };
            let style = TextStyle {
                size: 18.0,
                max_width: lbl_rect.width,
                max_height: lbl_rect.height,
                min_size: 8.0,
                max_size: 200.0,
                align: TextAlign::Center,
                weight: 400,
                line_height: 1.2,
                letter_spacing: 0.0,
                auto_fit: false,
                highlight: None,
            };
            let layout = layout_text(label, &style, &font);
            ops.push(DrawOp {
                item_id: format!("{item_id}_label_{r_idx}"),
                transform,
                effects: LayerEffects::default(),
                shape: DrawShape::Text {
                    rect: lbl_rect,
                    layout,
                    color: stroke_color,
                    highlight_color: None,
                    weight: 400,
                    font_name: None,
                },
            });
        }
    }

    ops
}
