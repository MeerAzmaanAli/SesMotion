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
        Ok((out, exit_code)) => {
            use std::io::Write;
            if let Err(e) = writeln!(std::io::stdout(), "{out}") {
                if e.kind() != std::io::ErrorKind::BrokenPipe {
                    eprintln!("stdout error: {e}");
                    return ExitCode::FAILURE;
                }
            }
            exit_code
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

fn run(args: &[String]) -> Result<(String, ExitCode), StructuredError> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err(StructuredError::new(
            "E_CLI_USAGE",
            "cli",
            "missing subcommand",
            "Use one of: new, apply, get, validate, preview, export, extend, inspect, analyze, conform, gaps, diff, spec, doctor.",
        ));
    };

    match sub {
        "--help" | "-h" | "help" => Ok((
            to_pretty(&json!({
                "name": "sesmotion",
                "version": env!("CARGO_PKG_VERSION"),
                "commands": [
                    "new", "apply", "get", "validate", "preview", "export",
                    "extend", "inspect", "measure", "analyze", "conform", "gaps", "diff",
                    "spec", "doctor"
                ]
            }))?,
            ExitCode::SUCCESS,
        )),
        "--version" | "-V" | "version" => Ok((
            to_pretty(&json!({
                "name": "sesmotion",
                "version": env!("CARGO_PKG_VERSION")
            }))?,
            ExitCode::SUCCESS,
        )),
        "spec" => {
            validate_flags_pos(args, &["--tier"], &[], 0, 0, "spec")?;
            let sess = Session::new(AspectRatio::R9x16, 30, "default_dark");
            if let Some(raw_tier) = opt_flag(args, "--tier") {
                let t: u8 = raw_tier.parse().map_err(|_| {
                    StructuredError::new(
                        "E_CLI_USAGE",
                        "cli.spec.tier",
                        format!("invalid --tier '{raw_tier}'"),
                        "Pass `--tier 1`, `--tier 2`, or `--tier 3`.",
                    )
                })?;
                if !(1..=3).contains(&t) {
                    return Err(StructuredError::new(
                        "E_CLI_USAGE",
                        "cli.spec.tier",
                        format!("unsupported --tier {t}"),
                        "Pass `--tier 1`, `--tier 2`, or `--tier 3`.",
                    ));
                }
                Ok((to_pretty(&sess.spec_tier(t))?, ExitCode::SUCCESS))
            } else {
                Ok((to_pretty(&sess.spec())?, ExitCode::SUCCESS))
            }
        }
        "doctor" => {
            validate_flags_pos(args, &[], &[], 0, 0, "doctor")?;
            let report = Session::doctor();
            Ok((
                to_pretty(&json!({
                    "ffmpeg_found": report.ffmpeg_found,
                    "version_line": report.version_line,
                    "guidance": report.guidance,
                }))?,
                ExitCode::SUCCESS,
            ))
        }
        "new" => {
            validate_flags_pos(
                args,
                &["--ratio", "--fps", "--theme"],
                &["--force"],
                1,
                1,
                "new",
            )?;
            let path = req_arg(args, 1, "new <file> [--force]")?;
            if std::path::Path::new(path).exists() && !has_flag(args, "--force") {
                return Err(StructuredError::new(
                    "E_FILE_EXISTS",
                    path,
                    format!("project file '{path}' already exists"),
                    "Pass `--force` to overwrite the existing project.",
                ));
            }
            let ratio = match opt_flag(args, "--ratio").as_deref() {
                None | Some("9:16") => AspectRatio::R9x16,
                Some("16:9") => AspectRatio::R16x9,
                Some("1:1") => AspectRatio::R1x1,
                Some("4:5") => AspectRatio::R4x5,
                Some(other) => {
                    return Err(StructuredError::new(
                        "E_CLI_USAGE",
                        "cli.new.ratio",
                        format!("invalid --ratio '{other}'"),
                        "Use one of: 9:16, 16:9, 1:1, 4:5.",
                    ));
                }
            };
            let fps: u32 = match opt_flag(args, "--fps") {
                None => 30,
                Some(raw) => {
                    let parsed: u32 = raw.parse().map_err(|_| {
                        StructuredError::new(
                            "E_CLI_USAGE",
                            "cli.new.fps",
                            format!("invalid --fps '{raw}'"),
                            "Pass a positive integer fps (e.g. 24, 30, 60).",
                        )
                    })?;
                    if parsed == 0 {
                        return Err(StructuredError::new(
                            "E_CLI_USAGE",
                            "cli.new.fps",
                            "fps must be > 0",
                            "Pass a positive integer fps (e.g. 24, 30, 60).",
                        ));
                    }
                    parsed
                }
            };
            let theme = opt_flag(args, "--theme").unwrap_or_else(|| "default_dark".to_owned());
            if !matches!(
                theme.as_str(),
                "default_dark" | "default_light" | "sample_brand"
            ) {
                return Err(StructuredError::new(
                    "E_CLI_USAGE",
                    "cli.new.theme",
                    format!("unknown theme '{theme}'"),
                    "Use one of: default_dark, default_light, sample_brand.",
                ));
            }
            let session = Session::new(ratio, fps, &theme);
            session.save(&PathBuf::from(path))?;
            Ok((to_pretty(&session.summary())?, ExitCode::SUCCESS))
        }
        "apply" => {
            validate_flags_pos(args, &["--commands", "--scene"], &[], 1, 1, "apply")?;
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
            Ok((to_pretty(&res)?, ExitCode::SUCCESS))
        }
        "get" => {
            validate_flags_pos(args, &["--item"], &[], 1, 1, "get")?;
            let path = PathBuf::from(req_arg(args, 1, "get <file> [--item <id>]")?);
            let item_id = opt_flag(args, "--item");
            let session = Session::load(&path)?;
            let val = session.get(item_id.as_deref())?;
            Ok((to_pretty(&val)?, ExitCode::SUCCESS))
        }
        "measure" => {
            validate_flags_pos(args, &["--item", "--time"], &[], 1, 1, "measure")?;
            let path = PathBuf::from(req_arg(args, 1, "measure <file> --item <id> [--time <t>]")?);
            let item_id = opt_flag(args, "--item").ok_or_else(|| {
                StructuredError::new(
                    "E_CLI_USAGE",
                    "cli.measure.item",
                    "missing --item <id>",
                    "Pass `--item <id>` to measure an item's rendered bounding box.",
                )
            })?;
            let time_s = match opt_flag(args, "--time") {
                None => 0.0,
                Some(raw) => raw.parse::<f64>().map_err(|_| {
                    StructuredError::new(
                        "E_INVALID_TIME",
                        "cli.measure.time",
                        format!("invalid --time '{raw}'"),
                        "Pass a finite number of seconds, e.g. `--time 0.5`.",
                    )
                })?,
            };
            let session = Session::load(&path)?;
            let val = session.measure(&item_id, time_s)?;
            Ok((to_pretty(&val)?, ExitCode::SUCCESS))
        }
        "validate" => {
            validate_flags_pos(args, &[], &[], 1, 1, "validate")?;
            let path = PathBuf::from(req_arg(args, 1, "validate <file>")?);
            let session = Session::load(&path)?;
            let issues = session.validate();
            let valid = !issues.iter().any(|i| {
                matches!(
                    i.severity,
                    sesmotion_engine::ValidationSeverity::Error
                )
            });
            let code = if valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
            Ok((
                to_pretty(&json!({
                    "valid": valid,
                    "issues": issues,
                }))?,
                code,
            ))
        }
        "preview" => {
            validate_flags_pos(
                args,
                &["--times", "--sheet", "--out", "--width"],
                &[],
                1,
                1,
                "preview",
            )?;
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
            let sheet = opt_flag(args, "--sheet")
                .or_else(|| opt_flag(args, "--out"))
                .map(PathBuf::from);
            let width = match opt_flag(args, "--width") {
                None => None,
                Some(raw) => {
                    let w = raw.parse::<u32>().map_err(|_| {
                        StructuredError::new(
                            "E_CLI_USAGE",
                            "cli.preview.width",
                            format!("invalid --width '{raw}'"),
                            "Pass a positive integer width (e.g. 270, 360).",
                        )
                    })?;
                    if w == 0 {
                        return Err(StructuredError::new(
                            "E_CLI_USAGE",
                            "cli.preview.width",
                            "width must be > 0",
                            "Pass a positive integer width (e.g. 270, 360).",
                        ));
                    }
                    Some(w)
                }
            };
            let session = Session::load(&path)?;
            let total_dur: f64 = session.project().scenes.iter().map(|s| s.duration).sum();
            for &t in &times {
                if !t.is_finite() || t < 0.0 || (total_dur > 0.0 && t > total_dur) {
                    return Err(StructuredError::new(
                        "E_INVALID_TIME",
                        "cli.preview.times",
                        format!("preview time {t}s is out of range 0.0..={total_dur:.3}s"),
                        "Pass times within the project duration.",
                    ));
                }
            }
            let res = session.preview(&times, sheet.as_deref(), width)?;
            Ok((to_pretty(&res)?, ExitCode::SUCCESS))
        }
        "export" => {
            validate_flags_pos(args, &["--out", "--format", "--quality"], &[], 1, 2, "export")?;
            let path = PathBuf::from(req_arg(args, 1, "export <file> <out>")?);
            let out = if let Some(p) = opt_flag(args, "--out") {
                PathBuf::from(p)
            } else {
                PathBuf::from(req_arg(args, 2, "export <file> <out>")?)
            };
            let format = match opt_flag(args, "--format").as_deref() {
                Some("png" | "png_sequence") => ExportFormat::PngSequence,
                Some("gif") => ExportFormat::Gif,
                Some("mp4") => ExportFormat::Mp4,
                Some(other) => {
                    return Err(StructuredError::new(
                        "E_CLI_USAGE",
                        "cli.export.format",
                        format!("invalid --format '{other}'"),
                        "Use one of: mp4, gif, png, png_sequence.",
                    ));
                }
                None => {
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
            let quality = match opt_flag(args, "--quality") {
                None => QualityPreset::Final,
                Some(s) => QualityPreset::parse(&s).ok_or_else(|| {
                    StructuredError::new(
                        "E_CLI_USAGE",
                        "cli.export.quality",
                        format!("invalid --quality '{s}'"),
                        "Use `draft` or `final`.",
                    )
                })?,
            };
            if format == ExportFormat::PngSequence && out.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&out) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.starts_with("frame_") && n.ends_with(".png"))
                        {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                }
            }
            let mut session = Session::load(&path)?;
            let stats = session.export(&out, format, quality)?;
            Ok((
                to_pretty(&json!({
                    "output": out.display().to_string(),
                    "total_frames": stats.total_frames,
                    "rendered_frames": stats.rendered_frames,
                    "cache_hits": stats.cache_hits,
                }))?,
                ExitCode::SUCCESS,
            ))
        }
        "extend" => {
            validate_flags_pos(
                args,
                &["--manifest", "--script", "--name", "--scope"],
                &[],
                2,
                2,
                "extend",
            )?;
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
            Ok((to_pretty(&res)?, ExitCode::SUCCESS))
        }
        "inspect" => {
            validate_flags_pos(
                args,
                &["--kind", "--target", "--range", "--out", "--reference"],
                &[],
                1,
                1,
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
            if let Some(ref op) = out_path {
                let is_img_ext = op
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"));
                let writes_image =
                    matches!(kind_str.as_str(), "onion" | "curves" | "energy" | "filmstrip");
                if is_img_ext && !writes_image {
                    return Err(StructuredError::new(
                        "E_CLI_USAGE",
                        "cli.inspect.out",
                        format!("inspect kind '{kind_str}' produces JSON, not an image file ('{}')", op.display()),
                        "Use a .json path for --out, or omit --out for JSON kinds.",
                    ));
                }
            }
            let ref_path = opt_flag(args, "--reference").map(PathBuf::from);
            let session = Session::load(&path)?;
            let res = session.inspect(&sesmotion_engine::InspectRequest {
                kind,
                target: target.as_deref(),
                range,
                out_path: out_path.as_deref(),
                reference_path: ref_path.as_deref(),
            })?;
            Ok((to_pretty(&res)?, ExitCode::SUCCESS))
        }
        "analyze" => {
            validate_flags_pos(args, &["--out"], &[], 1, 1, "analyze")?;
            let video = PathBuf::from(req_arg(args, 1, "analyze <video.mp4> [--out <dir>]")?);
            let out_dir = opt_flag(args, "--out")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("out/analyze"));
            let pkg = sesmotion_engine::analyze_video_file(&video, &out_dir).map_err(|msg| {
                StructuredError::new("E_ANALYZE_FAILED", "cli.analyze", msg, "Verify video path and ffmpeg/ffprobe.")
            })?;
            Ok((to_pretty(&pkg)?, ExitCode::SUCCESS))
        }
        "conform" => {
            validate_flags_pos(args, &["--min-rate"], &[], 1, 1, "conform")?;
            let area = req_arg(args, 1, "conform <area> [--min-rate <0.0..=1.0>]")?;
            let min_rate: f64 = match opt_flag(args, "--min-rate") {
                None => 0.0,
                Some(raw) => {
                    let r: f64 = raw.parse().map_err(|_| {
                        StructuredError::new(
                            "E_CLI_USAGE",
                            "cli.conform.min_rate",
                            format!("invalid --min-rate '{raw}'"),
                            "Pass a number in 0.0..=1.0.",
                        )
                    })?;
                    if !(0.0..=1.0).contains(&r) {
                        return Err(StructuredError::new(
                            "E_CLI_USAGE",
                            "cli.conform.min_rate",
                            format!("--min-rate {r} out of range 0.0..=1.0"),
                            "Pass a number in 0.0..=1.0.",
                        ));
                    }
                    r
                }
            };
            let report = sesmotion_engine::run_conform_area(area, min_rate);
            if report
                .cases
                .iter()
                .any(|c| c.feature_key.ends_with(".unknown"))
            {
                return Err(StructuredError::new(
                    "E_UNKNOWN_CONFORM_AREA",
                    "cli.conform",
                    format!("unknown conform area '{area}'"),
                    "Pass `all` or a known conform area.",
                ));
            }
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
            Ok((to_pretty(&report)?, ExitCode::SUCCESS))
        }
        "gaps" => {
            validate_flags_pos(args, &["--log"], &[], 0, 0, "gaps")?;
            let log_path = opt_flag(args, "--log")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(".sesmotion/gaps.jsonl"));
            let ranked = sesmotion_engine::rank_capability_gaps(&log_path).map_err(|msg| {
                StructuredError::new("E_GAPS_READ", "cli.gaps", msg, "Check .sesmotion/gaps.jsonl.")
            })?;
            Ok((to_pretty(&ranked)?, ExitCode::SUCCESS))
        }
        "diff" => {
            validate_flags_pos(args, &[], &[], 2, 2, "diff")?;
            let path_a = PathBuf::from(req_arg(args, 1, "diff <a.json> <b.json>")?);
            let path_b = PathBuf::from(req_arg(args, 2, "diff <a.json> <b.json>")?);
            let sa = Session::load(&path_a)?;
            let sb = Session::load(&path_b)?;
            let pa = sa.project();
            let pb = sb.project();
            let mut changed_scenes = Vec::new();
            let mut removed_scenes = Vec::new();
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
                    for item in &sb_scene.items {
                        added_items.push(item.id.clone());
                    }
                }
            }
            for sa_scene in pa.scenes.iter().skip(pb.scenes.len()) {
                removed_scenes.push(sa_scene.id.clone());
                for item in &sa_scene.items {
                    removed_items.push(item.id.clone());
                }
            }
            Ok((
                to_pretty(&json!({
                    "theme_changed": pa.theme != pb.theme,
                    "pack_changed": pa.pack != pb.pack,
                    "canvas_changed": pa.canvas != pb.canvas,
                    "changed_scenes": changed_scenes,
                    "removed_scenes": removed_scenes,
                    "added_items": added_items,
                    "removed_items": removed_items,
                    "changed_items": changed_items,
                }))?,
                ExitCode::SUCCESS,
            ))
        }
        other => Err(StructuredError::new(
            "E_CLI_USAGE",
            "cli",
            format!("unknown subcommand '{other}'"),
            "Use one of: new, apply, get, validate, preview, export, extend, inspect, analyze, conform, gaps, diff, spec, doctor.",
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

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn validate_flags_pos(
    args: &[String],
    allowed: &[&str],
    bool_flags: &[&str],
    min_pos: usize,
    max_pos: usize,
    cmd: &str,
) -> Result<(), StructuredError> {
    let mut i = 1;
    let mut pos_count = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if arg.starts_with("--") {
            if bool_flags.contains(&arg.as_str()) {
                i += 1;
                continue;
            }
            if !allowed.contains(&arg.as_str()) {
                return Err(StructuredError::new(
                    "E_UNKNOWN_FLAG",
                    format!("cli.{cmd}"),
                    format!("unknown flag '{arg}' for `{cmd}`"),
                    format!(
                        "Allowed flags for `{cmd}`: {}",
                        if allowed.is_empty() && bool_flags.is_empty() {
                            "(none)".to_owned()
                        } else {
                            allowed
                                .iter()
                                .chain(bool_flags.iter())
                                .copied()
                                .collect::<Vec<_>>()
                                .join(", ")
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
            pos_count += 1;
            if pos_count > max_pos {
                return Err(StructuredError::new(
                    "E_CLI_USAGE",
                    format!("cli.{cmd}"),
                    format!("unexpected positional argument '{arg}' for `{cmd}`"),
                    format!("Expected at most {max_pos} positional argument(s) for `{cmd}`."),
                ));
            }
            i += 1;
        }
    }
    if pos_count < min_pos {
        return Err(StructuredError::new(
            "E_CLI_USAGE",
            format!("cli.{cmd}"),
            format!("missing required positional argument for `{cmd}`"),
            format!("Expected at least {min_pos} positional argument(s) for `{cmd}`."),
        ));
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
