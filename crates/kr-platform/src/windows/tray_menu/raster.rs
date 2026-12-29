use super::items::TrayIcon;

pub(super) struct Canvas<'a> {
    bits: &'a mut [u8],
    w: i32,
    h: i32,
}

pub(super) fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    [
        (a[0] as f32 * inv + b[0] as f32 * t)
            .round()
            .clamp(0.0, 255.0) as u8,
        (a[1] as f32 * inv + b[1] as f32 * t)
            .round()
            .clamp(0.0, 255.0) as u8,
        (a[2] as f32 * inv + b[2] as f32 * t)
            .round()
            .clamp(0.0, 255.0) as u8,
    ]
}

fn sd_rounded_box(px: f32, py: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let r = r.min(hw).min(hh).max(0.0);
    let qx = px.abs() - (hw - r);
    let qy = py.abs() - (hh - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    ox.hypot(oy) + qx.max(qy).min(0.0) - r
}

fn dist_to_segment(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len2 = dx * dx + dy * dy;
    if len2 <= 1e-6 {
        return (px - x0).hypot(py - y0);
    }
    let t = (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0);
    (px - (x0 + t * dx)).hypot(py - (y0 + t * dy))
}

fn dist_to_arc(px: f32, py: f32, cx: f32, cy: f32, r: f32, start_rad: f32, sweep_rad: f32) -> f32 {
    let dx = px - cx;
    let dy = py - cy;
    let ang = dy.atan2(dx);
    let rel = (ang - start_rad).rem_euclid(std::f32::consts::TAU);
    if rel <= sweep_rad {
        (dx.hypot(dy) - r).abs()
    } else {
        let sx = cx + r * start_rad.cos();
        let sy = cy + r * start_rad.sin();
        let ex = cx + r * (start_rad + sweep_rad).cos();
        let ey = cy + r * (start_rad + sweep_rad).sin();
        (px - sx).hypot(py - sy).min((px - ex).hypot(py - ey))
    }
}

impl<'a> Canvas<'a> {
    pub(super) fn new(bits: &'a mut [u8], w: i32, h: i32) -> Self {
        Self { bits, w, h }
    }

    pub(super) fn clear(&mut self, rgb: [u8; 3]) {
        for px in self.bits.chunks_exact_mut(4) {
            px[0] = rgb[2];
            px[1] = rgb[1];
            px[2] = rgb[0];
            px[3] = 255;
        }
    }

    #[inline]
    pub(super) fn blend_px(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.001 {
            return;
        }
        let a = a.clamp(0.0, 1.0);
        let inv = 1.0 - a;
        let idx = ((y * self.w + x) * 4) as usize;
        self.bits[idx] = (self.bits[idx] as f32 * inv + rgb[2] as f32 * a).round() as u8;
        self.bits[idx + 1] = (self.bits[idx + 1] as f32 * inv + rgb[1] as f32 * a).round() as u8;
        self.bits[idx + 2] = (self.bits[idx + 2] as f32 * inv + rgb[0] as f32 * a).round() as u8;
        self.bits[idx + 3] = 255;
    }

    pub(super) fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, rgb: [u8; 3], a: f32) {
        let sx = x0.max(0);
        let sy = y0.max(0);
        let ex = x1.min(self.w);
        let ey = y1.min(self.h);
        for y in sy..ey {
            for x in sx..ex {
                self.blend_px(x, y, rgb, a);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_rounded_rect(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        rgb: [u8; 3],
        a: f32,
    ) {
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hw = ((x1 - x0) * 0.5).max(0.0);
        let hh = ((y1 - y0) * 0.5).max(0.0);
        let sx = (x0.floor() as i32 - 1).max(0);
        let sy = (y0.floor() as i32 - 1).max(0);
        let ex = (x1.ceil() as i32 + 1).min(self.w);
        let ey = (y1.ceil() as i32 + 1).min(self.h);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let d = sd_rounded_box(px - cx, py - cy, hw, hh, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, rgb, a * cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn stroke_rounded_rect(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        thickness: f32,
        rgb: [u8; 3],
        a: f32,
    ) {
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hw = ((x1 - x0) * 0.5).max(0.0);
        let hh = ((y1 - y0) * 0.5).max(0.0);
        let half_t = thickness * 0.5;
        let sx = (x0.floor() as i32 - 1).max(0);
        let sy = (y0.floor() as i32 - 1).max(0);
        let ex = (x1.ceil() as i32 + 1).min(self.w);
        let ey = (y1.ceil() as i32 + 1).min(self.h);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let d = sd_rounded_box(px - cx, py - cy, hw, hh, r);
                let ds = (d + half_t).abs() - half_t;
                let cov = (0.5 - ds).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, rgb, a * cov);
                }
            }
        }
    }

    pub(super) fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, rgb: [u8; 3], a: f32) {
        let sx = ((cx - r).floor() as i32 - 1).max(0);
        let sy = ((cy - r).floor() as i32 - 1).max(0);
        let ex = ((cx + r).ceil() as i32 + 1).min(self.w);
        let ey = ((cy + r).ceil() as i32 + 1).min(self.h);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let d = (px - cx).hypot(py - cy) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, rgb, a * cov);
                }
            }
        }
    }

    pub(super) fn stroke_circle(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        thickness: f32,
        rgb: [u8; 3],
        a: f32,
    ) {
        let half_t = thickness * 0.5;
        let pad = r + half_t + 1.0;
        let sx = ((cx - pad).floor() as i32).max(0);
        let sy = ((cy - pad).floor() as i32).max(0);
        let ex = ((cx + pad).ceil() as i32).min(self.w);
        let ey = ((cy + pad).ceil() as i32).min(self.h);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let d = ((px - cx).hypot(py - cy) - r).abs() - half_t;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, rgb, a * cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn stroke_segment(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        thickness: f32,
        rgb: [u8; 3],
        a: f32,
    ) {
        let half_t = thickness * 0.5;
        let pad = half_t + 1.0;
        let sx = ((x0.min(x1) - pad).floor() as i32).max(0);
        let sy = ((y0.min(y1) - pad).floor() as i32).max(0);
        let ex = ((x0.max(x1) + pad).ceil() as i32).min(self.w);
        let ey = ((y0.max(y1) + pad).ceil() as i32).min(self.h);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let d = dist_to_segment(px, py, x0, y0, x1, y1) - half_t;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, rgb, a * cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn stroke_arc(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        start_rad: f32,
        sweep_rad: f32,
        thickness: f32,
        rgb: [u8; 3],
        a: f32,
    ) {
        let half_t = thickness * 0.5;
        let pad = r + half_t + 1.0;
        let sx = ((cx - pad).floor() as i32).max(0);
        let sy = ((cy - pad).floor() as i32).max(0);
        let ex = ((cx + pad).ceil() as i32).min(self.w);
        let ey = ((cy + pad).ceil() as i32).min(self.h);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let d = dist_to_arc(px, py, cx, cy, r, start_rad, sweep_rad) - half_t;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, rgb, a * cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_header_card(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        dark: bool,
        accent: [u8; 3],
        accent_2: [u8; 3],
    ) {
        let cw = (x1 - x0).max(1.0);
        let ch = (y1 - y0).max(1.0);
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hw = cw * 0.5;
        let hh = ch * 0.5;
        // Match `StageGradKind::HeroDark`/`HeroLight` from `kr-ui/src/theme/paint.rs`.
        let aspect = (cw / ch).clamp(1.2, 6.0);
        let base = if dark {
            [12.0_f32, 12.0_f32, 16.0_f32]
        } else {
            [242.0_f32, 242.0_f32, 247.0_f32]
        };
        let g1_alpha = if dark { 0.44 } else { 0.20 };
        let lerp_rgb = |rgb: &mut [f32; 3], col: [u8; 3], a: f32| {
            let a = a.clamp(0.0, 1.0);
            rgb[0] += (col[0] as f32 - rgb[0]) * a;
            rgb[1] += (col[1] as f32 - rgb[1]) * a;
            rgb[2] += (col[2] as f32 - rgb[2]) * a;
        };

        let sx = (x0.floor() as i32 - 1).max(0);
        let sy = (y0.floor() as i32 - 1).max(0);
        let ex = (x1.ceil() as i32 + 1).min(self.w);
        let ey = (y1.ceil() as i32 + 1).min(self.h);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            let v = (py - y0) / ch;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let d = sd_rounded_box(px - cx, py - cy, hw, hh, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let u = (px - x0) / cw;
                let mut rgb = base;
                let d1 = (((u - 0.18) * aspect * 0.55).powi(2) + (v - 0.20).powi(2)).sqrt();
                let t1 = (1.0 - d1 / 0.85).clamp(0.0, 1.0);
                lerp_rgb(&mut rgb, accent, g1_alpha * t1 * t1);
                if dark {
                    let d2 = (((u - 0.86) * aspect * 0.55).powi(2) + (v - 0.82).powi(2)).sqrt();
                    let t2 = (1.0 - d2 / 0.90).clamp(0.0, 1.0);
                    lerp_rgb(&mut rgb, accent_2, 0.55 * t2 * t2);
                }
                let col = [
                    rgb[0].round().clamp(0.0, 255.0) as u8,
                    rgb[1].round().clamp(0.0, 255.0) as u8,
                    rgb[2].round().clamp(0.0, 255.0) as u8,
                ];
                self.blend_px(x, y, col, cov);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_progress_bar(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        frac: f32,
        track: [u8; 3],
        accent: [u8; 3],
        accent_2: [u8; 3],
    ) {
        let r = (y1 - y0) * 0.5;
        self.fill_rounded_rect(x0, y0, x1, y1, r, track, 1.0);
        let frac = frac.clamp(0.0, 1.0);
        let fill_w = (x1 - x0) * frac;
        if fill_w < 0.5 {
            return;
        }
        let fx1 = x0 + fill_w;
        let start = mix_rgb(accent_2, accent, 0.38);
        let cx = (x0 + fx1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hw = (fx1 - x0) * 0.5;
        let hh = r;
        let sx = (x0.floor() as i32 - 1).max(0);
        let sy = (y0.floor() as i32 - 1).max(0);
        let ex = (fx1.ceil() as i32 + 1).min(self.w);
        let ey = (y1.ceil() as i32 + 1).min(self.h);
        for y in sy..ey {
            let py = y as f32 + 0.5;
            for x in sx..ex {
                let px = x as f32 + 0.5;
                let d = sd_rounded_box(px - cx, py - cy, hw, hh, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let t = ((px - x0) / fill_w).clamp(0.0, 1.0);
                    self.blend_px(x, y, mix_rgb(start, accent, t), cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn blit_rounded_rgba(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        sw: u32,
        sh: u32,
        rgba: &[u8],
    ) {
        if sw == 0 || sh == 0 || rgba.len() < (sw * sh * 4) as usize {
            return;
        }
        let dst_w = (x1 - x0).max(1.0);
        let dst_h = (y1 - y0).max(1.0);
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hw = dst_w * 0.5;
        let hh = dst_h * 0.5;
        let sx0 = (x0.floor() as i32 - 1).max(0);
        let sy0 = (y0.floor() as i32 - 1).max(0);
        let sx1 = (x1.ceil() as i32 + 1).min(self.w);
        let sy1 = (y1.ceil() as i32 + 1).min(self.h);
        for y in sy0..sy1 {
            let py = y as f32 + 0.5;
            let v = (((py - y0) / dst_h) * (sh as f32 - 1.0)).clamp(0.0, (sh - 1) as f32);
            let iy0 = v.floor() as u32;
            let iy1 = (iy0 + 1).min(sh - 1);
            let fy = v - iy0 as f32;
            for x in sx0..sx1 {
                let px = x as f32 + 0.5;
                let d = sd_rounded_box(px - cx, py - cy, hw, hh, r);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let u = (((px - x0) / dst_w) * (sw as f32 - 1.0)).clamp(0.0, (sw - 1) as f32);
                let ix0 = u.floor() as u32;
                let ix1 = (ix0 + 1).min(sw - 1);
                let fx = u - ix0 as f32;

                let sample = |ix: u32, iy: u32| -> [f32; 4] {
                    let i = ((iy * sw + ix) * 4) as usize;
                    [
                        rgba[i] as f32,
                        rgba[i + 1] as f32,
                        rgba[i + 2] as f32,
                        rgba[i + 3] as f32 / 255.0,
                    ]
                };
                let p00 = sample(ix0, iy0);
                let p10 = sample(ix1, iy0);
                let p01 = sample(ix0, iy1);
                let p11 = sample(ix1, iy1);
                let w00 = (1.0 - fx) * (1.0 - fy);
                let w10 = fx * (1.0 - fy);
                let w01 = (1.0 - fx) * fy;
                let w11 = fx * fy;
                let col = [
                    (p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    (p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    (p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                ];
                let alpha = (p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11) * cov;
                self.blend_px(x, y, col, alpha);
            }
        }
    }

    pub(super) fn draw_status_dot(&mut self, cx: f32, cy: f32, scale: f32, playing: bool) {
        if playing {
            let emerald = [0x49, 0xA8, 0x7E];
            self.fill_circle(cx, cy, 7.0 * scale, emerald, 0.18);
            self.fill_circle(cx, cy, 4.0 * scale, emerald, 1.0);
        } else {
            self.fill_circle(cx, cy, 4.0 * scale, [0xA8, 0xA8, 0xB3], 0.55);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_mini_switch(
        &mut self,
        x0: f32,
        cy: f32,
        scale: f32,
        on: bool,
        track_on: [u8; 3],
        track_off: [u8; 3],
        border: [u8; 3],
        border_a: f32,
    ) {
        let w = 30.0 * scale;
        let h = 17.0 * scale;
        let y0 = cy - h * 0.5;
        let r = h * 0.5;
        if on {
            self.fill_rounded_rect(x0, y0, x0 + w, y0 + h, r, track_on, 1.0);
        } else {
            self.fill_rounded_rect(x0, y0, x0 + w, y0 + h, r, track_off, 1.0);
            self.stroke_rounded_rect(x0, y0, x0 + w, y0 + h, r, scale.max(1.0), border, border_a);
        }
        let thumb_r = 6.5 * scale;
        let tx = if on {
            x0 + w - 2.0 * scale - thumb_r
        } else {
            x0 + 2.0 * scale + thumb_r
        };
        self.fill_circle(tx, cy + 0.8 * scale, thumb_r, [0, 0, 0], 0.22);
        self.fill_circle(tx, cy, thumb_r, [255, 255, 255], 1.0);
    }

    pub(super) fn draw_icon(
        &mut self,
        icon: TrayIcon,
        cx: f32,
        cy: f32,
        size: f32,
        color: [u8; 3],
    ) {
        let k = size / 24.0;
        let sw = (1.85 * k).max(1.2);
        let px = |u: f32| cx + (u - 12.0) * k;
        let py = |v: f32| cy + (v - 12.0) * k;
        let line = |c: &mut Canvas, u0: f32, v0: f32, u1: f32, v1: f32| {
            c.stroke_segment(px(u0), py(v0), px(u1), py(v1), sw, color, 1.0);
        };
        match icon {
            TrayIcon::None => {}
            TrayIcon::Update => {
                line(self, 12.0, 3.0, 12.0, 15.0);
                line(self, 7.0, 10.0, 12.0, 15.0);
                line(self, 17.0, 10.0, 12.0, 15.0);
                line(self, 5.0, 20.0, 19.0, 20.0);
            }
            TrayIcon::Eye => {
                let steps = 10;
                for i in 0..steps {
                    let t0 = i as f32 / steps as f32;
                    let t1 = (i + 1) as f32 / steps as f32;
                    let u0 = 2.0 + 20.0 * t0;
                    let u1 = 2.0 + 20.0 * t1;
                    let y0_off = (t0 * std::f32::consts::PI).sin() * 6.8;
                    let y1_off = (t1 * std::f32::consts::PI).sin() * 6.8;
                    line(self, u0, 12.0 - y0_off, u1, 12.0 - y1_off);
                    line(self, u0, 12.0 + y0_off, u1, 12.0 + y1_off);
                }
                self.stroke_circle(px(12.0), py(12.0), 3.0 * k, sw, color, 1.0);
            }
            TrayIcon::Pause => {
                self.stroke_rounded_rect(
                    px(6.0),
                    py(4.0),
                    px(10.0),
                    py(20.0),
                    1.2 * k,
                    sw,
                    color,
                    1.0,
                );
                self.stroke_rounded_rect(
                    px(14.0),
                    py(4.0),
                    px(18.0),
                    py(20.0),
                    1.2 * k,
                    sw,
                    color,
                    1.0,
                );
            }
            TrayIcon::Copy => {
                self.stroke_rounded_rect(
                    px(9.0),
                    py(9.0),
                    px(20.0),
                    py(20.0),
                    2.0 * k,
                    sw,
                    color,
                    1.0,
                );
                line(self, 5.0, 15.0, 3.8, 15.0);
                line(self, 3.0, 14.0, 3.0, 4.0);
                line(self, 4.0, 3.0, 14.0, 3.0);
                line(self, 15.0, 4.0, 15.0, 5.5);
            }
            TrayIcon::Disc => {
                self.stroke_circle(px(12.0), py(12.0), 9.0 * k, sw, color, 1.0);
                self.stroke_circle(px(12.0), py(12.0), 3.0 * k, sw, color, 1.0);
            }
            TrayIcon::Notch => {
                self.stroke_rounded_rect(
                    px(3.0),
                    py(5.0),
                    px(21.0),
                    py(19.0),
                    3.0 * k,
                    sw,
                    color,
                    1.0,
                );
                self.fill_rounded_rect(px(8.5), py(5.0), px(15.5), py(8.6), 1.0 * k, color, 1.0);
            }
            TrayIcon::Power => {
                line(self, 12.0, 2.5, 12.0, 9.0);
                let start = -0.92;
                let sweep = std::f32::consts::TAU - 1.30;
                self.stroke_arc(px(12.0), py(13.0), 8.2 * k, start, sweep, sw, color, 1.0);
            }
            TrayIcon::Gear => {
                self.stroke_circle(px(12.0), py(12.0), 3.0 * k, sw, color, 1.0);
                self.stroke_circle(px(12.0), py(12.0), 6.5 * k, sw, color, 1.0);
                let tooth_w = (2.6 * k).max(1.5);
                for i in 0..8 {
                    let ang = i as f32 * std::f32::consts::FRAC_PI_4;
                    let ca = ang.cos();
                    let sa = ang.sin();
                    self.stroke_segment(
                        px(12.0 + ca * 6.8),
                        py(12.0 + sa * 6.8),
                        px(12.0 + ca * 9.8),
                        py(12.0 + sa * 9.8),
                        tooth_w,
                        color,
                        1.0,
                    );
                }
            }
            TrayIcon::Quit => {
                line(self, 9.0, 21.0, 4.0, 21.0);
                line(self, 4.0, 21.0, 4.0, 3.0);
                line(self, 4.0, 3.0, 9.0, 3.0);
                line(self, 9.0, 12.0, 21.0, 12.0);
                line(self, 16.0, 7.0, 21.0, 12.0);
                line(self, 16.0, 17.0, 21.0, 12.0);
            }
        }
    }
}
