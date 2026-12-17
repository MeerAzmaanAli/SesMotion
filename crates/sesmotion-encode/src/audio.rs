//! Audio track mixdown, ducking, WAV I/O, beat detection, and FFmpeg muxing (`P11-T1`, `P11-T2`, `P11-T5`).

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

use sesmotion_core::{AudioClip, AudioTrack, MarkerStub};

use crate::EncodeError;

/// Default sample rate for deterministic audio mixdown.
pub const DEFAULT_SAMPLE_RATE: u32 = 44_100;

/// Reads a 16-bit PCM WAV file into mono `f32` samples in `[-1.0, 1.0]` and returns `(sample_rate, samples)`.
///
/// # Errors
/// Returns [`EncodeError`] if the file cannot be read or is not a valid 16-bit PCM WAV.
pub fn read_wav_mono(path: &Path) -> Result<(u32, Vec<f32>), EncodeError> {
    let mut file = File::open(path)
        .map_err(|e| EncodeError::Io(format!("failed to open WAV '{}': {e}", path.display())))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|e| EncodeError::Io(e.to_string()))?;
    parse_wav_mono(&bytes)
}

/// Reads an audio or video file into mono `f32` samples (`read_wav_mono` for `.wav`, FFmpeg decode for MP3/AAC/M4A/MP4/etc.).
///
/// # Errors
/// Returns [`EncodeError`] if the file cannot be read or decoded.
pub fn read_audio_mono(path: &Path) -> Result<(u32, Vec<f32>), EncodeError> {
    let is_wav = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
    if is_wav {
        return read_wav_mono(path);
    }
    if !path.exists() {
        return Err(EncodeError::Io(format!(
            "failed to open audio '{}': file not found",
            path.display()
        )));
    }
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "44100", "-f", "wav", "pipe:1"])
        .output()
        .map_err(|e| {
            EncodeError::Encode(format!(
                "failed to spawn ffmpeg for '{}': {e}",
                path.display()
            ))
        })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(EncodeError::Encode(format!(
            "ffmpeg audio decode failed for '{}': {}",
            path.display(),
            stderr.trim()
        )));
    }
    parse_wav_mono(&out.stdout)
}

/// Returns `true` if the media file at `path` contains at least one audio stream (via `ffprobe`).
#[must_use]
pub fn media_has_audio_stream(path: &Path) -> bool {
    let Ok(out) = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=index",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
    else {
        return false;
    };
    out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty()
}

/// Parses a 16-bit PCM WAV byte slice into `(sample_rate, mono_samples)`.
///
/// # Errors
/// Returns [`EncodeError`] if the WAV header or PCM data chunk is invalid.
pub fn parse_wav_mono(bytes: &[u8]) -> Result<(u32, Vec<f32>), EncodeError> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(EncodeError::Encode("invalid RIFF/WAVE header".to_owned()));
    }
    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut sample_rate = DEFAULT_SAMPLE_RATE;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        pos += 8;
        let end = pos.saturating_add(chunk_size).min(bytes.len());
        if chunk_id == b"fmt " && end - pos >= 16 {
            let audio_format = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
            if audio_format != 1 {
                return Err(EncodeError::Encode(format!(
                    "unsupported WAV format {audio_format}; expected PCM (1)"
                )));
            }
            channels = u16::from_le_bytes([bytes[pos + 2], bytes[pos + 3]]).max(1);
            sample_rate = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ])
            .max(1);
            let bits_per_sample = u16::from_le_bytes([bytes[pos + 14], bytes[pos + 15]]);
            if bits_per_sample != 16 {
                return Err(EncodeError::Encode(format!(
                    "unsupported WAV bit depth {bits_per_sample}; expected 16-bit PCM"
                )));
            }
        } else if chunk_id == b"data" {
            data_slice = Some(&bytes[pos..end]);
            break;
        }
        pos = end + (chunk_size % 2);
    }

    let pcm = data_slice.ok_or_else(|| EncodeError::Encode("WAV missing data chunk".to_owned()))?;
    let frame_bytes = usize::from(channels) * 2;
    let num_frames = pcm.len() / frame_bytes.max(2);
    let mut mono = Vec::with_capacity(num_frames);
    let ch_f = f32::from(channels);
    for f in 0..num_frames {
        let mut sum = 0.0f32;
        for c in 0..usize::from(channels) {
            let idx = f * frame_bytes + c * 2;
            let sample = i16::from_le_bytes([pcm[idx], pcm[idx + 1]]);
            sum += f32::from(sample) / 32768.0;
        }
        mono.push(sum / ch_f);
    }
    Ok((sample_rate, mono))
}

