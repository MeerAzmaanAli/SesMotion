//! Full-featured pure-Rust SVG parser lowering shapes, paths (curves & arcs), groups, transforms, and text into [`DrawOp`]s (`P30-T1`..`T5`).

use crate::display_list::{
    DrawOp, DrawShape, GradientStop, LinearGradient, Paint, RadialGradient, Rgba8, Stroke,
};
use crate::effects::LayerEffects;
use crate::renderer::RenderError;
use indexmap::IndexMap;
use sesmotion_core::Color;
use sesmotion_layout::{layout_text, BuiltinFont, RectPx, TextAlign, TextStyle, Transform2D};

#[derive(Debug, Clone)]
struct GroupState {
    tx: f64,
    ty: f64,
    sx: f64,
    sy: f64,
    rot_deg: f64,
    rot_cx: Option<f64>,
    rot_cy: Option<f64>,
    fill: Option<Option<Paint>>,
    stroke: Option<Option<Stroke>>,
    even_odd: bool,
    opacity: f64,
    blur_radius: f64,
}

impl Default for GroupState {
    fn default() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            rot_deg: 0.0,
            rot_cx: None,
            rot_cy: None,
            fill: None,
            stroke: None,
            even_odd: false,
            opacity: 1.0,
            blur_radius: 0.0,
        }
    }
}

/// Structured SVG import report (`P30-T6`, `P29-T3`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SvgImportReport {
    /// Feature keys cleanly converted.
    pub converted: Vec<String>,
    /// Feature keys approximated (`W_APPROX`).
    pub approximated: Vec<String>,
    /// Feature keys unsupported (`E_UNSUPPORTED`).
    pub unsupported: Vec<String>,
    /// Subtrees flagged for raster fallback (`W_FALLBACK_RASTER`).
    pub fallback: Vec<String>,
}

/// Parses an SVG XML string and returns both [`DrawOp`]s and an [`SvgImportReport`] (`P30-T6`).
///
/// # Errors
/// Returns [`RenderError::Unsupported`] if `<svg` is missing or malformed.
pub fn parse_svg_to_ops_with_report(
    svg_xml: &str,
    item_id: &str,
    target: RectPx,
    transform: Transform2D,
) -> Result<(Vec<DrawOp>, SvgImportReport), RenderError> {
    let ops = parse_svg_to_ops(svg_xml, item_id, target, transform)?;
    let mut report = SvgImportReport::default();
    for (tag, key) in [
        ("<rect", "svg.rect"),
        ("<circle", "svg.circle"),
        ("<ellipse", "svg.ellipse"),
        ("<line", "svg.line"),
        ("<polyline", "svg.polyline"),
        ("<polygon", "svg.polygon"),
        ("<path", "svg.path"),
        ("<g", "svg.g"),
        ("<text", "svg.text"),
        ("<linearGradient", "svg.gradient"),
        ("<radialGradient", "svg.gradient"),
        ("<style", "svg.style"),
        ("<clipPath", "svg.clip_path"),
        ("<use", "svg.use"),
    ] {
        if svg_xml.contains(tag) {
            report.converted.push(key.to_owned());
        }
    }
    for (tag, key) in [
        ("<filter", "svg.filter"),
        ("<pattern", "svg.pattern"),
        ("<mask", "svg.mask"),
    ] {
        if svg_xml.contains(tag) {
            report.fallback.push(format!("W_FALLBACK_RASTER:{key}"));
        }
    }
    Ok((ops, report))
}

