use std::path::Path;

use super::{ZoneEditorState, capture_path};
use crate::theme::{
    border_focus, border_subtle, danger_text, show_focus_ring, surface_elevated, text_muted,
    text_primary, text_secondary,
};

impl ZoneEditorState {
    pub(super) fn ensure_preview_texture(&mut self, ctx: &egui::Context, data_dir: &Path) {
        let path = capture_path(data_dir, &self.selected_key);
        let mtime = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok());
        if self.bg_loaded_key == self.selected_key && self.bg_loaded_mtime == mtime {
            return;
        }
        self.bg_loaded_key = self.selected_key.clone();
        self.bg_loaded_mtime = mtime;
        self.bg_texture = None;
        if mtime.is_none() {
            return;
        }
        if let Ok(img) = image::open(&path) {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            self.bg_texture = Some(ctx.load_texture(
                "kr_zone_preview_bg",
                color_img,
                egui::TextureOptions::LINEAR,
            ));
        }
    }

    pub(super) fn capture_preview(
        &mut self,
        ctx: &egui::Context,
        data_dir: &Path,
        screen_key: &str,
    ) -> String {
        let platform = kr_platform::current_platform();
        let mons = platform.monitors();
        let rect = mons
            .iter()
            .find(|m| !screen_key.is_empty() && m.key == screen_key)
            .or_else(|| mons.iter().find(|m| m.primary))
            .or_else(|| mons.first())
            .map(|m| m.rect)
            .unwrap_or(kr_platform::WindowRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            });
        match platform.capture_screen(rect).and_then(|(w, h, rgba)| {
            let img = image::RgbaImage::from_raw(w, h, rgba)
                .ok_or_else(|| "Invalid capture buffer".to_owned())?;
            let dyn_img = image::DynamicImage::ImageRgba8(img);
            let scaled = if w > 1280 {
                let nh = ((h as f64) * 1280.0 / (w as f64)).round().max(1.0) as u32;
                dyn_img.resize_exact(1280, nh, image::imageops::FilterType::Triangle)
            } else {
                dyn_img
            };
            let dest = capture_path(data_dir, &self.selected_key);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("create captures dir failed: {e}"))?;
            }
            scaled
                .to_rgb8()
                .save_with_format(&dest, image::ImageFormat::Jpeg)
                .map_err(|e| format!("save capture failed: {e}"))
        }) {
            Ok(()) => {
                self.bg_loaded_mtime = None;
                self.ensure_preview_texture(ctx, data_dir);
                format!("Captured preview for {}", self.selected_key)
            }
            Err(err) => format!("Capture failed: {err}"),
        }
    }
}

pub(super) fn draw_zone_chip(ui: &mut egui::Ui, name: &str, selected: bool) -> (bool, bool) {
    let font = egui::FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(
        name.to_owned(),
        font,
        if selected {
            crate::theme::bg_base()
        } else {
            text_secondary()
        },
    );
    let pad_l = 11.0;
    let pad_r = 6.0;
    let gap = 5.0;
    let del_size = 16.0;
    let h = 24.0;
    let w = pad_l + galley.size().x + gap + del_size + pad_r;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let ptr = resp.hover_pos();
    let del_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - pad_r - del_size * 0.5, rect.center().y),
        egui::vec2(del_size, del_size),
    );
    let hover_del = ptr.is_some_and(|p| del_rect.expand(2.0).contains(p));
    let hover_chip = resp.hovered();
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let key_activated = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));

    let fill = if selected {
        text_primary()
    } else if hover_chip && !hover_del {
        crate::theme::nav_hover()
    } else {
        surface_elevated()
    };
    let fg = if selected {
        crate::theme::bg_base()
    } else {
        text_secondary()
    };
    let painter = ui.painter();
    painter.rect_filled(rect, h * 0.5, fill);
    painter.rect_stroke(
        rect,
        h * 0.5,
        egui::Stroke::new(1.0, border_subtle()),
        egui::StrokeKind::Inside,
    );
    if show_focus_ring(&resp) {
        painter.rect_stroke(
            rect.expand(1.5),
            h * 0.5 + 1.5,
            egui::Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    let text_pos = egui::pos2(rect.left() + pad_l, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, fg);

    let x_color = if hover_del {
        painter.circle_filled(
            del_rect.center(),
            del_size * 0.48,
            egui::Color32::from_rgba_unmultiplied(235, 80, 80, if selected { 45 } else { 55 }),
        );
        danger_text()
    } else if selected {
        fg.linear_multiply(0.75)
    } else {
        text_muted()
    };
    let c = del_rect.center();
    let r = 3.2;
    let stroke = egui::Stroke::new(1.4, x_color);
    painter.line_segment(
        [egui::pos2(c.x - r, c.y - r), egui::pos2(c.x + r, c.y + r)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(c.x + r, c.y - r), egui::pos2(c.x - r, c.y + r)],
        stroke,
    );

    if key_activated {
        return (true, false);
    }
    if resp.clicked() {
        let on_del = resp
            .interact_pointer_pos()
            .is_some_and(|p| del_rect.expand(3.0).contains(p));
        if on_del {
            return (false, true);
        }
        return (true, false);
    }
    (false, false)
}

pub(super) fn advanced_toggle_header(ui: &mut egui::Ui, open: bool) -> bool {
    let label = "Advanced (% position & size)";
    let font = egui::FontId::proportional(11.5);
    let color = text_muted();
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let arrow_w = 12.0;
    let h = galley.size().y.max(18.0);
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(arrow_w + 4.0 + galley.size().x, h),
        egui::Sense::click(),
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let key_activated = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    let fg = if resp.hovered() {
        text_primary()
    } else {
        color
    };
    let ac = egui::pos2(rect.left() + 5.0, rect.center().y);
    let pts = if open {
        vec![
            egui::pos2(ac.x - 4.0, ac.y - 2.0),
            egui::pos2(ac.x + 4.0, ac.y - 2.0),
            egui::pos2(ac.x, ac.y + 3.0),
        ]
    } else {
        vec![
            egui::pos2(ac.x - 2.0, ac.y - 4.0),
            egui::pos2(ac.x + 3.0, ac.y),
            egui::pos2(ac.x - 2.0, ac.y + 4.0),
        ]
    };
    let painter = ui.painter();
    painter.add(egui::Shape::convex_polygon(pts, fg, egui::Stroke::NONE));
    painter.galley(
        egui::pos2(
            rect.left() + arrow_w + 4.0,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    if show_focus_ring(&resp) {
        painter.rect_stroke(
            rect.expand(2.0),
            4.0,
            egui::Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    resp.clicked() || key_activated
}