/// Writes mono `f32` samples in `[-1.0, 1.0]` as a 16-bit PCM WAV file.
///
/// # Errors
/// Returns [`EncodeError`] on I/O errors.
pub fn write_wav_mono(path: &Path, sample_rate: u32, samples: &[f32]) -> Result<(), EncodeError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| EncodeError::Io(e.to_string()))?;
    }
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36u32.saturating_add(data_bytes);
    let byte_rate = sample_rate * 2;

    let mut file = File::create(path).map_err(|e| EncodeError::Io(e.to_string()))?;
    let write_all = |f: &mut File, buf: &[u8]| -> Result<(), EncodeError> {
        f.write_all(buf).map_err(|e| EncodeError::Io(e.to_string()))
    };
    write_all(&mut file, b"RIFF")?;
    write_all(&mut file, &riff_size.to_le_bytes())?;
    write_all(&mut file, b"WAVE")?;
    write_all(&mut file, b"fmt ")?;
    write_all(&mut file, &16u32.to_le_bytes())?;
    write_all(&mut file, &1u16.to_le_bytes())?; // PCM
    write_all(&mut file, &1u16.to_le_bytes())?; // Mono
    write_all(&mut file, &sample_rate.to_le_bytes())?;
    write_all(&mut file, &byte_rate.to_le_bytes())?;
    write_all(&mut file, &2u16.to_le_bytes())?; // Block align
    write_all(&mut file, &16u16.to_le_bytes())?; // Bits per sample
    write_all(&mut file, b"data")?;
    write_all(&mut file, &data_bytes.to_le_bytes())?;

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let q = (clamped * 32767.0).round() as i16;
        write_all(&mut file, &q.to_le_bytes())?;
    }
    Ok(())
}

/// Computes deterministic beat markers from mono PCM samples (`P11-T2`).
///
/// Identical audio always yields the exact same [`MarkerStub`] list.
#[must_use]
pub fn detect_beat_markers(
    samples: &[f32],
    sample_rate: u32,
    min_interval_s: f64,
    threshold_ratio: f64,
) -> Vec<MarkerStub> {
    if samples.is_empty() || sample_rate == 0 {
        return Vec::new();
    }
    let hop = ((sample_rate as usize) / 50).max(1); // 20ms windows
    let mut energies = Vec::with_capacity(samples.len() / hop + 1);
    for chunk in samples.chunks(hop) {
        let sum_sq: f64 = chunk.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
        energies.push((sum_sq / (chunk.len() as f64)).sqrt());
    }
    if energies.is_empty() {
        return Vec::new();
    }
    let mean = energies.iter().sum::<f64>() / (energies.len() as f64);
    let cutoff = (mean * threshold_ratio.max(1.0)).max(1e-4);

    let mut markers = Vec::new();
    let mut last_beat_s = -min_interval_s;
    let mut idx = 1usize;
    for i in 1..energies.len().saturating_sub(1) {
        let e = energies[i];
        if e >= cutoff && e >= energies[i - 1] && e > energies[i + 1] {
            let t_s = (i * hop) as f64 / f64::from(sample_rate);
            if t_s - last_beat_s >= min_interval_s {
                markers.push(MarkerStub {
                    name: format!("beat_{idx}"),
                    at: (t_s * 1000.0).round() / 1000.0,
                    kind: Some("beat".to_owned()),
                });
                last_beat_s = t_s;
                idx += 1;
            }
        }
    }
    markers
}

/// Computes deterministic beat markers directly from a 16-bit PCM WAV file (`P11-T2`).
///
/// # Errors
/// Returns [`EncodeError`] if reading or parsing the WAV file fails.
pub fn compute_beat_markers_from_wav(
    path: &Path,
    min_interval_s: f64,
    threshold_ratio: f64,
) -> Result<Vec<MarkerStub>, EncodeError> {
    let (sr, samples) = read_wav_mono(path)?;
    Ok(detect_beat_markers(
        &samples,
        sr,
        min_interval_s,
        threshold_ratio,
    ))
}

/// Mixes all [`AudioTrack`]s into a mono `f32` buffer at `sample_rate`, applying fades and ducking (`P11-T1`, `P11-T5`).
///
/// # Errors
/// Returns [`EncodeError`] if any clip WAV file fails to load.
pub fn mix_audio_tracks(
    tracks: &[AudioTrack],
    total_duration_s: f64,
    sample_rate: u32,
) -> Result<Vec<f32>, EncodeError> {
    let total_samples =
        ((total_duration_s.max(0.0) * f64::from(sample_rate)).round() as usize).max(1);
    let mut out = vec![0.0f32; total_samples];

    // Precompute active intervals per track ID / role for ducking (`P11-T5`)
    let active_intervals = |target: &str| -> Vec<(f64, f64)> {
        let mut ranges = Vec::new();
        for tr in tracks {
            if tr.id == target || tr.role.as_deref() == Some(target) {
                for clip in &tr.clips {
                    let (raw_src, speed) = parse_clip_src_speed(&clip.src);
                    let dur = clip.dur.unwrap_or_else(|| {
                        read_audio_mono(Path::new(raw_src))
                            .map(|(sr, s)| (s.len() as f64) / f64::from(sr) / speed)
                            .unwrap_or(0.0)
                    });
                    if dur > 0.0 {
                        ranges.push((clip.start.max(0.0), (clip.start + dur).max(0.0)));
                    }
                }
            }
        }
        ranges
    };

    for track in tracks {
        let duck_ranges = track
            .duck_under
            .as_deref()
            .map(active_intervals)
            .unwrap_or_default();
        let duck_gain = if track.duck_under.is_some() {
            let db = track.duck_db.unwrap_or(-12.0);
            10.0f64.powf(db / 20.0)
        } else {
            1.0
        };

        for clip in &track.clips {
            mix_single_clip(
                clip,
                track.volume,
                &duck_ranges,
                duck_gain,
                sample_rate,
                &mut out,
            )?;
        }
    }

    for s in &mut out {
        *s = s.clamp(-1.0, 1.0);
    }
    Ok(out)
}