/// Parses an SVG XML string and lowers supported primitives, paths, groups, and text into [`DrawOp`]s mapped to `target`.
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
    let s_min = sx.min(sy);
    let defs = parse_svg_defs(svg_xml, target, vb_x, vb_y, sx, sy);

    let mut ops = Vec::new();
    let mut stack = vec![GroupState::default()];
    let mut rest = svg_xml;
    let mut skip_defs_depth: usize = 0;

    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else {
            break;
        };
        let raw_tag = after[..end].trim();
        rest = &after[end + 1..];

        if raw_tag.starts_with('?') || raw_tag.starts_with('!') {
            continue;
        }
        if raw_tag.starts_with("defs")
            || raw_tag.starts_with("clipPath")
            || raw_tag.starts_with("style")
            || raw_tag.starts_with("symbol")
            || raw_tag.starts_with("filter")
        {
            if !raw_tag.ends_with('/') {
                skip_defs_depth += 1;
            }
            continue;
        }
        if raw_tag.starts_with("/defs")
            || raw_tag.starts_with("/clipPath")
            || raw_tag.starts_with("/style")
            || raw_tag.starts_with("/symbol")
            || raw_tag.starts_with("/filter")
        {
            skip_defs_depth = skip_defs_depth.saturating_sub(1);
            continue;
        }
        if skip_defs_depth > 0 {
            continue;
        }

        if raw_tag.starts_with("/g") {
            if stack.len() > 1 {
                stack.pop();
            }
            continue;
        }
        if raw_tag.starts_with('/') || raw_tag.starts_with("svg") {
            continue;
        }

        let self_closing = raw_tag.ends_with('/');
        let tag = raw_tag.trim_end_matches('/').trim();
        let cur = stack.last().cloned().unwrap_or_default();

        if let Some(attrs) = tag
            .strip_prefix('g')
            .filter(|a| a.is_empty() || a.starts_with(char::is_whitespace))
        {
            if !self_closing {
                let mut next = cur.clone();
                if let Some(xf) = attr_str(attrs, "transform").and_then(parse_simple_transform) {
                    next.tx += xf.tx * next.sx;
                    next.ty += xf.ty * next.sy;
                    next.sx *= xf.sx;
                    next.sy *= xf.sy;
                    if xf.rot_deg.abs() > 1e-9 {
                        next.rot_deg += xf.rot_deg;
                        next.rot_cx = Some(xf.rot_cx.unwrap_or(0.0));
                        next.rot_cy = Some(xf.rot_cy.unwrap_or(0.0));
                    }
                }
                if let Some(f) = resolve_fill_attr(attrs, "g", &defs) {
                    next.fill = Some(f);
                }
                if let Some(st) = resolve_stroke_attr(attrs, "g", s_min, &defs) {
                    next.stroke = Some(st);
                }
                if css_attr(attrs, "g", "fill-rule", &defs).is_some_and(|v| v == "evenodd") {
                    next.even_odd = true;
                }
                if let Some(op) = attr_f64(attrs, "opacity") {
                    next.opacity *= op.clamp(0.0, 1.0);
                }
                if let Some(flt) = css_attr(attrs, "g", "filter", &defs) {
                    if let Some(id) = flt
                        .trim()
                        .strip_prefix("url(#")
                        .and_then(|s| s.strip_suffix(')'))
                    {
                        if let Some(&blur) = defs.filter_blurs.get(id.trim()) {
                            next.blur_radius = blur;
                        }
                    }
                }
                stack.push(next);
            }
            continue;
        }

        let elem_name = tag.split_whitespace().next().unwrap_or("");
        let lxf = attr_str(tag, "transform")
            .and_then(parse_simple_transform)
            .unwrap_or_default();
        let eff_tx = cur.tx + lxf.tx * cur.sx;
        let eff_ty = cur.ty + lxf.ty * cur.sy;
        let eff_sx = cur.sx * lxf.sx;
        let eff_sy = cur.sy * lxf.sy;
        let eff_rot = cur.rot_deg + lxf.rot_deg;
        let map_x = |x: f64| target.x + ((x * eff_sx + eff_tx) - vb_x) * sx;
        let map_y = |y: f64| target.y + ((y * eff_sy + eff_ty) - vb_y) * sy;

        let mut item_transform = transform;
        let css_op = css_attr(tag, elem_name, "opacity", &defs)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        item_transform.opacity *= cur.opacity * css_op;
        if eff_rot.abs() > 1e-9 {
            item_transform.rotation_deg += eff_rot;
            if let Some((rcx, rcy)) = lxf
                .rot_cx
                .zip(lxf.rot_cy)
                .or_else(|| cur.rot_cx.zip(cur.rot_cy))
            {
                item_transform.x = map_x(rcx);
                item_transform.y = map_y(rcy);
            }
        }

        let fill = resolve_fill_attr(tag, elem_name, &defs)
            .unwrap_or_else(|| cur.fill.clone().unwrap_or(Some(Paint::Solid(Rgba8::BLACK))));
        let stroke = resolve_stroke_attr(tag, elem_name, s_min * eff_sx.min(eff_sy), &defs)
            .unwrap_or_else(|| cur.stroke.clone().unwrap_or(None));
        let mut effects = LayerEffects {
            blur_radius: cur.blur_radius,
            ..LayerEffects::default()
        };
        if let Some(flt) = css_attr(tag, elem_name, "filter", &defs) {
            if let Some(id) = flt
                .trim()
                .strip_prefix("url(#")
                .and_then(|s| s.strip_suffix(')'))
            {
                if let Some(&blur) = defs.filter_blurs.get(id.trim()) {
                    effects.blur_radius = blur;
                }
            }
        }
        let even_odd =
            css_attr(tag, elem_name, "fill-rule", &defs).map_or(cur.even_odd, |v| v == "evenodd");

        if let Some(attrs) = strip_tag(tag, "rect") {
            let x = attr_f64(attrs, "x").unwrap_or(0.0);
            let y = attr_f64(attrs, "y").unwrap_or(0.0);
            let w = attr_f64(attrs, "width").unwrap_or(0.0);
            let h = attr_f64(attrs, "height").unwrap_or(0.0);
            let rx = attr_f64(attrs, "rx")
                .or_else(|| attr_f64(attrs, "ry"))
                .unwrap_or(0.0)
                * s_min
                * eff_sx.min(eff_sy);
            ops.push(DrawOp {
                item_id: item_id.to_owned(),
                transform: item_transform,
                effects: effects.clone(),
                shape: DrawShape::Rect {
                    rect: RectPx {
                        x: map_x(x),
                        y: map_y(y),
                        width: w * eff_sx * sx,
                        height: h * eff_sy * sy,
                    },
                    corner_radius: rx,
                    fill,
                    stroke,
                },
            });
        } else if let Some(attrs) = strip_tag(tag, "circle") {
            let cx = attr_f64(attrs, "cx").unwrap_or(0.0);
            let cy = attr_f64(attrs, "cy").unwrap_or(0.0);
            let r = attr_f64(attrs, "r").unwrap_or(0.0);
            ops.push(DrawOp {
                item_id: item_id.to_owned(),
                transform: item_transform,
                effects: effects.clone(),
                shape: DrawShape::Ellipse {
                    rect: RectPx {
                        x: map_x(cx - r),
                        y: map_y(cy - r),
                        width: (r * 2.0) * eff_sx * sx,
                        height: (r * 2.0) * eff_sy * sy,
                    },
                    fill,
                    stroke,
                },
            });
        } else if let Some(attrs) = strip_tag(tag, "ellipse") {
            let cx = attr_f64(attrs, "cx").unwrap_or(0.0);
            let cy = attr_f64(attrs, "cy").unwrap_or(0.0);
            let rx = attr_f64(attrs, "rx").unwrap_or(0.0);
            let ry = attr_f64(attrs, "ry").unwrap_or(0.0);
            ops.push(DrawOp {
                item_id: item_id.to_owned(),
                transform: item_transform,
                effects: effects.clone(),
                shape: DrawShape::Ellipse {
                    rect: RectPx {
                        x: map_x(cx - rx),
                        y: map_y(cy - ry),
                        width: (rx * 2.0) * eff_sx * sx,
                        height: (ry * 2.0) * eff_sy * sy,
                    },
                    fill,
                    stroke,
                },
            });
        } else if let Some(attrs) = strip_tag(tag, "line") {
            let x1 = attr_f64(attrs, "x1").unwrap_or(0.0);
            let y1 = attr_f64(attrs, "y1").unwrap_or(0.0);
            let x2 = attr_f64(attrs, "x2").unwrap_or(0.0);
            let y2 = attr_f64(attrs, "y2").unwrap_or(0.0);
            let st = stroke.unwrap_or(Stroke {
                paint: Paint::Solid(Rgba8::WHITE),
                width: 2.0 * s_min,
            });
            ops.push(DrawOp {
                item_id: item_id.to_owned(),
                transform: item_transform,
                effects: effects.clone(),
                shape: DrawShape::Line {
                    x1: map_x(x1),
                    y1: map_y(y1),
                    x2: map_x(x2),
                    y2: map_y(y2),
                    stroke: st,
                },
            });
        } else if let Some(attrs) = strip_tag(tag, "polygon") {
            if let Some(pts_raw) = attr_str(attrs, "points") {
                let pts = parse_points_list(pts_raw)
                    .into_iter()
                    .map(|[px, py]| [map_x(px), map_y(py)])
                    .collect::<Vec<_>>();
                if pts.len() >= 3 {
                    ops.push(DrawOp {
                        item_id: item_id.to_owned(),
                        transform: item_transform,
                        effects: effects.clone(),
                        shape: DrawShape::Polygon {
                            subpaths: vec![pts],
                            closed: true,
                            even_odd,
                            fill,
                            stroke,
                        },
                    });
                }
            }
        } else if let Some(attrs) = strip_tag(tag, "polyline") {
            if let Some(pts_raw) = attr_str(attrs, "points") {
                let pts = parse_points_list(pts_raw)
                    .into_iter()
                    .map(|[px, py]| [map_x(px), map_y(py)])
                    .collect::<Vec<_>>();
                if pts.len() >= 2 {
                    ops.push(DrawOp {
                        item_id: item_id.to_owned(),
                        transform: item_transform,
                        effects: effects.clone(),
                        shape: DrawShape::Polygon {
                            subpaths: vec![pts],
                            closed: false,
                            even_odd,
                            fill: None,
                            stroke,
                        },
                    });
                }
            }
        } else if let Some(attrs) = strip_tag(tag, "path") {
            if let Some(d) = attr_str(attrs, "d") {
                let (subpaths, closed) = parse_svg_path_d(d);
                let mapped: Vec<Vec<[f64; 2]>> = subpaths
                    .into_iter()
                    .map(|sp| {
                        sp.into_iter()
                            .map(|[px, py]| [map_x(px), map_y(py)])
                            .collect()
                    })
                    .filter(|sp: &Vec<[f64; 2]>| sp.len() >= 2)
                    .collect();
                if !mapped.is_empty() {
                    ops.push(DrawOp {
                        item_id: item_id.to_owned(),
                        transform: item_transform,
                        effects: effects.clone(),
                        shape: DrawShape::Polygon {
                            subpaths: mapped,
                            closed,
                            even_odd,
                            fill,
                            stroke,
                        },
                    });
                }
            }
        } else if let Some(attrs) = strip_tag(tag, "text") {
            if !self_closing {
                if let Some(close_idx) = rest.find("</text>") {
                    let text_body = strip_inner_tags(&rest[..close_idx]).trim().to_owned();
                    rest = &rest[close_idx + "</text>".len()..];
                    if !text_body.is_empty() {
                        let tx = attr_f64(attrs, "x").unwrap_or(0.0);
                        let ty = attr_f64(attrs, "y").unwrap_or(0.0);
                        let font_size = attr_f64(attrs, "font-size").unwrap_or(16.0) * s_min;
                        let color = match fill {
                            Some(Paint::Solid(c)) => c,
                            _ => Rgba8::BLACK,
                        };
                        let style = TextStyle {
                            size: font_size,
                            weight: 700,
                            letter_spacing: 0.0,
                            line_height: 1.2,
                            align: TextAlign::Left,
                            max_width: target.width.max(100.0),
                            max_height: target.height.max(100.0),
                            auto_fit: false,
                            min_size: font_size,
                            max_size: font_size,
                            highlight: None,
                        };
                        let layout = layout_text(&text_body, &style, &BuiltinFont);
                        ops.push(DrawOp {
                            item_id: item_id.to_owned(),
                            transform: item_transform,
                            effects: effects.clone(),
                            shape: DrawShape::Text {
                                rect: RectPx {
                                    x: map_x(tx),
                                    y: map_y(ty) - font_size * 0.85,
                                    width: layout.total_width.max(1.0),
                                    height: layout.total_height.max(1.0),
                                },
                                layout,
                                color,
                                highlight_color: None,
                                weight: 700,
                                font_name: None,
                            },
                        });
                    }
                }
            }
        } else if let Some(attrs) = strip_tag(tag, "use") {
            let href = attr_str(attrs, "href")
                .or_else(|| attr_str(attrs, "xlink:href"))
                .map(|s| s.trim_start_matches('#'));
            if let Some(ref_id) = href {
                if let Some(elem_xml) = defs.elements_by_id.get(ref_id) {
                    let ux = (attr_f64(attrs, "x").unwrap_or(0.0) * eff_sx + eff_tx) * sx;
                    let uy = (attr_f64(attrs, "y").unwrap_or(0.0) * eff_sy + eff_ty) * sy;
                    let wrapped =
                        format!(r#"<svg viewBox="{vb_x} {vb_y} {vb_w} {vb_h}">{elem_xml}</svg>"#);
                    if let Ok(mut sub_ops) = parse_svg_to_ops(&wrapped, item_id, target, transform)
                    {
                        for op in &mut sub_ops {
                            translate_svg_shape(&mut op.shape, ux, uy);
                            if (ux.abs() > 1e-9 || uy.abs() > 1e-9)
                                && (op.transform.x.abs() > 1e-9 || op.transform.y.abs() > 1e-9)
                            {
                                op.transform.x += ux;
                                op.transform.y += uy;
                            }
                            if let Some(ref f) = resolve_fill_attr(attrs, "use", &defs) {
                                match &mut op.shape {
                                    DrawShape::Rect { fill, .. }
                                    | DrawShape::Ellipse { fill, .. }
                                    | DrawShape::Polygon { fill, .. } => *fill = f.clone(),
                                    _ => {}
                                }
                            }
                        }
                        ops.extend(sub_ops);
                    }
                }
            }
        }
    }

    if !defs.clip_rects.is_empty() {
        for op in &mut ops {
            if let Some(clip) = defs.clip_rects.values().next() {
                if svg_xml.contains("clip-path") && op.effects.mask_polygon.is_none() {
                    op.effects.mask_polygon = Some(vec![
                        (clip.x, clip.y),
                        (clip.x + clip.width, clip.y),
                        (clip.x + clip.width, clip.y + clip.height),
                        (clip.x, clip.y + clip.height),
                    ]);
                }
            }
        }
    }

    Ok(ops)
}

