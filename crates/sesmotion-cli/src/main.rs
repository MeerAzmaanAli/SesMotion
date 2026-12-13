//! The `sesmotion` CLI binary (thin front end over `sesmotion-engine`).

use serde_json::json;
use sesmotion_engine::{
    AspectRatio, Command, ExportFormat, ExtendAction, QualityPreset, Session, StructuredError,
    ToolManifest, ToolScope,
};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            let err_json = serde_json::to_string_pretty(&err).unwrap_or_else(|_| {
                format!(r#"{{"code":"{}","message":"{}"}}"#, err.code, err.message)
            });
            eprintln!("{err_json}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, StructuredError> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err(StructuredError::new(
            "E_CLI_USAGE",
            "cli",
            "missing subcommand",
            "Use one of: new, apply, get, validate, preview, export, extend, spec, doctor.",
        ));
    };

    match sub {
        "spec" => {
            let sess = Session::new(AspectRatio::R9x16, 30, "default_dark");
            if let Some(t) = opt_flag(args, "--tier").and_then(|v| v.parse::<u8>().ok()) {
                to_pretty(&sess.spec_tier(t))
            } else {
                to_pretty(&sess.spec())
            }
        }
        "doctor" => {
            let report = Session::doctor();
            to_pretty(&json!({
                "ffmpeg_found": report.ffmpeg_found,
                "version_line": report.version_line,
                "guidance": report.guidance,
            }))
        }
        "new" => {
            let path = req_arg(args, 1, "new <file>")?;
            let ratio = match opt_flag(args, "--ratio").as_deref() {
                Some("16:9") => AspectRatio::R16x9,
                Some("1:1") => AspectRatio::R1x1,
                Some("4:5") => AspectRatio::R4x5,
                _ => AspectRatio::R9x16,
            };
            let fps: u32 = opt_flag(args, "--fps")
                .and_then(|s| s.parse().ok())
                .unwrap_or(30);
            let theme = opt_flag(args, "--theme").unwrap_or_else(|| "default_dark".to_owned());
            let session = Session::new(ratio, fps, &theme);
            session.save(&PathBuf::from(path))?;
            to_pretty(&session.summary())
        }
        "apply" => {
            let path = PathBuf::from(req_arg(args, 1, "apply <file> --commands <json>")?);
            let cmds_raw = opt_flag(args, "--commands").ok_or_else(|| {
                StructuredError::new(
                    "E_CLI_USAGE",
                    "cli.apply",
                    "missing --commands <json-or-@file>",
                    "Pass `--commands '[...]'` or `--commands @cmds.json`.",
                )
            })?;
            let json_str = if let Some(file) = cmds_raw.strip_prefix('@') {
                std::fs::read_to_string(file).map_err(|e| {
                    StructuredError::new(
                        "E_IO_READ",
                        file,
                        e.to_string(),
                        "Verify the commands file exists.",
                    )
                })?
            } else {
                cmds_raw
            };
            let cmds: Vec<Command> = serde_json::from_str(&json_str).map_err(|e| {
                StructuredError::new(
                    "E_INVALID_JSON",
                    "cli.apply.commands",
                    format!("invalid commands JSON: {e}"),
                    "Pass a JSON array of command objects.",
                )
            })?;
            let scene_id = opt_flag(args, "--scene");
            let mut session = Session::load(&path)?;
            let res = session.apply(scene_id.as_deref(), &cmds)?;
            session.save(&path)?;
            to_pretty(&res)
        }
        "get" => {
            let path = PathBuf::from(req_arg(args, 1, "get <file> [--item <id>]")?);
            let item_id = opt_flag(args, "--item");
            let session = Session::load(&path)?;
            let val = session.get(item_id.as_deref())?;
            to_pretty(&val)
        }
        "validate" => {
            validate_flags(args, &[], "validate")?;
            let path = PathBuf::from(req_arg(args, 1, "validate <file>")?);
            let session = Session::load(&path)?;
            let issues = session.validate();
            let valid = !issues.iter().any(|i| {
                !matches!(
                    i.severity,
                    sesmotion_engine::ValidationSeverity::Info
                )
            });
            to_pretty(&json!({
                "valid": valid,
                "issues": issues,
            }))
        }
        "preview" => {
            validate_flags(args, &["--times", "--sheet", "--width"], "preview")?;
            let path = PathBuf::from(req_arg(args, 1, "preview <file> --times 0.0,1.5")?);
            let times_raw = opt_flag(args, "--times").unwrap_or_else(|| "0.0".to_owned());
            let mut times = Vec::new();
            for part in times_raw.split(',') {
                let t = part.trim().parse::<f64>().map_err(|_| {
                    StructuredError::new(
                        "E_INVALID_TIME",
                        "cli.preview.times",
                        format!("invalid time '{part}'"),
                        "Pass comma-separated numbers in seconds, e.g. `--times 0.0,1.5`.",
                    )
                })?;
                times.push(t);
            }
            let sheet = opt_flag(args, "--sheet").map(PathBuf::from);
            let width = opt_flag(args, "--width").and_then(|s| s.parse::<u32>().ok());
            let session = Session::load(&path)?;
            let res = session.preview(&times, sheet.as_deref(), width)?;
            to_pretty(&res)
        }
        "export" => {
            let path = PathBuf::from(req_arg(args, 1, "export <file> <out>")?);
            let out = if let Some(p) = opt_flag(args, "--out") {
                PathBuf::from(p)
            } else {
                PathBuf::from(req_arg(args, 2, "export <file> <out>")?)
            };
            let format = match opt_flag(args, "--format").as_deref() {
                Some("png") => ExportFormat::PngSequence,
                Some("gif") => ExportFormat::Gif,
                Some("mp4") => ExportFormat::Mp4,
                _ => {
                    if out
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("gif"))
                    {
                        ExportFormat::Gif
                    } else {
                        ExportFormat::Mp4
                    }
                }
            };
            let quality = opt_flag(args, "--quality")
                .and_then(|s| QualityPreset::parse(&s))
                .unwrap_or(QualityPreset::Final);
            let mut session = Session::load(&path)?;
            let stats = session.export(&out, format, quality)?;
            to_pretty(&json!({
                "output": out.display().to_string(),
                "total_frames": stats.total_frames,
                "rendered_frames": stats.rendered_frames,
                "cache_hits": stats.cache_hits,
            }))
        }
        "extend" => {
            let sub_action = req_arg(args, 1, "extend <define|test|list|remove> <file> [flags]")?;
            let path = PathBuf::from(req_arg(
                args,
                2,
                "extend <define|test|list|remove> <file> [flags]",
            )?);
            let scope = match opt_flag(args, "--scope").as_deref() {
                Some("personal") => Some(ToolScope::Personal),
                Some("project") => Some(ToolScope::Project),
                Some(other) => {
                    return Err(StructuredError::new(
                        "E_CLI_USAGE",
                        "cli.extend.scope",
                        format!("invalid scope '{other}'"),
                        "Use `--scope project` or `--scope personal`.",
                    ));
                }
                None => None,
            };
            let mut session = Session::load(&path)?;
            let action = match sub_action {
                "define" => {
                    let manifest_raw =
                        read_json_or_at_file(&opt_flag(args, "--manifest").ok_or_else(|| {
                            StructuredError::new(
                                "E_CLI_USAGE",
                                "cli.extend.define",
                                "missing --manifest <json-or-@file>",
                                "Pass `--manifest '{...}'` or `--manifest @manifest.json`.",
                            )
                        })?)?;
                    let manifest: ToolManifest =
                        serde_json::from_str(&manifest_raw).map_err(|e| {
                            StructuredError::new(
                                "E_INVALID_JSON",
                                "cli.extend.manifest",
                                format!("invalid manifest JSON: {e}"),
                                "Provide a valid ToolManifest JSON object.",
                            )
                        })?;
                    let script =
                        read_json_or_at_file(&opt_flag(args, "--script").ok_or_else(|| {
                            StructuredError::new(
                                "E_CLI_USAGE",
                                "cli.extend.define",
                                "missing --script <js-or-@file>",
                                "Pass `--script '...'` or `--script @tool.js`.",
                            )
                        })?)?;
                    ExtendAction::Define {
                        manifest,
                        script,
                        scope: scope.unwrap_or(ToolScope::Project),
                    }
                }
                "test" => ExtendAction::Test {
                    name: opt_flag(args, "--name"),
                    manifest: None,
                    script: None,
                    scope,
                },
                "list" => ExtendAction::List,
                "remove" => ExtendAction::Remove {
                    name: opt_flag(args, "--name").ok_or_else(|| {
                        StructuredError::new(
                            "E_CLI_USAGE",
                            "cli.extend.remove",
                            "missing --name <tool_name>",
                            "Pass `--name <tool_name>`.",
                        )
                    })?,
                    scope,
                },
                other => {
                    return Err(StructuredError::new(
                        "E_CLI_USAGE",
                        "cli.extend",
                        format!("unknown extend action '{other}'"),
                        "Use one of: define, test, list, remove.",
                    ));
                }
            };
            let res = session.extend(action)?;
            to_pretty(&res)
        }
        "inspect" => {
            validate_flags(
                args,
                &["--kind", "--target", "--range", "--out", "--reference"],
                "inspect",
            )?;
            let path = PathBuf::from(req_arg(args, 1, "inspect <file> --kind <kind>")?);
            let kind_str = opt_flag(args, "--kind").ok_or_else(|| {
                StructuredError::new(
                    "E_CLI_USAGE",
                    "cli.inspect.kind",
                    "missing --kind <kind>",
                    "Pass `--kind <trace|onion|timeline|curves|energy|grid|filmstrip|compare>`.",
                )
            })?;
            let kind = sesmotion_engine::InspectKind::parse(&kind_str)?;
            let target = opt_flag(args, "--target");
            let range = match opt_flag(args, "--range") {
                Some(r) => Some(sesmotion_engine::parse_range(&r)?),
                None => None,
            };
            let out_path = opt_flag(args, "--out").map(PathBuf::from);
            let ref_path = opt_flag(args, "--reference").map(PathBuf::from);
            let session = Session::load(&path)?;
            let res = session.inspect(&sesmotion_engine::InspectRequest {
                kind,
                target: target.as_deref(),
                range,
                out_path: out_path.as_deref(),
                reference_path: ref_path.as_deref(),
            })?;
            to_pretty(&res)
        }
        "analyze" => {
            let video = PathBuf::from(req_arg(args, 1, "analyze <video.mp4> [--out <dir>]")?);
            let out_dir = opt_flag(args, "--out")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("out/analyze"));
            let pkg = sesmotion_engine::analyze_video_file(&video, &out_dir).map_err(|msg| {
                StructuredError::new("E_ANALYZE_FAILED", "cli.analyze", msg, "Verify video path and ffmpeg/ffprobe.")
            })?;
            to_pretty(&pkg)
        }
        "conform" => {
            let area = req_arg(args, 1, "conform <area> [--min-rate <0.0..=1.0>]")?;
            let min_rate: f64 = opt_flag(args, "--min-rate")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            let report = sesmotion_engine::run_conform_area(area, min_rate);
            if !report.regression_ok {
                return Err(StructuredError::new(
                    "E_CONFORM_REGRESSION",
                    "cli.conform",
                    format!(
                        "conformance pass rate {:.1}% is below threshold {:.1}%",
                        report.pass_rate * 100.0,
                        min_rate * 100.0
                    ),
                    "Fix failing checklist cases or lower --min-rate.",
                ));
            }
            to_pretty(&report)
        }
        "gaps" => {
            let log_path = opt_flag(args, "--log")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(".sesmotion/gaps.jsonl"));
            let ranked = sesmotion_engine::rank_capability_gaps(&log_path).map_err(|msg| {
                StructuredError::new("E_GAPS_READ", "cli.gaps", msg, "Check .sesmotion/gaps.jsonl.")
            })?;
            to_pretty(&ranked)
        }
        "diff" => {
            validate_flags(args, &[], "diff")?;
            let path_a = PathBuf::from(req_arg(args, 1, "diff <a.json> <b.json>")?);
            let path_b = PathBuf::from(req_arg(args, 2, "diff <a.json> <b.json>")?);
            let sa = Session::load(&path_a)?;
            let sb = Session::load(&path_b)?;
            let pa = sa.project();
            let pb = sb.project();
            let mut changed_scenes = Vec::new();
            let mut added_items = Vec::new();
            let mut removed_items = Vec::new();
            let mut changed_items = Vec::new();
            for (i, sb_scene) in pb.scenes.iter().enumerate() {
                if let Some(sa_scene) = pa.scenes.get(i) {
                    if sa_scene != sb_scene {
                        changed_scenes.push(sb_scene.id.clone());
                    }
                    for item in &sb_scene.items {
                        match sa_scene.items.iter().find(|x| x.id == item.id) {
                            None => added_items.push(item.id.clone()),
                            Some(old) if old != item => changed_items.push(item.id.clone()),
                            _ => {}
                        }
                    }
                    for item in &sa_scene.items {
                        if !sb_scene.items.iter().any(|x| x.id == item.id) {
                            removed_items.push(item.id.clone());
                        }
                    }
                } else {
                    changed_scenes.push(sb_scene.id.clone());
                }
            }
            to_pretty(&json!({
                "changed_scenes": changed_scenes,
                "added_items": added_items,
                "removed_items": removed_items,
                "changed_items": changed_items,
            }))
        }
        other => Err(StructuredError::new(
            "E_CLI_USAGE",
            "cli",
            format!("unknown subcommand '{other}'"),
            "Use one of: new, apply, get, validate, preview, export, extend, inspect, analyze, conform, gaps, spec, doctor.",
        )),
    }
}

