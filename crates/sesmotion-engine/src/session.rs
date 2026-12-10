//! Single [`Session`] facade in `sesmotion-engine` for CLI, MCP, and library callers.

use crate::commands::Command;
use crate::preview::{render_preview, PreviewResult};
use crate::spec::{build_spec, SpecOutput};
use crate::transaction::{DiffEntry, TransactionHistory};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sesmotion_anim::{evaluate_project, seconds_to_frames};
use sesmotion_core::{
    is_valid_snake_case, load_project_file, save_project_file, AspectRatio, Canvas, ItemRegistry,
    Project, Scene, SceneTree, StructuredError, SCHEMA_VERSION_V1,
};
use sesmotion_encode::{
    check_ffmpeg, export_project_cached, DoctorReport, ExportStats, FfmpegPipeSink, FrameCache,
    GifSink, PngSequenceSink, QualityPreset,
};
use sesmotion_render::{Rgba8, SoftwareRenderer};
use std::path::Path;

/// Export output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    /// H.264 MP4 via FFmpeg.
    Mp4,
    /// Numbered PNG sequence in a directory.
    PngSequence,
    /// Animated GIF.
    Gif,
}

/// History action for [`Session::history`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum HistoryAction {
    /// Undo the last applied batch on the active scene.
    Undo,
    /// Redo the last undone batch on the active scene.
    Redo,
    /// List snapshot cursor and count.
    List,
    /// Diff two snapshots by index.
    Diff {
        /// First snapshot index.
        a: usize,
        /// Second snapshot index.
        b: usize,
    },
}

/// Severity of a [`ValidationIssue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity {
    /// Blocking issue.
    Error,
    /// Non-blocking warning.
    Warn,
    /// Informational note.
    Info,
}

/// Structured validation issue with fix hint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// Issue severity.
    pub severity: ValidationSeverity,
    /// Machine-readable code (`E_*` or `W_*`).
    pub code: String,
    /// Path to offending scene/item/property.
    pub path: String,
    /// Human-readable description.
    pub message: String,
    /// Actionable fix hint.
    pub hint: String,
}

/// Compact summary of one scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSummary {
    /// Scene ID.
    pub id: String,
    /// Duration in seconds.
    pub duration: f64,
    /// Item IDs in z-order.
    pub item_ids: Vec<String>,
}

/// Compact project summary returned by `apply` and `get`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectSummary {
    /// Schema version.
    pub version: u32,
    /// Canvas width x height @ fps.
    pub width: u32,
    /// Canvas height.
    pub height: u32,
    /// Frames per second.
    pub fps: u32,
    /// Active theme name.
    pub theme: String,
    /// Scene summaries.
    pub scenes: Vec<SceneSummary>,
}

/// Result of [`Session::apply`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplyResult {
    /// Compact project summary after the batch.
    pub summary: ProjectSummary,
    /// Diff entries produced by the batch.
    pub diff: Vec<DiffEntry>,
}

/// Stateful editing and rendering session for a SesMotion project.
#[derive(Debug, Clone)]
pub struct Session {
    project: Project,
    active_scene: usize,
    histories: Vec<TransactionHistory>,
    registry: ItemRegistry,
    cache: FrameCache,
    theme_tokens: IndexMap<String, Rgba8>,
}

impl Session {
    /// Creates a new [`Session`] with one empty `intro` scene (3.0s).
    #[must_use]
    pub fn new(ratio: AspectRatio, fps: u32, theme: &str) -> Self {
        let (width, height) = match ratio {
            AspectRatio::R9x16 => (1080, 1920),
            AspectRatio::R16x9 => (1920, 1080),
            AspectRatio::R1x1 => (1080, 1080),
            AspectRatio::R4x5 => (1080, 1350),
        };
        let project = Project {
            version: SCHEMA_VERSION_V1,
            canvas: Canvas {
                ratio,
                width,
                height,
                fps: fps.max(1),
                background: Some("$bg".to_owned()),
            },
            theme: theme.to_owned(),
            scenes: vec![Scene {
                id: "intro".to_owned(),
                duration: 3.0,
                transition: None,
                camera: None,
                items: Vec::new(),
            }],
            audio_tracks: Vec::new(),
            markers: Vec::new(),
        };
        let registry = ItemRegistry::v1();
        let histories = vec![TransactionHistory::new(SceneTree::new(), registry.clone())];
        let theme_tokens = default_theme_tokens(theme);
        Self {
            project,
            active_scene: 0,
            histories,
            registry,
            cache: FrameCache::new(),
            theme_tokens,
        }
    }

