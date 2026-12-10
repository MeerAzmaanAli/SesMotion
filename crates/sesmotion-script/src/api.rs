//! Read-only scene access, math helpers, and command builders for SesMotion scripts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use sesmotion_core::StructuredError;

use crate::sandbox::{JsFunc, JsValue, Sandbox, SandboxLimits};

/// Read-only canvas metadata exposed to scripts as `scene.canvas`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasView {
    /// Canvas width in pixels.
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// Frames per second.
    pub fps: u32,
    /// Aspect ratio string (e.g. `"16:9"`).
    pub ratio: String,
}

/// Read-only item summary exposed to scripts in `scene.items`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneItemView {
    /// Item identifier.
    pub id: String,
    /// Item type name (e.g. `"rect"`, `"text"`, `"group"`).
    pub item_type: String,
    /// Optional parent group identifier.
    pub parent: Option<String>,
}

/// Read-only scene snapshot exposed to scripts as `scene`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneView {
    /// Active scene identifier.
    pub id: String,
    /// Scene duration in seconds.
    pub duration: f64,
    /// Canvas metadata.
    pub canvas: CanvasView,
    /// Top-level and nested items in the scene.
    pub items: Vec<SceneItemView>,
}

impl Default for SceneView {
    fn default() -> Self {
        Self {
            id: "intro".to_owned(),
            duration: 3.0,
            canvas: CanvasView {
                width: 1920,
                height: 1080,
                fps: 30,
                ratio: "16:9".to_owned(),
            },
            items: Vec::new(),
        }
    }
}

/// Executes a sandboxed SesMotion script with read-only `scene`, `params`, `Math`, and `cmd` builders.
///
/// The script must return an array of command JSON objects. It cannot mutate the scene directly.
///
/// # Errors
/// Returns [`StructuredError`] if execution fails or the script does not return a command array.
pub fn run_script(
    source: &str,
    params: &JsonValue,
    scene: &SceneView,
    limits: SandboxLimits,
) -> Result<Vec<JsonValue>, StructuredError> {
    let mut sb = Sandbox::new(limits);

    sb.set_global("params", JsValue::from_json(params));
    let scene_json = serde_json::to_value(scene).map_err(|e| {
        StructuredError::new(
            "E_SCRIPT_SCENE_SERIALIZE",
            "script.scene",
            e.to_string(),
            "Ensure SceneView is serializable.",
        )
    })?;
    sb.set_global("scene", JsValue::from_json(&scene_json));

    install_math_api(&mut sb);
    install_cmd_api(&mut sb);

    let result = sb.eval(source)?;
    match result {
        JsValue::Array(items) => {
            let mut cmds = Vec::with_capacity(items.len());
            for (idx, item) in items.into_iter().enumerate() {
                let json = item.to_json();
                if !json.is_object() {
                    return Err(StructuredError::new(
                        "E_SCRIPT_INVALID_OUTPUT",
                        format!("script.return[{idx}]"),
                        "each returned command must be an object",
                        "Use cmd.add(...) / cmd.update(...) / etc. to build command objects.",
                    ));
                }
                cmds.push(json);
            }
            Ok(cmds)
        }
        _ => Err(StructuredError::new(
            "E_SCRIPT_INVALID_OUTPUT",
            "script.return",
            "script must return an array of command objects",
            "Return an array of commands, e.g. `return cmds;` or `function build(params, scene) { return cmds; }`.",
        )),
    }
}

fn install_math_api(sb: &mut Sandbox) {
    let mut math = BTreeMap::new();
    math.insert("PI".to_owned(), JsValue::Number(std::f64::consts::PI));
    math.insert("TAU".to_owned(), JsValue::Number(std::f64::consts::TAU));

    for name in [
        "sin", "cos", "tan", "sqrt", "abs", "floor", "ceil", "round", "min", "max", "pow", "random",
    ] {
        let native_name = format!("__math_{name}");
        math.insert(
            name.to_owned(),
            JsValue::Function(JsFunc::Native(native_name.clone())),
        );
    }
    sb.set_global("Math", JsValue::Object(math));

    sb.register_native(
        "__math_sin",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).sin()))),
    );
    sb.register_native(
        "__math_cos",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).cos()))),
    );
    sb.register_native(
        "__math_tan",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).tan()))),
    );
    sb.register_native(
        "__math_sqrt",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).sqrt()))),
    );
    sb.register_native(
        "__math_abs",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).abs()))),
    );
    sb.register_native(
        "__math_floor",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).floor()))),
    );
    sb.register_native(
        "__math_ceil",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).ceil()))),
    );
    sb.register_native(
        "__math_round",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).round()))),
    );
    sb.register_native(
        "__math_min",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).min(num_arg(&a, 1))))),
    );
    sb.register_native(
        "__math_max",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).max(num_arg(&a, 1))))),
    );
    sb.register_native(
        "__math_pow",
        Box::new(|_, a| Ok(JsValue::Number(num_arg(&a, 0).powf(num_arg(&a, 1))))),
    );
    sb.register_native(
        "__math_random",
        Box::new(|sb, _| Ok(JsValue::Number(sb.next_rand()))),
    );

    sb.set_global(
        "rand",
        JsValue::Function(JsFunc::Native("__math_random".to_owned())),
    );
    sb.set_global(
        "clamp",
        JsValue::Function(JsFunc::Native("__helper_clamp".to_owned())),
    );
    sb.register_native(
        "__helper_clamp",
        Box::new(|_, a| {
            let x = num_arg(&a, 0);
            let lo = num_arg(&a, 1);
            let hi = num_arg(&a, 2);
            Ok(JsValue::Number(x.clamp(lo, hi)))
        }),
    );
    sb.set_global(
        "lerp",
        JsValue::Function(JsFunc::Native("__helper_lerp".to_owned())),
    );
    sb.register_native(
        "__helper_lerp",
        Box::new(|_, a| {
            let x = num_arg(&a, 0);
            let y = num_arg(&a, 1);
            let t = num_arg(&a, 2);
            Ok(JsValue::Number(x + (y - x) * t))
        }),
    );
}

