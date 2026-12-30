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
            false,
            "Segoe UI",
            true,
            false,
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
            false,
            "Segoe UI",
            true,
            false,
        )
        .expect("plan b");
    assert_ne!(pa.pieces[0].word.text, pb.pieces[0].word.text);
}

#[test]
fn paper_inline_romaji_and_translation_strip_handle_edge_cases() {
    use kr_core::lyrics::model::RomajiSpan;

    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut sr = StageRenderer::new();

    let jp_text = "みっつ まっすぐなこの気持ち 気づいて";
    let mut jp = Line::new(0.0, jp_text);
    jp.romaji = "mittsu massugu na kono kimochi kizuite".to_owned();
    jp.translation =
        "Ketiga, sadari perasaanku yang tulus ini meski terasa panjang sekali untuk satu baris"
            .to_owned();
    jp.adlib = "お願い".to_owned();
    jp.adlib_romaji = "onegai".to_owned();
    jp.romaji_spans = ["みっつ", "まっすぐ", "な", "この", "気持ち", "気づいて"]
        .into_iter()
        .zip(["mittsu", "massugu", "na", "kono", "kimochi", "kizuite"])
        .map(|(n, r)| {
            let s = jp_text.find(n).unwrap();
            RomajiSpan {
                byte_start: s,
                byte_end: s + n.len(),
                reading: r.to_owned(),
            }
        })
        .collect();

    let kr_text = "그렇게나 말하고 싶던 I say I love you";
    let mut kr = Line::new(4.0, kr_text);
    kr.romaji = "geureokena malhago sipdeon I say I love you".to_owned();
    kr.translation = "Yang begitu ingin kukatakan, aku cinta padamu".to_owned();
    kr.romaji_spans = [
        ("그렇게나", "geureokena"),
        ("말하고", "malhago"),
        ("싶던", "sipdeon"),
    ]
    .into_iter()
    .map(|(n, r)| {
        let s = kr_text.find(n).unwrap();
        RomajiSpan {
            byte_start: s,
            byte_end: s + n.len(),
            reading: r.to_owned(),
        }
    })
    .collect();

    let mut fallback = Line::new(8.0, "Fallback romaji line");
    fallback.romaji = "line without spans".to_owned();
    fallback.translation = "Baris cadangan tanpa span".to_owned();

    let lines = vec![jp, kr, fallback];
    let pal = [[244, 134, 162], [116, 190, 255], [255, 224, 178]];

    for (idx, dark, pos, custom_pos, glow) in [
        (0, false, Position::Right, Some((0.90, 0.50)), true),
        (0, true, Position::Left, Some((0.10, 0.89)), true),
        (1, false, Position::Center, None, false),
        (2, true, Position::Right, Some((0.90, 0.11)), false),
    ] {
        let mut cfg = Config {
            mode: kr_core::config::DisplayMode::Edit,
            edit_template: EditTemplate::Paper,
            paper_dark: dark,
            paper_washi: true,
            paper_tilt: 1.0,
            position: pos,
            edit_custom_pos: custom_pos.is_some(),
            edit_x: custom_pos.map_or(0.5, |p| p.0),
            edit_y: custom_pos.map_or(0.5, |p| p.1),
            romaji: kr_core::config::RomajiSettings {
                enabled: true,
                opacity: 0.8,
                ..Default::default()
            },
            translation: kr_core::config::TranslationSettings {
                enabled: true,
                opacity: 0.5,
                ..Default::default()
            },
            ..Default::default()
        };
        cfg.glow.enabled = glow;
        cfg.outline.enabled = glow;
        cfg.clamp();

        let mut stage = Stage::new(7);
        let t0 = lines[idx].time_secs;
        stage.advance(
            &lines,
            Some(idx),
            t0,
            1280.0,
            720.0,
            cfg.effective_edit_scale(),
            36.0,
            &cfg,
            None,
            false,
            |_, _| (220.0, 56.0),
        );
        let mut input = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: t0 + 2.0,
            pos_secs: t0 + 2.0,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        let frame = sr
            .render(&mut fs, &mut sw, &mut input)
            .expect("paper frame");
        assert!(frame.x >= 0 && frame.y >= 0);
        assert!(frame.x + frame.width as i32 <= 1280);
        assert!(frame.y + frame.height as i32 <= 720);
        assert!(frame.bgra_premul.chunks_exact(4).any(|px| px[3] > 200));
    }

    // Plan cache must separate romaji on/off and never leak romaji into Block/Editorial.
    let wl = HashMap::new();
    let p_off = sr
        .template_renderer
        .get_or_build_plan(
            &mut fs,
            &mut sw,
            EditTemplate::Paper,
            &lines,
            &wl,
            0,
            Position::Center,
            1280.0,
            720.0,
            0.9,
            true,
            false,
            "Lagu Sans",
            true,
            false,
        )
        .expect("paper plan off");
    let p_on = sr
        .template_renderer
        .get_or_build_plan(
            &mut fs,
            &mut sw,
            EditTemplate::Paper,
            &lines,
            &wl,
            0,
            Position::Center,
            1280.0,
            720.0,
            0.9,
            true,
            true,
            "Lagu Sans",
            true,
            false,
        )
        .expect("paper plan on");
    assert!(p_off.pieces.iter().all(|p| p.romaji.is_empty()));
    assert!(p_on.pieces.iter().any(|p| p.romaji == "kimochi"));
    assert!(
        p_on.pieces
            .iter()
            .any(|p| p.word.is_adlib && p.romaji == "onegai")
    );

    let p_block = sr
        .template_renderer
        .get_or_build_plan(
            &mut fs,
            &mut sw,
            EditTemplate::Block,
            &lines,
            &wl,
            0,
            Position::Center,
            1280.0,
            720.0,
            0.9,
            true,
            true,
            "Lagu Sans",
            true,
            false,
        )
        .expect("block plan");
    assert!(p_block.pieces.iter().all(|p| p.romaji.is_empty()));
}