    /// Creates a [`Session`] from an existing [`Project`].
    ///
    /// # Errors
    /// Returns [`StructuredError`] if any scene tree is invalid.
    pub fn from_project(project: Project) -> Result<Self, StructuredError> {
        let registry = ItemRegistry::v1();
        let mut histories = Vec::with_capacity(project.scenes.len());
        for scene in &project.scenes {
            let tree =
                SceneTree::from_items(&scene.items).map_err(|e| StructuredError::from(&e))?;
            histories.push(TransactionHistory::new(tree, registry.clone()));
        }
        let theme_tokens = default_theme_tokens(&project.theme);
        Ok(Self {
            project,
            active_scene: 0,
            histories,
            registry,
            cache: FrameCache::new(),
            theme_tokens,
        })
    }

    /// Loads a [`Session`] from a project JSON file on disk.
    ///
    /// # Errors
    /// Returns [`StructuredError`] on read or validation failure.
    pub fn load(path: &Path) -> Result<Self, StructuredError> {
        let project = load_project_file(path)?;
        Self::from_project(project)
    }

    /// Saves the current project to disk.
    ///
    /// # Errors
    /// Returns [`StructuredError`] on write failure.
    pub fn save(&self, path: &Path) -> Result<(), StructuredError> {
        save_project_file(path, &self.project)
    }

    /// Returns a reference to the underlying [`Project`].
    #[must_use]
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Returns a reference to the [`ItemRegistry`].
    #[must_use]
    pub fn registry(&self) -> &ItemRegistry {
        &self.registry
    }

    /// Returns the resolved theme token map.
    #[must_use]
    pub fn theme_tokens(&self) -> &IndexMap<String, Rgba8> {
        &self.theme_tokens
    }

    /// Returns a compact [`ProjectSummary`].
    #[must_use]
    pub fn summary(&self) -> ProjectSummary {
        let scenes = self
            .project
            .scenes
            .iter()
            .zip(self.histories.iter())
            .map(|(s, h)| {
                let item_ids = h
                    .tree()
                    .z_order_dfs()
                    .into_iter()
                    .filter_map(|idx| h.tree().node(idx).map(|n| n.id.clone()))
                    .collect();
                SceneSummary {
                    id: s.id.clone(),
                    duration: s.duration,
                    item_ids,
                }
            })
            .collect();
        ProjectSummary {
            version: self.project.version,
            width: self.project.canvas.width,
            height: self.project.canvas.height,
            fps: self.project.canvas.fps,
            theme: self.project.theme.clone(),
            scenes,
        }
    }

    /// Applies an atomic batch of [`Command`]s to `scene_id` (or the active scene).
    ///
    /// If any command fails, all changes in the batch are rolled back.
    ///
    /// # Errors
    /// Returns [`StructuredError`] on the first failing command.
    pub fn apply(
        &mut self,
        scene_id: Option<&str>,
        commands: &[Command],
    ) -> Result<ApplyResult, StructuredError> {
        let backup_project = self.project.clone();
        let backup_histories = self.histories.clone();
        let backup_active = self.active_scene;
        let backup_tokens = self.theme_tokens.clone();

        let result = self.apply_inner(scene_id, commands);
        if result.is_err() {
            self.project = backup_project;
            self.histories = backup_histories;
            self.active_scene = backup_active;
            self.theme_tokens = backup_tokens;
        }
        result
    }