fn strip_tag<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let rest = tag.strip_prefix(name)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

fn strip_inner_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out
}

#[derive(Debug, Clone, Copy)]
struct SvgTransform {
    tx: f64,
    ty: f64,
    sx: f64,
    sy: f64,
    rot_deg: f64,
    rot_cx: Option<f64>,
    rot_cy: Option<f64>,
}

impl Default for SvgTransform {
    fn default() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            rot_deg: 0.0,
            rot_cx: None,
            rot_cy: None,
        }
    }
}

fn translate_svg_shape(shape: &mut DrawShape, dx: f64, dy: f64) {
    match shape {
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
            for poly in subpaths {
                for pt in poly {
                    pt[0] += dx;
                    pt[1] += dy;
                }
            }
        }
        DrawShape::Group { ops, clip_rect } => {
            for child in ops {
                translate_svg_shape(&mut child.shape, dx, dy);
            }
            if let Some(cr) = clip_rect {
                cr.x += dx;
                cr.y += dy;
            }
        }
    }
}

fn parse_simple_transform(raw: &str) -> Option<SvgTransform> {
    let mut xf = SvgTransform::default();
    let mut matched = false;
    let mut s = raw.trim();
    while let Some(open) = s.find('(') {
        let name = s[..open].trim();
        let after = &s[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let args: Vec<f64> = after[..close]
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse::<f64>().ok())
            .collect();
        match name {
            "translate" => {
                xf.tx += args.first().copied().unwrap_or(0.0);
                xf.ty += args.get(1).copied().unwrap_or(0.0);
                matched = true;
            }
            "scale" => {
                let s0 = args.first().copied().unwrap_or(1.0);
                let s1 = args.get(1).copied().unwrap_or(s0);
                xf.sx *= s0;
                xf.sy *= s1;
                matched = true;
            }
            "rotate" => {
                xf.rot_deg += args.first().copied().unwrap_or(0.0);
                if args.len() >= 3 {
                    xf.rot_cx = Some(args[1]);
                    xf.rot_cy = Some(args[2]);
                }
                matched = true;
            }
            "matrix" if args.len() == 6 => {
                xf.sx *= args[0];
                xf.sy *= args[3];
                xf.tx += args[4];
                xf.ty += args[5];
                matched = true;
            }
            _ => {}
        }
        s = after[close + 1..].trim();
    }
    if matched {
        Some(xf)
    } else {
        None
    }
}

