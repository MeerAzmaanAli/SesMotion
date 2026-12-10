//! Display list, Renderer trait, rasterizer, and layer effects for SesMotion.

pub mod bitmap_font;
pub mod display_list;
pub mod effects;
pub mod renderer;
pub mod software;
pub mod svg;

pub use display_list::{
    build_display_list, decode_image_bytes, load_image_file, DisplayList, DrawOp, DrawShape,
    GradientStop, ImageData, ImageFit, LinearGradient, Paint, Rgba8, Stroke,
};
pub use effects::{
    blend_transition_frames, composite_rgba_over, gaussian_blur_rgba, gaussian_kernel_1d,
    tint_alpha_mask, GlowSpec, LayerEffects, ShadowSpec,
};
pub use renderer::{FrameBuffer, RenderError, Renderer};
pub use software::SoftwareRenderer;
pub use svg::parse_svg_to_ops;