    fn apply_inner(
        &mut self,
        scene_id: Option<&str>,
        commands: &[Command],
    ) -> Result<ApplyResult, StructuredError> {
        if let Some(sid) = scene_id {
            let idx = self
                .project
                .scenes
                .iter()
                .position(|s| s.id == sid)
                .ok_or_else(|| {
                    StructuredError::new(
                        "E_UNKNOWN_SCENE",
                        format!("scenes.{sid}"),
                        format!("unknown scene '{sid}'"),
                        "Check scene ids with `get` or add one with `scene_add`.",
                    )
                })?;
            self.active_scene = idx;
        }

        let mut all_diffs = Vec::new();
        let mut pending_tree_cmds = Vec::new();

        for cmd in commands {
            match cmd {
                Command::SceneAdd {
                    id,
                    duration,
                    transition,
                } => {
                    if !pending_tree_cmds.is_empty() {
                        let d = self.flush_tree_cmds(&pending_tree_cmds)?;
                        all_diffs.extend(d);
                        pending_tree_cmds.clear();
                    }
                    if !is_valid_snake_case(id) {
                        return Err(StructuredError::new(
                            "E_INVALID_ID",
                            format!("scenes.{id}"),
                            format!("invalid scene id '{id}': must be non-empty snake_case"),
                            "Use lowercase snake_case for scene ids.",
                        ));
                    }
                    if self.project.scenes.iter().any(|s| s.id == *id) {
                        return Err(StructuredError::new(
                            "E_DUPLICATE_SCENE",
                            format!("scenes.{id}"),
                            format!("duplicate scene id '{id}'"),
                            "Choose a unique scene id.",
                        ));
                    }
                    if !duration.is_finite() || *duration <= 0.0 {
                        return Err(StructuredError::new(
                            "E_INVALID_DURATION",
                            format!("scenes.{id}.duration"),
                            format!("invalid scene duration {duration}"),
                            "Provide a finite duration > 0 seconds.",
                        ));
                    }
                    self.project.scenes.push(Scene {
                        id: id.clone(),
                        duration: *duration,
                        transition: transition.clone(),
                        camera: None,
                        items: Vec::new(),
                    });
                    self.histories.push(TransactionHistory::new(
                        SceneTree::new(),
                        self.registry.clone(),
                    ));
                    self.active_scene = self.project.scenes.len() - 1;
                }
                Command::ThemeSet { theme } => {
                    self.project.theme = theme.clone();
                    self.theme_tokens = default_theme_tokens(theme);
                }
                other => {
                    pending_tree_cmds.push(other.clone());
                }
            }
        }

        if !pending_tree_cmds.is_empty() {
            let d = self.flush_tree_cmds(&pending_tree_cmds)?;
            all_diffs.extend(d);
        }

        Ok(ApplyResult {
            summary: self.summary(),
            diff: all_diffs,
        })
    }

    fn flush_tree_cmds(&mut self, cmds: &[Command]) -> Result<Vec<DiffEntry>, StructuredError> {
        let idx = self.active_scene;
        let history = self.histories.get_mut(idx).ok_or_else(|| {
            StructuredError::new(
                "E_UNKNOWN_SCENE",
                "scenes",
                "no active scene in project",
                "Add a scene with `scene_add` first.",
            )
        })?;
        let diffs = history.apply_batch(cmds).map_err(|e| {
            let item_id = match cmds.first() {
                Some(
                    Command::Add { id, .. }
                    | Command::Set { id, .. }
                    | Command::Remove { id }
                    | Command::Move { id, .. }
                    | Command::Group { id, .. }
                    | Command::Animate { id, .. },
                ) => id.as_str(),
                _ => "unknown",
            };
            e.to_structured(item_id)
        })?;
        self.project.scenes[idx].items = history.tree().to_items();
        Ok(diffs)
    }

