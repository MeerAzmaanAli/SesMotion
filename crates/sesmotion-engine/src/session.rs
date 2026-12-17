//! Single [`Session`] facade in `sesmotion-engine` for CLI, MCP, and library callers.

use crate::commands::Command;
use crate::macros::{MacroDef, MacroStore};
use crate::preview::{render_preview, PreviewResult};
use crate::spec::{build_spec_with_tools, SpecOutput};
use crate::transaction::{DiffEntry, TransactionHistory};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sesmotion_core::{
    is_valid_snake_case, load_project_file, save_project_file, AspectRatio, Canvas, Color,
    ItemRegistry, Project, Scene, SceneTree, StructuredError, SCHEMA_VERSION_V1,
};
use sesmotion_encode::{
    check_ffmpeg, export_project, media_has_audio_stream, mix_audio_tracks, mux_audio_into_mp4,
    write_wav_mono, DoctorReport, ExportStats, FfmpegPipeSink, FrameCache, GifSink,
    PngSequenceSink, QualityPreset, DEFAULT_SAMPLE_RATE,
};
use sesmotion_render::{Renderer, Rgba8, SoftwareRenderer};
use sesmotion_script::{
    default_personal_dir, project_tools_dir, validate_manifest, CanvasView, SandboxLimits,
    SceneItemView, SceneView, ToolDefinition, ToolManifest, ToolRegistry, ToolScope,
};
pub use sesmotion_validate::{
    PlatformProfile, RuleId, RuleSeverity, ValidationConfig, ValidationIssue, ValidationSeverity,
};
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

