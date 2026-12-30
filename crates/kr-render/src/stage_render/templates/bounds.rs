use kr_core::config::{Config, EditTemplate};
use kr_core::stage::RectF;
use kr_core::stage::edit_template::TemplatePlan;
use tiny_skia::Transform;

pub(super) const SAFE_PAD: f32 = 18.0;

pub(super) fn block_cam_linear(
    plan: &TemplatePlan,
    cfg: &Config,
    screen_w: f32,
    yaw_deg: f32,
    unit: f32,
    zoom: f32,
) -> Transform {
    let mut cam = Transform::identity();
    if cfg.tilt && cfg.tilt_strength > 0.01 {
        let strength = cfg.tilt_strength.clamp(0.0, 2.0);
        let yaw = yaw_deg.to_radians() * strength.min(1.4);
        let sx = yaw.cos().clamp(0.84, 1.0);
        let depth = (screen_w * 0.62).max(200.0);
        let ky = (yaw.sin() * 24.0 / depth).clamp(-0.08, 0.08);
        cam = cam
            .pre_concat(Transform::from_row(sx, ky, 0.0, 1.0, 0.0, 0.0))
            .pre_rotate(plan.roll_deg * cfg.tilt_rotation.clamp(0.0, 2.5));
    }
    cam.pre_scale(unit * zoom, unit * zoom)
}

pub(super) fn project_rect_extents(
    rect: RectF,
    t: Transform,
    cx_local: f32,
    cy_local: f32,
) -> (f32, f32, f32, f32) {
    let xs = [rect.x - cx_local, rect.right() - cx_local];
    let ys = [rect.y - cy_local, rect.bottom() - cy_local];
    let mut min_x = 0.0_f32;
    let mut max_x = 0.0_f32;
    let mut min_y = 0.0_f32;
    let mut max_y = 0.0_f32;
    for dx in xs {
        for dy in ys {
            let px = t.sx * dx + t.kx * dy;
            let py = t.ky * dx + t.sy * dy;
            min_x = min_x.min(px);
            max_x = max_x.max(px);
            min_y = min_y.min(py);
            max_y = max_y.max(py);
        }
    }
    (-min_x, -min_y, max_x, max_y)
}

