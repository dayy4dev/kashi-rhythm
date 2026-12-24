use egui::{
    Color32, CursorIcon, Id, Pos2, Rect, ResizeDirection, Sense, Stroke, Vec2, ViewportCommand,
};

use crate::theme::{bg_base, border_focus, surface_elevated, text_muted, text_primary};

const STRIP_H: f32 = 38.0;
const RESIZE_MARGIN: f32 = 5.0;

// macOS traffic-light colors.
const MAC_RED: Color32 = Color32::from_rgb(0xFF, 0x5F, 0x57);
const MAC_RED_RING: Color32 = Color32::from_rgb(0xE0, 0x44, 0x3E);
const MAC_RED_ICON: Color32 = Color32::from_rgb(0x4D, 0x00, 0x00);

const MAC_YELLOW: Color32 = Color32::from_rgb(0xFE, 0xBC, 0x2E);
const MAC_YELLOW_RING: Color32 = Color32::from_rgb(0xD8, 0x9E, 0x24);
const MAC_YELLOW_ICON: Color32 = Color32::from_rgb(0x99, 0x57, 0x00);

const MAC_GREEN: Color32 = Color32::from_rgb(0x28, 0xC8, 0x40);
const MAC_GREEN_RING: Color32 = Color32::from_rgb(0x1A, 0xAB, 0x29);
const MAC_GREEN_ICON: Color32 = Color32::from_rgb(0x00, 0x65, 0x00);

const DOT_D: f32 = 12.0;
const DOT_GAP: f32 = 8.0;