fn parse_clip_src_speed(raw: &str) -> (&str, f64) {
    if let Some((path, sp)) = raw.rsplit_once("#speed=") {
        if let Ok(v) = sp.parse::<f64>() {
            if v.is_finite() && v > 0.05 {
                return (path, v);
            }
        }
    }
    (raw, 1.0)
}

fn mix_single_clip(
    clip: &AudioClip,
    track_vol: f64,
    duck_ranges: &[(f64, f64)],
    duck_gain: f64,
    sample_rate: u32,
    out: &mut [f32],
) -> Result<(), EncodeError> {
    let (raw_src, speed) = parse_clip_src_speed(&clip.src);
    let (src_sr, src_samples) = read_audio_mono(Path::new(raw_src))?;
    if src_samples.is_empty() {
        return Ok(());
    }
    let src_dur = (src_samples.len() as f64) / f64::from(src_sr);
    let offset_s = clip.offset.max(0.0);
    let max_avail = ((src_dur - offset_s).max(0.0)) / speed;
    let dur_s = clip.dur.map_or(max_avail, |d| d.min(max_avail)).max(0.0);
    if dur_s <= 0.0 {
        return Ok(());
    }

    let start_idx =
        ((clip.start.max(0.0) * f64::from(sample_rate)).round() as usize).min(out.len());
    let clip_len = ((dur_s * f64::from(sample_rate)).round() as usize).min(out.len() - start_idx);
    let ramp_s = 0.05; // 50ms smooth ducking ramp

    for i in 0..clip_len {
        let local_t = (i as f64) / f64::from(sample_rate);
        let timeline_t = clip.start.max(0.0) + local_t;
        let src_t = offset_s + local_t * speed;
        let src_pos = src_t * f64::from(src_sr);
        let s0 = (src_pos.floor() as usize).min(src_samples.len() - 1);
        let s1 = (s0 + 1).min(src_samples.len() - 1);
        let frac = (src_pos - (s0 as f64)) as f32;
        let sample = src_samples[s0] + (src_samples[s1] - src_samples[s0]) * frac;

        let mut env = 1.0f64;
        if clip.fade_in > 0.0 && local_t < clip.fade_in {
            env *= (local_t / clip.fade_in).clamp(0.0, 1.0);
        }
        if clip.fade_out > 0.0 && dur_s - local_t < clip.fade_out {
            env *= ((dur_s - local_t) / clip.fade_out).clamp(0.0, 1.0);
        }

        let mut duck = 1.0f64;
        for &(ds, de) in duck_ranges {
            if timeline_t >= ds && timeline_t <= de {
                let d_in = ((timeline_t - ds) / ramp_s).clamp(0.0, 1.0);
                let d_out = ((de - timeline_t) / ramp_s).clamp(0.0, 1.0);
                let active = d_in.min(d_out);
                duck = duck.min(1.0 - (1.0 - duck_gain) * active);
            }
        }

        let gain = (track_vol * clip.volume * env * duck) as f32;
        out[start_idx + i] += sample * gain;
    }
    Ok(())
}

/// Muxes a WAV audio track into an MP4 video file using FFmpeg (`P11-T1`).
///
/// # Errors
/// Returns [`EncodeError`] if FFmpeg fails to launch or exits with non-zero status.
pub fn mux_audio_into_mp4(
    video_path: &Path,
    wav_path: &Path,
    output_path: &Path,
) -> Result<(), EncodeError> {
    let status = Command::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(video_path)
        .arg("-i")
        .arg(wav_path)
        .args([
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-metadata",
            "encoder=SesMotion",
            "-metadata",
            "comment=Made with SesMotion",
            "-shortest",
        ])
        .arg(output_path)
        .output()
        .map_err(|e| EncodeError::Encode(format!("failed to invoke ffmpeg for audio mux: {e}")))?;
    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(EncodeError::Encode(format!(
            "ffmpeg audio mux failed: {stderr}"
        )));
    }
    Ok(())
}
