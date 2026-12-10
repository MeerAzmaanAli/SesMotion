#![allow(missing_docs, clippy::expect_used)]

use serde_json::json;
use sesmotion_core::AspectRatio;
use sesmotion_engine::{
    build_component_commands, bundled_fonts, theme_spec, verify_bundled_font_licences, Command,
    ComponentKind, Session, ValidationSeverity,
};

#[test]
fn p7_t1_t4_t5_themes_and_bundled_font_licences() {
    verify_bundled_font_licences().expect("bundled font licences must verify");
    assert!(!bundled_fonts().is_empty());

    for name in ["default_dark", "default_light", "sample_brand"] {
        let spec = theme_spec(name);
        assert_eq!(spec.name, name);
        assert!(spec.palette.contains_key("bg"));
        assert!(spec.palette.contains_key("surface"));
        assert!(spec.palette.contains_key("fg"));
        assert!(spec.palette.contains_key("accent"));
        assert!(!spec.fonts.heading.is_empty());
        assert!(spec.sizes.title_px > spec.sizes.body_px);
        assert!(spec.motion.normal_dur > 0.0);
    }
}

#[test]
fn p7_t2_t3_components_and_theme_switching_in_16x9_and_9x16() {
    for ratio in [AspectRatio::R16x9, AspectRatio::R9x16] {
        let mut session = Session::new(ratio, 30, "default_dark");

        // All 4 components appear in spec output.
        let spec = session.spec();
        let comp_names: Vec<&str> = spec.components.iter().map(|c| c.name).collect();
        assert_eq!(
            comp_names,
            vec!["title_card", "lower_third", "stat_card", "callout"]
        );

        let mut cmds = Vec::new();
        cmds.extend(
            build_component_commands(
                ComponentKind::TitleCard,
                "hero",
                &json!({ "title": "SesMotion", "subtitle": "Deterministic Motion" }),
            )
            .expect("title_card"),
        );
        cmds.extend(
            build_component_commands(
                ComponentKind::LowerThird,
                "lt",
                &json!({ "title": "Alex Rivera", "subtitle": "Motion Lead" }),
            )
            .expect("lower_third"),
        );
        cmds.extend(
            build_component_commands(
                ComponentKind::StatCard,
                "stat",
                &json!({ "value": "60 FPS", "label": "Deterministic" }),
            )
            .expect("stat_card"),
        );
        cmds.extend(
            build_component_commands(
                ComponentKind::Callout,
                "note",
                &json!({ "label": "TIP", "body": "Zero-code MCP" }),
            )
            .expect("callout"),
        );

        session.apply(None, &cmds).expect("apply components");

        // Zero blocking validation errors in both themes.
        for theme in ["default_dark", "default_light"] {
            session
                .apply(
                    None,
                    &[Command::ThemeSet {
                        theme: theme.to_owned(),
                    }],
                )
                .expect("theme_set");
            let issues = session.validate();
            let errors: Vec<_> = issues
                .iter()
                .filter(|i| i.severity == ValidationSeverity::Error)
                .collect();
            assert!(
                errors.is_empty(),
                "unexpected validation errors in {ratio:?} / {theme}: {errors:?}"
            );
            let preview = session
                .preview(&[0.5], None, Some(180))
                .expect("preview should render");
            assert_eq!(preview.frames.len(), 1);
        }
    }
}