pub(super) fn union_extents(
    a: (f32, f32, f32, f32),
    b: (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    (a.0.max(b.0), a.1.max(b.1), a.2.max(b.2), a.3.max(b.3))
}

pub(super) fn worst_case_extents(
    template: EditTemplate,
    plan: &TemplatePlan,
    cfg: &Config,
    screen_w: f32,
) -> (f32, f32, f32, f32) {
    let beat_mul = if cfg.beat && cfg.beat_text {
        match template {
            EditTemplate::Block => 1.038,
            EditTemplate::Paper => 1.04,
            EditTemplate::Editorial => 1.025,
            EditTemplate::Original => 1.0,
        }
    } else {
        1.0
    };
    match template {
        EditTemplate::Block => {
            let zoom_peak = 1.072 * beat_mul;
            let t_lo = block_cam_linear(
                plan,
                cfg,
                screen_w,
                plan.yaw_deg - 3.2,
                plan.unit,
                zoom_peak,
            );
            let t_hi = block_cam_linear(
                plan,
                cfg,
                screen_w,
                plan.yaw_deg + 3.2,
                plan.unit,
                zoom_peak,
            );
            let cx = plan.bounds.center_x();
            let cy = plan.bounds.center_y();
            let e = union_extents(
                project_rect_extents(plan.bounds, t_lo, cx, cy),
                project_rect_extents(plan.bounds, t_hi, cx, cy),
            );
            let pad_x = (0.28 * plan.unit).max(8.0);
            let pad_y = (0.16 * plan.unit).max(6.0);
            // Allow room on the right/top for the Kashi Star flash and glyph right-bearing overhang.
            let star_pad = (0.55 * plan.unit).max(12.0);
            (e.0 + pad_x, e.1 + pad_y, e.2 + star_pad, e.3 + pad_y)
        }
        EditTemplate::Paper => {
            let hw = plan.bounds.w * plan.unit * 0.5 * 1.05 * beat_mul + 10.0;
            let hh = plan.bounds.h * plan.unit * 0.5 * 1.05 * beat_mul + 10.0;
            (hw, hh, hw, hh)
        }
        EditTemplate::Editorial => {
            let side = (plan.bounds.w * 0.5 + 0.52) * plan.unit * beat_mul + 10.0;
            let top = (plan.bounds.h * 0.5 + 0.72) * plan.unit * beat_mul + 10.0;
            let bot = (plan.bounds.h * 0.5 + 0.44) * plan.unit * beat_mul + 10.0;
            (side, top, side + 0.25 * plan.unit, bot)
        }
        EditTemplate::Original => (0.0, 0.0, 0.0, 0.0),
    }
}

pub(super) fn clamp_scale_to_fit(
    ext: (f32, f32, f32, f32),
    sw: f32,
    sh: f32,
    safe_pad: f32,
) -> f32 {
    let avail_w = (sw - safe_pad * 2.0).max(40.0);
    let avail_h = (sh - safe_pad * 2.0).max(40.0);
    let total_w = ext.0 + ext.2;
    let total_h = ext.1 + ext.3;
    let sx = if total_w > avail_w {
        avail_w / total_w
    } else {
        1.0
    };
    let sy = if total_h > avail_h {
        avail_h / total_h
    } else {
        1.0
    };
    sx.min(sy).clamp(0.35, 1.0)
}

pub(super) fn clamp_anchor_inside_screen(
    anchor: (f32, f32),
    ext: (f32, f32, f32, f32),
    sw: f32,
    sh: f32,
    safe_pad: f32,
) -> (f32, f32) {
    let min_x = safe_pad + ext.0;
    let max_x = sw - safe_pad - ext.2;
    let cx = if min_x >= max_x {
        sw * 0.5 + (ext.0 - ext.2) * 0.5
    } else {
        anchor.0.clamp(min_x, max_x)
    };
    let min_y = safe_pad + ext.1;
    let max_y = sh - safe_pad - ext.3;
    let cy = if min_y >= max_y {
        sh * 0.5 + (ext.1 - ext.3) * 0.5
    } else {
        anchor.1.clamp(min_y, max_y)
    };
    (cx, cy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kr_core::config::EditTemplate;
    use kr_core::stage::edit_template::CameraView;

    #[test]
    fn clamp_keeps_asymmetric_tilted_box_inside_screen() {
        let plan = TemplatePlan {
            template: EditTemplate::Block,
            pieces: Vec::new(),
            views: vec![CameraView {
                cx: 4.0,
                cy: 3.0,
                fit: 40.0,
            }],
            leave_secs: 4.0,
            seed: 1,
            unit: 40.0,
            yaw_deg: 14.0,
            roll_deg: 2.2,
            slices: Vec::new(),
            line_num: 1,
            is_chorus: false,
            bounds: RectF::new(0.0, 0.0, 8.0, 6.0),
        };
        let cfg = Config {
            tilt: true,
            tilt_strength: 1.0,
            tilt_rotation: 1.0,
            beat: true,
            beat_text: true,
            ..Default::default()
        };
        let ext = worst_case_extents(EditTemplate::Block, &plan, &cfg, 1920.0);
        let c = clamp_anchor_inside_screen((1910.0, 540.0), ext, 1920.0, 1080.0, SAFE_PAD);
        assert!(c.0 + ext.2 <= 1920.0 - SAFE_PAD + 0.01);
        assert!(c.0 - ext.0 >= SAFE_PAD - 0.01);
        assert!(ext.2 > plan.bounds.w * plan.unit * 0.5);
    }
}
