//! Tests for quality and platform presets (P4-T5).

use sesmotion_core::AspectRatio;
use sesmotion_encode::{PlatformPreset, QualityPreset};

#[test]
fn quality_and_platform_presets_resolve() {
    let draft = QualityPreset::Draft.settings();
    let final_q = QualityPreset::Final.settings();
    assert!(draft.resolution_scale < final_q.resolution_scale);
    assert!(draft.crf > final_q.crf);
    assert_eq!(QualityPreset::parse("draft"), Some(QualityPreset::Draft));
    assert_eq!(QualityPreset::parse("final"), Some(QualityPreset::Final));

    let reels = PlatformPreset::Reels.to_canvas(None);
    assert_eq!(reels.ratio, AspectRatio::R9x16);
    assert_eq!((reels.width, reels.height, reels.fps), (1080, 1920, 30));

    let yt = PlatformPreset::YouTube.to_canvas(None);
    assert_eq!(yt.ratio, AspectRatio::R16x9);
    assert_eq!((yt.width, yt.height), (1920, 1080));

    assert_eq!(PlatformPreset::parse("reels"), Some(PlatformPreset::Reels));
    assert_eq!(
        PlatformPreset::parse("4:5"),
        Some(PlatformPreset::InstagramFeed)
    );
}
