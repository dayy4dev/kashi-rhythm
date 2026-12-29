//! Perceptual OKLab album palette extraction and smooth gradient ramps.

const K: usize = 8;
const CHROMA_MIN: f64 = 0.042;
const SHARE_MIN: f64 = 0.03;
const SECOND_SHARE_MIN: f64 = 0.10;
const SECOND_SCORE_RATIO: f64 = 0.38;
const HUE_GAP_MIN: f64 = 18.0;
const HUE_GAP_MAX: f64 = 155.0;
const TEXT_L_MIN: f64 = 0.72;
const TEXT_L_MAX: f64 = 0.92;
const TEXT_C_MAX: f64 = 0.15;

pub const NEUTRAL_PALETTE: [[u8; 3]; 3] = [[248, 249, 252], [235, 238, 245], [218, 224, 236]];
pub const WHITE_PALETTE: [[u8; 3]; 3] = [[255, 255, 255], [244, 246, 251], [230, 234, 243]];
pub const IDLE_ACCENT_TRIPLET: ([u8; 3], [u8; 3], [u8; 3]) =
    ([0x5C, 0x9A, 0xE2], [0x2F, 0x69, 0xB2], [0x1D, 0x2F, 0x4A]);

fn wcag_contrast_vs_white(rgb: [u8; 3]) -> f64 {
    let ch = |c: u8| {
        let v = c as f64 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = 0.2126 * ch(rgb[0]) + 0.7152 * ch(rgb[1]) + 0.0722 * ch(rgb[2]);
    1.05 / (lum + 0.05)
}

/// Derives `(accent, accent_btn, accent_2)` from a primary cover color, falling back to idle blue.
pub fn album_accent_triplet(primary: Option<[u8; 3]>) -> ([u8; 3], [u8; 3], [u8; 3]) {
    let Some(raw) = primary else {
        return IDLE_ACCENT_TRIPLET;
    };
    let [_l, c, h] = rgb_to_lch(raw);
    if c < 0.035 {
        return IDLE_ACCENT_TRIPLET;
    }
    let acc = lch_to_rgb(0.66, c.clamp(0.10, 0.16), h);
    let mut btn_l = 0.48;
    let mut btn = lch_to_rgb(btn_l, c.clamp(0.10, 0.14), h);
    while btn_l > 0.28 && wcag_contrast_vs_white(btn) < 4.6 {
        btn_l -= 0.03;
        btn = lch_to_rgb(btn_l, c.clamp(0.09, 0.14), h);
    }
    let deep = lch_to_rgb(0.27, c.clamp(0.05, 0.09), h);
    (acc, btn, deep)
}

#[derive(Debug, Clone, Copy)]
struct FamilyStats {
    share: f64,
    l: f64,
    c: f64,
    h: f64,
}

fn srgb_ch_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb_ch(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn srgb_to_oklab(rgb: [u8; 3]) -> [f64; 3] {
    let r = srgb_ch_to_linear(rgb[0] as f64 / 255.0);
    let g = srgb_ch_to_linear(rgb[1] as f64 / 255.0);
    let b = srgb_ch_to_linear(rgb[2] as f64 / 255.0);
    let l_ = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m_ = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s_ = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l_ + 0.793_617_785_0 * m_ - 0.004_072_046_8 * s_,
        1.977_998_495_1 * l_ - 2.428_592_205_0 * m_ + 0.450_593_709_9 * s_,
        0.025_904_037_1 * l_ + 0.782_771_766_2 * m_ - 0.808_675_766_0 * s_,
    ]
}

fn oklab_to_linear(lab: [f64; 3]) -> [f64; 3] {
    let (l, a, b) = (lab[0], lab[1], lab[2]);
    let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m_ = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s_ = (l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_,
        -1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701_0 * s_,
    ]
}

fn in_gamut(l: f64, c: f64, h_deg: f64) -> bool {
    let hr = h_deg.to_radians();
    oklab_to_linear([l, c * hr.cos(), c * hr.sin()])
        .into_iter()
        .all(|v| (-0.0005..=1.0005).contains(&v))
}

fn max_chroma(l: f64, h_deg: f64) -> f64 {
    let (mut lo, mut hi) = (0.0_f64, 0.4_f64);
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if in_gamut(l, mid, h_deg) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

pub fn lch_to_rgb(l: f64, mut c: f64, h_deg: f64) -> [u8; 3] {
    let hr = h_deg.to_radians();
    let mut lin = [0.0; 3];
    for _ in 0..40 {
        lin = oklab_to_linear([l, c * hr.cos(), c * hr.sin()]);
        if lin.iter().all(|&v| (-0.0005..=1.0005).contains(&v)) {
            break;
        }
        c *= 0.95;
    }
    [
        linear_to_srgb_ch(lin[0]),
        linear_to_srgb_ch(lin[1]),
        linear_to_srgb_ch(lin[2]),
    ]
}

pub fn rgb_to_lch(rgb: [u8; 3]) -> [f64; 3] {
    let lab = srgb_to_oklab(rgb);
    [
        lab[0],
        lab[1].hypot(lab[2]),
        lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0),
    ]
}

fn hue_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).abs().rem_euclid(360.0);
    d.min(360.0 - d)
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dl = a[0] - b[0];
    let da = a[1] - b[1];
    let db = a[2] - b[2];
    dl * dl + da * da + db * db
}

