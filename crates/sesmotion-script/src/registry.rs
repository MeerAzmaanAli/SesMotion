//! Tool manifest validation and per-project / personal-library registry.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use sesmotion_core::{is_valid_snake_case, StructuredError};

use crate::api::{run_script, SceneView};
use crate::sandbox::SandboxLimits;

const RESERVED_TOOL_NAMES: &[&str] = &[
    // Built-in commands
    "add",
    "set",
    "remove",
    "move",
    "group",
    "animate",
    "scene_add",
    "theme_set",
    "tool",
    // Built-in animation & text-reveal presets
    "fade_in",
    "fade_out",
    "slide_up",
    "slide_down",
    "slide_left",
    "slide_right",
    "scale_pop",
    "wipe",
    "draw_on",
    "bounce",
    "per_word",
    "per_letter",
    "typewriter",
    "count_up",
    // Built-in components
    "title_card",
    "lower_third",
    "stat_card",
    "callout",
];

/// Storage scope for a registered custom tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolScope {
    /// Stored alongside the project (`.sesmotion/tools/<name>.json`).
    #[default]
    Project,
    /// Stored in the user's personal tool library (`~/.sesmotion/tools/<name>.json`).
    Personal,
}

/// Public manifest describing a custom scripted tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolManifest {
    /// Unique `snake_case` tool name (must not collide with built-in commands/presets/components).
    pub name: String,
    /// Single-line description shown in `spec` and `extend list`.
    pub description: String,
    /// JSON Schema object describing the tool's `args` parameter object.
    pub params: JsonValue,
    /// Example `args` object used by `extend test`.
    pub example: JsonValue,
    /// Semantic version string recorded in the project when the tool is used.
    pub version: String,
}

/// Complete tool definition: manifest, script source, and storage scope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolDefinition {
    /// Tool metadata and parameter schema.
    pub manifest: ToolManifest,
    /// JavaScript source executed in the `sesmotion-script` sandbox.
    pub script: String,
    /// Storage scope (`project` or `personal`).
    #[serde(default)]
    pub scope: ToolScope,
}

/// Validates that `name` is `snake_case` and does not collide with built-in names.
///
/// # Errors
/// Returns [`StructuredError`] with `E_INVALID_TOOL_NAME` or `E_RESERVED_TOOL_NAME`.
pub fn validate_tool_name(name: &str) -> Result<(), StructuredError> {
    if !is_valid_snake_case(name) {
        return Err(StructuredError::new(
            "E_INVALID_TOOL_NAME",
            "tool.manifest.name",
            format!("invalid tool name '{name}': must be non-empty snake_case"),
            "Use lowercase letters, digits, and underscores (e.g. 'radial_layout').",
        ));
    }
    if RESERVED_TOOL_NAMES.contains(&name) {
        return Err(StructuredError::new(
            "E_RESERVED_TOOL_NAME",
            "tool.manifest.name",
            format!("tool name '{name}' conflicts with a built-in command, preset, or component"),
            "Choose a distinct snake_case tool name.",
        ));
    }
    Ok(())
}

/// Validates all fields of a [`ToolManifest`].
///
/// # Errors
/// Returns [`StructuredError`] if any required manifest field is invalid.
pub fn validate_manifest(manifest: &ToolManifest) -> Result<(), StructuredError> {
    validate_tool_name(&manifest.name)?;

    if manifest.description.trim().is_empty() || manifest.description.contains('\n') {
        return Err(StructuredError::new(
            "E_INVALID_TOOL_MANIFEST",
            "tool.manifest.description",
            "tool description must be a non-empty single line",
            "Provide a concise one-line description.",
        ));
    }
    if manifest.version.trim().is_empty() {
        return Err(StructuredError::new(
            "E_INVALID_TOOL_MANIFEST",
            "tool.manifest.version",
            "tool version must not be empty",
            "Provide a version string such as '0.1.0'.",
        ));
    }
    if !manifest.params.is_object() {
        return Err(StructuredError::new(
            "E_INVALID_TOOL_MANIFEST",
            "tool.manifest.params",
            "tool params must be a JSON Schema object",
            "Pass `{ \"type\": \"object\", \"properties\": { ... } }`.",
        ));
    }
    if !manifest.example.is_object() {
        return Err(StructuredError::new(
            "E_INVALID_TOOL_MANIFEST",
            "tool.manifest.example",
            "tool example must be a JSON object of sample arguments",
            "Provide a valid example argument object for `extend test`.",
        ));
    }
    Ok(())
}

/// Returns the default per-project tools directory for a project file (`<parent>/.sesmotion/tools`).
#[must_use]
pub fn project_tools_dir(project_file: &Path) -> PathBuf {
    let parent = project_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    parent.join(".sesmotion").join("tools")
}

/// Returns the user's personal tool library directory (`~/.sesmotion/tools`), if a home directory is set.
#[must_use]
pub fn default_personal_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .map(|home| home.join(".sesmotion").join("tools"))
}

