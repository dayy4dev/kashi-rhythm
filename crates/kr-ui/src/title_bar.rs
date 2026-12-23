use egui::{
    Align2, CursorIcon, Id, Pos2, Rect, ResizeDirection, Sense, Stroke, Vec2, ViewportCommand,
};

use crate::theme::{
    EGGSHELL, EMBER_ORANGE, bg_color, hairline_color, hover_color, ink_color, muted_color,
    title_color,
};

const TITLE_BAR_H: f32 = 42.0;
const BTN_W: f32 = 44.0;
const RESIZE_MARGIN: f32 = 5.0;

fn icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let cache_id = Id::unique("kr_title_icon_tex");
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(cache_id)) {
        return Some(tex);
    }
    let bytes = include_bytes!("../../../assets/icon_64.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let color_img =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    let tex = ctx.load_texture("kr_app_icon", color_img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(cache_id, tex.clone()));
    Some(tex)
}

pub(crate) fn show(ui: &mut egui::Ui, dark: bool) -> bool {
    let is_maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let full_w = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, TITLE_BAR_H), Sense::hover());

    let controls_w = BTN_W * 4.0;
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

    let p = ui.painter();
    let dot_y = bar_rect.center().y;
    let mark_x = bar_rect.min.x + 18.0;
    let text_x = if let Some(tex) = icon_texture(ui.ctx()) {
        let icon_rect = Rect::from_center_size(Pos2::new(mark_x + 9.0, dot_y), Vec2::splat(20.0));
        p.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        mark_x + 26.0
    } else {
        mark_x
    };

    let ink = ink_color();
    let muted = muted_color();
    let title_fg = title_color();
    let hover = hover_color();
    let bg = bg_color();

    let title_galley = p.layout_no_wrap(
        "Kashi Rhythm".to_owned(),
        egui::FontId::proportional(14.5),
        ink,
    );
    let title_w = title_galley.size().x;
    p.galley(
        Pos2::new(text_x, dot_y - title_galley.size().y * 0.5),
        title_galley,
        ink,
    );
    p.text(
        Pos2::new(text_x + 6.0 + title_w, dot_y),
        Align2::LEFT_CENTER,
        "Settings",
        egui::FontId::proportional(12.5),
        muted,
    );

    let btn_y0 = bar_rect.min.y;
    let btn_y1 = bar_rect.max.y;
    let close_rect = Rect::from_min_max(Pos2::new(bar_rect.max.x - BTN_W, btn_y0), bar_rect.max);
    let max_rect = Rect::from_min_max(
        Pos2::new(close_rect.min.x - BTN_W, btn_y0),
        Pos2::new(close_rect.min.x, btn_y1),
    );
    let min_rect = Rect::from_min_max(
        Pos2::new(max_rect.min.x - BTN_W, btn_y0),
        Pos2::new(max_rect.min.x, btn_y1),
    );
    let theme_rect = Rect::from_min_max(
        Pos2::new(min_rect.min.x - BTN_W, btn_y0),
        Pos2::new(min_rect.min.x, btn_y1),
    );

    let theme_resp = ui
        .interact(theme_rect, Id::unique("kr_win_theme"), Sense::click())
        .on_hover_text(if dark {
            "Switch to light mode"
        } else {
            "Switch to dark mode"
        });
    if theme_resp.hovered() {
        p.rect_filled(theme_rect, 0.0, hover);
    }
    let tc = theme_rect.center();
    if dark {
        // Sun icon when dark mode is active.
        p.circle_stroke(tc, 4.0, Stroke::new(1.3, title_fg));
        for i in 0..8 {
            let ang = i as f32 * std::f32::consts::FRAC_PI_4;
            let (sa, ca) = ang.sin_cos();
            p.line_segment(
                [
                    Pos2::new(tc.x + ca * 5.8, tc.y + sa * 5.8),
                    Pos2::new(tc.x + ca * 7.6, tc.y + sa * 7.6),
                ],
                Stroke::new(1.2, title_fg),
            );
        }
    } else {
        // Crescent moon icon when light mode is active.
        p.circle_filled(tc, 5.6, title_fg);
        p.circle_filled(
            Pos2::new(tc.x + 2.4, tc.y - 1.8),
            4.8,
            if theme_resp.hovered() { hover } else { bg },
        );
    }
    let toggled_theme = theme_resp.clicked();

    let min_resp = ui.interact(min_rect, Id::unique("kr_win_min"), Sense::click());
    if min_resp.hovered() {
        p.rect_filled(min_rect, 0.0, hover);
    }
    let mc = min_rect.center();
    p.line_segment(
        [
            Pos2::new(mc.x - 5.5, mc.y + 0.5),
            Pos2::new(mc.x + 5.5, mc.y + 0.5),
        ],
        Stroke::new(1.3, title_fg),
    );
    if min_resp.clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }

    let max_resp = ui.interact(max_rect, Id::unique("kr_win_max"), Sense::click());
    if max_resp.hovered() {
        p.rect_filled(max_rect, 0.0, hover);
    }
    let xc = max_rect.center();
    if is_maximized {
        let back = Rect::from_center_size(Pos2::new(xc.x + 1.5, xc.y - 1.5), Vec2::splat(8.0));
        let front = Rect::from_center_size(Pos2::new(xc.x - 1.5, xc.y + 1.5), Vec2::splat(8.0));
        p.rect_stroke(
            back,
            1.0,
            Stroke::new(1.2, title_fg),
            egui::StrokeKind::Inside,
        );
        p.rect_filled(front, 1.0, if max_resp.hovered() { hover } else { bg });
        p.rect_stroke(
            front,
            1.0,
            Stroke::new(1.2, title_fg),
            egui::StrokeKind::Inside,
        );
    } else {
        let box_r = Rect::from_center_size(xc, Vec2::splat(9.5));
        p.rect_stroke(
            box_r,
            1.2,
            Stroke::new(1.2, title_fg),
            egui::StrokeKind::Inside,
        );
    }
    if max_resp.clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
    }

    let close_resp = ui.interact(close_rect, Id::unique("kr_win_close"), Sense::click());
    let close_fg = if close_resp.hovered() {
        p.rect_filled(close_rect, 0.0, EMBER_ORANGE);
        EGGSHELL
    } else {
        title_fg
    };
    let cc = close_rect.center();
    let d = 4.75;
    p.line_segment(
        [Pos2::new(cc.x - d, cc.y - d), Pos2::new(cc.x + d, cc.y + d)],
        Stroke::new(1.3, close_fg),
    );
    p.line_segment(
        [Pos2::new(cc.x + d, cc.y - d), Pos2::new(cc.x - d, cc.y + d)],
        Stroke::new(1.3, close_fg),
    );
    if close_resp.clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }

    p.line_segment(
        [
            Pos2::new(bar_rect.min.x, bar_rect.max.y),
            Pos2::new(bar_rect.max.x, bar_rect.max.y),
        ],
        Stroke::new(1.0, hairline_color()),
    );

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
