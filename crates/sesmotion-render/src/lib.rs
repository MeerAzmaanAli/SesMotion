//! Display list, Renderer trait, rasterizer, and layer effects for SesMotion.

pub mod bitmap_font;
pub mod charts;
pub mod display_list;
pub mod effects;
pub mod map;
pub mod renderer;
pub mod software;
pub mod svg;
pub mod video;

pub use display_list::{
    build_display_list, decode_image_bytes, load_image_file, DisplayList, DrawOp, DrawShape,
    GradientStop, ImageData, ImageFit, LinearGradient, Paint, Rgba8, Stroke,
};
pub use effects::{
    apply_alpha_mask, apply_clip_rect, apply_matte, blend_transition_frames, check_seamless_loop,
    composite_rgba_over, composite_with_blend, gaussian_blur_rgba, gaussian_kernel_1d,
    tint_alpha_mask, BlendMode, ClipRect, GlowSpec, LayerEffects, MaskMode, MatteMode, ShadowSpec,
};
pub use renderer::{FrameBuffer, RenderError, Renderer};
pub use software::SoftwareRenderer;
pub use svg::parse_svg_to_ops;
pub use video::{compute_video_source_time, decode_video_frame_ffmpeg};
