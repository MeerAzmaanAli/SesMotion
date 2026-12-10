//! Session facade, commands, transactions, undo, snapshots, diff, and frame cache for SesMotion.

pub mod commands;
pub mod preview;
pub mod session;
pub mod spec;
pub mod style;
pub mod transaction;

pub use commands::{apply_command, Command, CommandError};
pub use preview::{render_preview, PreviewFrameSummary, PreviewResult};
pub use sesmotion_core::{AspectRatio, StructuredError};
pub use sesmotion_encode::QualityPreset;
pub use session::{
    default_theme_tokens, ApplyResult, ExportFormat, HistoryAction, ProjectSummary, SceneSummary,
    Session, ValidationIssue, ValidationSeverity,
};
pub use spec::{build_spec, SpecOutput};
pub use style::{
    build_component_commands, bundled_fonts, component_specs, theme_spec,
    verify_bundled_font_licences, BundledFontInfo, ComponentKind, ComponentSpec, ThemeFonts,
    ThemeMotion, ThemeSizes, ThemeSpec,
};
pub use transaction::{diff_trees, DiffEntry, TransactionHistory};
