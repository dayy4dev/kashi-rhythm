use egui::{CursorIcon, Id, Pos2, Rect, ResizeDirection, Sense, Stroke, Vec2, ViewportCommand};

use crate::theme::{
    bg_base, border_focus, danger_hover_bg, danger_text, surface_elevated, text_muted, text_primary,
};

const STRIP_H: f32 = 34.0;
const BTN_W: f32 = 30.0;
const BTN_H: f32 = 24.0;
const RESIZE_MARGIN: f32 = 5.0;

pub(crate) fn show(ui: &mut egui::Ui, dark: bool) -> bool {
    let is_maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let full_w = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, STRIP_H), Sense::hover());

    let controls_w = BTN_W * 4.0 + 30.0;
    let drag_rect = Rect::from_min_max(
        bar_rect.min,
        Pos2::new(
            (bar_rect.max.x - controls_w).max(bar_rect.min.x),
            bar_rect.max.y,
        ),
    );
    let drag_resp = ui.interact(
        drag_rect,
        Id::unique("kr_title_drag"),
        Sense::click_and_drag(),
    );
    if drag_resp.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
    } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    let cy = bar_rect.center().y + 1.0;
    let close_rect = Rect::from_center_size(
        Pos2::new(bar_rect.max.x - 14.0 - BTN_W * 0.5, cy),
        Vec2::new(BTN_W, BTN_H),
    );
    let max_rect = Rect::from_center_size(
        Pos2::new(close_rect.min.x - 4.0 - BTN_W * 0.5, cy),
        Vec2::new(BTN_W, BTN_H),
    );
    let min_rect = Rect::from_center_size(
        Pos2::new(max_rect.min.x - 4.0 - BTN_W * 0.5, cy),
        Vec2::new(BTN_W, BTN_H),
    );
    let theme_rect = Rect::from_center_size(
        Pos2::new(min_rect.min.x - 6.0 - BTN_W * 0.5, cy),
        Vec2::new(BTN_W, BTN_H),
    );

    let p = ui.painter();
    let hover = surface_elevated();
    let muted = text_muted();
    let primary = text_primary();
    let focus = border_focus();
    let bg = bg_base();

    let theme_resp = ui
        .interact(theme_rect, Id::unique("kr_win_theme"), Sense::click())
        .on_hover_text(if dark {
            "Switch to light mode"
        } else {
            "Switch to dark mode"
        })
        .on_hover_cursor(CursorIcon::PointingHand);
    let theme_fg = if theme_resp.hovered() {
        p.rect_filled(theme_rect, 5.0, hover);
        primary
    } else {
        muted
    };
    let tc = theme_rect.center();
    if dark {
        // Sun icon when dark mode is active.
        p.circle_stroke(tc, 3.6, Stroke::new(1.25, theme_fg));
        for i in 0..8 {
            let ang = i as f32 * std::f32::consts::FRAC_PI_4;
            let (sa, ca) = ang.sin_cos();
            p.line_segment(
                [
                    Pos2::new(tc.x + ca * 5.2, tc.y + sa * 5.2),
                    Pos2::new(tc.x + ca * 6.9, tc.y + sa * 6.9),
                ],
                Stroke::new(1.15, theme_fg),
            );
        }
    } else {
        // Crescent moon icon when light mode is active.
        p.circle_filled(tc, 5.2, theme_fg);
        p.circle_filled(
            Pos2::new(tc.x + 2.2, tc.y - 1.6),
            4.4,
            if theme_resp.hovered() { hover } else { bg },
        );
    }
    if theme_resp.has_focus() {
        p.rect_stroke(
            theme_rect,
            5.0,
            Stroke::new(1.5, focus),
            egui::StrokeKind::Inside,
        );
    }
    let toggled_theme = theme_resp.clicked();

    let min_resp = ui
        .interact(min_rect, Id::unique("kr_win_min"), Sense::click())
        .on_hover_text("Minimize")
        .on_hover_cursor(CursorIcon::PointingHand);
    let min_fg = if min_resp.hovered() {
        p.rect_filled(min_rect, 5.0, hover);
        primary
    } else {
        muted
    };
    let mc = min_rect.center();
    p.line_segment(
        [
            Pos2::new(mc.x - 5.0, mc.y + 0.5),
            Pos2::new(mc.x + 5.0, mc.y + 0.5),
        ],
        Stroke::new(1.3, min_fg),
    );
    if min_resp.has_focus() {
        p.rect_stroke(
            min_rect,
            5.0,
            Stroke::new(1.5, focus),
            egui::StrokeKind::Inside,
        );
    }
    if min_resp.clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }

    let max_resp = ui
        .interact(max_rect, Id::unique("kr_win_max"), Sense::click())
        .on_hover_text(if is_maximized { "Restore" } else { "Maximize" })
        .on_hover_cursor(CursorIcon::PointingHand);
    let max_fg = if max_resp.hovered() {
        p.rect_filled(max_rect, 5.0, hover);
        primary
    } else {
        muted
    };
    let xc = max_rect.center();
    if is_maximized {
        let back = Rect::from_center_size(Pos2::new(xc.x + 1.5, xc.y - 1.5), Vec2::splat(7.5));
        let front = Rect::from_center_size(Pos2::new(xc.x - 1.5, xc.y + 1.5), Vec2::splat(7.5));
        p.rect_stroke(
            back,
            1.0,
            Stroke::new(1.2, max_fg),
            egui::StrokeKind::Inside,
        );
        p.rect_filled(front, 1.0, if max_resp.hovered() { hover } else { bg });
        p.rect_stroke(
            front,
            1.0,
            Stroke::new(1.2, max_fg),
            egui::StrokeKind::Inside,
        );
    } else {
        p.rect_stroke(
            Rect::from_center_size(xc, Vec2::splat(9.0)),
            1.2,
            Stroke::new(1.2, max_fg),
            egui::StrokeKind::Inside,
        );
    }
    if max_resp.has_focus() {
        p.rect_stroke(
            max_rect,
            5.0,
            Stroke::new(1.5, focus),
            egui::StrokeKind::Inside,
        );
    }
    if max_resp.clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
    }

    let close_resp = ui
        .interact(close_rect, Id::unique("kr_win_close"), Sense::click())
        .on_hover_text("Close")
        .on_hover_cursor(CursorIcon::PointingHand);
    let close_fg = if close_resp.hovered() {
        p.rect_filled(close_rect, 5.0, danger_hover_bg());
        danger_text()
    } else {
        muted
    };
    let cc = close_rect.center();
    let d = 4.5;
    p.line_segment(
        [Pos2::new(cc.x - d, cc.y - d), Pos2::new(cc.x + d, cc.y + d)],
        Stroke::new(1.3, close_fg),
    );
    p.line_segment(
        [Pos2::new(cc.x + d, cc.y - d), Pos2::new(cc.x - d, cc.y + d)],
        Stroke::new(1.3, close_fg),
    );
    if close_resp.has_focus() {
        p.rect_stroke(
            close_rect,
            5.0,
            Stroke::new(1.5, focus),
            egui::StrokeKind::Inside,
        );
    }
    if close_resp.clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }

    toggled_theme
}

pub(crate) fn edge_resize(ctx: &egui::Context) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let rect = ctx.content_rect();
    let m = RESIZE_MARGIN;
    let left = pos.x <= rect.min.x + m;
    let right = pos.x >= rect.max.x - m;
    let top = pos.y <= rect.min.y + m;
    let bottom = pos.y >= rect.max.y - m;

    let (dir, cursor) = match (left, right, top, bottom) {
        (true, false, true, false) => (ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
        (false, true, true, false) => (ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
        (true, false, false, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
        (false, true, false, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
        (true, false, false, false) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (false, true, false, false) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (false, false, true, false) => (ResizeDirection::North, CursorIcon::ResizeVertical),
        (false, false, false, true) => (ResizeDirection::South, CursorIcon::ResizeVertical),
        _ => return,
    };

    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}
