#![allow(clippy::expect_used, missing_docs)]

use sesmotion_core::{AudioClip, AudioTrack};
use sesmotion_encode::{
    compute_beat_markers_from_wav, mix_audio_tracks, mux_audio_into_mp4, write_wav_mono,
    FfmpegPipeSink, FrameSink, DEFAULT_SAMPLE_RATE,
};
use sesmotion_render::FrameBuffer;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn p11_t1_t5_audio_mixdown_fades_ducking_and_mp4_mux() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("sesmotion_p11_audio_{stamp}"));
    let _ = fs::create_dir_all(&dir);

    let music_path = dir.join("music.wav");
    let vo_path = dir.join("vo.wav");

    // 4 seconds of constant-amplitude 440Hz tone for music, 1.5s tone for voiceover
    let sr = DEFAULT_SAMPLE_RATE;
    let music_samples: Vec<f32> = (0..(sr * 4))
        .map(|i| (2.0 * std::f32::consts::PI * 440.0 * (i as f32) / (sr as f32)).sin() * 0.5)
        .collect();
    let vo_samples: Vec<f32> = (0..(sr * 3 / 2))
        .map(|i| (2.0 * std::f32::consts::PI * 220.0 * (i as f32) / (sr as f32)).sin() * 0.4)
        .collect();

    write_wav_mono(&music_path, sr, &music_samples).expect("write music wav");
    write_wav_mono(&vo_path, sr, &vo_samples).expect("write vo wav");

    // Mix music only vs music + voiceover with ducking (-12 dB)
    let music_only = vec![AudioTrack {
        id: "music".to_owned(),
        role: Some("music".to_owned()),
        volume: 1.0,
        duck_under: Some("voiceover".to_owned()),
        duck_db: Some(-12.0),
        clips: vec![AudioClip {
            src: music_path.to_string_lossy().into_owned(),
            start: 0.0,
            offset: 0.0,
            dur: Some(4.0),
            volume: 1.0,
            fade_in: 0.1,
            fade_out: 0.1,
        }],
    }];
    let vo_track = AudioTrack {
        id: "vo".to_owned(),
        role: Some("voiceover".to_owned()),
        volume: 1.0,
        duck_under: None,
        duck_db: None,
        clips: vec![AudioClip {
            src: vo_path.to_string_lossy().into_owned(),
            start: 1.5,
            offset: 0.0,
            dur: Some(1.5),
            volume: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
        }],
    };

    // Music ducked under voiceover: measure music-only track with silent vo clip vs no vo
    let silent_vo_path = dir.join("silent_vo.wav");
    write_wav_mono(&silent_vo_path, sr, &vec![0.0f32; (sr * 3 / 2) as usize])
        .expect("write silent vo");
    let mut duck_test_tracks = music_only.clone();
    duck_test_tracks.push(AudioTrack {
        id: "vo".to_owned(),
        role: Some("voiceover".to_owned()),
        volume: 1.0,
        duck_under: None,
        duck_db: None,
        clips: vec![AudioClip {
            src: silent_vo_path.to_string_lossy().into_owned(),
            start: 1.5,
            offset: 0.0,
            dur: Some(1.5),
            volume: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
        }],
    });
    let ducked = mix_audio_tracks(&duck_test_tracks, 4.0, sr).expect("mix ducked");

    // RMS in un-ducked window [0.5s..1.0s] vs ducked window [2.0s..2.5s]
    let rms = |slice: &[f32]| -> f32 {
        (slice.iter().map(|&x| x * x).sum::<f32>() / (slice.len() as f32)).sqrt()
    };
    let rms_normal = rms(&ducked[(sr / 2) as usize..(sr) as usize]);
    let rms_ducked = rms(&ducked[(sr * 2) as usize..(sr * 5 / 2) as usize]);
    assert!(
        rms_ducked < rms_normal * 0.35,
        "expected music to duck under voiceover: normal={rms_normal}, ducked={rms_ducked}"
    );

    // Full mix + FFmpeg MP4 mux (only when ffmpeg is available on PATH)
    let mut full_tracks = music_only;
    full_tracks.push(vo_track);
    let mixed = mix_audio_tracks(&full_tracks, 4.0, sr).expect("mix full");
    let mix_wav = dir.join("mix.wav");
    write_wav_mono(&mix_wav, sr, &mixed).expect("write mix wav");

    if sesmotion_encode::check_ffmpeg().ffmpeg_found {
        let video_only = dir.join("video_only.mp4");
        let final_mp4 = dir.join("final_with_audio.mp4");
        let mut sink =
            FfmpegPipeSink::spawn(&video_only, 64, 64, 10, 28, "ultrafast").expect("spawn ffmpeg");
        let fb = FrameBuffer {
            width: 64,
            height: 64,
            rgba: vec![42u8; 64 * 64 * 4],
        };
        for _ in 0..10 {
            sink.write_frame(&fb).expect("write frame");
        }
        sink.finish().expect("finish video");

        mux_audio_into_mp4(&video_only, &mix_wav, &final_mp4).expect("mux audio into mp4");
        assert!(fs::metadata(&final_mp4).map_or(0, |m| m.len()) > 0);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p11_t2_beat_markers_are_deterministic() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("sesmotion_p11_beats_{stamp}"));
    let _ = fs::create_dir_all(&dir);
    let wav_path = dir.join("beats.wav");

    let sr = DEFAULT_SAMPLE_RATE;
    // 3 seconds with sharp beat impulses at 0.5s, 1.0s, 1.5s, 2.0s, 2.5s
    let mut samples = vec![0.01f32; (sr * 3) as usize];
    for beat_t in [0.5f64, 1.0, 1.5, 2.0, 2.5] {
        let center = (beat_t * f64::from(sr)) as usize;
        for j in 0..800 {
            if center + j < samples.len() {
                samples[center + j] = 0.9;
            }
        }
    }
    write_wav_mono(&wav_path, sr, &samples).expect("write beat wav");

    let m1 = compute_beat_markers_from_wav(&wav_path, 0.3, 2.0).expect("detect beats 1");
    let m2 = compute_beat_markers_from_wav(&wav_path, 0.3, 2.0).expect("detect beats 2");
    assert_eq!(m1, m2, "beat detection must be deterministic");
    assert!(
        m1.len() >= 4,
        "expected >= 4 beat markers, got {}",
        m1.len()
    );
    let _ = fs::remove_dir_all(&dir);
}