#[test]
fn paper_translation_supports_note_and_clean_styles_with_delayed_reveal() {
    use kr_core::config::PaperTranslationStyle;

    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut sr = StageRenderer::new();
    let mut line = Line::new(0.0, "one two three four five six");
    line.translation = "Satu dua tiga empat lima enam".to_owned();
    let lines = vec![line, Line::new(6.0, "Next")];
    let pal = [[124, 206, 232], [234, 96, 114], [255, 224, 178]];

    for (style, t_sample) in [
        (PaperTranslationStyle::Note, 0.05),
        (PaperTranslationStyle::Note, 1.8),
        (PaperTranslationStyle::Clean, 0.05),
        (PaperTranslationStyle::Clean, 1.8),
    ] {
        let mut cfg = Config {
            mode: kr_core::config::DisplayMode::Edit,
            edit_template: EditTemplate::Paper,
            paper_translation_style: style,
            translation: kr_core::config::TranslationSettings {
                enabled: true,
                opacity: 0.75,
                ..Default::default()
            },
            ..Default::default()
        };
        cfg.clamp();
        let mut stage = Stage::new(11);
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
            |_, _| (220.0, 56.0),
        );
        let mut input = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: t_sample,
            pos_secs: t_sample,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        let frame = sr
            .render(&mut fs, &mut sw, &mut input)
            .expect("paper frame");
        assert!(frame.x >= 0 && frame.y >= 0);
        assert!(frame.x + frame.width as i32 <= 1280);
        assert!(frame.y + frame.height as i32 <= 720);
        assert!(frame.bgra_premul.chunks_exact(4).any(|px| px[3] > 180));
    }
}