fn install_cmd_api(sb: &mut Sandbox) {
    let mut cmd_obj = BTreeMap::new();
    for name in ["add", "update", "remove", "animate", "group", "set_scene"] {
        let native_name = format!("__cmd_{name}");
        cmd_obj.insert(
            name.to_owned(),
            JsValue::Function(JsFunc::Native(native_name)),
        );
    }
    sb.set_global("cmd", JsValue::Object(cmd_obj));

    // cmd.add(id, type, props?, opts?)
    sb.register_native(
        "__cmd_add",
        Box::new(|_, args| {
            let mut obj = BTreeMap::new();
            obj.insert("cmd".to_owned(), JsValue::String("add".to_owned()));
            if let Some(id) = args.first() {
                obj.insert("id".to_owned(), id.clone());
            }
            if let Some(ty) = args.get(1) {
                obj.insert("type".to_owned(), ty.clone());
            }
            if let Some(props) = args.get(2) {
                obj.insert("props".to_owned(), props.clone());
            }
            if let Some(JsValue::Object(opts)) = args.get(3) {
                for (k, v) in opts {
                    obj.insert(k.clone(), v.clone());
                }
            }
            Ok(JsValue::Object(obj))
        }),
    );

    // cmd.update(id, props, opts?)
    sb.register_native(
        "__cmd_update",
        Box::new(|_, args| {
            let mut obj = BTreeMap::new();
            obj.insert("cmd".to_owned(), JsValue::String("update".to_owned()));
            if let Some(id) = args.first() {
                obj.insert("id".to_owned(), id.clone());
            }
            if let Some(props) = args.get(1) {
                obj.insert("props".to_owned(), props.clone());
            }
            if let Some(JsValue::Object(opts)) = args.get(2) {
                for (k, v) in opts {
                    obj.insert(k.clone(), v.clone());
                }
            }
            Ok(JsValue::Object(obj))
        }),
    );

    // cmd.remove(id)
    sb.register_native(
        "__cmd_remove",
        Box::new(|_, args| {
            let mut obj = BTreeMap::new();
            obj.insert("cmd".to_owned(), JsValue::String("remove".to_owned()));
            if let Some(id) = args.first() {
                obj.insert("id".to_owned(), id.clone());
            }
            Ok(JsValue::Object(obj))
        }),
    );

    // cmd.animate(id, anim)
    sb.register_native(
        "__cmd_animate",
        Box::new(|_, args| {
            let mut obj = BTreeMap::new();
            obj.insert("cmd".to_owned(), JsValue::String("animate".to_owned()));
            if let Some(id) = args.first() {
                obj.insert("id".to_owned(), id.clone());
            }
            if let Some(JsValue::Object(anim)) = args.get(1) {
                for (k, v) in anim {
                    obj.insert(k.clone(), v.clone());
                }
            }
            Ok(JsValue::Object(obj))
        }),
    );

    // cmd.group(id, items, opts?)
    sb.register_native(
        "__cmd_group",
        Box::new(|_, args| {
            let mut obj = BTreeMap::new();
            obj.insert("cmd".to_owned(), JsValue::String("group".to_owned()));
            if let Some(id) = args.first() {
                obj.insert("id".to_owned(), id.clone());
            }
            if let Some(items) = args.get(1) {
                obj.insert("items".to_owned(), items.clone());
            }
            if let Some(JsValue::Object(opts)) = args.get(2) {
                for (k, v) in opts {
                    obj.insert(k.clone(), v.clone());
                }
            }
            Ok(JsValue::Object(obj))
        }),
    );

    // cmd.set_scene(opts)
    sb.register_native(
        "__cmd_set_scene",
        Box::new(|_, args| {
            let mut obj = BTreeMap::new();
            obj.insert("cmd".to_owned(), JsValue::String("set_scene".to_owned()));
            if let Some(JsValue::Object(opts)) = args.first() {
                for (k, v) in opts {
                    obj.insert(k.clone(), v.clone());
                }
            }
            Ok(JsValue::Object(obj))
        }),
    );
}

fn num_arg(args: &[JsValue], idx: usize) -> f64 {
    match args.get(idx) {
        Some(JsValue::Number(n)) => *n,
        _ => 0.0,
    }
}
