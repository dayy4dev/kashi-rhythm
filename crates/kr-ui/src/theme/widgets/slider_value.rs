use std::hash::Hash;
use std::time::{Duration, Instant};

use egui::{Margin, Sense, Stroke, Vec2};

use super::{
    INNER_RADIUS, border_hover, border_subtle, danger_border, danger_fill_bottom, danger_fill_top,
    danger_hover_bg, danger_hover_border, danger_text, danger_text_hover, draw_reset_icon,
    field_bg, paint_focus_ring, paint_rounded_vgrad, show_focus_ring, surface_elevated,
    surface_strong, text_muted, text_primary, text_secondary,
};

const RESET_CONFIRM_TIMEOUT: Duration = Duration::from_secs(3);
const RESET_BTN_SIZE: Vec2 = Vec2::new(26.0, 26.0);

pub(crate) fn mark_escape_consumed(ctx: &egui::Context) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("kr_esc_consumed_frame"), frame));
}

pub(crate) fn escape_consumed_this_frame(ctx: &egui::Context) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<u64>(egui::Id::unique("kr_esc_consumed_frame"))) == Some(frame)
}

fn parse_numeric_input(raw: &str, allow_off_zero: bool) -> Option<f64> {
    let mut s = raw.trim().replace(',', ".");
    if allow_off_zero && s.eq_ignore_ascii_case("off") {
        return Some(0.0);
    }
    let lower = s.to_ascii_lowercase();
    for suffix in ["min", "px", "ms", "s", "x", "%"] {
        if lower.ends_with(suffix) {
            s.truncate(s.len() - suffix.len());
            break;
        }
    }
    let cleaned = s.trim();
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn plain_number_f64(val: f64, is_int: bool) -> String {
    if is_int || ((val.abs() >= 10.0) && (val - val.round()).abs() < 0.005) {
        format!("{:.0}", val.round())
    } else {
        let s = format!("{val:.2}");
        if s == "-0.00" { "0.00".to_owned() } else { s }
    }
}

/// Icon-only reset button with color-only two-click confirmation within 3 seconds.
/// Returns `true` only on the second (confirmed) click.
pub fn reset_icon_button(
    ui: &mut egui::Ui,
    id_salt: impl Hash + std::fmt::Debug,
    at_default: bool,
) -> bool {
    let confirm_id = egui::Id::unique(("kr_rst_confirm", id_salt));
    let mut confirm_at = ui
        .ctx()
        .data(|d| d.get_temp::<Option<Instant>>(confirm_id))
        .flatten();
    if let Some(t0) = confirm_at {
        if t0.elapsed() >= RESET_CONFIRM_TIMEOUT {
            confirm_at = None;
            ui.ctx()
                .data_mut(|d| d.remove::<Option<Instant>>(confirm_id));
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }
    }
    if at_default && confirm_at.is_some() {
        confirm_at = None;
        ui.ctx()
            .data_mut(|d| d.remove::<Option<Instant>>(confirm_id));
    }

    let confirming = confirm_at.is_some();
    let enabled = ui.is_enabled() && !at_default;
    if confirming && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        mark_escape_consumed(ui.ctx());
        ui.ctx()
            .data_mut(|d| d.remove::<Option<Instant>>(confirm_id));
        return false;
    }

    let (rect, mut resp) = ui.allocate_exact_size(RESET_BTN_SIZE, Sense::click());
    let hovered = enabled && resp.hovered();
    let key_activate = enabled
        && resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    let clicked = enabled && (resp.clicked() || key_activate);

    if !enabled {
        ui.painter().rect_filled(rect, INNER_RADIUS, field_bg());
        ui.painter().rect_stroke(
            rect,
            INNER_RADIUS,
            Stroke::new(1.0, border_subtle()),
            egui::StrokeKind::Inside,
        );
        draw_reset_icon(
            ui.painter(),
            rect.center(),
            12.0,
            text_muted().gamma_multiply(0.55),
        );
    } else if confirming {
        let (top, bot, border, fg) = if hovered {
            let hbg = danger_hover_bg();
            (hbg, hbg, danger_hover_border(), danger_text_hover())
        } else {
            (
                danger_fill_top(),
                danger_fill_bottom(),
                danger_border(),
                danger_text(),
            )
        };
        paint_rounded_vgrad(ui.painter(), rect, INNER_RADIUS, top, bot);
        ui.painter().rect_stroke(
            rect,
            INNER_RADIUS,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        draw_reset_icon(ui.painter(), rect.center(), 12.0, fg);
    } else {
        let fill = if hovered {
            surface_strong()
        } else {
            surface_elevated()
        };
        let border = if hovered {
            border_hover()
        } else {
            border_subtle()
        };
        let fg = if hovered {
            text_primary()
        } else {
            text_secondary()
        };
        ui.painter().rect_filled(rect, INNER_RADIUS, fill);
        ui.painter().rect_stroke(
            rect,
            INNER_RADIUS,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        draw_reset_icon(ui.painter(), rect.center(), 12.0, fg);
    }

    if enabled && show_focus_ring(&resp) {
        paint_focus_ring(ui, rect, INNER_RADIUS);
    }
    resp = resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    });
    let _ = if confirming {
        resp.on_hover_text("Click again to reset")
    } else if at_default {
        resp.on_hover_text("Already at default")
    } else {
        resp.on_hover_text("Click twice to reset")
    };

    if clicked {
        if confirming {
            ui.ctx()
                .data_mut(|d| d.remove::<Option<Instant>>(confirm_id));
            return true;
        }
        ui.ctx()
            .data_mut(|d| d.insert_temp(confirm_id, Some(Instant::now())));
        ui.ctx().request_repaint_after(RESET_CONFIRM_TIMEOUT);
    }
    false
}