#[test]
fn block_camera_aligned_sublines_handle_edges_feel_and_exit() {
    use kr_core::config::BlockCameraFeel;

    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut sr = StageRenderer::new();

    let mut jp = Line::new(0.0, "みっつ まっすぐなこの気持ち 気づいて");
    jp.romaji = "mittsu massugu na kono kimochi kizuite".to_owned();
    jp.translation =
        "Ketiga, sadari perasaanku yang tulus ini meski kalimatnya cukup panjang".to_owned();
    jp.chorus = true;

    let mut kr = Line::new(5.0, "그렇게나 말하고 싶던 I say I love you");
    kr.romaji = "geureokena malhago sipdeon I say I love you".to_owned();
    kr.translation = "Yang begitu ingin kukatakan, aku cinta padamu".to_owned();

    let lines = vec![jp, kr, Line::new(10.0, "Next")];
    let pal = [[244, 134, 162], [116, 190, 255], [255, 224, 178]];

    for (idx, feel, pos, custom, t_off, next_idx) in [
        (0, BlockCameraFeel::Snappy, Position::Center, None, 2.2, 0),
        (
            0,
            BlockCameraFeel::Calm,
            Position::Right,
            Some((0.90, 0.89)),
            2.4,
            0,
        ),
        (
            1,
            BlockCameraFeel::Snappy,
            Position::Left,
            Some((0.10, 0.11)),
            7.2,
            1,
        ),
        (0, BlockCameraFeel::Snappy, Position::Center, None, 5.1, 1),
    ] {
        let mut cfg = Config {
            mode: kr_core::config::DisplayMode::Edit,
            edit_template: EditTemplate::Block,
            block_camera: feel,
            block_color: kr_core::config::BlockColorMode::Album,
            block_scale: 0.78,
            tilt: true,
            tilt_strength: 1.25,
            tilt_rotation: 1.25,
            position: pos,
            edit_custom_pos: custom.is_some(),
            edit_x: custom.map_or(0.5, |p| p.0),
            edit_y: custom.map_or(0.5, |p| p.1),
            romaji: kr_core::config::RomajiSettings {
                enabled: true,
                opacity: 0.8,
                ..Default::default()
            },
            translation: kr_core::config::TranslationSettings {
                enabled: true,
                opacity: 0.5,
                ..Default::default()
            },
            ..Default::default()
        };
        cfg.clamp();
        let mut stage = Stage::new(19);
        stage.advance(
            &lines,
            Some(idx),
            lines[idx].time_secs,
            1280.0,
            720.0,
            cfg.effective_edit_scale(),
            36.0,
            &cfg,
            None,
            false,
            |_, _| (260.0, 64.0),
        );
        if next_idx != idx {
            stage.advance(
                &lines,
                Some(next_idx),
                lines[next_idx].time_secs,
                1280.0,
                720.0,
                cfg.effective_edit_scale(),
                36.0,
                &cfg,
                None,
                false,
                |_, _| (260.0, 64.0),
            );
        }
        let mut input = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: t_off,
            pos_secs: t_off,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        let frame = sr
            .render(&mut fs, &mut sw, &mut input)
            .expect("block frame");
        assert!(frame.x >= 0 && frame.y >= 0);
        assert!(frame.x + frame.width as i32 <= 1280);
        assert!(frame.y + frame.height as i32 <= 720);
        assert!(frame.bgra_premul.chunks_exact(4).any(|px| px[3] > 180));
    }
}

#[test]
fn block_never_clips_hanging_first_word_or_sublines_inside_screen() {
    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut sr = StageRenderer::new();

    let mut en = Line::new(0.0, "A hopeless romantic all my life");
    en.translation = "Seumur hidup aku selalu jadi romantis yang tak kunjung beruntung".to_owned();
    let mut kr = Line::new(5.0, "짭짤한 공기처럼 이 순간의 특별한");
    kr.romaji = "jjapjjalhan gonggicheoreom i sunganui teukbyeolhan".to_owned();
    kr.translation = "Bagaikan udara asin, momen spesial ini".to_owned();
    let lines = vec![en, kr, Line::new(10.0, "Next")];
    let pal = [[240, 156, 134], [250, 224, 198], [186, 114, 96]];

    for (idx, pos, custom, t_sample) in [
        (0, Position::Left, None, 1.3),
        (0, Position::Left, Some((0.10, 0.50)), 1.3),
        (0, Position::Right, None, 1.3),
        (0, Position::Right, Some((0.90, 0.50)), 1.3),
        (1, Position::Center, None, 7.2),
        (1, Position::Left, Some((0.10, 0.50)), 7.2),
    ] {
        let mut cfg = Config {
            mode: kr_core::config::DisplayMode::Edit,
            edit_template: EditTemplate::Block,
            block_color: kr_core::config::BlockColorMode::Album,
            block_pillars: true,
            tilt: true,
            tilt_strength: 1.2,
            tilt_rotation: 1.2,
            position: pos,
            edit_custom_pos: custom.is_some(),
            edit_x: custom.map_or(0.5, |p| p.0),
            edit_y: custom.map_or(0.5, |p| p.1),
            romaji: kr_core::config::RomajiSettings {
                enabled: true,
                opacity: 0.85,
                ..Default::default()
            },
            translation: kr_core::config::TranslationSettings {
                enabled: true,
                opacity: 0.8,
                ..Default::default()
            },
            ..Default::default()
        };
        cfg.clamp();
        let mut stage = Stage::new(23);
        let t0 = lines[idx].time_secs;
        stage.advance(
            &lines,
            Some(idx),
            t0,
            1280.0,
            720.0,
            cfg.effective_edit_scale(),
            36.0,
            &cfg,
            None,
            false,
            |_, _| (260.0, 64.0),
        );
        let mut input = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: t_sample,
            pos_secs: t_sample,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        let frame = sr
            .render(&mut fs, &mut sw, &mut input)
            .expect("block frame");
        let w = frame.width as usize;
        let h = frame.height as usize;
        if frame.x > 0 {
            let left_ink = (0..h).any(|y| frame.bgra_premul[y * w * 4 + 3] > 20);
            assert!(
                !left_ink,
                "left edge clipped for idx={idx} pos={pos:?} custom={custom:?} x={} w={}",
                frame.x, frame.width
            );
        }
        if frame.x + (frame.width as i32) < 1280 {
            let right_ink = (0..h).any(|y| frame.bgra_premul[(y * w + (w - 1)) * 4 + 3] > 20);
            assert!(
                !right_ink,
                "right edge clipped for idx={idx} pos={pos:?} custom={custom:?} x={} w={}",
                frame.x, frame.width
            );
        }
    }
}

