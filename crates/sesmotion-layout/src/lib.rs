//! Unit and anchor resolution, auto-layout, and text measurement for SesMotion.

pub mod text;
pub mod text_hardening;

pub use text::{
    layout_text, AbGlyphFont, BuiltinFont, FontMetrics, HighlightRange, PositionedGlyph, TextAlign,
    TextLayout, TextLine, TextStyle,
};
pub use text_hardening::{
    apply_bidi_visual_order, apply_latin_ligatures, contains_rtl, detect_script,
    resolve_fallback_font, text_corpus_6, wrap_with_max_lines, FontLoadWarning, GlyphTransform,
    OpenTypeFeatures, RichSpan, ScriptKind, TextCorpusCase,
};

use indexmap::IndexMap;
use sesmotion_core::{
    Anchor, ItemIndex, ItemRegistry, ItemType, PropError, PropValue, SceneTree, Unit,
};

/// Axis-aligned pixel rectangle (top-left origin).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectPx {
    /// Left edge in pixels.
    pub x: f64,
    /// Top edge in pixels.
    pub y: f64,
    /// Width in pixels.
    pub width: f64,
    /// Height in pixels.
    pub height: f64,
}

/// Resolved 2D transform and opacity for an item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform2D {
    /// Anchor pivot X in canvas pixels.
    pub x: f64,
    /// Anchor pivot Y in canvas pixels.
    pub y: f64,
    /// Rotation in degrees (clockwise).
    pub rotation_deg: f64,
    /// Uniform scale factor.
    pub scale: f64,
    /// Effective opacity in `0.0..=1.0`.
    pub opacity: f64,
}

/// Resolved layout box for a single item.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutBox {
    /// Item ID.
    pub id: String,
    /// Resolved pixel rectangle.
    pub rect: RectPx,
    /// Resolved 2D transform.
    pub transform: Transform2D,
    /// Anchor used for positioning.
    pub anchor: Anchor,
}

/// Returns the `(offset_x, offset_y)` within a `(width, height)` box for `anchor`.
#[must_use]
pub fn anchor_offset(anchor: Anchor, width: f64, height: f64) -> (f64, f64) {
    match anchor {
        Anchor::TopLeft => (0.0, 0.0),
        Anchor::Top => (width * 0.5, 0.0),
        Anchor::TopRight => (width, 0.0),
        Anchor::Left => (0.0, height * 0.5),
        Anchor::Center => (width * 0.5, height * 0.5),
        Anchor::Right => (width, height * 0.5),
        Anchor::BottomLeft => (0.0, height),
        Anchor::Bottom => (width * 0.5, height),
        Anchor::BottomRight => (width, height),
    }
}

/// Resolves position/size units and an [`Anchor`] into a [`RectPx`] relative to `parent_rect`.
#[must_use]
pub fn resolve_item_box(
    parent_rect: RectPx,
    x: Unit,
    y: Unit,
    width: Unit,
    height: Unit,
    anchor: Anchor,
) -> RectPx {
    let px_w = width.resolve(parent_rect.width);
    let px_h = height.resolve(parent_rect.height);
    let anchor_x = parent_rect.x + x.resolve(parent_rect.width);
    let anchor_y = parent_rect.y + y.resolve(parent_rect.height);
    let (ox, oy) = anchor_offset(anchor, px_w, px_h);
    RectPx {
        x: anchor_x - ox,
        y: anchor_y - oy,
        width: px_w,
        height: px_h,
    }
}

/// Resolves all items in `tree` into [`LayoutBox`]es in deterministic z-order.
///
/// # Errors
/// Returns [`PropError`] if any item has invalid property values.
pub fn resolve_tree_layout(
    tree: &SceneTree,
    registry: &ItemRegistry,
    canvas_width: u32,
    canvas_height: u32,
) -> Result<IndexMap<String, LayoutBox>, PropError> {
    let root_rect = RectPx {
        x: 0.0,
        y: 0.0,
        width: f64::from(canvas_width),
        height: f64::from(canvas_height),
    };
    let mut out = IndexMap::with_capacity(tree.len());
    for &root_idx in tree.roots() {
        resolve_node(
            tree,
            registry,
            root_idx,
            root_rect,
            Transform2D {
                x: 0.0,
                y: 0.0,
                rotation_deg: 0.0,
                scale: 1.0,
                opacity: 1.0,
            },
            &mut out,
        )?;
    }
    Ok(out)
}

