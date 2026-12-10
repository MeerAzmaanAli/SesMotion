//! Versioned JSON project load/save and schema migration stub.

use crate::error::StructuredError;
use crate::schema::{Project, SCHEMA_VERSION_V1};
use crate::tree::{is_valid_snake_case, SceneTree};
use serde_json::Value;
use std::path::Path;

/// Loads and validates a [`Project`] from a JSON string, running schema migration if needed.
///
/// # Errors
/// Returns [`StructuredError`] on invalid JSON, missing/unsupported version, or invalid scene data.
pub fn load_project_str(input: &str) -> Result<Project, StructuredError> {
    let raw: Value = serde_json::from_str(input).map_err(|e| {
        StructuredError::new(
            "E_INVALID_JSON",
            "project",
            format!("failed to parse project JSON: {e}"),
            "Ensure the file contains valid UTF-8 JSON.",
        )
    })?;

    let version_val = raw.get("version").ok_or_else(|| {
        StructuredError::new(
            "E_MISSING_VERSION",
            "version",
            "project JSON is missing required 'version' field",
            format!("Add \"version\": {SCHEMA_VERSION_V1} at the root of the project JSON."),
        )
    })?;

    let version_u64 = version_val.as_u64().ok_or_else(|| {
        StructuredError::new(
            "E_INVALID_VERSION",
            "version",
            format!("invalid project version '{version_val}'"),
            format!("Set \"version\" to a positive integer (current: {SCHEMA_VERSION_V1})."),
        )
    })?;

    let version = u32::try_from(version_u64).map_err(|_| {
        StructuredError::new(
            "E_INVALID_VERSION",
            "version",
            format!("project version {version_u64} is out of range"),
            format!("Set \"version\" to {SCHEMA_VERSION_V1}."),
        )
    })?;

    let migrated = migrate_project_value(raw, version)?;
    let project: Project = serde_json::from_value(migrated).map_err(|e| {
        StructuredError::new(
            "E_INVALID_SCHEMA",
            "project",
            format!("project does not match schema v{SCHEMA_VERSION_V1}: {e}"),
            "Run `spec` to inspect the v1 project schema.",
        )
    })?;

    for scene in &project.scenes {
        if !is_valid_snake_case(&scene.id) {
            return Err(StructuredError::new(
                "E_INVALID_ID",
                format!("scenes.{}", scene.id),
                format!(
                    "invalid scene id '{}': must be non-empty snake_case",
                    scene.id
                ),
                "Use lowercase snake_case for scene ids.",
            ));
        }
        SceneTree::from_items(&scene.items).map_err(|e| StructuredError::from(&e))?;
    }

    Ok(project)
}

/// Migration stub for upgrading older project schemas to [`SCHEMA_VERSION_V1`].
///
/// # Errors
/// Returns [`StructuredError`] if `version` is not supported.
pub fn migrate_project_value(value: Value, version: u32) -> Result<Value, StructuredError> {
    match version {
        SCHEMA_VERSION_V1 => Ok(value),
        other => Err(StructuredError::new(
            "E_UNSUPPORTED_VERSION",
            "version",
            format!("unsupported schema version {other} (supported: {SCHEMA_VERSION_V1})"),
            format!("Use schema version {SCHEMA_VERSION_V1}."),
        )),
    }
}

/// Serializes a [`Project`] to pretty-printed JSON with a trailing newline.
///
/// # Errors
/// Returns [`StructuredError`] if serialization fails.
pub fn save_project_str(project: &Project) -> Result<String, StructuredError> {
    let json = serde_json::to_string_pretty(project).map_err(|e| {
        StructuredError::new(
            "E_SERIALIZE_FAILED",
            "project",
            format!("failed to serialize project: {e}"),
            "Check that all project values are valid JSON.",
        )
    })?;
    Ok(format!("{json}\n"))
}

/// Loads a [`Project`] from disk.
///
/// # Errors
/// Returns [`StructuredError`] on I/O failure or invalid project data.
pub fn load_project_file(path: &Path) -> Result<Project, StructuredError> {
    let contents = std::fs::read_to_string(path).map_err(|e| {
        StructuredError::new(
            "E_IO_READ",
            path.display().to_string(),
            format!("failed to read '{}': {e}", path.display()),
            "Verify the file path exists and is readable.",
        )
    })?;
    load_project_str(&contents)
}

/// Saves a [`Project`] to disk.
///
/// # Errors
/// Returns [`StructuredError`] on serialization or I/O failure.
pub fn save_project_file(path: &Path, project: &Project) -> Result<(), StructuredError> {
    let json = save_project_str(project)?;
    std::fs::write(path, json).map_err(|e| {
        StructuredError::new(
            "E_IO_WRITE",
            path.display().to_string(),
            format!("failed to write '{}': {e}", path.display()),
            "Verify the parent directory exists and is writable.",
        )
    })
}