fn kmeans(pts: &[[f64; 3]], k: usize) -> (Vec<usize>, usize) {
    let n = pts.len();
    if n == 0 {
        return (Vec::new(), 0);
    }
    let mut seed = 7_u64;
    let mut next_f = || -> f64 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        ((seed >> 11) as f64) / ((1u64 << 53) as f64)
    };
    let mut centers = Vec::with_capacity(k);
    let first = ((next_f() * n as f64) as usize).min(n - 1);
    centers.push(pts[first]);
    let mut d2 = vec![f64::INFINITY; n];

    for _ in 1..k {
        let last = *centers.last().unwrap();
        let mut total = 0.0;
        for (i, &pt) in pts.iter().enumerate() {
            d2[i] = d2[i].min(dist2(pt, last));
            total += d2[i];
        }
        if total <= 1e-12 {
            break;
        }
        let target = next_f() * total;
        let mut acc = 0.0;
        let mut picked = n - 1;
        for (i, &v) in d2.iter().enumerate() {
            acc += v;
            if acc >= target {
                picked = i;
                break;
            }
        }
        centers.push(pts[picked]);
    }

    let ck = centers.len();
    let mut labels = vec![0usize; n];
    for _ in 0..14 {
        for (i, &pt) in pts.iter().enumerate() {
            let mut best_j = 0;
            let mut best_d = f64::INFINITY;
            for (j, &c) in centers.iter().enumerate() {
                let d = dist2(pt, c);
                if d < best_d {
                    best_d = d;
                    best_j = j;
                }
            }
            labels[i] = best_j;
        }
        let mut sums = vec![[0.0; 3]; ck];
        let mut cnts = vec![0usize; ck];
        for (&lbl, &pt) in labels.iter().zip(pts.iter()) {
            sums[lbl][0] += pt[0];
            sums[lbl][1] += pt[1];
            sums[lbl][2] += pt[2];
            cnts[lbl] += 1;
        }
        for j in 0..ck {
            if cnts[j] > 0 {
                let inv = 1.0 / cnts[j] as f64;
                centers[j] = [sums[j][0] * inv, sums[j][1] * inv, sums[j][2] * inv];
            }
        }
    }
    (labels, ck)
}

fn oklab_to_lch(lab: [f64; 3]) -> [f64; 3] {
    [
        lab[0],
        lab[1].hypot(lab[2]),
        lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0),
    ]
}

fn family_score(f: FamilyStats) -> f64 {
    let mut s = f.share.powf(0.70) * (0.025 + f.c).powf(0.85);
    if f.l < 0.20 {
        s *= 0.45;
    } else if f.l > 0.94 && f.c < 0.04 {
        s *= 0.55;
    }
    s
}

fn text_color(l: f64, c: f64, h: f64) -> [u8; 3] {
    let h = h.round().rem_euclid(360.0);
    let pref = TEXT_L_MIN + (TEXT_L_MAX - TEXT_L_MIN) * ((l - 0.18) / 0.65).clamp(0.0, 1.0);
    let want = c.min(TEXT_C_MAX);

    let mut best_ok: Option<(f64, f64)> = None;
    let mut best_any = (pref, max_chroma(pref, h).min(want));
    for i in 0..12 {
        let cand = TEXT_L_MIN + (TEXT_L_MAX - TEXT_L_MIN) * (i as f64 / 11.0);
        let mc = max_chroma(cand, h);
        if mc >= want {
            let d = (cand - pref).abs();
            if best_ok.is_none_or(|(bd, _)| d < bd) {
                best_ok = Some((d, cand));
            }
        } else if mc > best_any.1 {
            best_any = (cand, mc);
        }
    }
    let (chosen_l, chosen_c) = match best_ok {
        Some((_, cand)) => (cand, want),
        None => best_any,
    };
    lch_to_rgb(chosen_l, chosen_c, h)
}

