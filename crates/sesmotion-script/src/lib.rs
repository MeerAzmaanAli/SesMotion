//! Sandboxed script evaluator, script API, tool manifests, and registry for SesMotion.

pub mod api;
pub mod registry;
pub mod sandbox;

pub use api::{run_script, CanvasView, SceneItemView, SceneView};
pub use registry::{
    default_personal_dir, project_tools_dir, validate_manifest, validate_tool_name, ToolDefinition,
    ToolManifest, ToolRegistry, ToolScope,
};
pub use sandbox::{JsValue, Sandbox, SandboxLimits};