/// Extension lifecycle action for [`Session::extend`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ExtendAction {
    /// Validate and stage a custom tool definition (must pass `test` before registration).
    Define {
        /// Tool manifest (`name`, `description`, `params`, `example`, `version`).
        manifest: ToolManifest,
        /// JavaScript source code.
        script: String,
        /// Storage scope (`project` or `personal`).
        #[serde(default)]
        scope: ToolScope,
    },
    /// Run the tool's `example` on a scratch scene and run `validate`; registers only if both pass.
    Test {
        /// Name of a previously staged (or registered) tool to test.
        #[serde(default)]
        name: Option<String>,
        /// Optional inline manifest to test directly without staging first.
        #[serde(default)]
        manifest: Option<ToolManifest>,
        /// Optional inline script to test directly without staging first.
        #[serde(default)]
        script: Option<String>,
        /// Optional scope override when registering.
        #[serde(default)]
        scope: Option<ToolScope>,
    },
    /// List registered custom tools.
    List,
    /// Remove a custom tool by name.
    Remove {
        /// Tool name to remove.
        name: String,
        /// Optional scope (`project` or `personal`).
        #[serde(default)]
        scope: Option<ToolScope>,
    },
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
    #[allow(dead_code)]
    cache: FrameCache,
    theme_tokens: IndexMap<String, Rgba8>,
    macros: MacroStore,
    tool_registry: ToolRegistry,
    base_dir: Option<std::path::PathBuf>,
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
                motion_blur: None,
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
            tools: IndexMap::new(),
            paths: IndexMap::new(),
            feel: None,

            pack: None,
        };
        let registry = ItemRegistry::v1();
        let histories = vec![TransactionHistory::new(SceneTree::new(), registry.clone())];
        let theme_tokens = default_theme_tokens(theme);
        let tool_registry = ToolRegistry::new(None, default_personal_dir())
            .unwrap_or_else(|_| ToolRegistry::in_memory());
        Self {
            project,
            active_scene: 0,
            histories,
            registry,
            cache: FrameCache::new(),
            theme_tokens,
            macros: MacroStore::with_builtin_components(),
            tool_registry,
            base_dir: None,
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
        let tool_registry = ToolRegistry::new(None, default_personal_dir())
            .unwrap_or_else(|_| ToolRegistry::in_memory());
        Ok(Self {
            project,
            active_scene: 0,
            histories,
            registry,
            cache: FrameCache::new(),
            theme_tokens,
            macros: MacroStore::with_builtin_components(),
            tool_registry,
            base_dir: None,
        })
    }

    /// Loads a [`Session`] from a project JSON file on disk.
    ///
    /// # Errors
    /// Returns [`StructuredError`] on read or validation failure.
    pub fn load(path: &Path) -> Result<Self, StructuredError> {
        let project = load_project_file(path)?;
        let mut session = Self::from_project(project)?;
        session.base_dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf);
        session
            .tool_registry
            .set_project_dir(Some(project_tools_dir(path)))?;
        Ok(session)
    }

    /// Saves the current project to disk.
    ///
    /// # Errors
    /// Returns [`StructuredError`] on write failure.
    pub fn save(&self, path: &Path) -> Result<(), StructuredError> {
        save_project_file(path, &self.project)
    }

    fn resolve_asset_str(&self, raw: &str) -> String {
        let p = Path::new(raw);
        if p.is_absolute() {
            return raw.to_owned();
        }
        if let Some(ref base) = self.base_dir {
            let candidate = base.join(p);
            if candidate.exists() {
                return candidate.display().to_string();
            }
        }
        raw.to_owned()
    }

    fn resolve_project_assets(&self, verify_exists: bool) -> Result<Project, StructuredError> {
        let mut proj = self.project.clone();
        for scene in &mut proj.scenes {
            self.resolve_items_assets(&mut scene.items, verify_exists)?;
        }
        for track in &mut proj.audio_tracks {
            for clip in &mut track.clips {
                let resolved = self.resolve_asset_str(&clip.src);
                if verify_exists && !Path::new(&resolved).exists() {
                    return Err(StructuredError::new(
                        "E_MISSING_ASSET",
                        clip.src.clone(),
                        format!("missing audio asset '{}'", clip.src),
                        "Verify the audio path relative to the project file or working directory.",
                    ));
                }
                clip.src = resolved;
            }
        }
        Ok(proj)
    }

    fn resolve_items_assets(
        &self,
        items: &mut [sesmotion_core::Item],
        verify_exists: bool,
    ) -> Result<(), StructuredError> {
        use sesmotion_core::ItemType;
        for item in items.iter_mut() {
            match item.item_type {
                ItemType::Image | ItemType::Video => {
                    if let Some(src) = item
                        .props
                        .get("src")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                    {
                        let resolved = self.resolve_asset_str(&src);
                        if verify_exists && !Path::new(&resolved).exists() {
                            return Err(StructuredError::new(
                                "E_MISSING_ASSET",
                                format!("items.{}.src", item.id),
                                format!("missing asset '{src}' on '{}'", item.id),
                                "Check the asset path relative to the project file or CWD.",
                            ));
                        }
                        item.props.insert("src".to_owned(), Value::String(resolved));
                    }
                }
                ItemType::Svg => {
                    if let Some(src) = item
                        .props
                        .get("src")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.starts_with('<'))
                        .map(ToOwned::to_owned)
                    {
                        let resolved = self.resolve_asset_str(&src);
                        if verify_exists && !Path::new(&resolved).exists() {
                            return Err(StructuredError::new(
                                "E_MISSING_ASSET",
                                format!("items.{}.src", item.id),
                                format!("missing SVG asset '{src}' on '{}'", item.id),
                                "Check the SVG path or pass inline `<svg>...</svg>` XML.",
                            ));
                        }
                        item.props.insert("src".to_owned(), Value::String(resolved));
                    }
                }
                ItemType::Text => {
                    if let Some(font) = item
                        .props
                        .get("font")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                    {
                        let looks_like_file = font.ends_with(".ttf")
                            || font.ends_with(".otf")
                            || font.contains('/')
                            || font.contains('\\');
                        if looks_like_file {
                            let resolved = self.resolve_asset_str(&font);
                            if verify_exists && !Path::new(&resolved).exists() {
                                return Err(StructuredError::new(
                                    "E_MISSING_ASSET",
                                    format!("items.{}.font", item.id),
                                    format!("missing font file '{font}' on '{}'", item.id),
                                    "Check the font path relative to the project file or CWD.",
                                ));
                            }
                            item.props
                                .insert("font".to_owned(), Value::String(resolved));
                        }
                    }
                }
                ItemType::Chart => {
                    if let Some(ds) = item
                        .props
                        .get("data_src")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                    {
                        let resolved = self.resolve_asset_str(&ds);
                        if verify_exists && !Path::new(&resolved).exists() {
                            return Err(StructuredError::new(
                                "E_MISSING_ASSET",
                                format!("items.{}.data_src", item.id),
                                format!("missing chart data file '{ds}' on '{}'", item.id),
                                "Check the data_src path relative to the project file or CWD.",
                            ));
                        }
                        item.props
                            .insert("data_src".to_owned(), Value::String(resolved));
                    }
                }
                ItemType::Map => {
                    if let Some(svg) = item
                        .props
                        .get("svg_src")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                    {
                        let resolved = self.resolve_asset_str(&svg);
                        if verify_exists && !Path::new(&resolved).exists() {
                            return Err(StructuredError::new(
                                "E_MISSING_ASSET",
                                format!("items.{}.svg_src", item.id),
                                format!("missing map SVG '{svg}' on '{}'", item.id),
                                "Check svg_src path relative to the project file or CWD.",
                            ));
                        }
                        item.props
                            .insert("svg_src".to_owned(), Value::String(resolved));
                    }
                    if let Some(geo) = item
                        .props
                        .get("geojson")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.starts_with('{'))
                        .map(ToOwned::to_owned)
                    {
                        let resolved = self.resolve_asset_str(&geo);
                        if verify_exists && !Path::new(&resolved).exists() {
                            return Err(StructuredError::new(
                                "E_MISSING_ASSET",
                                format!("items.{}.geojson", item.id),
                                format!("missing GeoJSON file '{geo}' on '{}'", item.id),
                                "Check geojson file path or pass inline GeoJSON.",
                            ));
                        }
                        item.props
                            .insert("geojson".to_owned(), Value::String(resolved));
                    }
                }
                _ => {}
            }
            self.resolve_items_assets(&mut item.children, verify_exists)?;
        }
        Ok(())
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

    /// Returns a reference to the custom [`ToolRegistry`].
    #[must_use]
    pub fn tool_registry(&self) -> &ToolRegistry {
        &self.tool_registry
    }

    /// Returns a mutable reference to the custom [`ToolRegistry`].
    pub fn tool_registry_mut(&mut self) -> &mut ToolRegistry {
        &mut self.tool_registry
    }

    /// Builds a read-only [`SceneView`] of the active scene for scripted tools.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if there is no active scene.
    pub fn scene_view(&self) -> Result<SceneView, StructuredError> {
        let scene = self.project.scenes.get(self.active_scene).ok_or_else(|| {
            StructuredError::new(
                "E_UNKNOWN_SCENE",
                "scenes",
                "no active scene in project",
                "Add a scene with `scene_add` first.",
            )
        })?;
        let ratio = match self.project.canvas.ratio {
            AspectRatio::R16x9 => "16:9",
            AspectRatio::R9x16 => "9:16",
            AspectRatio::R1x1 => "1:1",
            AspectRatio::R4x5 => "4:5",
        };
        let mut items = Vec::new();
        collect_scene_item_views(&scene.items, None, &mut items);
        Ok(SceneView {
            id: scene.id.clone(),
            duration: scene.duration,
            canvas: CanvasView {
                width: self.project.canvas.width,
                height: self.project.canvas.height,
                fps: self.project.canvas.fps,
                ratio: ratio.to_owned(),
            },
            items,
        })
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
                Command::PathSet { name, path } => {
                    if !is_valid_snake_case(name) {
                        return Err(StructuredError::new(
                            "E_INVALID_ID",
                            format!("paths.{name}"),
                            format!("invalid path name '{name}': must be snake_case"),
                            "Use lowercase letters, digits, and underscores.",
                        ));
                    }
                    self.project.paths.insert(name.clone(), path.clone());
                }
                Command::PathOp {
                    op,
                    path,
                    out,
                    out_b,
                    u,
                    distance,
                    tolerance,
                    iterations,
                } => {
                    let asset = self.project.paths.get(path).ok_or_else(|| {
                        StructuredError::new(
                            "E_PATH_NOT_FOUND",
                            format!("paths.{path}"),
                            format!("unknown path '{path}'"),
                            "Define the path first with `path_set`.",
                        )
                    })?;
                    let compiled = sesmotion_anim::CompiledPath::compile(asset).map_err(|msg| {
                        StructuredError::new(
                            "E_PATH_INVALID",
                            format!("paths.{path}"),
                            msg,
                            "Provide a valid non-empty path.",
                        )
                    })?;
                    let dest_a = out.clone().unwrap_or_else(|| path.clone());
                    if !is_valid_snake_case(&dest_a) {
                        return Err(StructuredError::new(
                            "E_INVALID_ID",
                            format!("paths.{dest_a}"),
                            format!("invalid path name '{dest_a}': must be snake_case"),
                            "Use lowercase letters, digits, and underscores.",
                        ));
                    }
                    match op.as_str() {
                        "reverse" => {
                            let res = compiled.reverse().map_err(|msg| {
                                StructuredError::new(
                                    "E_PATH_OP",
                                    format!("paths.{path}"),
                                    msg,
                                    "Check path geometry.",
                                )
                            })?;
                            self.project.paths.insert(dest_a, res.to_path_asset());
                        }
                        "split" => {
                            let (a, b) = compiled.split(u.unwrap_or(0.5)).map_err(|msg| {
                                StructuredError::new(
                                    "E_PATH_OP",
                                    format!("paths.{path}"),
                                    msg,
                                    "Provide u in 0.0..=1.0.",
                                )
                            })?;
                            let dest_b = out_b.clone().unwrap_or_else(|| format!("{dest_a}_b"));
                            if !is_valid_snake_case(&dest_b) {
                                return Err(StructuredError::new(
                                    "E_INVALID_ID",
                                    format!("paths.{dest_b}"),
                                    format!("invalid path name '{dest_b}': must be snake_case"),
                                    "Use lowercase letters, digits, and underscores.",
                                ));
                            }
                            self.project.paths.insert(dest_a, a.to_path_asset());
                            self.project.paths.insert(dest_b, b.to_path_asset());
                        }
                        "offset" => {
                            let res = compiled.offset(distance.unwrap_or(10.0)).map_err(|msg| {
                                StructuredError::new(
                                    "E_PATH_OP",
                                    format!("paths.{path}"),
                                    msg,
                                    "Provide finite distance.",
                                )
                            })?;
                            self.project.paths.insert(dest_a, res.to_path_asset());
                        }
                        "simplify" => {
                            let res =
                                compiled.simplify(tolerance.unwrap_or(2.0)).map_err(|msg| {
                                    StructuredError::new(
                                        "E_PATH_OP",
                                        format!("paths.{path}"),
                                        msg,
                                        "Provide tolerance >= 0.",
                                    )
                                })?;
                            self.project.paths.insert(dest_a, res.to_path_asset());
                        }
                        "smooth_corners" => {
                            let res = compiled.smooth_corners(iterations.unwrap_or(2)).map_err(
                                |msg| {
                                    StructuredError::new(
                                        "E_PATH_OP",
                                        format!("paths.{path}"),
                                        msg,
                                        "Provide valid iterations.",
                                    )
                                },
                            )?;
                            self.project.paths.insert(dest_a, res.to_path_asset());
                        }
                        other => {
                            return Err(StructuredError::new(
                                "E_PATH_OP",
                                format!("paths.{path}"),
                                format!("unknown path_op '{other}'"),
                                "Use one of: reverse, split, offset, simplify, smooth_corners.",
                            ));
                        }
                    }
                }
                Command::Transition { scene, kind, dur } => {
                    let target_idx = match scene {
                        Some(sid) => self
                            .project
                            .scenes
                            .iter()
                            .position(|s| s.id == *sid)
                            .ok_or_else(|| {
                                StructuredError::new(
                                    "E_UNKNOWN_SCENE",
                                    format!("scenes.{sid}"),
                                    format!("unknown scene '{sid}'"),
                                    "Check available scene IDs via `get`.",
                                )
                            })?,
                        None => self.active_scene,
                    };
                    if let Some(s) = self.project.scenes.get_mut(target_idx) {
                        s.transition = Some(sesmotion_core::Transition {
                            kind: *kind,
                            dur: Some(dur.unwrap_or(0.4)),
                        });
                    }
                }
                Command::FeelSet { feel } => {
                    self.project.feel = Some(*feel);
                }
                Command::PackSet { pack } => {
                    self.project.pack = pack.clone();
                    if let Some(p) = pack.as_deref() {
                        let bg_is_default = self
                            .project
                            .canvas
                            .background
                            .as_deref()
                            .is_none_or(|b| b == "$bg");
                        match p {
                            "pack:paper_collage" => {
                                if self.project.feel.is_none() {
                                    self.project.feel = Some(sesmotion_core::Feel::Bouncy);
                                }
                                if bg_is_default {
                                    self.project.canvas.background = Some("#F4E9D8".to_owned());
                                }
                            }
                            "pack:kinetic_type" => {
                                if self.project.feel.is_none() {
                                    self.project.feel = Some(sesmotion_core::Feel::Snappy);
                                }
                                if bg_is_default {
                                    self.project.canvas.background = Some("#0E1116".to_owned());
                                }
                            }
                            "pack:flat_explainer" => {
                                if self.project.feel.is_none() {
                                    self.project.feel = Some(sesmotion_core::Feel::Smooth);
                                }
                                if bg_is_default {
                                    self.project.canvas.background = Some("#F8FAFC".to_owned());
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Command::ThemeSet { theme } => {
                    self.project.theme = theme.clone();
                    self.theme_tokens = default_theme_tokens(theme);
                }
                Command::Component { kind, id, params } => {
                    let parsed_kind = match kind.as_str() {
                        "title_card" => crate::style::ComponentKind::TitleCard,
                        "lower_third" => crate::style::ComponentKind::LowerThird,
                        "stat_card" => crate::style::ComponentKind::StatCard,
                        "callout" => crate::style::ComponentKind::Callout,
                        other => {
                            return Err(StructuredError::new(
                                "E_UNKNOWN_COMPONENT",
                                "command.component.kind",
                                format!("unknown component '{other}'"),
                                "Use one of: title_card, lower_third, stat_card, callout.",
                            ));
                        }
                    };
                    let comp_cmds =
                        crate::style::build_component_commands(parsed_kind, id, params)?;
                    pending_tree_cmds.extend(comp_cmds);
                }
                Command::Captions {
                    src,
                    id_prefix,
                    preset,
                } => {
                    let raw_text = if std::path::Path::new(src).exists() {
                        std::fs::read_to_string(src).map_err(|e| {
                            StructuredError::new(
                                "E_IO_READ",
                                src,
                                e.to_string(),
                                "Verify the caption file exists and is readable.",
                            )
                        })?
                    } else if let Some(base) = &self.base_dir {
                        let rel = base.join(src);
                        if rel.exists() {
                            std::fs::read_to_string(&rel).map_err(|e| {
                                StructuredError::new(
                                    "E_IO_READ",
                                    rel.display().to_string(),
                                    e.to_string(),
                                    "Verify the caption file is readable.",
                                )
                            })?
                        } else {
                            src.clone()
                        }
                    } else {
                        src.clone()
                    };
                    let words = if raw_text.trim_start().starts_with('[')
                        || raw_text.trim_start().starts_with('{')
                    {
                        sesmotion_anim::parse_word_timings_json(&raw_text)
                    } else {
                        sesmotion_anim::parse_srt_word_timings(&raw_text)
                    }
                    .map_err(|e| {
                        StructuredError::new(
                            "E_INVALID_CAPTIONS",
                            "command.captions",
                            e.to_string(),
                            "Provide valid SRT or JSON word-timing captions.",
                        )
                    })?;
                    let mut style = sesmotion_anim::CaptionStyle::default();
                    if let Some(p) = preset {
                        style.preset = p.clone();
                    }
                    let prefix = id_prefix.as_deref().unwrap_or("cap");
                    let (cap_items, cap_markers) =
                        sesmotion_anim::build_caption_items(&words, prefix, &style);
                    self.project.markers.extend(cap_markers);
                    for item in cap_items {
                        pending_tree_cmds.push(Command::Add {
                            id: item.id,
                            item_type: item.item_type,
                            props: item.props,
                            anims: item.anims,
                            parent: None,
                            z_index: None,
                            z: item.z,
                            pivot: item.pivot,
                        });
                    }
                }
                Command::Tool { name, args } => {
                    if !pending_tree_cmds.is_empty() {
                        let d = self.flush_tree_cmds(&pending_tree_cmds)?;
                        all_diffs.extend(d);
                        pending_tree_cmds.clear();
                    }
                    let scene_view = self.scene_view()?;
                    let (manifest, raw_cmds) = self.tool_registry.run_tool(
                        name,
                        args,
                        &scene_view,
                        SandboxLimits::default(),
                    )?;
                    let tool_name = manifest.name.clone();
                    let tool_version = manifest.version.clone();
                    let mut tool_cmds = Vec::with_capacity(raw_cmds.len());
                    for (idx, raw) in raw_cmds.into_iter().enumerate() {
                        let parsed: Command = serde_json::from_value(raw).map_err(|e| {
                            StructuredError::new(
                                "E_SCRIPT_INVALID_OUTPUT",
                                format!("tool.{tool_name}.commands[{idx}]"),
                                format!("tool '{tool_name}' emitted invalid command {idx}: {e}"),
                                "Ensure the tool script returns valid SesMotion command objects.",
                            )
                        })?;
                        if matches!(parsed, Command::Tool { .. }) {
                            return Err(StructuredError::new(
                                "E_SCRIPT_RECURSIVE_TOOL",
                                format!("tool.{tool_name}.commands[{idx}]"),
                                "custom tools cannot invoke other custom tools",
                                "Emit primitive scene commands (`add`, `set`, `group`, `animate`, etc.).",
                            ));
                        }
                        tool_cmds.push(parsed);
                    }
                    self.project.tools.insert(tool_name, tool_version);
                    let sub_res = self.apply_inner(None, &tool_cmds)?;
                    all_diffs.extend(sub_res.diff);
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
                Some(Command::FollowPath { id: Some(id), .. }) => id.as_str(),
                Some(Command::FollowPath { items, .. }) => {
                    items.first().map_or("follow_path", String::as_str)
                }
                Some(Command::Motion { id: Some(id), .. }) => id.as_str(),
                Some(Command::Motion { items, .. }) => {
                    items.first().map_or("motion", String::as_str)
                }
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

    /// Measures the exact rendered pixel bounding box of `item_id` at `time_s` (`P52`, `P58`).
    ///
    /// # Errors
    /// Returns [`StructuredError`] if `item_id` is missing or evaluation/rendering fails.
    pub fn measure(&self, item_id: &str, time_s: f64) -> Result<Value, StructuredError> {
        let proj = self.resolve_project_assets(false)?;
        let fps = proj.canvas.fps.max(1);
        let frame = (time_s.max(0.0) * f64::from(fps)).round() as u64;
        let sample =
            sesmotion_anim::evaluate_project(&proj, &self.registry, frame, 0.0).map_err(|e| {
                StructuredError::new(
                    "E_MEASURE_FAILED",
                    format!("items.{item_id}"),
                    e.to_string(),
                    "Ensure project scenes and animations are valid at this time.",
                )
            })?;
        let eval = match sample {
            sesmotion_anim::TimelineSample::Single(ev) => ev,
            sesmotion_anim::TimelineSample::Transition { from, .. } => from,
        };
        let tokens = effective_theme_tokens(&proj, &self.theme_tokens);
        let mut dl = sesmotion_render::build_display_list_with_paths(
            &eval.tree,
            &self.registry,
            proj.canvas.width,
            proj.canvas.height,
            Rgba8::TRANSPARENT,
            &tokens,
            &proj.paths,
        )
        .map_err(|e| {
            StructuredError::new(
                "E_MEASURE_FAILED",
                format!("items.{item_id}"),
                e.to_string(),
                "Check item properties.",
            )
        })?;
        let prefix = format!("{item_id}_");
        dl.ops
            .retain(|op| op.item_id == item_id || op.item_id.starts_with(&prefix));
        if dl.ops.is_empty() {
            return Err(StructuredError::new(
                "E_UNKNOWN_ITEM",
                format!("items.{item_id}"),
                format!("item '{item_id}' not found or produced no draw ops at {time_s}s"),
                "Call `get` to inspect available item IDs.",
            ));
        }
        let fb = SoftwareRenderer.render(&dl).map_err(|e| {
            StructuredError::new(
                "E_MEASURE_FAILED",
                format!("items.{item_id}"),
                e.to_string(),
                "Check item properties and assets.",
            )
        })?;
        let (mut min_x, mut min_y) = (fb.width, fb.height);
        let (mut max_x, mut max_y) = (0_u32, 0_u32);
        let mut lit_px = 0_u64;
        for py in 0..fb.height {
            let row = (py as usize) * (fb.width as usize) * 4;
            for px in 0..fb.width {
                if fb.rgba[row + (px as usize) * 4 + 3] > 0 {
                    min_x = min_x.min(px);
                    min_y = min_y.min(py);
                    max_x = max_x.max(px);
                    max_y = max_y.max(py);
                    lit_px += 1;
                }
            }
        }
        if lit_px == 0 {
            return Ok(json!({
                "id": item_id,
                "time_s": time_s,
                "visible": false,
                "x": 0,
                "y": 0,
                "width": 0,
                "height": 0,
                "lit_pixels": 0,
            }));
        }
        Ok(json!({
            "id": item_id,
            "time_s": time_s,
            "visible": true,
            "x": min_x,
            "y": min_y,
            "width": max_x - min_x + 1,
            "height": max_y - min_y + 1,
            "lit_pixels": lit_px,
        }))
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
        let profile = PlatformProfile::for_aspect_ratio(self.project.canvas.ratio);
        let config = ValidationConfig::for_platform(profile);
        self.validate_with_config(&config)
    }

    /// Validates the project using a custom [`ValidationConfig`].
    #[must_use]
    pub fn validate_with_config(&self, config: &ValidationConfig) -> Vec<ValidationIssue> {
        let theme_tokens: IndexMap<String, Color> = default_theme_tokens(&self.project.theme)
            .into_iter()
            .map(|(k, c)| {
                (
                    k,
                    Color::Rgba {
                        r: c.r,
                        g: c.g,
                        b: c.b,
                        a: c.a,
                    },
                )
            })
            .collect();
        let resolved_proj = self
            .resolve_project_assets(false)
            .unwrap_or_else(|_| self.project.clone());
        let issues = sesmotion_validate::validate_project(
            &resolved_proj,
            &self.registry,
            config,
            &theme_tokens,
        );
        for issue in &issues {
            if matches!(
                issue.code.as_str(),
                "E_UNKNOWN_PROP" | "W_FALLBACK_RASTER" | "E_UNSUPPORTED" | "W_PACK_UNKNOWN"
            ) {
                let _ = crate::hardening::log_capability_gap(
                    Path::new(".sesmotion/gaps.jsonl"),
                    &crate::hardening::GapLogEntry {
                        feature_key: format!("{}:{}", issue.code, issue.path),
                        code: issue.code.clone(),
                        context: self
                            .base_dir
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default(),
                    },
                );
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
        build_spec_with_tools(&self.tool_registry)
    }

    /// Returns a tiered specification view (`tier` 1, 2, or 3) (`D-018`, `P19-T8`).
    #[must_use]
    pub fn spec_tier(&self, tier: u8) -> Value {
        crate::spec::spec_for_tier(tier, &self.tool_registry)
    }

    /// Runs agent-vision inspection (`P19-T1`..`P19-T8`).
    ///
    /// # Errors
    /// Returns [`StructuredError`] on invalid kind/range or render failure.
    pub fn inspect(
        &self,
        req: &crate::inspect::InspectRequest<'_>,
    ) -> Result<crate::inspect::InspectOutput, StructuredError> {
        let proj = self
            .resolve_project_assets(false)
            .unwrap_or_else(|_| self.project.clone());
        let tokens = effective_theme_tokens(&proj, &self.theme_tokens);
        crate::inspect::inspect_project(&proj, &self.registry, &tokens, req)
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
        let proj = self.resolve_project_assets(true)?;
        let tokens = effective_theme_tokens(&proj, &self.theme_tokens);
        render_preview(
            &proj,
            &self.registry,
            &tokens,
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
        let mut proj = self.resolve_project_assets(true)?;
        let total_frames = sesmotion_anim::total_project_frames(&proj).map_err(|e| {
            StructuredError::new(
                "E_EXPORT_FAILED",
                output_path.display().to_string(),
                e.to_string(),
                "Check scene durations and canvas fps.",
            )
        })?;
        if total_frames == 0 {
            return Err(StructuredError::new(
                "E_NO_FRAMES",
                output_path.display().to_string(),
                "project has 0 frames to export",
                "Add at least one scene with positive duration.",
            ));
        }

        let settings = quality.settings();
        let w = ((f64::from(self.project.canvas.width) * settings.resolution_scale).round() as u32)
            .max(1);
        let h = ((f64::from(self.project.canvas.height) * settings.resolution_scale).round()
            as u32)
            .max(1);

        let tokens = effective_theme_tokens(&proj, &self.theme_tokens);
        let res = match format {
            ExportFormat::Mp4 => {
                if !w.is_multiple_of(2) || !h.is_multiple_of(2) {
                    return Err(StructuredError::new(
                        "E_INVALID_DIMENSIONS",
                        output_path.display().to_string(),
                        format!("MP4 H.264 requires even dimensions, got {w}x{h}"),
                        "Use even canvas width/height (e.g. divisible by 4 if exporting draft quality).",
                    ));
                }
                append_video_audio_tracks(&mut proj);
                let has_audio = proj.audio_tracks.iter().any(|t| !t.clips.is_empty());
                let pre_mixed_audio = if has_audio {
                    let total_dur: f64 = proj.scenes.iter().map(|s| s.duration).sum();
                    Some(
                        mix_audio_tracks(&proj.audio_tracks, total_dur, DEFAULT_SAMPLE_RATE)
                            .map_err(|e| {
                                StructuredError::new(
                                    "E_EXPORT_FAILED",
                                    output_path.display().to_string(),
                                    e.to_string(),
                                    "Check audio clip paths and WAV format.",
                                )
                            })?,
                    )
                } else {
                    None
                };

                let video_target = if has_audio {
                    output_path.with_extension("video_tmp.mp4")
                } else {
                    output_path.to_path_buf()
                };
                let mut sink = FfmpegPipeSink::spawn(
                    &video_target,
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
                let stats = if total_frames <= 180 {
                    if let Some(ref base) = self.base_dir {
                        hydrate_disk_cache(&proj, base, w, h, &tokens, &mut self.cache);
                    }
                    let r = sesmotion_encode::export_project_cached(
                        &proj,
                        &self.registry,
                        &SoftwareRenderer,
                        &tokens,
                        &mut sink,
                        &mut self.cache,
                        settings.resolution_scale,
                        None,
                    );
                    if r.is_ok() {
                        if let Some(ref base) = self.base_dir {
                            flush_disk_cache(base, &self.cache);
                        }
                    }
                    r
                } else {
                    export_project(
                        &proj,
                        &self.registry,
                        &SoftwareRenderer,
                        &tokens,
                        &mut sink,
                        settings.resolution_scale,
                        None,
                    )
                };
                if let Some(samples) = pre_mixed_audio {
                    if stats.is_ok() {
                        let wav_tmp = output_path.with_extension("mix_tmp.wav");
                        write_wav_mono(&wav_tmp, DEFAULT_SAMPLE_RATE, &samples).map_err(|e| {
                            StructuredError::new(
                                "E_EXPORT_FAILED",
                                wav_tmp.display().to_string(),
                                e.to_string(),
                                "Check temporary WAV write permissions.",
                            )
                        })?;
                        let mux_res = mux_audio_into_mp4(&video_target, &wav_tmp, output_path);
                        let _ = std::fs::remove_file(&video_target);
                        let _ = std::fs::remove_file(&wav_tmp);
                        mux_res.map_err(|e| {
                            StructuredError::new(
                                "E_EXPORT_FAILED",
                                output_path.display().to_string(),
                                e.to_string(),
                                "Verify FFmpeg supports AAC audio muxing.",
                            )
                        })?;
                    } else {
                        let _ = std::fs::remove_file(&video_target);
                    }
                }
                stats
            }
            ExportFormat::PngSequence => {
                let mut sink = PngSequenceSink::new(output_path.to_path_buf());
                if total_frames <= 180 {
                    if let Some(ref base) = self.base_dir {
                        hydrate_disk_cache(&proj, base, w, h, &tokens, &mut self.cache);
                    }
                    let r = sesmotion_encode::export_project_cached(
                        &proj,
                        &self.registry,
                        &SoftwareRenderer,
                        &tokens,
                        &mut sink,
                        &mut self.cache,
                        settings.resolution_scale,
                        None,
                    );
                    if r.is_ok() {
                        if let Some(ref base) = self.base_dir {
                            flush_disk_cache(base, &self.cache);
                        }
                    }
                    r
                } else {
                    export_project(
                        &proj,
                        &self.registry,
                        &SoftwareRenderer,
                        &tokens,
                        &mut sink,
                        settings.resolution_scale,
                        None,
                    )
                }
            }
            ExportFormat::Gif => {
                let mut sink =
                    GifSink::create(output_path, proj.canvas.fps, true).map_err(|e| {
                        StructuredError::new(
                            "E_EXPORT_FAILED",
                            output_path.display().to_string(),
                            e.to_string(),
                            "Verify output path is writable.",
                        )
                    })?;
                export_project(
                    &proj,
                    &self.registry,
                    &SoftwareRenderer,
                    &tokens,
                    &mut sink,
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

    /// Defines or replaces a named, parameterized macro in this session.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if the macro definition is invalid.
    pub fn define_macro(&mut self, def: MacroDef) -> Result<(), StructuredError> {
        self.macros.define(def)
    }

    /// Expands and applies a named macro with `args` in a single atomic transaction.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if expansion or command application fails.
    pub fn run_macro(
        &mut self,
        name: &str,
        args: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<ApplyResult, StructuredError> {
        let commands = self.macros.expand(name, args)?;
        self.apply(None, &commands)
    }

    /// Returns a reference to the session's macro store.
    #[must_use]
    pub fn macros(&self) -> &MacroStore {
        &self.macros
    }

    /// Returns a mutable reference to the session's macro store.
    pub fn macros_mut(&mut self) -> &mut MacroStore {
        &mut self.macros
    }

    /// Runs the `extend` lifecycle (`define`, `test`, `list`, `remove`) for custom scripted tools.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if manifest validation, script execution, or `validate` fails.
    pub fn extend(&mut self, action: ExtendAction) -> Result<Value, StructuredError> {
        match action {
            ExtendAction::Define {
                manifest,
                script,
                scope,
            } => {
                let name = manifest.name.clone();
                let version = manifest.version.clone();
                self.tool_registry.stage(
                    ToolDefinition {
                        manifest,
                        script,
                        scope,
                    },
                    scope,
                )?;
                Ok(json!({
                    "status": "staged",
                    "name": name,
                    "version": version,
                    "scope": scope,
                }))
            }
            ExtendAction::Test {
                name,
                manifest,
                script,
                scope,
            } => {
                let mut def = match (manifest, script) {
                    (Some(m), Some(s)) => ToolDefinition {
                        manifest: m,
                        script: s,
                        scope: scope.unwrap_or(ToolScope::Project),
                    },
                    _ => {
                        let tool_name = name.ok_or_else(|| {
                            StructuredError::new(
                                "E_MISSING_TOOL_NAME",
                                "extend.test.name",
                                "extend test requires `name` (or inline `manifest` and `script`)",
                                "Pass `name` of a defined tool, or provide `manifest` and `script`.",
                            )
                        })?;
                        self.tool_registry
                            .get_staged(&tool_name)
                            .cloned()
                            .or_else(|| self.tool_registry.get(&tool_name).cloned())
                            .ok_or_else(|| {
                                StructuredError::new(
                                    "E_UNKNOWN_TOOL",
                                    format!("tool.{tool_name}"),
                                    format!("tool '{tool_name}' is not staged or registered"),
                                    "Call `extend define` first to stage the tool.",
                                )
                            })?
                    }
                };
                if let Some(s) = scope {
                    def.scope = s;
                }
                validate_manifest(&def.manifest)?;

                let mut scratch = Session::new(
                    self.project.canvas.ratio,
                    self.project.canvas.fps,
                    &self.project.theme,
                );
                scratch.tool_registry = ToolRegistry::in_memory();
                scratch
                    .tool_registry
                    .register(def.clone(), ToolScope::Project)?;

                let tool_name = def.manifest.name.clone();
                let example = def.manifest.example.clone();
                let apply_res = scratch.apply(
                    None,
                    &[Command::Tool {
                        name: tool_name.clone(),
                        args: example,
                    }],
                )?;
                let issues = scratch.validate();
                let errors: Vec<&ValidationIssue> = issues
                    .iter()
                    .filter(|i| matches!(i.severity, ValidationSeverity::Error))
                    .collect();
                if let Some(first) = errors.first() {
                    return Err(StructuredError::new(
                        "E_TOOL_TEST_VALIDATE_FAILED",
                        format!("tool.{tool_name}.test"),
                        format!(
                            "tool '{tool_name}' failed validation with {} error(s): {}",
                            errors.len(),
                            first.message
                        ),
                        first.hint.clone(),
                    ));
                }

                let target_scope = def.scope;
                let version = def.manifest.version.clone();
                self.tool_registry.register(def, target_scope)?;
                let _ = self.tool_registry.unstage(&tool_name);
                let items_created = apply_res
                    .summary
                    .scenes
                    .first()
                    .map_or(0, |s| s.item_ids.len());
                Ok(json!({
                    "status": "registered",
                    "name": tool_name,
                    "version": version,
                    "scope": target_scope,
                    "items_created": items_created,
                    "issues": issues,
                }))
            }
            ExtendAction::List => {
                let tools: Vec<Value> = self
                    .tool_registry
                    .list()
                    .into_iter()
                    .map(|t| {
                        json!({
                            "name": t.manifest.name,
                            "version": t.manifest.version,
                            "description": t.manifest.description,
                            "scope": t.scope,
                            "params": t.manifest.params,
                        })
                    })
                    .collect();
                Ok(json!({ "tools": tools }))
            }
            ExtendAction::Remove { name, scope } => {
                let removed_reg = self.tool_registry.remove(&name, scope)?;
                let removed_staged = self.tool_registry.unstage(&name)?;
                Ok(json!({
                    "removed": removed_reg || removed_staged,
                    "name": name,
                }))
            }
        }
    }
}

fn collect_scene_item_views(
    items: &[sesmotion_core::Item],
    parent: Option<&str>,
    out: &mut Vec<SceneItemView>,
) {
    for item in items {
        let item_type = match item.item_type {
            sesmotion_core::ItemType::Text => "text",
            sesmotion_core::ItemType::Rect => "rect",
            sesmotion_core::ItemType::Ellipse => "ellipse",
            sesmotion_core::ItemType::Line => "line",
            sesmotion_core::ItemType::Path => "path",
            sesmotion_core::ItemType::Image => "image",
            sesmotion_core::ItemType::Svg => "svg",
            sesmotion_core::ItemType::Group => "group",
            sesmotion_core::ItemType::Chart => "chart",
            sesmotion_core::ItemType::Map => "map",
            sesmotion_core::ItemType::Video => "video",
            sesmotion_core::ItemType::Precomp => "precomp",
        };
        out.push(SceneItemView {
            id: item.id.clone(),
            item_type: item_type.to_owned(),
            parent: parent.map(str::to_owned),
        });
        if !item.children.is_empty() {
            collect_scene_item_views(&item.children, Some(item.id.as_str()), out);
        }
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
    crate::style::theme_spec(theme).palette
}

fn append_video_audio_tracks(proj: &mut Project) {
    fn collect_video_clips(
        items: &[sesmotion_core::Item],
        scene_start: f64,
        scene_dur: f64,
        clips: &mut Vec<sesmotion_core::AudioClip>,
    ) {
        for item in items {
            if item.item_type == sesmotion_core::ItemType::Video {
                let muted = item
                    .props
                    .get("mute")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if !muted {
                    if let Some(src) = item.props.get("src").and_then(Value::as_str) {
                        let p = Path::new(src);
                        if media_has_audio_stream(p) {
                            let trim_start = item
                                .props
                                .get("trim_start")
                                .and_then(Value::as_f64)
                                .unwrap_or(0.0)
                                .max(0.0);
                            let speed = item
                                .props
                                .get("speed")
                                .and_then(Value::as_f64)
                                .unwrap_or(1.0)
                                .max(0.1);
                            let trim_end = item.props.get("trim_end").and_then(Value::as_f64);
                            let max_dur = trim_end
                                .map(|end| ((end - trim_start).max(0.0)) / speed)
                                .unwrap_or(scene_dur)
                                .min(scene_dur);
                            if max_dur > 0.0 {
                                let effective_src = if (speed - 1.0).abs() > 1e-3 {
                                    format!("{src}#speed={speed}")
                                } else {
                                    src.to_owned()
                                };
                                clips.push(sesmotion_core::AudioClip {
                                    src: effective_src,
                                    start: scene_start,
                                    offset: trim_start,
                                    dur: Some(max_dur),
                                    fade_in: 0.0,
                                    fade_out: 0.0,
                                    volume: 1.0,
                                });
                            }
                        }
                    }
                }
            }
            collect_video_clips(&item.children, scene_start, scene_dur, clips);
        }
    }

    let mut video_clips = Vec::new();
    let mut t = 0.0f64;
    for scene in &proj.scenes {
        collect_video_clips(&scene.items, t, scene.duration, &mut video_clips);
        t += scene.duration.max(0.0);
    }
    if !video_clips.is_empty() {
        proj.audio_tracks.push(sesmotion_core::AudioTrack {
            id: "_video_audio".to_owned(),
            role: Some("sfx".to_owned()),
            clips: video_clips,
            volume: 1.0,
            duck_under: None,
            duck_db: None,
        });
    }
}

fn effective_theme_tokens(
    proj: &Project,
    base: &IndexMap<String, Rgba8>,
) -> IndexMap<String, Rgba8> {
    let mut out = base.clone();
    match proj.pack.as_deref() {
        Some("pack:paper_collage") => {
            out.insert(
                "bg".to_owned(),
                Rgba8 {
                    r: 244,
                    g: 233,
                    b: 216,
                    a: 255,
                },
            );
            out.insert(
                "surface".to_owned(),
                Rgba8 {
                    r: 234,
                    g: 218,
                    b: 194,
                    a: 255,
                },
            );
            out.insert(
                "fg".to_owned(),
                Rgba8 {
                    r: 30,
                    g: 27,
                    b: 24,
                    a: 255,
                },
            );
            out.insert(
                "accent".to_owned(),
                Rgba8 {
                    r: 217,
                    g: 107,
                    b: 39,
                    a: 255,
                },
            );
        }
        Some("pack:kinetic_type") => {
            out.insert(
                "bg".to_owned(),
                Rgba8 {
                    r: 14,
                    g: 17,
                    b: 22,
                    a: 255,
                },
            );
            out.insert(
                "surface".to_owned(),
                Rgba8 {
                    r: 26,
                    g: 31,
                    b: 40,
                    a: 255,
                },
            );
            out.insert(
                "fg".to_owned(),
                Rgba8 {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
            );
            out.insert(
                "accent".to_owned(),
                Rgba8 {
                    r: 255,
                    g: 77,
                    b: 109,
                    a: 255,
                },
            );
        }
        Some("pack:flat_explainer") => {
            out.insert(
                "bg".to_owned(),
                Rgba8 {
                    r: 248,
                    g: 250,
                    b: 252,
                    a: 255,
                },
            );
            out.insert(
                "surface".to_owned(),
                Rgba8 {
                    r: 226,
                    g: 232,
                    b: 240,
                    a: 255,
                },
            );
            out.insert(
                "fg".to_owned(),
                Rgba8 {
                    r: 15,
                    g: 23,
                    b: 42,
                    a: 255,
                },
            );
            out.insert(
                "accent".to_owned(),
                Rgba8 {
                    r: 37,
                    g: 99,
                    b: 235,
                    a: 255,
                },
            );
        }
        _ => {}
    }
    out
}

fn hydrate_disk_cache(
    proj: &Project,
    base_dir: &Path,
    width: u32,
    height: u32,
    tokens: &IndexMap<String, Rgba8>,
    cache: &mut FrameCache,
) {
    let dir = base_dir.join(".sesmotion").join("cache");
    if !dir.is_dir() {
        return;
    }
    let bg = sesmotion_encode::resolve_background(proj, tokens);
    for scene in &proj.scenes {
        let Ok(sh) =
            sesmotion_encode::scene_content_hash(scene, width, height, proj.canvas.fps, bg, tokens)
        else {
            continue;
        };
        let n_frames =
            sesmotion_anim::seconds_to_frames(scene.duration, proj.canvas.fps).unwrap_or(0);
        for f in 0..n_frames {
            let key = sesmotion_encode::SceneCacheKey {
                scene_hash: sh,
                local_frame: f,
            };
            if cache.get(&key).is_some() {
                continue;
            }
            let file = dir.join(format!("{sh:016x}_{f}.rgba"));
            if let Ok(rgba) = std::fs::read(&file) {
                let expected = (width as usize) * (height as usize) * 4;
                if rgba.len() == expected {
                    cache.insert(
                        key,
                        sesmotion_render::FrameBuffer {
                            width,
                            height,
                            rgba,
                        },
                    );
                }
            }
        }
    }
}

fn flush_disk_cache(base_dir: &Path, cache: &FrameCache) {
    let dir = base_dir.join(".sesmotion").join("cache");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    for (k, fb) in cache.entries() {
        let file = dir.join(format!("{:016x}_{}.rgba", k.scene_hash, k.local_frame));
        if !file.exists() {
            let _ = std::fs::write(file, &fb.rgba);
        }
    }
}