fn tonal_highlight(l: f64, c: f64, h: f64) -> (f64, f64, f64) {
    ((l + 0.14).min(0.95), c * 0.72, h)
}

fn tonal_mid(a: (f64, f64, f64), b: (f64, f64, f64)) -> (f64, f64, f64) {
    let ha = a.2.to_radians();
    let hb = b.2.to_radians();
    let lab_a = [a.0, a.1 * ha.cos(), a.1 * ha.sin()];
    let lab_b = [b.0, b.1 * hb.cos(), b.1 * hb.sin()];
    let lch = oklab_to_lch([
        (lab_a[0] + lab_b[0]) * 0.5,
        (lab_a[1] + lab_b[1]) * 0.5,
        (lab_a[2] + lab_b[2]) * 0.5,
    ]);
    (lch[0], lch[1], lch[2])
}

pub fn palette_from_rgba(rgba: &[u8]) -> [[u8; 3]; 3] {
    if rgba.len() < 4 {
        return NEUTRAL_PALETTE;
    }
    let mut labs = Vec::with_capacity(rgba.len() / 4);
    let mut pts = Vec::with_capacity(rgba.len() / 4);
    for px in rgba.chunks_exact(4) {
        if px[3] < 128 {
            continue;
        }
        let lab = srgb_to_oklab([px[0], px[1], px[2]]);
        labs.push(lab);
        pts.push([lab[0] * 0.75, lab[1], lab[2]]);
    }
    if labs.is_empty() {
        return NEUTRAL_PALETTE;
    }
    let (labels, ck) = kmeans(&pts, K);
    let total = labs.len() as f64;
    let mut fams = Vec::new();
    for j in 0..ck {
        let mut sl = 0.0;
        let mut sa = 0.0;
        let mut sb = 0.0;
        let mut count = 0usize;
        for (i, &lbl) in labels.iter().enumerate() {
            if lbl != j {
                continue;
            }
            sl += labs[i][0];
            sa += labs[i][1];
            sb += labs[i][2];
            count += 1;
        }
        if count == 0 {
            continue;
        }
        let inv = 1.0 / count as f64;
        let (l, a, b) = (sl * inv, sa * inv, sb * inv);
        fams.push(FamilyStats {
            share: count as f64 / total,
            l,
            c: a.hypot(b),
            h: b.atan2(a).to_degrees().rem_euclid(360.0),
        });
    }

    let mut colored: Vec<FamilyStats> = fams
        .into_iter()
        .filter(|f| f.c >= CHROMA_MIN && f.share >= SHARE_MIN)
        .collect();
    if colored.is_empty() {
        return NEUTRAL_PALETTE;
    }
    colored.sort_by(|a, b| family_score(*b).total_cmp(&family_score(*a)));
    let main = colored[0];
    let main_score = family_score(main);

    let companion = colored.iter().skip(1).copied().find_map(|f| {
        if f.share < SECOND_SHARE_MIN {
            return None;
        }
        let gap = hue_diff(f.h, main.h);
        if !(HUE_GAP_MIN..=HUE_GAP_MAX).contains(&gap) {
            return None;
        }
        let fs = family_score(f);
        (fs >= SECOND_SCORE_RATIO * main_score).then_some((fs, f))
    });

    let c0 = (main.l, main.c, main.h);
    let (c1, c2) = if let Some((_, second)) = companion {
        let end = (second.l, second.c, second.h);
        (tonal_mid(c0, end), end)
    } else {
        let hi = tonal_highlight(main.l, main.c, main.h);
        (tonal_mid(c0, hi), hi)
    };

    [
        text_color(c0.0, c0.1, c0.2),
        text_color(c1.0, c1.1, c1.2),
        text_color(c2.0, c2.1, c2.2),
    ]
}

