//! Chart lowering (`bar`, `line`, `pie`, `donut`, `counter`, `progress_ring`) into [`DrawOp`]s (`P12-T2`).

use std::path::Path;

use indexmap::IndexMap;
use serde_json::Value;
use sesmotion_core::{load_data_source, parse_json_data_str, PropValue};
use sesmotion_layout::{layout_text, BuiltinFont, RectPx, TextAlign, TextStyle, Transform2D};

use crate::display_list::{DrawOp, DrawShape, Paint, Rgba8, Stroke};
use crate::effects::LayerEffects;

/// A single parsed `(label, value)` data point for chart rendering.
#[derive(Debug, Clone)]
pub struct ChartDatum {
    /// Category label.
    pub label: String,
    /// Numeric value.
    pub value: f64,
}

/// Extracts [`ChartDatum`]s from `data_src` (CSV/JSON file) or inline `data` JSON.
#[must_use]
pub fn resolve_chart_data(props: &IndexMap<String, PropValue>) -> Vec<ChartDatum> {
    let data_src = match props.get("data_src") {
        Some(PropValue::Text(s)) if !s.trim().is_empty() => Some(s.trim()),
        _ => None,
    };
    let table = if let Some(path) = data_src {
        load_data_source(Path::new(path)).ok()
    } else if let Some(PropValue::Text(raw)) = props.get("data") {
        parse_json_data_str(raw).ok()
    } else {
        None
    };

    let Some(table) = table else {
        if let Some(PropValue::Text(raw)) = props.get("data") {
            if let Ok(nums) = serde_json::from_str::<Vec<f64>>(raw) {
                return nums
                    .into_iter()
                    .enumerate()
                    .map(|(idx, value)| ChartDatum {
                        label: format!("{}", idx + 1),
                        value,
                    })
                    .collect();
            }
            let csv_nums: Vec<f64> = raw
                .split(',')
                .filter_map(|s| s.trim().parse::<f64>().ok())
                .collect();
            if !csv_nums.is_empty() {
                return csv_nums
                    .into_iter()
                    .enumerate()
                    .map(|(idx, value)| ChartDatum {
                        label: format!("{}", idx + 1),
                        value,
                    })
                    .collect();
            }
        }
        return Vec::new();
    };
    let mut out = Vec::with_capacity(table.rows.len());
    for (idx, row) in table.rows.iter().enumerate() {
        let label = row
            .get("label")
            .or_else(|| row.get("name"))
            .or_else(|| row.get("category"))
            .or_else(|| table.headers.first().and_then(|h| row.get(h)))
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_else(|| format!("item_{idx}"));

        let value = row
            .get("value")
            .or_else(|| row.get("y"))
            .or_else(|| table.headers.get(1).and_then(|h| row.get(h)))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        out.push(ChartDatum { label, value });
    }
    out
}