/// Editable value box paired with an icon-only two-click reset button.
/// Returns `(value_changed, reset_confirmed)`.
#[allow(clippy::too_many_arguments)]
fn editable_slider_value(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    val: &mut f64,
    min: f64,
    max: f64,
    default: f64,
    is_int: bool,
    width: f32,
    allow_off_zero: bool,
    edit_seed: Option<String>,
) -> (bool, bool) {
    let base_id = egui::Id::unique(("kr_sval", id_salt));
    let edit_id = base_id.with("editing");
    let buf_id = base_id.with("buf");
    let init_id = base_id.with("select_all");
    let confirm_id = egui::Id::unique(("kr_rst_confirm", base_id));

    let mut changed = false;
    let mut reset_confirmed = false;
    let mut editing = ui.is_enabled()
        && ui
            .ctx()
            .data(|d| d.get_temp::<bool>(edit_id))
            .unwrap_or(false);

    if editing {
        let mut buf = ui
            .ctx()
            .data(|d| d.get_temp::<String>(buf_id))
            .unwrap_or_else(|| {
                edit_seed
                    .clone()
                    .unwrap_or_else(|| plain_number_f64(*val, is_int))
            });
        let te_id = base_id.with("text_edit");
        let resp = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .id(te_id)
                .desired_width(width)
                .min_size(Vec2::new(width, 26.0))
                .align(egui::Align2::CENTER_CENTER)
                .font(egui::FontId::proportional(11.5))
                .text_color(text_primary())
                .margin(Margin::symmetric(4, 4)),
        );
        let need_init = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(init_id))
            .unwrap_or(false);
        if need_init {
            resp.request_focus();
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), te_id) {
                let len = buf.chars().count();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(len),
                    )));
                state.store(ui.ctx(), te_id);
            }
            ui.ctx().data_mut(|d| d.remove::<bool>(init_id));
        }
        let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let submitted = ui.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus();
        if cancelled {
            mark_escape_consumed(ui.ctx());
            editing = false;
        } else if submitted {
            if let Some(parsed) = parse_numeric_input(&buf, allow_off_zero) {
                let mut next = parsed.clamp(min, max);
                if is_int {
                    next = next.round();
                }
                if (next - *val).abs() > 1e-5 {
                    *val = next;
                    changed = true;
                }
            }
            editing = false;
        }
        ui.ctx().data_mut(|d| {
            d.insert_temp(edit_id, editing);
            d.insert_temp(buf_id, buf);
        });
    } else {
        let enabled = ui.is_enabled();
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
        let hovered = enabled && resp.hovered();
        let fill = field_bg();
        let border = if hovered {
            border_hover()
        } else {
            border_subtle()
        };
        let fg = if !enabled {
            text_muted()
        } else if hovered {
            text_primary()
        } else {
            text_secondary()
        };
        ui.painter().rect_filled(rect, INNER_RADIUS, fill);
        ui.painter().rect_stroke(
            rect,
            INNER_RADIUS,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        let galley =
            ui.painter()
                .layout_no_wrap(label.to_owned(), egui::FontId::proportional(11.5), fg);
        let text_pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
        if enabled && show_focus_ring(&resp) {
            paint_focus_ring(ui, rect, INNER_RADIUS);
        }
        resp = resp
            .on_hover_text("Click to type value")
            .on_hover_cursor(if enabled {
                egui::CursorIcon::Text
            } else {
                egui::CursorIcon::Default
            });
        let key_open = enabled
            && resp.has_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
        if enabled && (resp.clicked() || key_open) {
            let seed = edit_seed.unwrap_or_else(|| plain_number_f64(*val, is_int));
            ui.ctx().data_mut(|d| {
                d.insert_temp(edit_id, true);
                d.insert_temp(buf_id, seed);
                d.insert_temp(init_id, true);
                d.remove::<Option<Instant>>(confirm_id);
            });
            ui.ctx().request_repaint();
        }
    }

    ui.add_space(4.0);
    let at_default = (*val - default).abs() <= if is_int { 0.01 } else { 0.001 };
    if reset_icon_button(ui, base_id, at_default) {
        *val = default.clamp(min, max);
        changed = true;
        reset_confirmed = true;
        ui.ctx().data_mut(|d| d.insert_temp(edit_id, false));
    }
    (changed, reset_confirmed)
}

