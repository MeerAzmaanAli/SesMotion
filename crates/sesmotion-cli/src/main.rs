//! The `sesmotion` CLI binary (thin front end over `sesmotion-engine`).

use serde_json::json;
use sesmotion_engine::{
    AspectRatio, Command, ExportFormat, QualityPreset, Session, StructuredError,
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
            "Use one of: new, apply, get, validate, preview, export, spec, doctor.",
        ));
    };

    match sub {
        "spec" => {
            let s = Session::new(AspectRatio::R9x16, 30, "default_dark").spec();
            to_pretty(&s)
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
            let path = PathBuf::from(req_arg(args, 1, "validate <file>")?);
            let session = Session::load(&path)?;
            let issues = session.validate();
            to_pretty(&json!({
                "valid": issues.is_empty(),
                "issues": issues,
            }))
        }
        "preview" => {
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
            let out = PathBuf::from(req_arg(args, 2, "export <file> <out>")?);
            let format = match opt_flag(args, "--format").as_deref() {
                Some("png") => ExportFormat::PngSequence,
                Some("gif") => ExportFormat::Gif,
                _ => ExportFormat::Mp4,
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
        other => Err(StructuredError::new(
            "E_CLI_USAGE",
            "cli",
            format!("unknown subcommand '{other}'"),
            "Use one of: new, apply, get, validate, preview, export, spec, doctor.",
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
