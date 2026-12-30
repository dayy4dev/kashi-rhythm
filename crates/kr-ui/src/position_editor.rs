use kr_core::config::{Config, Position};

use crate::theme::{
    INNER_RADIUS, PREVIEW_BOX_FILL, PREVIEW_GRID_LINE, PREVIEW_INK, accent, bold_text,
    border_focus, border_hover, ghost_button_sm, is_dark, mix_color, stage_dark, surface_elevated,
    surface_strong, text_primary, text_secondary, warn,
};

const BAND_H_FRAC: f32 = 0.14;
const MIN_WIDTH: f32 = 0.18;
const MAX_WIDTH: f32 = 0.90;
const EDGE_MARGIN: f32 = 0.03;
const SNAP_THRESHOLD: f32 = 0.022;
const HANDLE_HIT_PX: f32 = 8.0;
const GRID_STEP_PX: f32 = 28.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragKind {
    Move,
    ResizeLeft,
    ResizeRight,
}

#[derive(Default)]
pub struct PositionEditorState {
    drag: Option<DragKind>,
    drag_offset_x: f32,
    drag_offset_y: f32,
    snap_v: Option<f32>,
    snap_h: Option<f32>,
}

impl PositionEditorState {
    fn effective_box(cfg: &Config) -> (f32, f32, f32) {
        if cfg.column_custom {
            let w = cfg.column_width.clamp(MIN_WIDTH, MAX_WIDTH);
            let x = cfg.column_x.clamp(0.0, (1.0 - w).max(0.0));
            let y = cfg.column_y.clamp(0.0, (1.0 - BAND_H_FRAC).max(0.0));
            (x, y, w)
        } else {
            let w = 0.36;
            let x = match cfg.position {
                Position::Left => EDGE_MARGIN,
                Position::Center => (1.0 - w) * 0.5,
                Position::Right => 1.0 - EDGE_MARGIN - w,
            };
            (x, 0.04, w)
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, cfg: &mut Config) -> bool {
        let mut changed = false;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let anchor_col_w = 100.0_f32;
            let gap = 16.0_f32;
            let canvas_w = (ui.available_width() - anchor_col_w - gap).max(260.0);
            let canvas_h = (canvas_w * 0.48).clamp(200.0, 340.0);
            let (canvas_rect, response) = ui.allocate_exact_size(
                egui::vec2(canvas_w, canvas_h),
                egui::Sense::click_and_drag(),
            );
            let response = response.on_hover_text(
                "Drag box to move, drag edges to resize. Hold Shift to disable snap.",
            );

            let (mut bx, mut by, mut bw) = Self::effective_box(cfg);
            let box_rect = egui::Rect::from_min_size(
                egui::pos2(
                    canvas_rect.left() + bx * canvas_w,
                    canvas_rect.top() + by * canvas_h,
                ),
                egui::vec2(bw * canvas_w, BAND_H_FRAC * canvas_h),
            );

            let pointer_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
            let disable_snap = ui.input(|i| i.modifiers.shift);

            if let Some(pos) = pointer_pos
                && response.hovered()
                && self.drag.is_none()
            {
                let near_left = (pos.x - box_rect.left()).abs() <= HANDLE_HIT_PX
                    && pos.y >= box_rect.top() - 4.0
                    && pos.y <= box_rect.bottom() + 4.0;
                let near_right = (pos.x - box_rect.right()).abs() <= HANDLE_HIT_PX
                    && pos.y >= box_rect.top() - 4.0
                    && pos.y <= box_rect.bottom() + 4.0;
                if near_left || near_right {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                } else if box_rect.contains(pos) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
            }

            if response.drag_started()
                && let Some(pos) = ui.input(|i| i.pointer.press_origin())
            {
                let near_left = (pos.x - box_rect.left()).abs() <= HANDLE_HIT_PX
                    && pos.y >= box_rect.top() - 4.0
                    && pos.y <= box_rect.bottom() + 4.0;
                let near_right = (pos.x - box_rect.right()).abs() <= HANDLE_HIT_PX
                    && pos.y >= box_rect.top() - 4.0
                    && pos.y <= box_rect.bottom() + 4.0;
                if near_left {
                    self.drag = Some(DragKind::ResizeLeft);
                } else if near_right {
                    self.drag = Some(DragKind::ResizeRight);
                } else if box_rect.contains(pos) {
                    self.drag = Some(DragKind::Move);
                    self.drag_offset_x = pos.x - box_rect.left();
                    self.drag_offset_y = pos.y - box_rect.top();
                } else {
                    self.drag = Some(DragKind::Move);
                    self.drag_offset_x = box_rect.width() * 0.5;
                    self.drag_offset_y = box_rect.height() * 0.5;
                }
            }

            if response.dragged()
                && let (Some(kind), Some(pos)) = (self.drag, pointer_pos)
            {
                self.snap_v = None;
                self.snap_h = None;
                match kind {
                    DragKind::Move => {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        bx = ((pos.x - self.drag_offset_x - canvas_rect.left()) / canvas_w)
                            .clamp(0.0, (1.0 - bw).max(0.0));
                        by = ((pos.y - self.drag_offset_y - canvas_rect.top()) / canvas_h)
                            .clamp(0.0, (1.0 - BAND_H_FRAC).max(0.0));

                        if !disable_snap {
                            let cx = bx + bw * 0.5;
                            let cy = by + BAND_H_FRAC * 0.5;
                            if (cx - 0.5).abs() < SNAP_THRESHOLD {
                                bx = (0.5 - bw * 0.5).clamp(0.0, 1.0 - bw);
                                self.snap_v = Some(0.5);
                            } else if (bx - EDGE_MARGIN).abs() < SNAP_THRESHOLD {
                                bx = EDGE_MARGIN;
                                self.snap_v = Some(EDGE_MARGIN);
                            } else if ((bx + bw) - (1.0 - EDGE_MARGIN)).abs() < SNAP_THRESHOLD {
                                bx = 1.0 - EDGE_MARGIN - bw;
                                self.snap_v = Some(1.0 - EDGE_MARGIN);
                            }

                            if (cy - 0.5).abs() < SNAP_THRESHOLD {
                                by = (0.5 - BAND_H_FRAC * 0.5).clamp(0.0, 1.0 - BAND_H_FRAC);
                                self.snap_h = Some(0.5);
                            } else if (by - EDGE_MARGIN).abs() < SNAP_THRESHOLD {
                                by = EDGE_MARGIN;
                                self.snap_h = Some(EDGE_MARGIN);
                            } else if ((by + BAND_H_FRAC) - (1.0 - EDGE_MARGIN)).abs()
                                < SNAP_THRESHOLD
                            {
                                by = 1.0 - EDGE_MARGIN - BAND_H_FRAC;
                                self.snap_h = Some(1.0 - EDGE_MARGIN);
                            }
                        }
                    }
                    DragKind::ResizeLeft => {
                        let right = bx + bw;
                        let new_x = ((pos.x - canvas_rect.left()) / canvas_w)
                            .clamp(0.0, (right - MIN_WIDTH).max(0.0));
                        bw = (right - new_x).clamp(MIN_WIDTH, MAX_WIDTH);
                        bx = right - bw;
                    }
                    DragKind::ResizeRight => {
                        bw = ((pos.x - canvas_rect.left()) / canvas_w - bx)
                            .clamp(MIN_WIDTH, MAX_WIDTH.min(1.0 - bx));
                    }
                }
                cfg.column_custom = true;
                cfg.column_x = bx;
                cfg.column_y = by;
                cfg.column_width = bw;
                // Keep text alignment matched to the box's horizontal zone just like Quick anchor.
                let center_x = bx + bw * 0.5;
                cfg.position = if center_x < 1.0 / 3.0 {
                    Position::Left
                } else if center_x > 2.0 / 3.0 {
                    Position::Right
                } else {
                    Position::Center
                };
                changed = true;
            }

            if response.drag_stopped() {
                self.drag = None;
                self.snap_v = None;
                self.snap_h = None;
            }

            let painter = ui.painter_at(canvas_rect);
            painter.rect_filled(canvas_rect, 10.0, stage_dark());

            let stroke_grid = egui::Stroke::new(1.0, PREVIEW_GRID_LINE);
            let mut gx = canvas_rect.left() + GRID_STEP_PX;
            while gx < canvas_rect.right() {
                painter.line_segment(
                    [
                        egui::pos2(gx, canvas_rect.top()),
                        egui::pos2(gx, canvas_rect.bottom()),
                    ],
                    stroke_grid,
                );
                gx += GRID_STEP_PX;
            }
            let mut gy = canvas_rect.top() + GRID_STEP_PX;
            while gy < canvas_rect.bottom() {
                painter.line_segment(
                    [
                        egui::pos2(canvas_rect.left(), gy),
                        egui::pos2(canvas_rect.right(), gy),
                    ],
                    stroke_grid,
                );
                gy += GRID_STEP_PX;
            }

            if let Some(sx) = self.snap_v {
                let x = canvas_rect.left() + sx * canvas_w;
                painter.line_segment(
                    [
                        egui::pos2(x, canvas_rect.top()),
                        egui::pos2(x, canvas_rect.bottom()),
                    ],
                    egui::Stroke::new(1.0, warn()),
                );
            }
            if let Some(sy) = self.snap_h {
                let y = canvas_rect.top() + sy * canvas_h;
                painter.line_segment(
                    [
                        egui::pos2(canvas_rect.left(), y),
                        egui::pos2(canvas_rect.right(), y),
                    ],
                    egui::Stroke::new(1.0, warn()),
                );
            }

            let draw_box = egui::Rect::from_min_size(
                egui::pos2(
                    canvas_rect.left() + bx * canvas_w,
                    canvas_rect.top() + by * canvas_h,
                ),
                egui::vec2(bw * canvas_w, BAND_H_FRAC * canvas_h),
            );
            painter.rect_filled(draw_box, 6.0, PREVIEW_BOX_FILL);
            painter.rect_stroke(
                draw_box,
                6.0,
                egui::Stroke::new(1.5, PREVIEW_INK),
                egui::StrokeKind::Inside,
            );

            if response.hovered() || self.drag.is_some() {
                for hx in [draw_box.left(), draw_box.right()] {
                    let handle = egui::Rect::from_center_size(
                        egui::pos2(hx, draw_box.center().y),
                        egui::vec2(3.5, (draw_box.height() * 0.42).max(8.0)),
                    );
                    painter.rect_filled(handle, 2.0, PREVIEW_INK);
                }
            }

            painter.text(
                draw_box.center(),
                egui::Align2::CENTER_CENTER,
                "Sample lyric line",
                egui::FontId::proportional(11.5),
                PREVIEW_INK,
            );

            painter.rect_stroke(
                canvas_rect,
                10.0,
                egui::Stroke::new(1.0, border_hover()),
                egui::StrokeKind::Inside,
            );

            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                egui::vec2(anchor_col_w, canvas_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_width(anchor_col_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold_text("Quick anchor", 12.0, text_primary()));
                    ui.add_space(8.0);
                    type Anchor = (f32, f32, Position, i8, i8);
                    let anchors: [[Anchor; 3]; 3] = [
                        [
                            (EDGE_MARGIN, 0.04, Position::Left, -1, -1),
                            ((1.0 - bw) * 0.5, 0.04, Position::Center, 0, -1),
                            (1.0 - EDGE_MARGIN - bw, 0.04, Position::Right, 1, -1),
                        ],
                        [
                            (
                                EDGE_MARGIN,
                                (1.0 - BAND_H_FRAC) * 0.5,
                                Position::Left,
                                -1,
                                0,
                            ),
                            (
                                (1.0 - bw) * 0.5,
                                (1.0 - BAND_H_FRAC) * 0.5,
                                Position::Center,
                                0,
                                0,
                            ),
                            (
                                1.0 - EDGE_MARGIN - bw,
                                (1.0 - BAND_H_FRAC) * 0.5,
                                Position::Right,
                                1,
                                0,
                            ),
                        ],
                        [
                            (
                                EDGE_MARGIN,
                                1.0 - EDGE_MARGIN - BAND_H_FRAC,
                                Position::Left,
                                -1,
                                1,
                            ),
                            (
                                (1.0 - bw) * 0.5,
                                1.0 - EDGE_MARGIN - BAND_H_FRAC,
                                Position::Center,
                                0,
                                1,
                            ),
                            (
                                1.0 - EDGE_MARGIN - bw,
                                1.0 - EDGE_MARGIN - BAND_H_FRAC,
                                Position::Right,
                                1,
                                1,
                            ),
                        ],
                    ];
                    let acc = accent();
                    let active_bg =
                        mix_color(surface_elevated(), acc, if is_dark() { 0.22 } else { 0.14 });
                    for (ri, row) in anchors.iter().enumerate() {
                        if ri > 0 {
                            ui.add_space(5.0);
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                            for &(ax, ay, pos, ix, iy) in row {
                                let active = cfg.column_custom
                                    && (bx - ax).abs() < 0.015
                                    && (by - ay).abs() < 0.015;
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(30.0, 26.0),
                                    egui::Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                let activated = resp.clicked()
                                    || (resp.has_focus()
                                        && ui.input(|i| {
                                            i.key_pressed(egui::Key::Enter)
                                                || i.key_pressed(egui::Key::Space)
                                        }));
                                let fill = if active {
                                    active_bg
                                } else if resp.hovered() {
                                    surface_strong()
                                } else {
                                    surface_elevated()
                                };
                                let border = if active { acc } else { border_hover() };
                                let dot_col = if active { acc } else { text_secondary() };
                                let p = ui.painter();
                                p.rect_filled(rect, INNER_RADIUS, fill);
                                p.rect_stroke(
                                    rect,
                                    INNER_RADIUS,
                                    egui::Stroke::new(1.0, border),
                                    egui::StrokeKind::Inside,
                                );
                                if crate::theme::show_focus_ring(&resp) {
                                    p.rect_stroke(
                                        rect.expand(1.5),
                                        INNER_RADIUS + 1.0,
                                        egui::Stroke::new(1.5, border_focus()),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                                let c = rect.center();
                                let dx = ix as f32 * 8.0;
                                let dy = iy as f32 * 6.5;
                                p.circle_filled(egui::pos2(c.x + dx, c.y + dy), 2.5, dot_col);
                                if activated {
                                    cfg.column_custom = true;
                                    cfg.column_x = ax.clamp(0.0, (1.0 - bw).max(0.0));
                                    cfg.column_y = ay.clamp(0.0, (1.0 - BAND_H_FRAC).max(0.0));
                                    cfg.column_width = bw;
                                    cfg.position = pos;
                                    changed = true;
                                }
                            }
                        });
                    }
                    ui.add_space(10.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(anchor_col_w, 27.0),
                        egui::Layout::top_down_justified(egui::Align::Center),
                        |ui| {
                            if ghost_button_sm(ui, "Reset").clicked() {
                                cfg.column_custom = false;
                                cfg.column_x = 0.02;
                                cfg.column_y = 0.04;
                                cfg.column_width = 0.36;
                                changed = true;
                            }
                        },
                    );
                },
            );
        });