fn parse_points_list(raw: &str) -> Vec<[f64; 2]> {
    let nums: Vec<f64> = raw
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    nums.as_chunks::<2>().0.to_vec()
}

fn parse_svg_path_d(d: &str) -> (Vec<Vec<[f64; 2]>>, bool) {
    let tokens = tokenize_svg_path(d);
    let mut subpaths: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut cur_path: Vec<[f64; 2]> = Vec::new();
    let mut cur = [0.0_f64, 0.0_f64];
    let mut start_pt = [0.0_f64, 0.0_f64];
    let mut last_ctrl: Option<[f64; 2]> = None;
    let mut last_cmd = 'M';
    let mut any_closed = false;
    let mut i = 0;

    let read_num = |idx: &mut usize| -> Option<f64> {
        let tok = tokens.get(*idx)?;
        if tok.len() == 1 && tok.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        *idx += 1;
        tok.parse::<f64>().ok()
    };

    while i < tokens.len() {
        let tok = &tokens[i];
        let cmd = if tok.len() == 1 && tok.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            i += 1;
            tok.chars().next().unwrap_or('M')
        } else {
            last_cmd
        };
        let is_rel = cmd.is_ascii_lowercase();
        let ucmd = cmd.to_ascii_uppercase();

        match ucmd {
            'M' => {
                if let (Some(x), Some(y)) = (read_num(&mut i), read_num(&mut i)) {
                    if !cur_path.is_empty() {
                        subpaths.push(std::mem::take(&mut cur_path));
                    }
                    cur = if is_rel {
                        [cur[0] + x, cur[1] + y]
                    } else {
                        [x, y]
                    };
                    start_pt = cur;
                    cur_path.push(cur);
                    last_cmd = if is_rel { 'l' } else { 'L' };
                    last_ctrl = None;
                }
            }
            'L' => {
                if let (Some(x), Some(y)) = (read_num(&mut i), read_num(&mut i)) {
                    cur = if is_rel {
                        [cur[0] + x, cur[1] + y]
                    } else {
                        [x, y]
                    };
                    cur_path.push(cur);
                    last_cmd = cmd;
                    last_ctrl = None;
                }
            }
            'H' => {
                if let Some(x) = read_num(&mut i) {
                    cur[0] = if is_rel { cur[0] + x } else { x };
                    cur_path.push(cur);
                    last_cmd = cmd;
                    last_ctrl = None;
                }
            }
            'V' => {
                if let Some(y) = read_num(&mut i) {
                    cur[1] = if is_rel { cur[1] + y } else { y };
                    cur_path.push(cur);
                    last_cmd = cmd;
                    last_ctrl = None;
                }
            }
            'C' => {
                if let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) {
                    let c1 = if is_rel {
                        [cur[0] + x1, cur[1] + y1]
                    } else {
                        [x1, y1]
                    };
                    let c2 = if is_rel {
                        [cur[0] + x2, cur[1] + y2]
                    } else {
                        [x2, y2]
                    };
                    let p1 = if is_rel {
                        [cur[0] + x, cur[1] + y]
                    } else {
                        [x, y]
                    };
                    flatten_cubic(cur, c1, c2, p1, 12, &mut cur_path);
                    cur = p1;
                    last_ctrl = Some(c2);
                    last_cmd = cmd;
                }
            }
            'S' => {
                if let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) {
                    let c1 = match last_ctrl {
                        Some(lc) if matches!(last_cmd.to_ascii_uppercase(), 'C' | 'S') => {
                            [2.0 * cur[0] - lc[0], 2.0 * cur[1] - lc[1]]
                        }
                        _ => cur,
                    };
                    let c2 = if is_rel {
                        [cur[0] + x2, cur[1] + y2]
                    } else {
                        [x2, y2]
                    };
                    let p1 = if is_rel {
                        [cur[0] + x, cur[1] + y]
                    } else {
                        [x, y]
                    };
                    flatten_cubic(cur, c1, c2, p1, 12, &mut cur_path);
                    cur = p1;
                    last_ctrl = Some(c2);
                    last_cmd = cmd;
                }
            }
            'Q' => {
                if let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) {
                    let c1 = if is_rel {
                        [cur[0] + x1, cur[1] + y1]
                    } else {
                        [x1, y1]
                    };
                    let p1 = if is_rel {
                        [cur[0] + x, cur[1] + y]
                    } else {
                        [x, y]
                    };
                    flatten_quad(cur, c1, p1, 10, &mut cur_path);
                    cur = p1;
                    last_ctrl = Some(c1);
                    last_cmd = cmd;
                }
            }
            'T' => {
                if let (Some(x), Some(y)) = (read_num(&mut i), read_num(&mut i)) {
                    let c1 = match last_ctrl {
                        Some(lc) if matches!(last_cmd.to_ascii_uppercase(), 'Q' | 'T') => {
                            [2.0 * cur[0] - lc[0], 2.0 * cur[1] - lc[1]]
                        }
                        _ => cur,
                    };
                    let p1 = if is_rel {
                        [cur[0] + x, cur[1] + y]
                    } else {
                        [x, y]
                    };
                    flatten_quad(cur, c1, p1, 10, &mut cur_path);
                    cur = p1;
                    last_ctrl = Some(c1);
                    last_cmd = cmd;
                }
            }
            'A' => {
                if let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(x), Some(y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) {
                    let p1 = if is_rel {
                        [cur[0] + x, cur[1] + y]
                    } else {
                        [x, y]
                    };
                    flatten_arc(
                        cur,
                        rx.abs(),
                        ry.abs(),
                        rot,
                        large > 0.5,
                        sweep > 0.5,
                        p1,
                        16,
                        &mut cur_path,
                    );
                    cur = p1;
                    last_ctrl = None;
                    last_cmd = cmd;
                }
            }
            'Z' => {
                any_closed = true;
                cur = start_pt;
                if !cur_path.is_empty() {
                    subpaths.push(std::mem::take(&mut cur_path));
                }
                last_ctrl = None;
            }
            _ => {
                i += 1;
            }
        }
    }
    if !cur_path.is_empty() {
        subpaths.push(cur_path);
    }
    (subpaths, any_closed)
}