pub(crate) fn show(ui: &mut egui::Ui, dark: bool) -> bool {
    let is_maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let full_w = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, STRIP_H), Sense::hover());

    let group_w = DOT_D * 3.0 + DOT_GAP * 2.0;
    let controls_right = bar_rect.max.x - 16.0;
    let cy = bar_rect.center().y;

    let lights_rect = Rect::from_min_max(
        Pos2::new(controls_right - group_w, cy - 10.0),
        Pos2::new(controls_right, cy + 10.0),
    );
    let theme_rect = Rect::from_center_size(
        Pos2::new(lights_rect.min.x - 24.0, cy),
        Vec2::new(26.0, 24.0),
    );

    let drag_rect = Rect::from_min_max(
        bar_rect.min,
        Pos2::new((theme_rect.min.x - 8.0).max(bar_rect.min.x), bar_rect.max.y),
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

    let p = ui.painter();
    let hover = surface_elevated();
    let muted = text_muted();
    let primary = text_primary();
    let focus = border_focus();
    let bg = bg_base();

    // Theme toggle (sun/moon).
    let theme_resp = ui
        .interact(theme_rect, Id::unique("kr_win_theme"), Sense::click())
        .on_hover_text(if dark {
            "Switch to light mode"
        } else {
            "Switch to dark mode"
        })
        .on_hover_cursor(CursorIcon::PointingHand);
    let theme_fg = if theme_resp.hovered() {
        p.rect_filled(theme_rect, 6.0, hover);
        primary
    } else {
        muted
    };
    let tc = theme_rect.center();
    if dark {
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
        p.circle_filled(tc, 5.1, theme_fg);
        p.circle_filled(
            Pos2::new(tc.x + 2.2, tc.y - 1.6),
            4.3,
            if theme_resp.hovered() { hover } else { bg },
        );
    }
    if theme_resp.has_focus() {
        p.rect_stroke(
            theme_rect,
            6.0,
            Stroke::new(1.5, focus),
            egui::StrokeKind::Inside,
        );
    }
    let key_activate = |ui: &egui::Ui, resp: &egui::Response| {
        resp.clicked()
            || (resp.has_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)))
    };
    let toggled_theme = key_activate(ui, &theme_resp);

    // macOS traffic-light buttons: Minimize (yellow), Maximize/Restore (green), Close (red).
    let min_center = Pos2::new(lights_rect.min.x + DOT_D * 0.5, cy);
    let max_center = Pos2::new(min_center.x + DOT_D + DOT_GAP, cy);
    let close_center = Pos2::new(max_center.x + DOT_D + DOT_GAP, cy);

    let min_resp = ui
        .interact(
            Rect::from_center_size(min_center, Vec2::splat(DOT_D + 4.0)),
            Id::unique("kr_win_min"),
            Sense::click(),
        )
        .on_hover_text("Minimize")
        .on_hover_cursor(CursorIcon::PointingHand);
    let max_resp = ui
        .interact(
            Rect::from_center_size(max_center, Vec2::splat(DOT_D + 4.0)),
            Id::unique("kr_win_max"),
            Sense::click(),
        )
        .on_hover_text(if is_maximized { "Restore" } else { "Maximize" })
        .on_hover_cursor(CursorIcon::PointingHand);
    let close_resp = ui
        .interact(
            Rect::from_center_size(close_center, Vec2::splat(DOT_D + 4.0)),
            Id::unique("kr_win_close"),
            Sense::click(),
        )
        .on_hover_text("Close")
        .on_hover_cursor(CursorIcon::PointingHand);

    let r = DOT_D * 0.5;
    // Yellow: Minimize (icon reveals only when this button is hovered or focused).
    p.circle_filled(min_center, r, MAC_YELLOW);
    p.circle_stroke(min_center, r, Stroke::new(0.6, MAC_YELLOW_RING));
    if min_resp.hovered() || min_resp.has_focus() {
        p.line_segment(
            [
                Pos2::new(min_center.x - 3.2, min_center.y),
                Pos2::new(min_center.x + 3.2, min_center.y),
            ],
            Stroke::new(1.3, MAC_YELLOW_ICON),
        );
    }
    if min_resp.has_focus() {
        p.circle_stroke(min_center, r + 2.0, Stroke::new(1.5, focus));
    }

    // Green: Maximize / Restore (icon reveals only when this button is hovered or focused).
    p.circle_filled(max_center, r, MAC_GREEN);
    p.circle_stroke(max_center, r, Stroke::new(0.6, MAC_GREEN_RING));
    if max_resp.hovered() || max_resp.has_focus() {
        let d = 2.6;
        if is_maximized {
            // Inward chevrons for restore.
            p.line_segment(
                [
                    Pos2::new(max_center.x - d, max_center.y - 0.5),
                    Pos2::new(max_center.x - 0.5, max_center.y - d),
                ],
                Stroke::new(1.25, MAC_GREEN_ICON),
            );
            p.line_segment(
                [
                    Pos2::new(max_center.x + d, max_center.y + 0.5),
                    Pos2::new(max_center.x + 0.5, max_center.y + d),
                ],
                Stroke::new(1.25, MAC_GREEN_ICON),
            );
        } else {
            // Diagonal expand triangles (macOS zoom icon).
            let tri1 = vec![
                Pos2::new(max_center.x - d, max_center.y - d + 0.4),
                Pos2::new(max_center.x - d + 3.2, max_center.y - d + 0.4),
                Pos2::new(max_center.x - d, max_center.y - d + 3.6),
            ];
            let tri2 = vec![
                Pos2::new(max_center.x + d, max_center.y + d - 0.4),
                Pos2::new(max_center.x + d - 3.2, max_center.y + d - 0.4),
                Pos2::new(max_center.x + d, max_center.y + d - 3.6),
            ];
            p.add(egui::Shape::convex_polygon(
                tri1,
                MAC_GREEN_ICON,
                Stroke::NONE,
            ));
            p.add(egui::Shape::convex_polygon(
                tri2,
                MAC_GREEN_ICON,
                Stroke::NONE,
            ));
        }
    }
    if max_resp.has_focus() {
        p.circle_stroke(max_center, r + 2.0, Stroke::new(1.5, focus));
    }

    // Red: Close (icon reveals only when this button is hovered or focused).
    p.circle_filled(close_center, r, MAC_RED);
    p.circle_stroke(close_center, r, Stroke::new(0.6, MAC_RED_RING));
    if close_resp.hovered() || close_resp.has_focus() {
        let d = 2.5;
        p.line_segment(
            [
                Pos2::new(close_center.x - d, close_center.y - d),
                Pos2::new(close_center.x + d, close_center.y + d),
            ],
            Stroke::new(1.3, MAC_RED_ICON),
        );
        p.line_segment(
            [
                Pos2::new(close_center.x + d, close_center.y - d),
                Pos2::new(close_center.x - d, close_center.y + d),
            ],
            Stroke::new(1.3, MAC_RED_ICON),
        );
    }
    if close_resp.has_focus() {
        p.circle_stroke(close_center, r + 2.0, Stroke::new(1.5, focus));
    }

    if key_activate(ui, &min_resp) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    if key_activate(ui, &max_resp) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
    }
    if key_activate(ui, &close_resp) {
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