        ui.add_space(12.0);
        let (bx, by, bw) = Self::effective_box(cfg);
        let mut x_pct = bx * 100.0;
        let mut y_pct = by * 100.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 8.0);
            let max_x = (1.0 - bw).max(0.0) * 100.0;
            let max_y = (1.0 - BAND_H_FRAC).max(0.0) * 100.0;
            let def_x = match cfg.position {
                Position::Left => EDGE_MARGIN,
                Position::Center => (1.0 - 0.36) * 0.5,
                Position::Right => 1.0 - EDGE_MARGIN - 0.36,
            } * 100.0;
            let def_y = 4.0;
            let sw = ((ui.available_width() - 256.0) * 0.5).clamp(80.0, 150.0);
            ui.label(egui::RichText::new("X").size(12.0).color(text_secondary()));
            ui.spacing_mut().slider_width = sw;
            let mut x_changed =
                crate::theme::themed_slider_f32(ui, &mut x_pct, 0.0..=max_x, Some(1.0)).changed();
            let (ed_x, rst_x) = crate::theme::slider_value_controls_f32(
                ui,
                "pos_col_x",
                &format!("{x_pct:.0}%"),
                &mut x_pct,
                0.0..=max_x,
                def_x.clamp(0.0, max_x),
                52.0,
                None,
            );
            x_changed |= ed_x;
            if x_changed {
                cfg.column_x = (x_pct / 100.0).clamp(0.0, (1.0 - bw).max(0.0));
                cfg.column_custom =
                    !(rst_x && (y_pct - def_y).abs() < 0.1 && (bw - 0.36).abs() < 0.005);
                changed = true;
            }
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Y").size(12.0).color(text_secondary()));
            let mut y_changed =
                crate::theme::themed_slider_f32(ui, &mut y_pct, 0.0..=max_y, Some(1.0)).changed();
            let (ed_y, rst_y) = crate::theme::slider_value_controls_f32(
                ui,
                "pos_col_y",
                &format!("{y_pct:.0}%"),
                &mut y_pct,
                0.0..=max_y,
                def_y,
                52.0,
                None,
            );
            y_changed |= ed_y;
            if y_changed {
                cfg.column_y = (y_pct / 100.0).clamp(0.0, (1.0 - BAND_H_FRAC).max(0.0));
                cfg.column_custom =
                    !(rst_y && (x_pct - def_x).abs() < 0.1 && (bw - 0.36).abs() < 0.005);
                changed = true;
            }
        });

        changed
    }

    pub fn show_point_only(&mut self, ui: &mut egui::Ui, cfg: &mut Config) -> bool {
        let mut changed = false;
        let marker_w = 0.20_f32;
        let marker_h = 0.22_f32;
        let min_x = marker_w * 0.5;
        let max_x = 1.0 - min_x;
        let min_y = marker_h * 0.5;
        let max_y = 1.0 - min_y;
        let default_xy = |pos: Position| match pos {
            Position::Left => (0.20_f32, 0.30_f32),
            Position::Center => (0.50_f32, 0.30_f32),
            Position::Right => (0.80_f32, 0.30_f32),
        };
        let (mut cx_n, mut cy_n) = if cfg.edit_custom_pos {
            (
                cfg.edit_x.clamp(min_x, max_x),
                cfg.edit_y.clamp(min_y, max_y),
            )
        } else {
            default_xy(cfg.position)
        };

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let anchor_col_w = 100.0_f32;
            let gap = 16.0_f32;
            let canvas_w = (ui.available_width() - anchor_col_w - gap).max(260.0);
            let canvas_h = (canvas_w * 0.48).clamp(200.0, 340.0);
            let (canvas_rect, response) = ui.allocate_exact_size(
                egui::vec2(canvas_w, canvas_h),
                egui::Sense::click_and_drag(),
            );
            let response = response.on_hover_text(
                "Drag anchor to move template position. Hold Shift to disable snap.",
            );

            let box_rect = egui::Rect::from_center_size(
                egui::pos2(
                    canvas_rect.left() + cx_n * canvas_w,
                    canvas_rect.top() + cy_n * canvas_h,
                ),
                egui::vec2(marker_w * canvas_w, marker_h * canvas_h),
            );
            let pointer_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
            let disable_snap = ui.input(|i| i.modifiers.shift);

            if let Some(pos) = pointer_pos
                && response.hovered()
                && self.drag.is_none()
                && box_rect.contains(pos)
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }

            if response.drag_started()
                && let Some(pos) = ui.input(|i| i.pointer.press_origin())
            {
                self.drag = Some(DragKind::Move);
                if box_rect.contains(pos) {
                    self.drag_offset_x = pos.x - box_rect.center().x;
                    self.drag_offset_y = pos.y - box_rect.center().y;
                } else {
                    self.drag_offset_x = 0.0;
                    self.drag_offset_y = 0.0;
                }
            }

            if response.dragged()
                && let Some(pos) = pointer_pos
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                self.snap_v = None;
                self.snap_h = None;
                cx_n = ((pos.x - self.drag_offset_x - canvas_rect.left()) / canvas_w)
                    .clamp(min_x, max_x);
                cy_n = ((pos.y - self.drag_offset_y - canvas_rect.top()) / canvas_h)
                    .clamp(min_y, max_y);
                if !disable_snap {
                    for sx in [0.18_f32, 0.50, 0.82] {
                        if (cx_n - sx).abs() < SNAP_THRESHOLD {
                            cx_n = sx;
                            self.snap_v = Some(sx);
                            break;
                        }
                    }
                    for sy in [0.22_f32, 0.50, 0.78] {
                        if (cy_n - sy).abs() < SNAP_THRESHOLD {
                            cy_n = sy;
                            self.snap_h = Some(sy);
                            break;
                        }
                    }
                }
                cfg.edit_custom_pos = true;
                cfg.edit_x = cx_n;
                cfg.edit_y = cy_n;
                cfg.position = if cx_n < 1.0 / 3.0 {
                    Position::Left
                } else if cx_n > 2.0 / 3.0 {
                    Position::Right
                } else {
                    Position::Center
                };
                changed = true;
            }

            if response.drag_stopped() {
                self.drag = None;
                self.snap_v = None;
                self.snap_h = None;
            }

            let painter = ui.painter_at(canvas_rect);
            painter.rect_filled(canvas_rect, 10.0, stage_dark());
            let stroke_grid = egui::Stroke::new(1.0, PREVIEW_GRID_LINE);
            let mut gx = canvas_rect.left() + GRID_STEP_PX;
            while gx < canvas_rect.right() {
                painter.line_segment(
                    [
                        egui::pos2(gx, canvas_rect.top()),
                        egui::pos2(gx, canvas_rect.bottom()),
                    ],
                    stroke_grid,
                );
                gx += GRID_STEP_PX;
            }
            let mut gy = canvas_rect.top() + GRID_STEP_PX;
            while gy < canvas_rect.bottom() {
                painter.line_segment(
                    [
                        egui::pos2(canvas_rect.left(), gy),
                        egui::pos2(canvas_rect.right(), gy),
                    ],
                    stroke_grid,
                );
                gy += GRID_STEP_PX;
            }
            if let Some(sx) = self.snap_v {
                let x = canvas_rect.left() + sx * canvas_w;
                painter.line_segment(
                    [
                        egui::pos2(x, canvas_rect.top()),
                        egui::pos2(x, canvas_rect.bottom()),
                    ],
                    egui::Stroke::new(1.0, warn()),
                );
            }
            if let Some(sy) = self.snap_h {
                let y = canvas_rect.top() + sy * canvas_h;
                painter.line_segment(
                    [
                        egui::pos2(canvas_rect.left(), y),
                        egui::pos2(canvas_rect.right(), y),
                    ],
                    egui::Stroke::new(1.0, warn()),
                );
            }

            let draw_box = egui::Rect::from_center_size(
                egui::pos2(
                    canvas_rect.left() + cx_n * canvas_w,
                    canvas_rect.top() + cy_n * canvas_h,
                ),
                egui::vec2(marker_w * canvas_w, marker_h * canvas_h),
            );
            painter.rect_filled(draw_box, 7.0, PREVIEW_BOX_FILL);
            painter.rect_stroke(
                draw_box,
                7.0,
                egui::Stroke::new(1.5, PREVIEW_INK),
                egui::StrokeKind::Inside,
            );
            let c = draw_box.center();
            let cross = egui::Stroke::new(1.0, PREVIEW_INK);
            painter.line_segment(
                [egui::pos2(c.x - 7.0, c.y), egui::pos2(c.x + 7.0, c.y)],
                cross,
            );
            painter.line_segment(
                [egui::pos2(c.x, c.y - 7.0), egui::pos2(c.x, c.y + 7.0)],
                cross,
            );
            painter.circle_filled(c, 2.2, PREVIEW_INK);
            painter.rect_stroke(
                canvas_rect,
                10.0,
                egui::Stroke::new(1.0, border_hover()),
                egui::StrokeKind::Inside,
            );

            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                egui::vec2(anchor_col_w, canvas_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_width(anchor_col_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold_text("Quick anchor", 12.0, text_primary()));
                    ui.add_space(8.0);
                    let xs = [
                        (0.18_f32, Position::Left, -1i8),
                        (0.50, Position::Center, 0),
                        (0.82, Position::Right, 1),
                    ];
                    let ys = [(0.22_f32, -1i8), (0.50, 0), (0.78, 1)];
                    let acc = accent();
                    let active_bg =
                        mix_color(surface_elevated(), acc, if is_dark() { 0.22 } else { 0.14 });
                    for (ri, &(ay, iy)) in ys.iter().enumerate() {
                        if ri > 0 {
                            ui.add_space(5.0);
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                            for &(ax, pos, ix) in &xs {
                                let active = cfg.edit_custom_pos
                                    && (cx_n - ax).abs() < 0.02
                                    && (cy_n - ay).abs() < 0.02;
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(30.0, 26.0),
                                    egui::Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                let activated = resp.clicked()
                                    || (resp.has_focus()
                                        && ui.input(|i| {
                                            i.key_pressed(egui::Key::Enter)
                                                || i.key_pressed(egui::Key::Space)
                                        }));
                                let fill = if active {
                                    active_bg
                                } else if resp.hovered() {
                                    surface_strong()
                                } else {
                                    surface_elevated()
                                };
                                let border = if active { acc } else { border_hover() };
                                let dot_col = if active { acc } else { text_secondary() };
                                let p = ui.painter();
                                p.rect_filled(rect, INNER_RADIUS, fill);
                                p.rect_stroke(
                                    rect,
                                    INNER_RADIUS,
                                    egui::Stroke::new(1.0, border),
                                    egui::StrokeKind::Inside,
                                );
                                if crate::theme::show_focus_ring(&resp) {
                                    p.rect_stroke(
                                        rect.expand(1.5),
                                        INNER_RADIUS + 1.0,
                                        egui::Stroke::new(1.5, border_focus()),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                                let c = rect.center();
                                p.circle_filled(
                                    egui::pos2(c.x + ix as f32 * 8.0, c.y + iy as f32 * 6.5),
                                    2.5,
                                    dot_col,
                                );
                                if activated {
                                    cfg.edit_custom_pos = true;
                                    cfg.edit_x = ax;
                                    cfg.edit_y = ay;
                                    cfg.position = pos;
                                    changed = true;
                                }
                            }
                        });
                    }
                    ui.add_space(10.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(anchor_col_w, 27.0),
                        egui::Layout::top_down_justified(egui::Align::Center),
                        |ui| {
                            if ghost_button_sm(ui, "Reset").clicked() {
                                cfg.edit_custom_pos = false;
                                cfg.edit_x = 0.5;
                                cfg.edit_y = 0.30;
                                cfg.position = Position::Center;
                                changed = true;
                            }
                        },
                    );
                },
            );
        });

        ui.add_space(12.0);
        let (dx, dy) = if cfg.edit_custom_pos {
            (cfg.edit_x, cfg.edit_y)
        } else {
            default_xy(cfg.position)
        };
        let mut x_pct = dx * 100.0;
        let mut y_pct = dy * 100.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 8.0);
            let sw = ((ui.available_width() - 256.0) * 0.5).clamp(80.0, 150.0);
            ui.label(egui::RichText::new("X").size(12.0).color(text_secondary()));
            ui.spacing_mut().slider_width = sw;
            let mut x_changed =
                crate::theme::themed_slider_f32(ui, &mut x_pct, 10.0..=90.0, Some(1.0)).changed();
            let (ed_x, rst_x) = crate::theme::slider_value_controls_f32(
                ui,
                "pos_tpl_x",
                &format!("{x_pct:.0}%"),
                &mut x_pct,
                10.0..=90.0,
                50.0,
                52.0,
                None,
            );
            x_changed |= ed_x;
            if x_changed {
                cfg.edit_x = (x_pct / 100.0).clamp(min_x, max_x);
                cfg.position = if cfg.edit_x < 1.0 / 3.0 {
                    Position::Left
                } else if cfg.edit_x > 2.0 / 3.0 {
                    Position::Right
                } else {
                    Position::Center
                };
                cfg.edit_custom_pos = !(rst_x && (cfg.edit_y - 0.30).abs() < 0.005);
                changed = true;
            }
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Y").size(12.0).color(text_secondary()));
            let mut y_changed =
                crate::theme::themed_slider_f32(ui, &mut y_pct, 11.0..=89.0, Some(1.0)).changed();
            let (ed_y, rst_y) = crate::theme::slider_value_controls_f32(
                ui,
                "pos_tpl_y",
                &format!("{y_pct:.0}%"),
                &mut y_pct,
                11.0..=89.0,
                30.0,
                52.0,
                None,
            );
            y_changed |= ed_y;
            if y_changed {
                cfg.edit_y = (y_pct / 100.0).clamp(min_y, max_y);
                cfg.edit_custom_pos = !(rst_y && (cfg.edit_x - 0.50).abs() < 0.005);
                changed = true;
            }
        });

        changed
    }
}