#[test]
fn editorial_header_footer_sublines_handle_edges_numbers_and_exit() {
    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut sr = StageRenderer::new();

    let mut jp = Line::new(0.0, "みっつ まっすぐなこの気持ち 気づいて");
    jp.romaji = "mittsu massugu na kono kimochi kizuite".to_owned();
    jp.translation = "Ketiga, sadari perasaanku yang tulus ini".to_owned();
    jp.chorus = true;

    let mut kr = Line::new(5.0, "그렇게나 말하고 싶던 I say I love you");
    kr.romaji = "geureokena malhago sipdeon I say I love you".to_owned();
    kr.translation = "Yang begitu ingin kukatakan, aku cinta padamu".to_owned();

    let lines = vec![jp, kr, Line::new(10.0, "Next")];
    let pal = [[244, 134, 162], [116, 190, 255], [255, 224, 178]];

    for (idx, numbers, pos, custom, t_sample, next_idx) in [
        (0, true, Position::Center, None, 2.2, 0),
        (0, false, Position::Center, None, 2.2, 0),
        (0, true, Position::Left, Some((0.10, 0.11)), 2.2, 0),
        (1, true, Position::Right, Some((0.90, 0.89)), 7.2, 1),
        (0, true, Position::Center, None, 5.15, 1),
    ] {
        let mut cfg = Config {
            mode: kr_core::config::DisplayMode::Edit,
            edit_template: EditTemplate::Editorial,
            editorial_numbers: numbers,
            editorial_rules: true,
            editorial_accent: true,
            position: pos,
            edit_custom_pos: custom.is_some(),
            edit_x: custom.map_or(0.5, |p| p.0),
            edit_y: custom.map_or(0.5, |p| p.1),
            romaji: kr_core::config::RomajiSettings {
                enabled: true,
                opacity: 0.85,
                ..Default::default()
            },
            translation: kr_core::config::TranslationSettings {
                enabled: true,
                opacity: 0.8,
                italic: false,
                ..Default::default()
            },
            ..Default::default()
        };
        cfg.clamp();
        let mut stage = Stage::new(31);
        stage.advance(
            &lines,
            Some(idx),
            lines[idx].time_secs,
            1280.0,
            720.0,
            cfg.effective_edit_scale(),
            36.0,
            &cfg,
            None,
            false,
            |_, _| (260.0, 64.0),
        );
        if next_idx != idx {
            stage.advance(
                &lines,
                Some(next_idx),
                lines[next_idx].time_secs,
                1280.0,
                720.0,
                cfg.effective_edit_scale(),
                36.0,
                &cfg,
                None,
                false,
                |_, _| (260.0, 64.0),
            );
        }
        let mut input = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: t_sample,
            pos_secs: t_sample,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        let frame = sr
            .render(&mut fs, &mut sw, &mut input)
            .expect("editorial frame");
        assert!(frame.x >= 0 && frame.y >= 0);
        assert!(frame.x + (frame.width as i32) <= 1280);
        assert!(frame.y + (frame.height as i32) <= 720);
        assert!(frame.bgra_premul.chunks_exact(4).any(|px| px[3] > 180));
        let w = frame.width as usize;
        let h = frame.height as usize;
        if frame.x > 0 {
            let left_ink = (0..h).any(|y| frame.bgra_premul[y * w * 4 + 3] > 20);
            assert!(
                !left_ink,
                "editorial left clip idx={idx} numbers={numbers} pos={pos:?}"
            );
        }
        if frame.x + (frame.width as i32) < 1280 {
            let right_ink = (0..h).any(|y| frame.bgra_premul[(y * w + (w - 1)) * 4 + 3] > 20);
            assert!(
                !right_ink,
                "editorial right clip idx={idx} numbers={numbers} pos={pos:?}"
            );
        }
    }
}