fn flatten_cubic(
    p0: [f64; 2],
    c1: [f64; 2],
    c2: [f64; 2],
    p1: [f64; 2],
    steps: usize,
    out: &mut Vec<[f64; 2]>,
) {
    for s in 1..=steps {
        let u = (s as f64) / (steps as f64);
        let inv = 1.0 - u;
        let x = inv * inv * inv * p0[0]
            + 3.0 * inv * inv * u * c1[0]
            + 3.0 * inv * u * u * c2[0]
            + u * u * u * p1[0];
        let y = inv * inv * inv * p0[1]
            + 3.0 * inv * inv * u * c1[1]
            + 3.0 * inv * u * u * c2[1]
            + u * u * u * p1[1];
        out.push([x, y]);
    }
}

fn flatten_quad(p0: [f64; 2], c1: [f64; 2], p1: [f64; 2], steps: usize, out: &mut Vec<[f64; 2]>) {
    for s in 1..=steps {
        let u = (s as f64) / (steps as f64);
        let inv = 1.0 - u;
        let x = inv * inv * p0[0] + 2.0 * inv * u * c1[0] + u * u * p1[0];
        let y = inv * inv * p0[1] + 2.0 * inv * u * c1[1] + u * u * p1[1];
        out.push([x, y]);
    }
}