    /// Returns the project summary, or a single item by `item_id`.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if `item_id` is not found.
    pub fn get(&self, item_id: Option<&str>) -> Result<Value, StructuredError> {
        let Some(id) = item_id else {
            return serde_json::to_value(self.summary()).map_err(|e| {
                StructuredError::new(
                    "E_SERIALIZE_FAILED",
                    "project",
                    e.to_string(),
                    "Check project state.",
                )
            });
        };

        for scene in &self.project.scenes {
            if let Some(found) = find_item_recursive(&scene.items, id) {
                return serde_json::to_value(found).map_err(|e| {
                    StructuredError::new(
                        "E_SERIALIZE_FAILED",
                        format!("items.{id}"),
                        e.to_string(),
                        "Check item state.",
                    )
                });
            }
        }

        Err(StructuredError::new(
            "E_UNKNOWN_ITEM",
            format!("items.{id}"),
            format!("unknown item '{id}'"),
            "Call `get` with no item_id to list available item ids.",
        ))
    }

    /// Runs `undo`, `redo`, `list`, or `diff` on the active scene's snapshot history.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if the active scene is missing or snapshot indices are invalid.
    pub fn history(&mut self, action: HistoryAction) -> Result<Value, StructuredError> {
        let idx = self.active_scene;
        let history = self.histories.get_mut(idx).ok_or_else(|| {
            StructuredError::new(
                "E_UNKNOWN_SCENE",
                "scenes",
                "no active scene",
                "Add a scene first.",
            )
        })?;

        match action {
            HistoryAction::Undo => {
                let changed = history.undo();
                if changed {
                    self.project.scenes[idx].items = history.tree().to_items();
                }
                Ok(json!({
                    "undone": changed,
                    "cursor": history.cursor(),
                    "snapshots": history.snapshot_count(),
                }))
            }
            HistoryAction::Redo => {
                let changed = history.redo();
                if changed {
                    self.project.scenes[idx].items = history.tree().to_items();
                }
                Ok(json!({
                    "redone": changed,
                    "cursor": history.cursor(),
                    "snapshots": history.snapshot_count(),
                }))
            }
            HistoryAction::List => Ok(json!({
                "cursor": history.cursor(),
                "snapshots": history.snapshot_count(),
            })),
            HistoryAction::Diff { a, b } => {
                let diff = history.diff_snapshots(a, b).ok_or_else(|| {
                    StructuredError::new(
                        "E_INVALID_SNAPSHOT",
                        "history",
                        format!("snapshot indices ({a}, {b}) out of range"),
                        format!("Use indices in 0..{}.", history.snapshot_count()),
                    )
                })?;
                Ok(json!({ "diff": diff }))
            }
        }
    }