/// Registry of custom scripted tools backed by per-project and personal-library directories.
#[derive(Debug, Clone, Default)]
pub struct ToolRegistry {
    project_dir: Option<PathBuf>,
    personal_dir: Option<PathBuf>,
    project_tools: BTreeMap<String, ToolDefinition>,
    personal_tools: BTreeMap<String, ToolDefinition>,
    staged_tools: BTreeMap<String, ToolDefinition>,
}

impl ToolRegistry {
    /// Creates an in-memory registry with no disk backing.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Creates a registry backed by optional `project_dir` and `personal_dir`, loading any existing tools.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if an existing tool file on disk is unreadable or invalid JSON.
    pub fn new(
        project_dir: Option<PathBuf>,
        personal_dir: Option<PathBuf>,
    ) -> Result<Self, StructuredError> {
        let mut reg = Self {
            project_dir,
            personal_dir,
            project_tools: BTreeMap::new(),
            personal_tools: BTreeMap::new(),
            staged_tools: BTreeMap::new(),
        };
        if let Some(dir) = reg.personal_dir.clone() {
            reg.personal_tools = load_tools_from_dir(&dir, Some(ToolScope::Personal))?;
        }
        if let Some(dir) = reg.project_dir.clone() {
            reg.project_tools = load_tools_from_dir(&dir, Some(ToolScope::Project))?;
            let staged_dir = dir.join(".staged");
            reg.staged_tools = load_tools_from_dir(&staged_dir, None)?;
        }
        Ok(reg)
    }

    /// Updates the project tools directory and reloads project-scoped tools from disk.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if loading tools from `dir` fails.
    pub fn set_project_dir(&mut self, dir: Option<PathBuf>) -> Result<(), StructuredError> {
        self.project_dir = dir.clone();
        self.project_tools.clear();
        self.staged_tools.clear();
        if let Some(path) = dir {
            self.project_tools = load_tools_from_dir(&path, Some(ToolScope::Project))?;
            let staged_dir = path.join(".staged");
            self.staged_tools = load_tools_from_dir(&staged_dir, None)?;
        }
        Ok(())
    }

    /// Validates and stages a tool definition without registering it yet.
    ///
    /// A staged tool must pass `extend test` before it is promoted into the active registry.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if the manifest or script is invalid, or disk persistence fails.
    pub fn stage(
        &mut self,
        mut def: ToolDefinition,
        scope: ToolScope,
    ) -> Result<(), StructuredError> {
        validate_manifest(&def.manifest)?;
        if def.script.trim().is_empty() {
            return Err(StructuredError::new(
                "E_EMPTY_TOOL_SCRIPT",
                "tool.script",
                "tool script must not be empty",
                "Provide JavaScript source that returns an array of commands.",
            ));
        }
        def.scope = scope;
        if let Some(dir_path) = &self.project_dir {
            save_tool_to_dir(&dir_path.join(".staged"), &def)?;
        }
        self.staged_tools.insert(def.manifest.name.clone(), def);
        Ok(())
    }

    /// Looks up a staged (untested) tool definition by name.
    #[must_use]
    pub fn get_staged(&self, name: &str) -> Option<&ToolDefinition> {
        self.staged_tools.get(name)
    }

    /// Removes a staged tool definition by name.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if deleting the staged file fails.
    pub fn unstage(&mut self, name: &str) -> Result<bool, StructuredError> {
        let staged_dir = self.project_dir.as_ref().map(|d| d.join(".staged"));
        remove_from_scope(name, &mut self.staged_tools, staged_dir.as_deref())
    }

    /// Registers a validated tool in `scope` and persists it to disk if the scope directory is configured.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if the manifest/script is invalid or writing to disk fails.
    pub fn register(
        &mut self,
        mut def: ToolDefinition,
        scope: ToolScope,
    ) -> Result<(), StructuredError> {
        validate_manifest(&def.manifest)?;
        if def.script.trim().is_empty() {
            return Err(StructuredError::new(
                "E_EMPTY_TOOL_SCRIPT",
                "tool.script",
                "tool script must not be empty",
                "Provide JavaScript source that returns an array of commands.",
            ));
        }
        def.scope = scope;

        let dir = match scope {
            ToolScope::Project => self.project_dir.as_ref(),
            ToolScope::Personal => self.personal_dir.as_ref(),
        };
        if let Some(dir_path) = dir {
            save_tool_to_dir(dir_path, &def)?;
        }

        let name = def.manifest.name.clone();
        match scope {
            ToolScope::Project => {
                self.project_tools.insert(name, def);
            }
            ToolScope::Personal => {
                self.personal_tools.insert(name, def);
            }
        }
        Ok(())
    }

    /// Looks up a registered tool by name (project scope overrides personal scope).
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ToolDefinition> {
        self.project_tools
            .get(name)
            .or_else(|| self.personal_tools.get(name))
    }