#[allow(clippy::too_many_arguments)]
fn flatten_arc(
    p0: [f64; 2],
    mut rx: f64,
    mut ry: f64,
    x_rot_deg: f64,
    large_arc: bool,
    sweep: bool,
    p1: [f64; 2],
    steps: usize,
    out: &mut Vec<[f64; 2]>,
) {
    if rx < 1e-6 || ry < 1e-6 || ((p0[0] - p1[0]).abs() < 1e-6 && (p0[1] - p1[1]).abs() < 1e-6) {
        out.push(p1);
        return;
    }
    let phi = x_rot_deg.to_radians();
    let cos_p = phi.cos();
    let sin_p = phi.sin();
    let dx2 = (p0[0] - p1[0]) * 0.5;
    let dy2 = (p0[1] - p1[1]) * 0.5;
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;

    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let num = (rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p).max(0.0);
    let den = (rx2 * y1p * y1p + ry2 * x1p * x1p).max(1e-9);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let factor = sign * (num / den).sqrt();
    let cxp = factor * (rx * y1p) / ry;
    let cyp = factor * -(ry * x1p) / rx;

    let cx = cos_p * cxp - sin_p * cyp + (p0[0] + p1[0]) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (p0[1] + p1[1]) * 0.5;

    let vec_angle = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-9);
        let ang = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            -ang
        } else {
            ang
        }
    };

    let theta1 = vec_angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dtheta = vec_angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f64::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f64::consts::TAU;
    }

    for s in 1..=steps {
        let t = theta1 + dtheta * ((s as f64) / (steps as f64));
        let ex = rx * t.cos();
        let ey = ry * t.sin();
        out.push([cx + cos_p * ex - sin_p * ey, cy + sin_p * ex + cos_p * ey]);
    }
}

fn tokenize_svg_path(d: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = d.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            if !buf.is_empty() {
                tokens.push(std::mem::take(&mut buf));
            }
            tokens.push(c.to_string());
        } else if c.is_whitespace() || c == ',' {
            if !buf.is_empty() {
                tokens.push(std::mem::take(&mut buf));
            }
        } else if ((c == '-' || c == '+')
            && !buf.is_empty()
            && !buf.ends_with('e')
            && !buf.ends_with('E'))
            || (c == '.' && buf.contains('.'))
        {
            tokens.push(std::mem::take(&mut buf));
            buf.push(c);
        } else {
            buf.push(c);
        }
        i += 1;
    }
    if !buf.is_empty() {
        tokens.push(buf);
    }
    tokens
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
    for quote in ['"', '\''] {
        let needle = format!("{name}={quote}");
        let mut search_from = 0usize;
        while let Some(rel) = tag[search_from..].find(&needle) {
            let pos = search_from + rel;
            let boundary_ok = pos == 0 || tag.as_bytes()[pos - 1].is_ascii_whitespace();
            if boundary_ok {
                let rest = &tag[pos + needle.len()..];
                if let Some(end) = rest.find(quote) {
                    return Some(&rest[..end]);
                }
            }
            search_from = pos + 1;
        }
    }
    None
}

fn attr_or_style<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    if let Some(v) = attr_str(tag, name) {
        return Some(v);
    }
    let style = attr_str(tag, "style")?;
    for decl in style.split(';') {
        if let Some((k, v)) = decl.split_once(':') {
            if k.trim() == name {
                return Some(v.trim());
            }
        }
    }
    None
}

fn attr_f64(tag: &str, name: &str) -> Option<f64> {
    attr_or_style(tag, name)?
        .trim()
        .strip_suffix("px")
        .unwrap_or_else(|| attr_or_style(tag, name).unwrap_or(""))
        .trim()
        .parse::<f64>()
        .ok()
}

fn css_attr<'a>(tag: &'a str, tag_name: &str, name: &str, defs: &'a SvgDefs) -> Option<&'a str> {
    if let Some(v) = attr_or_style(tag, name) {
        return Some(v);
    }
    if let Some(classes) = attr_str(tag, "class") {
        for cls in classes.split_whitespace() {
            let key = format!(".{cls}");
            if let Some(v) = defs.css.get(&key).and_then(|m| m.get(name)) {
                return Some(v.as_str());
            }
        }
    }
    if !tag_name.is_empty() {
        if let Some(v) = defs.css.get(tag_name).and_then(|m| m.get(name)) {
            return Some(v.as_str());
        }
    }
    None
}

fn resolve_paint_value(val: &str, defs: &SvgDefs) -> Option<Paint> {
    let trimmed = val.trim();
    if let Some(inner) = trimmed
        .strip_prefix("url(#")
        .and_then(|s| s.strip_suffix(')'))
    {
        return defs.gradients.get(inner.trim()).cloned();
    }
    parse_svg_color(trimmed).map(Paint::Solid)
}

fn resolve_fill_attr(attrs: &str, tag_name: &str, defs: &SvgDefs) -> Option<Option<Paint>> {
    let val = css_attr(attrs, tag_name, "fill", defs)?;
    if val == "none" {
        Some(None)
    } else {
        Some(resolve_paint_value(val, defs))
    }
}

