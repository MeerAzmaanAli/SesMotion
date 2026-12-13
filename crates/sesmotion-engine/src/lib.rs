//! Session facade, commands, transactions, undo, snapshots, diff, and frame cache for SesMotion.

pub mod commands;
pub mod hardening;
pub mod inspect;
pub mod macros;
pub mod packs;
pub mod preview;
pub mod reference_analysis;
pub mod session;
pub mod spec;
pub mod style;
pub mod transaction;

pub use commands::{apply_command, Command, CommandError};
pub use hardening::{
    log_capability_gap, rank_capability_gaps, run_conform_area, ConformCaseResult, ConformReport,
    GapLogEntry, ImportReport, RankedGap, UnsupportedCode, UnsupportedFinding,
};
pub use inspect::{inspect_project, parse_range, InspectKind, InspectOutput, InspectRequest};
pub use macros::{builtin_component_macros, MacroDef, MacroParam, MacroStore};
pub use packs::{
    PackEffectsRule, PackLayoutRule, PackRegistry, PackTypographyRule, PaletteRule, Recipe,
    RecipeRegistry, RecipeSlot, ShotRhythmRule, StylePack,
};
pub use preview::{render_preview, PreviewFrameSummary, PreviewResult};
pub use reference_analysis::{
    analysis_to_recipe_candidate, analyze_video_file, build_compact_storyboard, compare_motion,
    dense_contact_sheet_frames, detect_beat_markers, detect_shot_cuts, extract_dominant_palette,
    fit_track_to_motion, ElementMotionDiff, FittedMotion, MotionComparison, OcrSpan, ShotSegment,
    StoryboardSheet, StoryboardShot, TrackSample, VideoAnalysisPackage,
};
pub use sesmotion_core::{AspectRatio, StructuredError};
pub use sesmotion_encode::QualityPreset;
pub use sesmotion_script::{
    default_personal_dir, project_tools_dir, SandboxLimits, SceneView, ToolDefinition,
    ToolManifest, ToolRegistry, ToolScope,
};
pub use session::{
    default_theme_tokens, ApplyResult, ExportFormat, ExtendAction, HistoryAction, ProjectSummary,
    SceneSummary, Session, ValidationIssue, ValidationSeverity,
};
pub use spec::{build_spec, build_spec_with_tools, spec_for_tier, SpecOutput};
pub use style::{
    build_component_commands, bundled_fonts, component_specs, theme_spec,
    verify_bundled_font_licences, BundledFontInfo, ComponentKind, ComponentSpec, ThemeFonts,
    ThemeMotion, ThemeSizes, ThemeSpec,
};
pub use transaction::{diff_trees, DiffEntry, TransactionHistory};
