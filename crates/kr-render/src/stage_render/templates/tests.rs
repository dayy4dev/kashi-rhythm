use std::collections::HashMap;

use cosmic_text::SwashCache;
use kr_core::config::{Config, EditTemplate, Position};
use kr_core::lyrics::model::Line;
use kr_core::stage::Stage;

use super::TemplateRenderer;
use crate::stage_render::{StageRenderInput, StageRenderer};

#[test]
fn all_edit_templates_render_visible_frames() {
    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut sr = StageRenderer::new();
    let mut line = Line::new(0.0, "Dancing in the neon night");
    line.adlib = "yeah".to_owned();
    line.romaji = "odoru yoru".to_owned();
    line.translation = "Menari di malam neon".to_owned();
    line.chorus = true;
    let lines = vec![line, Line::new(5.0, "Next line")];
    let pal = [[240, 120, 160], [120, 195, 255], [255, 240, 210]];

    for tpl in [
        EditTemplate::Block,
        EditTemplate::Paper,
        EditTemplate::Editorial,
    ] {
        let mut cfg = Config {
            mode: kr_core::config::DisplayMode::Edit,
            edit_template: tpl,
            block_album: true,
            paper_washi: true,
            translation: kr_core::config::TranslationSettings {
                enabled: true,
                ..Default::default()
            },
            romaji: kr_core::config::RomajiSettings {
                enabled: true,
                ..Default::default()
            },
            ..Default::default()
        };
        cfg.clamp();
        let mut stage = Stage::new(42);
        stage.advance(
            &lines,
            Some(0),
            0.0,
            1280.0,
            720.0,
            cfg.effective_edit_scale(),
            36.0,
            &cfg,
            None,
            false,
            |_, _| (240.0, 60.0),
        );
        let mut input = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: 1.8,
            pos_secs: 1.8,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        let frame = sr
            .render(&mut fs, &mut sw, &mut input)
            .unwrap_or_else(|| panic!("template {tpl:?} returned None"));
        assert!(frame.width > 0 && frame.height > 0);
        let has_alpha = frame.bgra_premul.chunks_exact(4).any(|px| px[3] > 20);
        assert!(has_alpha, "template {tpl:?} produced empty alpha");
    }
}

#[test]
fn plan_cache_distinguishes_different_text_at_same_timestamp() {
    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut tr = TemplateRenderer::new();
    let wl = HashMap::new();
    let a = vec![Line::new(0.0, "First song opening")];
    let b = vec![Line::new(0.0, "Different lyric line")];
    let pa = tr
        .get_or_build_plan(
            &mut fs,
            &mut sw,
            EditTemplate::Block,
            &a,
            &wl,
            0,
            Position::Center,
            1280.0,
            720.0,
            1.0,
            true,
        )
        .expect("plan a");
    let pb = tr
        .get_or_build_plan(
            &mut fs,
            &mut sw,
            EditTemplate::Block,
            &b,
            &wl,
            0,
            Position::Center,
            1280.0,
            720.0,
            1.0,
            true,
        )
        .expect("plan b");
    assert_ne!(pa.pieces[0].word.text, pb.pieces[0].word.text);
}