#[test]
fn edit_templates_fade_out_last_line_during_outro_instrumental() {
    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut sr = StageRenderer::new();

    let mut last = Line::new(10.0, "Last lyric before outro");
    last.end_secs = Some(13.0);
    let lines = vec![last];
    let pal = [[240, 140, 160], [120, 190, 255], [255, 230, 190]];

    for tpl in [
        EditTemplate::Block,
        EditTemplate::Paper,
        EditTemplate::Editorial,
    ] {
        let mut cfg = Config {
            mode: kr_core::config::DisplayMode::Edit,
            edit_template: tpl,
            ..Default::default()
        };
        cfg.clamp();
        let mut stage = Stage::new(41);
        stage.advance(
            &lines,
            Some(0),
            10.0,
            1280.0,
            720.0,
            cfg.effective_edit_scale(),
            36.0,
            &cfg,
            None,
            false,
            |_, _| (240.0, 56.0),
        );

        let mut active_in = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: 12.0,
            pos_secs: 12.0,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        assert!(sr.render(&mut fs, &mut sw, &mut active_in).is_some());

        let mut outro_in = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: 17.0,
            pos_secs: 17.0,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        assert!(
            sr.render(&mut fs, &mut sw, &mut outro_in).is_none(),
            "template {tpl:?} should clear after last lyric ends"
        );
        assert!(!stage.is_animating(&lines, 17.0, 17.0, &cfg));
    }
}

#[test]
fn subline_outline_renders_across_templates_and_classic() {
    let mut fs = crate::fonts::create_font_system();
    let mut sw = SwashCache::new();
    let mut sr = StageRenderer::new();

    let mut line = Line::new(0.0, "みっつ まっすぐな気持ち");
    line.romaji = "mittsu massugu na kimochi".to_owned();
    line.translation = "Perasaan yang tulus ini".to_owned();
    let lines = vec![line, Line::new(6.0, "Next")];
    let pal = [[244, 134, 162], [116, 190, 255], [255, 224, 178]];
    let vivid = kr_core::config::RgbColor {
        r: 0,
        g: 255,
        b: 128,
    };

    for (mode, tpl) in [
        (
            kr_core::config::DisplayMode::Classic,
            EditTemplate::Original,
        ),
        (kr_core::config::DisplayMode::Edit, EditTemplate::Block),
        (kr_core::config::DisplayMode::Edit, EditTemplate::Paper),
        (kr_core::config::DisplayMode::Edit, EditTemplate::Editorial),
    ] {
        let mut cfg = Config {
            mode,
            edit_template: tpl,
            romaji: kr_core::config::RomajiSettings {
                enabled: true,
                outline: true,
                outline_width: 2.5,
                outline_color: vivid,
                ..Default::default()
            },
            translation: kr_core::config::TranslationSettings {
                enabled: true,
                outline: true,
                outline_width: 2.5,
                outline_color: vivid,
                ..Default::default()
            },
            ..Default::default()
        };
        cfg.clamp();
        let mut stage = Stage::new(53);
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
            |_, _| (240.0, 56.0),
        );
        let mut input = StageRenderInput {
            screen_w: 1280,
            screen_h: 720,
            scale_factor: 1.0,
            cfg: &cfg,
            lines: &lines,
            stage: &mut stage,
            now_secs: 2.0,
            pos_secs: 2.0,
            overlay_alpha: 1.0,
            palette: pal,
            card_rect: None,
        };
        let frame = sr
            .render(&mut fs, &mut sw, &mut input)
            .expect("outlined frame");
        let has_vivid_outline = frame
            .bgra_premul
            .chunks_exact(4)
            .any(|px| px[3] > 180 && px[1] > 180 && px[0] > 80 && px[2] < 40);
        assert!(
            has_vivid_outline,
            "missing vivid outline pixels for {mode:?}/{tpl:?}"
        );
    }
}