fn req_arg<'a>(args: &'a [String], idx: usize, usage: &str) -> Result<&'a str, StructuredError> {
    args.get(idx).map(String::as_str).ok_or_else(|| {
        StructuredError::new(
            "E_CLI_USAGE",
            "cli",
            format!("missing argument at position {idx}"),
            format!("Usage: sesmotion {usage}"),
        )
    })
}

fn opt_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn validate_flags(args: &[String], allowed: &[&str], cmd: &str) -> Result<(), StructuredError> {
    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg.starts_with("--") {
            if !allowed.contains(&arg.as_str()) {
                return Err(StructuredError::new(
                    "E_UNKNOWN_FLAG",
                    format!("cli.{cmd}"),
                    format!("unknown flag '{arg}' for `{cmd}`"),
                    format!(
                        "Allowed flags for `{cmd}`: {}",
                        if allowed.is_empty() {
                            "(none)".to_owned()
                        } else {
                            allowed.join(", ")
                        }
                    ),
                ));
            }
            match args.get(i + 1) {
                Some(val) if !val.starts_with("--") => {
                    i += 2;
                }
                _ => {
                    return Err(StructuredError::new(
                        "E_CLI_USAGE",
                        format!("cli.{cmd}"),
                        format!("flag '{arg}' requires a value"),
                        format!("Pass a value after `{arg}`."),
                    ));
                }
            }
        } else {
            i += 1;
        }
    }
    Ok(())
}

fn read_json_or_at_file(raw: &str) -> Result<String, StructuredError> {
    if let Some(file) = raw.strip_prefix('@') {
        std::fs::read_to_string(file).map_err(|e| {
            StructuredError::new(
                "E_IO_READ",
                file,
                e.to_string(),
                "Verify the referenced file exists.",
            )
        })
    } else {
        Ok(raw.to_owned())
    }
}

fn to_pretty<T: serde::Serialize>(val: &T) -> Result<String, StructuredError> {
    serde_json::to_string_pretty(val).map_err(|e| {
        StructuredError::new(
            "E_SERIALIZE_FAILED",
            "cli",
            e.to_string(),
            "Internal serialization failure.",
        )
    })
}