/// Lowers a `Chart` item into [`DrawOp`]s inside `rect`.
#[allow(clippy::too_many_arguments)]
pub fn lower_chart_ops(
    item_id: &str,
    chart_type: &str,
    data: &[ChartDatum],
    rect: RectPx,
    transform: Transform2D,
    fill: Rgba8,
    label_color: Rgba8,
    label_size: f64,
    bar_gap: f64,
    progress: f64,
    effects: &LayerEffects,
) -> Vec<DrawOp> {
    let p = progress.clamp(0.0, 1.0);
    let mut ops = Vec::new();
    let max_val = data
        .iter()
        .map(|d| d.value.abs())
        .fold(0.0_f64, f64::max)
        .max(1e-6);

    match chart_type {
        "line" => {
            if data.len() >= 2 {
                let step_x = rect.width / ((data.len() - 1) as f64);
                let visible_segs = ((data.len() - 1) as f64 * p).ceil() as usize;
                for i in 0..visible_segs.min(data.len() - 1) {
                    let x1 = rect.x + (i as f64) * step_x;
                    let y1 =
                        rect.y + rect.height * (1.0 - (data[i].value / max_val).clamp(0.0, 1.0));
                    let x2 = rect.x + ((i + 1) as f64) * step_x;
                    let y2 = rect.y
                        + rect.height * (1.0 - (data[i + 1].value / max_val).clamp(0.0, 1.0));
                    ops.push(DrawOp {
                        item_id: format!("{item_id}_seg_{i}"),
                        transform,
                        effects: effects.clone(),
                        shape: DrawShape::Line {
                            x1,
                            y1,
                            x2,
                            y2,
                            stroke: Stroke {
                                paint: Paint::Solid(fill),
                                width: 4.0,
                            },
                        },
                    });
                }
            }
        }
        "pie" | "donut" | "progress_ring" => {
            let cx = rect.x + rect.width * 0.5;
            let cy = rect.y + rect.height * 0.5;
            let r = (rect.width.min(rect.height) * 0.42).max(8.0);
            let ring_w = if chart_type == "pie" {
                r * 0.9
            } else {
                r * 0.25
            };
            if chart_type == "pie" && !data.is_empty() {
                let palette = [
                    fill,
                    Rgba8 {
                        r: 230,
                        g: 126,
                        b: 34,
                        a: 255,
                    },
                    Rgba8 {
                        r: 46,
                        g: 204,
                        b: 113,
                        a: 255,
                    },
                    Rgba8 {
                        r: 155,
                        g: 89,
                        b: 182,
                        a: 255,
                    },
                    Rgba8 {
                        r: 241,
                        g: 196,
                        b: 15,
                        a: 255,
                    },
                    Rgba8 {
                        r: 231,
                        g: 76,
                        b: 60,
                        a: 255,
                    },
                ];
                let total: f64 = data.iter().map(|d| d.value.max(0.0)).sum::<f64>().max(1e-6);
                let mut angle_acc = -std::f64::consts::FRAC_PI_2;
                for (s_idx, datum) in data.iter().enumerate() {
                    let frac = (datum.value.max(0.0) / total) * p;
                    let sweep = frac * std::f64::consts::TAU;
                    if sweep <= 1e-4 {
                        continue;
                    }
                    let segs = ((frac * 48.0).ceil() as usize).max(2);
                    let slice_color = palette[s_idx % palette.len()];
                    let mut pts = Vec::with_capacity(segs + 2);
                    pts.push([cx, cy]);
                    for i in 0..=segs {
                        let a = angle_acc + (i as f64 / segs as f64) * sweep;
                        pts.push([cx + a.cos() * r, cy + a.sin() * r]);
                    }
                    ops.push(DrawOp {
                        item_id: format!("{item_id}_slice_{s_idx}"),
                        transform,
                        effects: effects.clone(),
                        shape: DrawShape::Polygon {
                            subpaths: vec![pts],
                            closed: true,
                            even_odd: false,
                            fill: Some(Paint::Solid(slice_color)),
                            stroke: None,
                        },
                    });
                    angle_acc += sweep;
                }
            } else if chart_type == "donut" && !data.is_empty() {
                let outer_r = r;
                let inner_r = r * 0.56;
                let palette = [
                    fill,
                    Rgba8 {
                        r: 230,
                        g: 126,
                        b: 34,
                        a: 255,
                    },
                    Rgba8 {
                        r: 46,
                        g: 204,
                        b: 113,
                        a: 255,
                    },
                    Rgba8 {
                        r: 155,
                        g: 89,
                        b: 182,
                        a: 255,
                    },
                    Rgba8 {
                        r: 241,
                        g: 196,
                        b: 15,
                        a: 255,
                    },
                    Rgba8 {
                        r: 231,
                        g: 76,
                        b: 60,
                        a: 255,
                    },
                ];
                let total: f64 = data.iter().map(|d| d.value.max(0.0)).sum::<f64>().max(1e-6);
                let mut angle_acc = -std::f64::consts::FRAC_PI_2;
                for (s_idx, datum) in data.iter().enumerate() {
                    let frac = (datum.value.max(0.0) / total) * p;
                    let sweep = frac * std::f64::consts::TAU;
                    if sweep <= 1e-4 {
                        continue;
                    }
                    let segs = ((frac * 48.0).ceil() as usize).max(2);
                    let slice_color = palette[s_idx % palette.len()];
                    let mut pts = Vec::with_capacity((segs + 1) * 2);
                    for i in 0..=segs {
                        let a = angle_acc + (i as f64 / segs as f64) * sweep;
                        pts.push([cx + a.cos() * outer_r, cy + a.sin() * outer_r]);
                    }
                    for i in (0..=segs).rev() {
                        let a = angle_acc + (i as f64 / segs as f64) * sweep;
                        pts.push([cx + a.cos() * inner_r, cy + a.sin() * inner_r]);
                    }
                    ops.push(DrawOp {
                        item_id: format!("{item_id}_donut_slice_{s_idx}"),
                        transform,
                        effects: effects.clone(),
                        shape: DrawShape::Polygon {
                            subpaths: vec![pts],
                            closed: true,
                            even_odd: false,
                            fill: Some(Paint::Solid(slice_color)),
                            stroke: None,
                        },
                    });
                    angle_acc += sweep;
                }
            } else {
                let segs = (24.0 * p).round() as usize;
                for i in 0..segs.max(1) {
                    let a0 =
                        (i as f64 / 24.0) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
                    let a1 = ((i + 1) as f64 / 24.0) * std::f64::consts::TAU
                        - std::f64::consts::FRAC_PI_2;
                    ops.push(DrawOp {
                        item_id: format!("{item_id}_arc_{i}"),
                        transform,
                        effects: effects.clone(),
                        shape: DrawShape::Line {
                            x1: cx + a0.cos() * r,
                            y1: cy + a0.sin() * r,
                            x2: cx + a1.cos() * r,
                            y2: cy + a1.sin() * r,
                            stroke: Stroke {
                                paint: Paint::Solid(fill),
                                width: ring_w,
                            },
                        },
                    });
                }
            }
        }
        "counter" => {
            let target_val = data.first().map_or(100.0, |d| d.value) * p;
            let text_str = format!("{}", target_val.round() as i64);
            let font = BuiltinFont;
            let style = TextStyle {
                size: label_size.max(24.0),
                max_width: rect.width,
                max_height: rect.height,
                min_size: 8.0,
                max_size: 200.0,
                align: TextAlign::Center,
                weight: 400,
                line_height: 1.2,
                letter_spacing: 0.0,
                auto_fit: false,
                highlight: None,
            };
            let layout = layout_text(&text_str, &style, &font);
            ops.push(DrawOp {
                item_id: format!("{item_id}_counter"),
                transform,
                effects: effects.clone(),
                shape: DrawShape::Text {
                    rect,
                    layout,
                    color: label_color,
                    highlight_color: None,
                    weight: 400,
                    font_name: None,
                },
            });
        }
        _ => {
            // Default: "bar"
            if !data.is_empty() {
                let n = data.len() as f64;
                let gap = bar_gap.max(0.0);
                let bar_w = ((rect.width - gap * (n - 1.0)) / n).max(4.0);
                let chart_h = (rect.height - label_size * 1.5).max(16.0);
                let font = BuiltinFont;

                for (i, d) in data.iter().enumerate() {
                    let h = (d.value / max_val).clamp(0.0, 1.0) * chart_h * p;
                    let x = rect.x + (i as f64) * (bar_w + gap);
                    let y = rect.y + chart_h - h;
                    ops.push(DrawOp {
                        item_id: format!("{item_id}_bar_{i}"),
                        transform,
                        effects: effects.clone(),
                        shape: DrawShape::Rect {
                            rect: RectPx {
                                x,
                                y,
                                width: bar_w,
                                height: h.max(2.0),
                            },
                            corner_radius: 4.0,
                            fill: Some(Paint::Solid(fill)),
                            stroke: None,
                        },
                    });

                    let lbl_rect = RectPx {
                        x,
                        y: rect.y + chart_h + 4.0,
                        width: bar_w,
                        height: label_size * 1.4,
                    };
                    let style = TextStyle {
                        size: label_size,
                        max_width: bar_w,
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
                    let layout = layout_text(&d.label, &style, &font);
                    ops.push(DrawOp {
                        item_id: format!("{item_id}_lbl_{i}"),
                        transform,
                        effects: effects.clone(),
                        shape: DrawShape::Text {
                            rect: lbl_rect,
                            layout,
                            color: label_color,
                            highlight_color: None,
                            weight: 400,
                            font_name: None,
                        },
                    });
                }
            }
        }
    }
    ops
}