    /// Validates the project and returns structured issues with fix hints.
    #[must_use]
    pub fn validate(&self) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        if self.project.scenes.is_empty() {
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                code: "E_NO_SCENES".to_owned(),
                path: "scenes".to_owned(),
                message: "project has no scenes".to_owned(),
                hint: "Add a scene using the `scene_add` command.".to_owned(),
            });
            return issues;
        }

        for scene in &self.project.scenes {
            let frames = seconds_to_frames(scene.duration, self.project.canvas.fps).unwrap_or(1);
            for f in [0, frames.saturating_sub(1)] {
                if let Err(e) = evaluate_project(&self.project, &self.registry, f, 0.0) {
                    issues.push(ValidationIssue {
                        severity: ValidationSeverity::Error,
                        code: "E_TIME_OUT_OF_SCENE".to_owned(),
                        path: format!("scenes.{}", scene.id),
                        message: e.to_string(),
                        hint: "Adjust animation `at`/`dur` or increase scene `duration`."
                            .to_owned(),
                    });
                    break;
                }
            }
        }
        issues
    }

    /// Checks FFmpeg availability (`sesmotion doctor`).
    #[must_use]
    pub fn doctor() -> DoctorReport {
        check_ffmpeg()
    }

    /// Returns the compact `spec` output (`P5-T4`).
    #[must_use]
    pub fn spec(&self) -> SpecOutput {
        build_spec()
    }

    /// Renders preview frames and an optional contact sheet (`P5-T5`).
    ///
    /// # Errors
    /// Returns [`StructuredError`] on rendering or file-writing failure.
    pub fn preview(
        &self,
        times_s: &[f64],
        contact_sheet_path: Option<&Path>,
        preview_width: Option<u32>,
    ) -> Result<PreviewResult, StructuredError> {
        render_preview(
            &self.project,
            &self.registry,
            &self.theme_tokens,
            times_s,
            contact_sheet_path,
            preview_width,
        )
    }

    /// Exports the project to `output_path` using `format` and `quality`.
    ///
    /// # Errors
    /// Returns [`StructuredError`] on encoding or I/O failure.
    pub fn export(
        &mut self,
        output_path: &Path,
        format: ExportFormat,
        quality: QualityPreset,
    ) -> Result<ExportStats, StructuredError> {
        let settings = quality.settings();
        let w = ((f64::from(self.project.canvas.width) * settings.resolution_scale).round() as u32)
            .max(1);
        let h = ((f64::from(self.project.canvas.height) * settings.resolution_scale).round()
            as u32)
            .max(1);

        let res = match format {
            ExportFormat::Mp4 => {
                let mut sink = FfmpegPipeSink::spawn(
                    output_path,
                    w,
                    h,
                    self.project.canvas.fps,
                    settings.crf,
                    settings.ffmpeg_preset,
                )
                .map_err(|e| {
                    StructuredError::new(
                        "E_EXPORT_FAILED",
                        output_path.display().to_string(),
                        e.to_string(),
                        "Run `sesmotion doctor` to verify FFmpeg is installed.",
                    )
                })?;
                export_project_cached(
                    &self.project,
                    &self.registry,
                    &SoftwareRenderer,
                    &self.theme_tokens,
                    &mut sink,
                    &mut self.cache,
                    settings.resolution_scale,
                    None,
                )
            }
            ExportFormat::PngSequence => {
                let mut sink = PngSequenceSink::new(output_path.to_path_buf());
                export_project_cached(
                    &self.project,
                    &self.registry,
                    &SoftwareRenderer,
                    &self.theme_tokens,
                    &mut sink,
                    &mut self.cache,
                    settings.resolution_scale,
                    None,
                )
            }
            ExportFormat::Gif => {
                let mut sink = GifSink::create(output_path, self.project.canvas.fps, true)
                    .map_err(|e| {
                        StructuredError::new(
                            "E_EXPORT_FAILED",
                            output_path.display().to_string(),
                            e.to_string(),
                            "Verify output path is writable.",
                        )
                    })?;
                export_project_cached(
                    &self.project,
                    &self.registry,
                    &SoftwareRenderer,
                    &self.theme_tokens,
                    &mut sink,
                    &mut self.cache,
                    settings.resolution_scale,
                    None,
                )
            }
        };

        res.map_err(|e| {
            StructuredError::new(
                "E_EXPORT_FAILED",
                output_path.display().to_string(),
                e.to_string(),
                "Check project scenes and output path.",
            )
        })
    }
}

fn find_item_recursive<'a>(
    items: &'a [sesmotion_core::Item],
    id: &str,
) -> Option<&'a sesmotion_core::Item> {
    for item in items {
        if item.id == id {
            return Some(item);
        }
        if let Some(found) = find_item_recursive(&item.children, id) {
            return Some(found);
        }
    }
    None
}

/// Returns built-in palette tokens for `theme`.
#[must_use]
pub fn default_theme_tokens(theme: &str) -> IndexMap<String, Rgba8> {
    let mut map = IndexMap::new();
    if theme == "default_light" {
        map.insert(
            "bg".to_owned(),
            Rgba8 {
                r: 248,
                g: 250,
                b: 252,
                a: 255,
            },
        );
        map.insert(
            "text".to_owned(),
            Rgba8 {
                r: 15,
                g: 23,
                b: 42,
                a: 255,
            },
        );
        map.insert(
            "accent".to_owned(),
            Rgba8 {
                r: 37,
                g: 99,
                b: 235,
                a: 255,
            },
        );
    } else {
        map.insert(
            "bg".to_owned(),
            Rgba8 {
                r: 15,
                g: 23,
                b: 42,
                a: 255,
            },
        );
        map.insert("text".to_owned(), Rgba8::WHITE);
        map.insert(
            "accent".to_owned(),
            Rgba8 {
                r: 56,
                g: 189,
                b: 248,
                a: 255,
            },
        );
    }
    map
}