fn resolve_node(
    tree: &SceneTree,
    registry: &ItemRegistry,
    idx: ItemIndex,
    parent_rect: RectPx,
    parent_transform: Transform2D,
    out: &mut IndexMap<String, LayoutBox>,
) -> Result<(), PropError> {
    let Some(node) = tree.node(idx) else {
        return Ok(());
    };
    let props = registry.resolve_props(node.item_type, &node.props)?;

    let x = get_unit(&props, "x", Unit::Percent(50.0));
    let y = get_unit(&props, "y", Unit::Percent(50.0));
    let scale_x = get_number(&props, "scale_x", 1.0).max(0.0);
    let scale_y = get_number(&props, "scale_y", 1.0).max(0.0);
    let raw_w = get_unit(&props, "width", Unit::Px(200.0));
    let raw_h = get_unit(
        &props,
        "height",
        if node.item_type == ItemType::Text {
            Unit::Px(64.0)
        } else {
            Unit::Px(200.0)
        },
    );
    let width = match raw_w {
        Unit::Px(v) => Unit::Px((v * scale_x).max(0.0)),
        Unit::Percent(v) => Unit::Percent((v * scale_x).max(0.0)),
    };
    let height = match raw_h {
        Unit::Px(v) => Unit::Px((v * scale_y).max(0.0)),
        Unit::Percent(v) => Unit::Percent((v * scale_y).max(0.0)),
    };
    let anchor = get_anchor(&props, "anchor", Anchor::Center);
    let local_rotation_deg = get_number(&props, "rotation", 0.0);
    let local_scale = get_number(&props, "scale", 1.0);
    let opacity = (parent_transform.opacity * get_number(&props, "opacity", 1.0)).clamp(0.0, 1.0);

    let local_rect = resolve_item_box(parent_rect, x, y, width, height, anchor);
    let (local_anchor_x, local_anchor_y) = match node.pivot {
        Some(piv) => {
            let (px, py) = anchor_offset(piv, local_rect.width, local_rect.height);
            (local_rect.x + px, local_rect.y + py)
        }
        None => (
            parent_rect.x + x.resolve(parent_rect.width),
            parent_rect.y + y.resolve(parent_rect.height),
        ),
    };

    // Compose child position around parent's pivot when parent has rotation or scale.
    let (anchor_x, anchor_y) = if parent_transform.rotation_deg.abs() > 1e-9
        || (parent_transform.scale - 1.0).abs() > 1e-9
    {
        let dx = (local_anchor_x - parent_transform.x) * parent_transform.scale;
        let dy = (local_anchor_y - parent_transform.y) * parent_transform.scale;
        let rad = parent_transform.rotation_deg.to_radians();
        let (sin_a, cos_a) = rad.sin_cos();
        (
            parent_transform.x + dx * cos_a - dy * sin_a,
            parent_transform.y + dx * sin_a + dy * cos_a,
        )
    } else {
        (local_anchor_x, local_anchor_y)
    };

    let rotation_deg = parent_transform.rotation_deg + local_rotation_deg;
    let scale = parent_transform.scale * local_scale;
    let rect = RectPx {
        x: local_rect.x + (anchor_x - local_anchor_x),
        y: local_rect.y + (anchor_y - local_anchor_y),
        width: local_rect.width,
        height: local_rect.height,
    };
    let transform = Transform2D {
        x: anchor_x,
        y: anchor_y,
        rotation_deg,
        scale,
        opacity,
    };

    out.insert(
        node.id.clone(),
        LayoutBox {
            id: node.id.clone(),
            rect,
            transform,
            anchor,
        },
    );

    for &child_idx in &node.children {
        resolve_node(tree, registry, child_idx, rect, transform, out)?;
    }
    Ok(())
}

fn get_unit(props: &IndexMap<String, PropValue>, key: &str, default: Unit) -> Unit {
    match props.get(key) {
        Some(PropValue::Unit(u)) => *u,
        _ => default,
    }
}

fn get_anchor(props: &IndexMap<String, PropValue>, key: &str, default: Anchor) -> Anchor {
    match props.get(key) {
        Some(PropValue::Anchor(a)) => *a,
        _ => default,
    }
}

fn get_number(props: &IndexMap<String, PropValue>, key: &str, default: f64) -> f64 {
    match props.get(key) {
        Some(PropValue::Number(n)) => *n,
        _ => default,
    }
}