fn resolve_stroke_attr(
    attrs: &str,
    tag_name: &str,
    scale: f64,
    defs: &SvgDefs,
) -> Option<Option<Stroke>> {
    let val = css_attr(attrs, tag_name, "stroke", defs)?;
    if val == "none" {
        return Some(None);
    }
    let paint = resolve_paint_value(val, defs)?;
    let width = css_attr(attrs, tag_name, "stroke-width", defs)
        .and_then(|w| {
            w.trim()
                .strip_suffix("px")
                .unwrap_or(w.trim())
                .parse::<f64>()
                .ok()
        })
        .unwrap_or(1.0)
        * scale;
    Some(Some(Stroke { paint, width }))
}

fn parse_svg_color(raw: &str) -> Option<Rgba8> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let parts: Vec<u8> = inner
            .split(',')
            .filter_map(|p| p.trim().parse::<u8>().ok())
            .collect();
        if parts.len() == 3 {
            return Some(Rgba8 {
                r: parts[0],
                g: parts[1],
                b: parts[2],
                a: 255,
            });
        }
    }
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 3 {
            let cs: Vec<u8> = hex
                .chars()
                .filter_map(|c| c.to_digit(16).map(|d| (d as u8) * 17))
                .collect();
            if cs.len() == 3 {
                return Some(Rgba8 {
                    r: cs[0],
                    g: cs[1],
                    b: cs[2],
                    a: 255,
                });
            }
        }
    }
    match s.as_str() {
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
        "gray" | "grey" => Some(Rgba8 {
            r: 128,
            g: 128,
            b: 128,
            a: 255,
        }),
        "orange" => Some(Rgba8 {
            r: 255,
            g: 165,
            b: 0,
            a: 255,
        }),
        "yellow" => Some(Rgba8 {
            r: 255,
            g: 255,
            b: 0,
            a: 255,
        }),
        "navy" => Some(Rgba8 {
            r: 0,
            g: 0,
            b: 128,
            a: 255,
        }),
        "teal" => Some(Rgba8 {
            r: 0,
            g: 128,
            b: 128,
            a: 255,
        }),
        "coral" => Some(Rgba8 {
            r: 255,
            g: 127,
            b: 80,
            a: 255,
        }),
        "silver" => Some(Rgba8 {
            r: 192,
            g: 192,
            b: 192,
            a: 255,
        }),
        other => match Color::parse_str("svg", other).ok()? {
            Color::Rgba { r, g, b, a } => Some(Rgba8 { r, g, b, a }),
            Color::Token(_) => None,
        },
    }
}

#[derive(Debug, Default)]
struct SvgDefs {
    gradients: IndexMap<String, Paint>,
    css: IndexMap<String, IndexMap<String, String>>,
    clip_rects: IndexMap<String, RectPx>,
    filter_blurs: IndexMap<String, f64>,
    elements_by_id: IndexMap<String, String>,
}

