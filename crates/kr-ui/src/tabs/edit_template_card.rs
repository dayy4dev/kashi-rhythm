use kr_core::config::{
    BlockCameraFeel, BlockColorMode, Config, EditTemplate, PaperTranslationStyle,
};

use crate::theme::{
    card_row, card_row_sep, card_slider_row_f32, card_toggle_row, color_row, group_card,
    section_label, segmented_bar,
};

pub(crate) fn render_edit_template_card(ui: &mut egui::Ui, cfg: &mut Config) -> bool {
    let tpl = cfg.active_edit_template();
    if !tpl.is_templated() {
        return false;
    }
    let mut changed = false;

    let (title, desc) = match tpl {
        EditTemplate::Block => (
            "Kinetic Block Options",
            "Customize poster colors, camera feel, effects, and tilt",
        ),
        EditTemplate::Paper => (
            "Paper Cutout Options",
            "Customize paper finish, washi tape, and scrap angle",
        ),
        EditTemplate::Editorial => (
            "Editorial Options",
            "Customize serif accent, magazine framing, and shadow",
        ),
        EditTemplate::Original => unreachable!(),
    };

    ui.add_space(14.0);
    section_label(ui, title, Some(desc));
    group_card(ui, |ui| match tpl {
        EditTemplate::Block => {
            changed |= card_slider_row_f32(
                ui,
                "tpl_blk_scale",
                "Text scale (Block)",
                None,
                &mut cfg.block_scale,
                0.3..=1.6,
                None,
                1.0,
                |v| format!("{v:.2}x"),
            );
            card_row_sep(ui);
            card_row(
                ui,
                "Block color style",
                Some("Accent highlights pillar and key word; Album tints all bold words."),
                |ui| {
                    if segmented_bar(
                        ui,
                        &mut cfg.block_color,
                        &[
                            (BlockColorMode::White, "White"),
                            (BlockColorMode::Accent, "Accent"),
                            (BlockColorMode::Album, "Album"),
                        ],
                    ) {
                        cfg.block_album = cfg.block_color == BlockColorMode::Album;
                        changed = true;
                    }
                },
            );
            card_row_sep(ui);
            card_row(
                ui,
                "Camera feel",
                Some("Snappy uses crisp poster cuts; Calm glides smoothly between words."),
                |ui| {
                    changed |= segmented_bar(
                        ui,
                        &mut cfg.block_camera,
                        &[
                            (BlockCameraFeel::Snappy, "Snappy"),
                            (BlockCameraFeel::Calm, "Calm"),
                        ],
                    );
                },
            );
            card_row_sep(ui);
            let mut sh_pct = (cfg.block_shadow * 100.0).round();
            if card_slider_row_f32(
                ui,
                "tpl_blk_shadow",
                "Text shadow",
                Some("Set to 0% to disable."),
                &mut sh_pct,
                0.0..=100.0,
                Some(2.0),
                32.0,
                |v| format!("{v:.0}%"),
            ) {
                cfg.block_shadow = (sh_pct / 100.0).clamp(0.0, 1.0);
                changed = true;
            }
            card_row_sep(ui);
            changed |= card_slider_row_f32(
                ui,
                "tpl_blk_outline",
                "Text outline",
                Some("Set to 0.0 px to disable."),
                &mut cfg.block_outline,
                0.0..=6.0,
                Some(0.25),
                0.0,
                |v| format!("{v:.1} px"),
            );
            if cfg.block_outline >= 0.2 {
                card_row_sep(ui);
                card_row(ui, "Outline color", None, |ui| {
                    changed |= color_row(ui, &mut cfg.block_outline_color);
                });
            }
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut cfg.block_glitch,
                "Slice glitch",
                Some("Apply brief horizontal slices on heavy beats and line exits."),
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut cfg.block_trail,
                "Motion trail",
                Some("Add subtle optical ghosting during fast word entrances."),
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut cfg.block_star,
                "Kashi star flash",
                Some("Show the 8-point accent star on punch hits and beats."),
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut cfg.block_pillars,
                "Vertical pillar words",
                Some("Allow occasional rotated words framing poster rows."),
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut cfg.tilt,
                "Perspective tilt",
                Some("Apply 2D perspective skew and slight roll to each block."),
            );
            card_row_sep(ui);
            ui.add_enabled_ui(cfg.tilt, |ui| {
                let mut pct = (cfg.tilt_strength * 100.0).round();
                if card_slider_row_f32(
                    ui,
                    "tpl_blk_tilt_str",
                    "Tilt strength",
                    None,
                    &mut pct,
                    0.0..=200.0,
                    Some(5.0),
                    100.0,
                    |v| format!("{v:.0}%"),
                ) {
                    cfg.tilt_strength = (pct / 100.0).clamp(0.0, 2.0);
                    changed = true;
                }
                card_row_sep(ui);
                let mut rot_pct = (cfg.tilt_rotation * 100.0).round();
                if card_slider_row_f32(
                    ui,
                    "tpl_blk_tilt_rot",
                    "Tilt rotation",
                    None,
                    &mut rot_pct,
                    0.0..=250.0,
                    Some(5.0),
                    100.0,
                    |v| format!("{v:.0}%"),
                ) {
                    cfg.tilt_rotation = (rot_pct / 100.0).clamp(0.0, 2.5);
                    changed = true;
                }
            });
        }
        EditTemplate::Paper => {
            changed |= card_slider_row_f32(
                ui,
                "tpl_ppr_scale",
                "Text scale (Paper)",
                None,
                &mut cfg.paper_scale,
                0.3..=1.6,
                None,
                0.9,
                |v| format!("{v:.2}x"),
            );
            card_row_sep(ui);
            card_row(
                ui,
                "Paper theme",
                Some("Switch between warm cream cutouts and dark charcoal scraps."),
                |ui| {
                    changed |=
                        segmented_bar(ui, &mut cfg.paper_dark, &[(false, "Cream"), (true, "Dark")]);
                },
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut cfg.paper_washi,
                "Album-tinted washi tape",
                Some("Add a subtle translucent masking tape tab matching the cover art."),
            );
            card_row_sep(ui);
            let mut tilt_pct = (cfg.paper_tilt * 100.0).round();
            if card_slider_row_f32(
                ui,
                "tpl_ppr_tilt",
                "Scrap tilt amount",
                Some("Set to 0% for straight, neat cutouts."),
                &mut tilt_pct,
                0.0..=150.0,
                Some(5.0),
                100.0,
                |v| format!("{v:.0}%"),
            ) {
                cfg.paper_tilt = (tilt_pct / 100.0).clamp(0.0, 1.5);
                changed = true;
            }
            if cfg.translation.enabled {
                card_row_sep(ui);
                card_row(
                    ui,
                    "Translation style",
                    Some(
                        "Torn Note matches the cutouts and fades in mid-line; Plain Text stays minimal.",
                    ),
                    |ui| {
                        changed |= segmented_bar(
                            ui,
                            &mut cfg.paper_translation_style,
                            &[
                                (PaperTranslationStyle::Note, "Torn Note"),
                                (PaperTranslationStyle::Clean, "Plain Text"),
                            ],
                        );
                    },
                );
            }
        }
        EditTemplate::Editorial => {
            changed |= card_slider_row_f32(
                ui,
                "tpl_edt_scale",
                "Text scale (Editorial)",
                None,
                &mut cfg.editorial_scale,
                0.3..=1.6,
                None,
                1.0,
                |v| format!("{v:.2}x"),
            );
            card_row_sep(ui);
            card_row(
                ui,
                "Serif accent color",
                Some("Color italic Georgia emphasis words using Color palette or keep them white."),
                |ui| {
                    changed |= segmented_bar(
                        ui,
                        &mut cfg.editorial_accent,
                        &[(true, "Color palette"), (false, "White")],
                    );
                },
            );
            card_row_sep(ui);
            let mut sh_pct = (cfg.editorial_shadow * 100.0).round();
            if card_slider_row_f32(
                ui,
                "tpl_edt_shadow",
                "Text shadow",
                Some("Set to 0% to disable."),
                &mut sh_pct,
                0.0..=100.0,
                Some(2.0),
                30.0,
                |v| format!("{v:.0}%"),
            ) {
                cfg.editorial_shadow = (sh_pct / 100.0).clamp(0.0, 1.0);
                changed = true;
            }
            card_row_sep(ui);
            changed |= card_slider_row_f32(
                ui,
                "tpl_edt_outline",
                "Text outline",
                Some("Set to 0.0 px to disable."),
                &mut cfg.editorial_outline,
                0.0..=6.0,
                Some(0.25),
                0.0,
                |v| format!("{v:.1} px"),
            );
            if cfg.editorial_outline >= 0.2 {
                card_row_sep(ui);
                card_row(ui, "Outline color", None, |ui| {
                    changed |= color_row(ui, &mut cfg.editorial_outline_color);
                });
            }
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut cfg.editorial_rules,
                "Brackets & hairline",
                Some("Show magazine corner brackets, top rule, and star mark."),
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut cfg.editorial_numbers,
                "Line number index",
                Some("Show the subtle 01, 02 track index badge above the line."),
            );
        }
        EditTemplate::Original => unreachable!(),
    });

    changed
}