pub fn palette_ramp(palette: [[u8; 3]; 3], steps: usize) -> Vec<(f32, [u8; 3])> {
    let labs: [[f64; 3]; 3] = [
        srgb_to_oklab(palette[0]),
        srgb_to_oklab(palette[1]),
        srgb_to_oklab(palette[2]),
    ];
    let n = labs.len() - 1;
    let steps = steps.max(1);
    let mut stops = Vec::with_capacity(n * steps + 1);
    for i in 0..n {
        let a = labs[i];
        let b = labs[i + 1];
        for s in 0..steps {
            let t = s as f64 / steps as f64;
            let lab = [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ];
            let lch = oklab_to_lch(lab);
            stops.push((
                ((i as f64 + t) / n as f64) as f32,
                lch_to_rgb(lch[0], lch[1], lch[2]),
            ));
        }
    }
    stops.push((1.0, palette[2]));
    stops
}

pub fn mix_rgb(a: [u8; 3], b: [u8; 3], k: f32) -> [u8; 3] {
    let k = k.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * k).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * k).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * k).round() as u8,
    ]
}

pub fn glow_color(primary: [u8; 3], white_mode: bool) -> [u8; 3] {
    if white_mode {
        return [236, 244, 255];
    }
    let r = primary[0] as f32 / 255.0;
    let g = primary[1] as f32 / 255.0;
    let b = primary[2] as f32 / 255.0;
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let delta = max_c - min_c;
    let sat = if max_c > 1e-4 { delta / max_c } else { 0.0 };
    if sat < 0.10 {
        return [236, 244, 255];
    }
    let hue = if delta < 1e-5 {
        0.0
    } else if (max_c - r).abs() < 1e-5 {
        ((g - b) / delta).rem_euclid(6.0)
    } else if (max_c - g).abs() < 1e-5 {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    let s2 = (sat * 1.05).min(0.85);
    let c = s2;
    let x = c * (1.0 - ((hue.rem_euclid(2.0)) - 1.0).abs());
    let (r1, g1, b1) = match hue.floor() as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = 1.0 - c;
    [
        ((r1 + m) * 255.0).round() as u8,
        ((g1 + m) * 255.0).round() as u8,
        ((b1 + m) * 255.0).round() as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_vivid_three_color_palette() {
        let mut rgba = Vec::with_capacity(4 * 64);
        for i in 0..64 {
            if i < 40 {
                rgba.extend_from_slice(&[230, 60, 120, 255]);
            } else {
                rgba.extend_from_slice(&[40, 180, 240, 255]);
            }
        }
        let pal = palette_from_rgba(&rgba);
        assert!(pal[0][0] > pal[0][1]);
        let ramp = palette_ramp(pal, 5);
        assert_eq!(ramp.len(), 11);
        assert_eq!(ramp[0].0, 0.0);
        assert_eq!(ramp[10].0, 1.0);
    }

    #[test]
    fn dominant_area_beats_tiny_neon_corner() {
        let mut rgba = Vec::with_capacity(4 * 100);
        for i in 0..100 {
            if i < 96 {
                rgba.extend_from_slice(&[72, 92, 118, 255]);
            } else {
                rgba.extend_from_slice(&[255, 0, 220, 255]);
            }
        }
        let pal = palette_from_rgba(&rgba);
        assert!(pal[0][2] > pal[0][0]);
    }

    #[test]
    fn monochrome_cover_stays_same_hue_family() {
        let mut rgba = Vec::with_capacity(4 * 64);
        for _ in 0..64 {
            rgba.extend_from_slice(&[140, 96, 62, 255]);
        }
        let pal = palette_from_rgba(&rgba);
        let h0 = rgb_to_lch(pal[0])[2];
        let h2 = rgb_to_lch(pal[2])[2];
        assert!(hue_diff(h0, h2) < 8.0);
        assert!(rgb_to_lch(pal[2])[0] > rgb_to_lch(pal[0])[0]);
    }

    #[test]
    fn real_accent_beats_larger_muted_beige_without_neon() {
        let mut rgba = Vec::with_capacity(4 * 100);
        for i in 0..100 {
            if i < 48 {
                rgba.extend_from_slice(&[28, 28, 32, 255]);
            } else if i < 88 {
                rgba.extend_from_slice(&[214, 198, 178, 255]);
            } else {
                rgba.extend_from_slice(&[218, 92, 108, 255]);
            }
        }
        let pal = palette_from_rgba(&rgba);
        let lch = rgb_to_lch(pal[0]);
        assert!(pal[0][0] > pal[0][1].saturating_add(25));
        assert!(lch[1] <= TEXT_C_MAX + 0.01);
    }
}
