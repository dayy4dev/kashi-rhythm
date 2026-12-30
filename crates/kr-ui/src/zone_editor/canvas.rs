use kr_core::profiles::ForbiddenZone;

use crate::theme::{border_subtle, stage_dark};

pub(super) const MIN_ZONE_SIZE: f32 = 0.04;
const EDGE_HIT_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ResizeMask {
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

impl ResizeMask {
    fn any(self) -> bool {
        self.left || self.right || self.top || self.bottom
    }

    fn cursor(self) -> egui::CursorIcon {
        match (self.left, self.right, self.top, self.bottom) {
            (true, false, true, false) | (false, true, false, true) => egui::CursorIcon::ResizeNwSe,
            (false, true, true, false) | (true, false, false, true) => egui::CursorIcon::ResizeNeSw,
            (true, false, false, false) | (false, true, false, false) => {
                egui::CursorIcon::ResizeHorizontal
            }
            (false, false, true, false) | (false, false, false, true) => {
                egui::CursorIcon::ResizeVertical
            }
            _ => egui::CursorIcon::Grab,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DragMode {
    Move(usize),
    Resize(usize, ResizeMask),
    CreateNew,
}

pub(super) struct CanvasState<'a> {
    pub zones: &'a mut Vec<ForbiddenZone>,
    pub selected_zone: &'a mut Option<usize>,
    pub drag: &'a mut Option<DragMode>,
    pub drag_offset: &'a mut egui::Vec2,
    pub create_origin: &'a mut egui::Pos2,
    pub create_current: &'a mut egui::Pos2,
    pub bg_texture: Option<&'a egui::TextureHandle>,
    pub edit_allow_bottom: bool,
}

pub(super) struct CanvasResult {
    pub changed_now: bool,
    pub committed: bool,
    pub push_undo_snapshot: Option<Vec<ForbiddenZone>>,
}

pub(super) fn draw_canvas(ui: &mut egui::Ui, state: CanvasState<'_>) -> CanvasResult {
    let avail_w = ui.available_width().clamp(320.0, 680.0);
    let canvas_h = (avail_w * 9.0 / 16.0).round();
    let (canvas_rect, resp) =
        ui.allocate_exact_size(egui::vec2(avail_w, canvas_h), egui::Sense::drag());

    let painter = ui.painter_at(canvas_rect);
    painter.rect_filled(canvas_rect, 8.0, stage_dark());
    if let Some(tex) = state.bg_texture {
        painter.image(
            tex.id(),
            canvas_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        painter.rect_filled(
            canvas_rect,
            8.0,
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 60),
        );
    } else if state.zones.is_empty() {
        painter.text(
            egui::pos2(
                canvas_rect.center().x,
                canvas_rect.top() + canvas_rect.height() * 0.28,
            ),
            egui::Align2::CENTER_CENTER,
            "No screenshot yet. Click Capture Screen or press Ctrl+Alt+E in-game.",
            egui::FontId::proportional(12.5),
            egui::Color32::from_rgba_unmultiplied(210, 220, 232, 160),
        );
    }
    painter.rect_stroke(
        canvas_rect,
        8.0,
        egui::Stroke::new(1.0, border_subtle()),
        egui::StrokeKind::Inside,
    );

    let guide_frac = if state.edit_allow_bottom { 0.88 } else { 0.5 };
    let mid_y = canvas_rect.top() + canvas_rect.height() * guide_frac;
    let mut gx = canvas_rect.left();
    while gx < canvas_rect.right() {
        let x2 = (gx + 10.0).min(canvas_rect.right());
        painter.line_segment(
            [egui::pos2(gx, mid_y), egui::pos2(x2, mid_y)],
            egui::Stroke::new(
                1.2,
                egui::Color32::from_rgba_unmultiplied(120, 200, 255, 190),
            ),
        );
        gx += 16.0;
    }

    let ptr_pos = resp.interact_pointer_pos();
    let hover_pos = resp.hover_pos();
    let to_screen = |z: &ForbiddenZone| -> egui::Rect {
        egui::Rect::from_min_size(
            egui::pos2(
                canvas_rect.left() + z.x * canvas_rect.width(),
                canvas_rect.top() + z.y * canvas_rect.height(),
            ),
            egui::vec2(z.l * canvas_rect.width(), z.h * canvas_rect.height()),
        )
    };

    let mut changed_now = false;
    let mut committed = false;
    let mut push_undo_snapshot = None;

    if state.drag.is_none()
        && let Some(hp) = hover_pos
    {
        let mut icon = egui::CursorIcon::Crosshair;
        for z in state.zones.iter().rev() {
            let zr = to_screen(z);
            let mask = hit_resize_mask(zr, hp);
            if mask.any() {
                icon = mask.cursor();
                break;
            } else if zr.contains(hp) {
                icon = egui::CursorIcon::Grab;
                break;
            }
        }
        ui.ctx().set_cursor_icon(icon);
    }

    let snap_id = egui::Id::unique("kr_zone_drag_snap");
    if resp.drag_started()
        && let Some(pos) = ptr_pos
    {
        *state.drag = None;
        for i in (0..state.zones.len()).rev() {
            let zr = to_screen(&state.zones[i]);
            let mask = hit_resize_mask(zr, pos);
            if mask.any() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(snap_id, state.zones.clone()));
                *state.selected_zone = Some(i);
                *state.drag = Some(DragMode::Resize(i, mask));
                break;
            } else if zr.contains(pos) {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(snap_id, state.zones.clone()));
                *state.selected_zone = Some(i);
                *state.drag = Some(DragMode::Move(i));
                *state.drag_offset = pos - zr.min;
                break;
            }
        }
        if state.drag.is_none() && canvas_rect.contains(pos) {
            *state.drag = Some(DragMode::CreateNew);
            *state.create_origin = pos;
            *state.create_current = pos;
        }
    }

    if resp.dragged()
        && let Some(pos) = ptr_pos
    {
        match *state.drag {
            Some(DragMode::Move(i)) if i < state.zones.len() => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                let nx = ((pos.x - state.drag_offset.x - canvas_rect.left()) / canvas_rect.width())
                    .clamp(0.0, (1.0 - state.zones[i].l).max(0.0));
                let ny = ((pos.y - state.drag_offset.y - canvas_rect.top()) / canvas_rect.height())
                    .clamp(0.0, (1.0 - state.zones[i].h).max(0.0));
                state.zones[i].x = round3(nx);
                state.zones[i].y = round3(ny);
                changed_now = true;
            }
            Some(DragMode::Resize(i, mask)) if i < state.zones.len() => {
                ui.ctx().set_cursor_icon(mask.cursor());
                let nx = ((pos.x - canvas_rect.left()) / canvas_rect.width()).clamp(0.0, 1.0);
                let ny = ((pos.y - canvas_rect.top()) / canvas_rect.height()).clamp(0.0, 1.0);
                let mut left = state.zones[i].x;
                let mut top = state.zones[i].y;
                let mut right = state.zones[i].x + state.zones[i].l;
                let mut bottom = state.zones[i].y + state.zones[i].h;
                if mask.left {
                    left = nx.min(right - MIN_ZONE_SIZE).max(0.0);
                }
                if mask.right {
                    right = nx.max(left + MIN_ZONE_SIZE).min(1.0);
                }
                if mask.top {
                    top = ny.min(bottom - MIN_ZONE_SIZE).max(0.0);
                }
                if mask.bottom {
                    bottom = ny.max(top + MIN_ZONE_SIZE).min(1.0);
                }
                state.zones[i].x = round3(left);
                state.zones[i].y = round3(top);
                state.zones[i].l = round3((right - left).max(MIN_ZONE_SIZE));
                state.zones[i].h = round3((bottom - top).max(MIN_ZONE_SIZE));
                changed_now = true;
            }
            Some(DragMode::CreateNew) => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                *state.create_current = egui::pos2(
                    pos.x.clamp(canvas_rect.left(), canvas_rect.right()),
                    pos.y.clamp(canvas_rect.top(), canvas_rect.bottom()),
                );
            }
            _ => {}
        }
    }

    if resp.drag_stopped() {
        match *state.drag {
            Some(DragMode::CreateNew) => {
                let x0 = ((state.create_origin.x.min(state.create_current.x) - canvas_rect.left())
                    / canvas_rect.width())
                .clamp(0.0, 1.0);
                let y0 = ((state.create_origin.y.min(state.create_current.y) - canvas_rect.top())
                    / canvas_rect.height())
                .clamp(0.0, 1.0);
                let x1 = ((state.create_origin.x.max(state.create_current.x) - canvas_rect.left())
                    / canvas_rect.width())
                .clamp(0.0, 1.0);
                let y1 = ((state.create_origin.y.max(state.create_current.y) - canvas_rect.top())
                    / canvas_rect.height())
                .clamp(0.0, 1.0);
                if (x1 - x0) >= MIN_ZONE_SIZE && (y1 - y0) >= MIN_ZONE_SIZE {
                    push_undo_snapshot = Some(state.zones.clone());
                    let idx = state.zones.len() + 1;
                    state.zones.push(ForbiddenZone {
                        name: format!("Zone {idx}"),
                        x: round3(x0),
                        y: round3(y0),
                        l: round3(x1 - x0),
                        h: round3(y1 - y0),
                    });
                    *state.selected_zone = Some(state.zones.len() - 1);
                    committed = true;
                }
            }
            Some(DragMode::Move(_)) | Some(DragMode::Resize(_, _)) => {
                let prev = ui
                    .ctx()
                    .data_mut(|d| d.remove_temp::<Vec<ForbiddenZone>>(snap_id));
                if let Some(snap) = prev
                    && snap != *state.zones
                {
                    push_undo_snapshot = Some(snap);
                    committed = true;
                }
            }
            None => {}
        }
        *state.drag = None;
    }

    for (i, z) in state.zones.iter().enumerate() {
        let zr = to_screen(z);
        let is_sel = *state.selected_zone == Some(i);
        let fill = if is_sel {
            egui::Color32::from_rgba_unmultiplied(255, 70, 70, 92)
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 45, 45, 52)
        };
        let stroke = if is_sel {
            egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 195, 95))
        } else {
            egui::Stroke::new(1.2, egui::Color32::from_rgb(255, 85, 85))
        };
        painter.rect_filled(zr, 2.0, fill);
        painter.rect_stroke(zr, 2.0, stroke, egui::StrokeKind::Inside);
        painter.text(
            egui::pos2(zr.left() + 5.0, zr.top() + 4.0),
            egui::Align2::LEFT_TOP,
            &z.name,
            egui::FontId::proportional(11.5),
            egui::Color32::WHITE,
        );
        if is_sel {
            let hcol = egui::Color32::from_rgb(255, 200, 95);
            let pts = [
                zr.left_top(),
                egui::pos2(zr.center().x, zr.top()),
                zr.right_top(),
                egui::pos2(zr.left(), zr.center().y),
                egui::pos2(zr.right(), zr.center().y),
                zr.left_bottom(),
                egui::pos2(zr.center().x, zr.bottom()),
                zr.right_bottom(),
            ];
            for p in pts {
                let hr = egui::Rect::from_center_size(p, egui::vec2(6.5, 6.5));
                painter.rect_filled(hr, 1.0, hcol);
            }
        }
    }

    if *state.drag == Some(DragMode::CreateNew) {
        let preview = egui::Rect::from_two_pos(*state.create_origin, *state.create_current);
        painter.rect_filled(
            preview,
            2.0,
            egui::Color32::from_rgba_unmultiplied(100, 200, 255, 50),
        );
        painter.rect_stroke(
            preview,
            2.0,
            egui::Stroke::new(1.5, egui::Color32::from_rgb(120, 210, 255)),
            egui::StrokeKind::Inside,
        );
    }

    let guide_text = if state.edit_allow_bottom {
        "Edit limit: bottom allowed (set in General)"
    } else {
        "Edit limit: upper half only (set in General)"
    };
    let label_galley = painter.layout_no_wrap(
        guide_text.to_owned(),
        egui::FontId::proportional(10.5),
        egui::Color32::from_rgb(180, 225, 255),
    );
    let badge_pos = egui::pos2(
        canvas_rect.center().x - label_galley.size().x * 0.5,
        mid_y - label_galley.size().y - 6.0,
    );
    let badge_rect = egui::Rect::from_min_size(
        badge_pos - egui::vec2(6.0, 2.0),
        label_galley.size() + egui::vec2(12.0, 4.0),
    );
    painter.rect_filled(
        badge_rect,
        4.0,
        egui::Color32::from_rgba_unmultiplied(12, 22, 34, 220),
    );
    painter.galley(badge_pos, label_galley, egui::Color32::WHITE);

    CanvasResult {
        changed_now,
        committed,
        push_undo_snapshot,
    }
}

fn hit_resize_mask(rect: egui::Rect, pos: egui::Pos2) -> ResizeMask {
    let expanded = rect.expand(EDGE_HIT_PX);
    if !expanded.contains(pos) {
        return ResizeMask {
            left: false,
            right: false,
            top: false,
            bottom: false,
        };
    }
    ResizeMask {
        left: (pos.x - rect.left()).abs() <= EDGE_HIT_PX,
        right: (pos.x - rect.right()).abs() <= EDGE_HIT_PX,
        top: (pos.y - rect.top()).abs() <= EDGE_HIT_PX,
        bottom: (pos.y - rect.bottom()).abs() <= EDGE_HIT_PX,
    }
}

pub(super) fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}