#[allow(clippy::too_many_arguments)]
pub fn slider_value_controls_f32(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    width: f32,
    edit_seed: Option<String>,
) -> (bool, bool) {
    let mut v = *val as f64;
    let (changed, reset) = editable_slider_value(
        ui,
        id_salt,
        label,
        &mut v,
        *range.start() as f64,
        *range.end() as f64,
        default as f64,
        false,
        width,
        false,
        edit_seed,
    );
    if changed {
        *val = v as f32;
    }
    (changed, reset)
}

#[allow(clippy::too_many_arguments)]
pub fn slider_value_controls_i32(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    val: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    default: i32,
    width: f32,
) -> (bool, bool) {
    let mut v = *val as f64;
    let (changed, reset) = editable_slider_value(
        ui,
        id_salt,
        label,
        &mut v,
        *range.start() as f64,
        *range.end() as f64,
        default as f64,
        true,
        width,
        false,
        None,
    );
    if changed {
        *val = v.round() as i32;
    }
    (changed, reset)
}

#[allow(clippy::too_many_arguments)]
pub fn slider_value_controls_u32(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    val: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    default: u32,
    width: f32,
    allow_off_zero: bool,
) -> (bool, bool) {
    let mut v = *val as f64;
    let (changed, reset) = editable_slider_value(
        ui,
        id_salt,
        label,
        &mut v,
        *range.start() as f64,
        *range.end() as f64,
        default as f64,
        true,
        width,
        allow_off_zero,
        None,
    );
    if changed {
        *val = v.round().max(0.0) as u32;
    }
    (changed, reset)
}

/// Interactive timing offset editor: click the numeric badge to type with the keyboard,
/// and use the adjacent icon-only reset button (2 clicks within 3 seconds).
/// Returns `(value_changed, reset_confirmed)`.
pub fn offset_value_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    decimals: usize,
) -> (bool, bool) {
    let label = format!("{:+.prec$} s", *value, prec = decimals);
    let seed = format!("{:.prec$}", *value, prec = decimals);
    slider_value_controls_f32(ui, id_salt, &label, value, min..=max, 0.0, 64.0, Some(seed))
}

#[cfg(test)]
mod tests {
    use super::parse_numeric_input;

    #[test]
    fn parses_units_commas_and_off_keyword() {
        assert_eq!(parse_numeric_input("0.90x", false), Some(0.9));
        assert_eq!(parse_numeric_input("100%", false), Some(100.0));
        assert_eq!(parse_numeric_input("-12 px", false), Some(-12.0));
        assert_eq!(parse_numeric_input("+1,25 s", false), Some(1.25));
        assert_eq!(parse_numeric_input("15 min", false), Some(15.0));
        assert_eq!(parse_numeric_input("off", true), Some(0.0));
        assert_eq!(parse_numeric_input("off", false), None);
        assert_eq!(parse_numeric_input("", false), None);
        assert_eq!(parse_numeric_input("abc", false), None);
        assert_eq!(parse_numeric_input("NaN", false), None);
    }
}