    /// Lists all registered tools sorted by name (project scope overrides personal scope).
    #[must_use]
    pub fn list(&self) -> Vec<&ToolDefinition> {
        let mut merged: BTreeMap<&str, &ToolDefinition> = BTreeMap::new();
        for (k, v) in &self.personal_tools {
            merged.insert(k.as_str(), v);
        }
        for (k, v) in &self.project_tools {
            merged.insert(k.as_str(), v);
        }
        merged.into_values().collect()
    }

    /// Removes a tool by name from `scope` (or from project first, then personal, if `scope` is `None`).
    ///
    /// Returns `true` if a tool was removed.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if deleting the persisted tool file fails.
    pub fn remove(
        &mut self,
        name: &str,
        scope: Option<ToolScope>,
    ) -> Result<bool, StructuredError> {
        match scope {
            Some(ToolScope::Project) => {
                remove_from_scope(name, &mut self.project_tools, self.project_dir.as_deref())
            }
            Some(ToolScope::Personal) => {
                remove_from_scope(name, &mut self.personal_tools, self.personal_dir.as_deref())
            }
            None => {
                let removed_project =
                    remove_from_scope(name, &mut self.project_tools, self.project_dir.as_deref())?;
                if removed_project {
                    return Ok(true);
                }
                remove_from_scope(name, &mut self.personal_tools, self.personal_dir.as_deref())
            }
        }
    }

    /// Executes a registered tool by name and returns its manifest plus generated command JSON objects.
    ///
    /// # Errors
    /// Returns [`StructuredError`] if the tool is not registered or script execution fails.
    pub fn run_tool(
        &self,
        name: &str,
        params: &JsonValue,
        scene: &SceneView,
        limits: SandboxLimits,
    ) -> Result<(&ToolManifest, Vec<JsonValue>), StructuredError> {
        let def = self.get(name).ok_or_else(|| {
            StructuredError::new(
                "E_UNKNOWN_TOOL",
                format!("tool.{name}"),
                format!("custom tool '{name}' is not registered"),
                "Register the tool with `extend define` + `extend test`, or list tools with `extend list`.",
            )
        })?;
        let cmds = run_script(&def.script, params, scene, limits)?;
        Ok((&def.manifest, cmds))
    }
}

fn load_tools_from_dir(
    dir: &Path,
    override_scope: Option<ToolScope>,
) -> Result<BTreeMap<String, ToolDefinition>, StructuredError> {
    let mut out = BTreeMap::new();
    if !dir.exists() {
        return Ok(out);
    }
    let entries = std::fs::read_dir(dir).map_err(|e| {
        StructuredError::new(
            "E_IO_READ",
            dir.display().to_string(),
            format!("failed to read tools directory: {e}"),
            "Check directory permissions.",
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|e| {
            StructuredError::new(
                "E_IO_READ",
                dir.display().to_string(),
                format!("failed to read tool directory entry: {e}"),
                "Check directory permissions.",
            )
        })?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let raw = std::fs::read_to_string(&path).map_err(|e| {
            StructuredError::new(
                "E_IO_READ",
                path.display().to_string(),
                format!("failed to read tool file: {e}"),
                "Ensure the tool JSON file is readable.",
            )
        })?;
        let mut def: ToolDefinition = serde_json::from_str(&raw).map_err(|e| {
            StructuredError::new(
                "E_INVALID_TOOL_FILE",
                path.display().to_string(),
                format!("invalid tool JSON: {e}"),
                "Fix or remove the corrupted tool file.",
            )
        })?;
        validate_manifest(&def.manifest)?;
        if let Some(scope) = override_scope {
            def.scope = scope;
        }
        out.insert(def.manifest.name.clone(), def);
    }
    Ok(out)
}

fn save_tool_to_dir(dir: &Path, def: &ToolDefinition) -> Result<(), StructuredError> {
    std::fs::create_dir_all(dir).map_err(|e| {
        StructuredError::new(
            "E_IO_WRITE",
            dir.display().to_string(),
            format!("failed to create tools directory: {e}"),
            "Check directory permissions.",
        )
    })?;
    let path = dir.join(format!("{}.json", def.manifest.name));
    let json = serde_json::to_string_pretty(def).map_err(|e| {
        StructuredError::new(
            "E_SERIALIZE_FAILED",
            path.display().to_string(),
            e.to_string(),
            "Ensure tool definition is serializable.",
        )
    })?;
    std::fs::write(&path, format!("{json}\n")).map_err(|e| {
        StructuredError::new(
            "E_IO_WRITE",
            path.display().to_string(),
            format!("failed to write tool file: {e}"),
            "Check file permissions.",
        )
    })?;
    Ok(())
}

fn remove_from_scope(
    name: &str,
    map: &mut BTreeMap<String, ToolDefinition>,
    dir: Option<&Path>,
) -> Result<bool, StructuredError> {
    let existed = map.remove(name).is_some();
    if let Some(dir_path) = dir {
        let path = dir_path.join(format!("{name}.json"));
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| {
                StructuredError::new(
                    "E_IO_WRITE",
                    path.display().to_string(),
                    format!("failed to remove tool file: {e}"),
                    "Check file permissions.",
                )
            })?;
            return Ok(true);
        }
    }
    Ok(existed)
}