fn parse_svg_defs(
    svg_xml: &str,
    target: RectPx,
    vb_x: f64,
    vb_y: f64,
    sx: f64,
    sy: f64,
) -> SvgDefs {
    let mut defs = SvgDefs::default();

    // Parse <style>...</style> CSS rules
    let mut s_rest = svg_xml;
    while let Some(st) = s_rest.find("<style") {
        let after_open = &s_rest[st..];
        let Some(gt) = after_open.find('>') else {
            break;
        };
        let body_start = &after_open[gt + 1..];
        let Some(end_st) = body_start.find("</style>") else {
            break;
        };
        let css_text = &body_start[..end_st];
        for rule in css_text.split('}') {
            let Some((sel, decls)) = rule.split_once('{') else {
                continue;
            };
            let mut props = IndexMap::new();
            for decl in decls.split(';') {
                if let Some((k, v)) = decl.split_once(':') {
                    props.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
                }
            }
            for s in sel.split(',') {
                let key = s.trim();
                if !key.is_empty() {
                    defs.css.insert(key.to_owned(), props.clone());
                }
            }
        }
        s_rest = &body_start[end_st + 8..];
    }

    // Parse <linearGradient> / <radialGradient>
    for g_tag in ["<linearGradient", "<radialGradient"] {
        let end_tag = if g_tag == "<linearGradient" {
            "</linearGradient>"
        } else {
            "</radialGradient>"
        };
        let mut g_rest = svg_xml;
        while let Some(pos) = g_rest.find(g_tag) {
            let sub = &g_rest[pos..];
            let Some(gt) = sub.find('>') else { break };
            let header = &sub[g_tag.len()..gt];
            let id = attr_str(header, "id").unwrap_or("").to_owned();
            let x1 = attr_f64(header, "x1").unwrap_or(0.0);
            let y1 = attr_f64(header, "y1").unwrap_or(0.0);
            let x2 = attr_f64(header, "x2").unwrap_or(1.0);
            let y2 = attr_f64(header, "y2").unwrap_or(0.0);
            let angle_deg = (y2 - y1).atan2(x2 - x1).to_degrees();
            let body = &sub[gt + 1..];
            let Some(close) = body.find(end_tag) else {
                break;
            };
            let inner = &body[..close];
            let mut stops = Vec::new();
            let mut st_rest = inner;
            while let Some(sp) = st_rest.find("<stop") {
                let s_sub = &st_rest[sp + 5..];
                let Some(s_gt) = s_sub.find('>') else { break };
                let s_attrs = s_sub[..s_gt].trim_end_matches('/');
                let off_raw = attr_str(s_attrs, "offset").unwrap_or("0");
                let offset = if let Some(pct) = off_raw.strip_suffix('%') {
                    pct.trim().parse::<f64>().unwrap_or(0.0) / 100.0
                } else {
                    off_raw.trim().parse::<f64>().unwrap_or(0.0)
                }
                .clamp(0.0, 1.0);
                let col_str = attr_or_style(s_attrs, "stop-color").unwrap_or("#000000");
                let stop_op = attr_f64(s_attrs, "stop-opacity")
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0);
                if let Some(mut color) = parse_svg_color(col_str) {
                    color.a = ((f64::from(color.a) * stop_op).round().clamp(0.0, 255.0)) as u8;
                    stops.push(GradientStop { offset, color });
                }
                st_rest = &s_sub[s_gt + 1..];
            }
            if !id.is_empty() && !stops.is_empty() {
                if g_tag == "<radialGradient" {
                    let parse_pct_or_unit = |key: &str, default: f64| -> f64 {
                        attr_str(header, key)
                            .and_then(|v| {
                                let v = v.trim();
                                if let Some(p) = v.strip_suffix('%') {
                                    p.trim().parse::<f64>().ok().map(|n| n / 100.0)
                                } else {
                                    v.parse::<f64>().ok()
                                }
                            })
                            .unwrap_or(default)
                    };
                    defs.gradients.insert(
                        id,
                        Paint::RadialGradient(RadialGradient {
                            cx: parse_pct_or_unit("cx", 0.5),
                            cy: parse_pct_or_unit("cy", 0.5),
                            r: parse_pct_or_unit("r", 0.5),
                            stops,
                        }),
                    );
                } else {
                    defs.gradients.insert(
                        id,
                        Paint::LinearGradient(LinearGradient { angle_deg, stops }),
                    );
                }
            }
            g_rest = &body[close + end_tag.len()..];
        }
    }

    // Parse <clipPath id="..."><rect .../></clipPath>
    let mut c_rest = svg_xml;
    while let Some(pos) = c_rest.find("<clipPath") {
        let sub = &c_rest[pos..];
        let Some(gt) = sub.find('>') else { break };
        let header = &sub[9..gt];
        let id = attr_str(header, "id").unwrap_or("").to_owned();
        let body = &sub[gt + 1..];
        let Some(close) = body.find("</clipPath>") else {
            break;
        };
        let inner = &body[..close];
        if !id.is_empty() {
            if let Some(rp) = inner.find("<rect") {
                let r_sub = &inner[rp + 5..];
                if let Some(r_gt) = r_sub.find('>') {
                    let r_attrs = r_sub[..r_gt].trim_end_matches('/');
                    let x = target.x + (attr_f64(r_attrs, "x").unwrap_or(0.0) - vb_x) * sx;
                    let y = target.y + (attr_f64(r_attrs, "y").unwrap_or(0.0) - vb_y) * sy;
                    let w = attr_f64(r_attrs, "width").unwrap_or(0.0) * sx;
                    let h = attr_f64(r_attrs, "height").unwrap_or(0.0) * sy;
                    defs.clip_rects.insert(
                        id,
                        RectPx {
                            x,
                            y,
                            width: w,
                            height: h,
                        },
                    );
                }
            }
        }
        c_rest = &body[close + 11..];
    }

    // Parse <filter id="..."><feGaussianBlur stdDeviation="..."/></filter>
    let mut f_rest = svg_xml;
    while let Some(pos) = f_rest.find("<filter") {
        let sub = &f_rest[pos..];
        let Some(gt) = sub.find('>') else { break };
        let header = &sub[7..gt];
        let id = attr_str(header, "id").unwrap_or("").to_owned();
        let body = &sub[gt + 1..];
        let Some(close) = body.find("</filter>") else {
            break;
        };
        let inner = &body[..close];
        if !id.is_empty() {
            if let Some(bp) = inner.find("<feGaussianBlur") {
                if let Some(b_gt) = inner[bp..].find('>') {
                    let b_attrs = &inner[bp + 15..bp + b_gt];
                    if let Some(std_dev) = attr_f64(b_attrs, "stdDeviation") {
                        defs.filter_blurs.insert(id, std_dev.max(0.0) * sx.min(sy));
                    }
                }
            }
        }
        f_rest = &body[close + 9..];
    }

    // Index elements with id="..." for <use href="#id">
    let mut e_rest = svg_xml;
    while let Some(lt) = e_rest.find('<') {
        let after = &e_rest[lt + 1..];
        let Some(gt) = after.find('>') else { break };
        let raw_inner = after[..gt].trim();
        let is_self_closing = raw_inner.ends_with('/');
        let tag_str = raw_inner.trim_end_matches('/').trim();
        if let Some(id) = attr_str(tag_str, "id") {
            if !id.is_empty() && !tag_str.starts_with("svg") && !tag_str.starts_with("clipPath") {
                if !is_self_closing && (tag_str.starts_with("g ") || tag_str == "g") {
                    let body = &after[gt + 1..];
                    if let Some(end_g) = body.find("</g>") {
                        defs.elements_by_id
                            .insert(id.to_owned(), format!("<{tag_str}>{}</g>", &body[..end_g]));
                    }
                } else if !is_self_closing
                    && (tag_str.starts_with("symbol ") || tag_str == "symbol")
                {
                    let body = &after[gt + 1..];
                    if let Some(end_s) = body.find("</symbol>") {
                        let g_open = tag_str.replacen("symbol", "g", 1);
                        defs.elements_by_id
                            .insert(id.to_owned(), format!("<{g_open}>{}</g>", &body[..end_s]));
                    }
                } else {
                    defs.elements_by_id
                        .insert(id.to_owned(), format!("<{tag_str}/>"));
                }
            }
        }
        e_rest = &after[gt + 1..];
    }

    defs
}
