//! Cover art decoding, center-crop resizing, Gaussian frost blur, and accent extraction.

use image::imageops::FilterType;

pub const ART_SIZE: u32 = 192;
pub const FROST_SIZE: u32 = 48;

/// Decoded album artwork cached once per track change.
pub struct DecodedCover {
    pub art_rgba: Vec<u8>,
    small_rgba: Vec<f32>,
    pub accent_rgb: [f32; 3],
    pub palette: [[u8; 3]; 3],
}

impl DecodedCover {
    /// Decodes raw image bytes (PNG/JPEG/WebP/BMP) into square cover art and frost base.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let img = image::load_from_memory(bytes).ok()?;
        let cropped = crop_center_square(&img);
        let art = cropped
            .resize_exact(ART_SIZE, ART_SIZE, FilterType::Triangle)
            .to_rgba8();
        let small = cropped
            .resize_exact(FROST_SIZE, FROST_SIZE, FilterType::Triangle)
            .to_rgba8();

        let small_raw = small.as_raw();
        let small_rgba: Vec<f32> = small_raw.iter().map(|&b| b as f32).collect();
        let palette = crate::colors::palette_from_rgba(small_raw);
        let accent_rgb = [
            palette[0][0] as f32 / 255.0,
            palette[0][1] as f32 / 255.0,
            palette[0][2] as f32 / 255.0,
        ];

        Some(Self {
            art_rgba: art.into_raw(),
            small_rgba,
            accent_rgb,
            palette,
        })
    }

    /// Returns a `64x64` RGBA thumbnail box-downsampled from the cached `192x192` cover art.
    pub fn thumbnail_64(&self) -> (u32, u32, Vec<u8>) {
        const OUT_SIDE: usize = 64;
        const SRC_SIDE: usize = ART_SIZE as usize;
        const STEP: usize = SRC_SIDE / OUT_SIDE;
        let mut out = vec![0u8; OUT_SIDE * OUT_SIDE * 4];
        let area = (STEP * STEP) as u32;
        let half = area / 2;
        for dy in 0..OUT_SIDE {
            let sy0 = dy * STEP;
            for dx in 0..OUT_SIDE {
                let sx0 = dx * STEP;
                let mut acc = [0u32; 4];
                for oy in 0..STEP {
                    let row = (sy0 + oy) * SRC_SIDE * 4;
                    for ox in 0..STEP {
                        let si = row + (sx0 + ox) * 4;
                        acc[0] += self.art_rgba[si] as u32;
                        acc[1] += self.art_rgba[si + 1] as u32;
                        acc[2] += self.art_rgba[si + 2] as u32;
                        acc[3] += self.art_rgba[si + 3] as u32;
                    }
                }
                let di = (dy * OUT_SIDE + dx) * 4;
                out[di] = ((acc[0] + half) / area) as u8;
                out[di + 1] = ((acc[1] + half) / area) as u8;
                out[di + 2] = ((acc[2] + half) / area) as u8;
                out[di + 3] = ((acc[3] + half) / area) as u8;
            }
        }
        (OUT_SIDE as u32, OUT_SIDE as u32, out)
    }

    /// Computes a `48x48` Gaussian-blurred RGBA buffer for the frosted notch backdrop.
    pub fn frosted_rgba(&self, blur_radius: i32) -> Vec<u8> {
        let sigma = blur_radius.clamp(0, 32) as f32 / 4.0;
        if sigma < 0.4 {
            return self
                .small_rgba
                .iter()
                .map(|&v| v.round().clamp(0.0, 255.0) as u8)
                .collect();
        }
        let w = FROST_SIZE as usize;
        let h = FROST_SIZE as usize;
        let radius = (sigma * 2.5).ceil() as isize;
        let kernel = gaussian_kernel(sigma, radius);

        let mut tmp = vec![0.0_f32; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0_f32; 3];
                for (k, &weight) in kernel.iter().enumerate() {
                    let sx = (x as isize + k as isize - radius).clamp(0, w as isize - 1) as usize;
                    let idx = (y * w + sx) * 4;
                    acc[0] += self.small_rgba[idx] * weight;
                    acc[1] += self.small_rgba[idx + 1] * weight;
                    acc[2] += self.small_rgba[idx + 2] * weight;
                }
                let dst = (y * w + x) * 4;
                tmp[dst] = acc[0];
                tmp[dst + 1] = acc[1];
                tmp[dst + 2] = acc[2];
                tmp[dst + 3] = 255.0;
            }
        }

        let mut out = vec![255u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0_f32; 3];
                for (k, &weight) in kernel.iter().enumerate() {
                    let sy = (y as isize + k as isize - radius).clamp(0, h as isize - 1) as usize;
                    let idx = (sy * w + x) * 4;
                    acc[0] += tmp[idx] * weight;
                    acc[1] += tmp[idx + 1] * weight;
                    acc[2] += tmp[idx + 2] * weight;
                }
                let dst = (y * w + x) * 4;
                out[dst] = acc[0].round().clamp(0.0, 255.0) as u8;
                out[dst + 1] = acc[1].round().clamp(0.0, 255.0) as u8;
                out[dst + 2] = acc[2].round().clamp(0.0, 255.0) as u8;
                out[dst + 3] = 255;
            }
        }
        out
    }
}

/// Decodes raw image bytes into a square RGBA thumbnail.
pub fn decode_thumbnail_rgba(bytes: &[u8], size: u32) -> Option<(u32, u32, Vec<u8>)> {
    let side = size.max(1);
    let img = image::load_from_memory(bytes).ok()?;
    let cropped = crop_center_square(&img);
    let rgba = cropped
        .resize_exact(side, side, FilterType::Triangle)
        .to_rgba8();
    Some((side, side, rgba.into_raw()))
}

/// Decodes raw cover bytes into a square RGBA thumbnail and its primary palette color.
pub fn decode_cover_thumb(bytes: &[u8], size: u32) -> Option<(u32, u32, Vec<u8>, [u8; 3])> {
    let side = size.max(1);
    let img = image::load_from_memory(bytes).ok()?;
    let cropped = crop_center_square(&img);
    let thumb = cropped
        .resize_exact(side, side, FilterType::Triangle)
        .to_rgba8();
    let palette = if side == FROST_SIZE {
        crate::colors::palette_from_rgba(thumb.as_raw())
    } else {
        let small = cropped
            .resize_exact(FROST_SIZE, FROST_SIZE, FilterType::Triangle)
            .to_rgba8();
        crate::colors::palette_from_rgba(small.as_raw())
    };
    Some((side, side, thumb.into_raw(), palette[0]))
}

fn crop_center_square(img: &image::DynamicImage) -> image::DynamicImage {
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    img.crop_imm(x, y, side, side)
}

fn gaussian_kernel(sigma: f32, radius: isize) -> Vec<f32> {
    let len = (radius * 2 + 1) as usize;
    let mut k = Vec::with_capacity(len);
    let denom = 2.0 * sigma * sigma;
    let mut sum = 0.0_f32;
    for i in -radius..=radius {
        let val = (-(i * i) as f32 / denom).exp();
        k.push(val);
        sum += val;
    }
    if sum > 0.0 {
        for v in &mut k {
            *v /= sum;
        }
    }
    k
}

/// Picks a vibrant weighted-average accent color (falls back to soft sky blue).
#[cfg(test)]
fn extract_accent(rgba: &[u8]) -> [f32; 3] {
    let mut sum_r = 0.0_f32;
    let mut sum_g = 0.0_f32;
    let mut sum_b = 0.0_f32;
    let mut weight_sum = 0.0_f32;

    for px in rgba.chunks_exact(4) {
        if px[3] < 128 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 0.001 {
            (max_c - min_c) / max_c
        } else {
            0.0
        };
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        // Prefer vivid, mid-brightness tones for lyric glow and notch tint.
        let lum_w = if lum > 0.12 && lum < 0.90 { 1.0 } else { 0.15 };
        let w = (0.1 + sat * sat * 4.0) * lum_w;
        sum_r += r * w;
        sum_g += g * w;
        sum_b += b * w;
        weight_sum += w;
    }

    if weight_sum < 0.01 {
        return [0.45, 0.72, 1.0];
    }
    let avg = [sum_r / weight_sum, sum_g / weight_sum, sum_b / weight_sum];
    let peak = avg[0].max(avg[1]).max(avg[2]);
    if peak < 0.35 {
        // Gently brighten very dark album covers so the glow remains legible.
        let lift = 0.55 / peak.max(0.05);
        [
            (avg[0] * lift).clamp(0.0, 1.0),
            (avg[1] * lift).clamp(0.0, 1.0),
            (avg[2] * lift).clamp(0.0, 1.0),
        ]
    } else {
        avg
    }
}

/// Resizes an RGBA screen capture (max 1280px wide) and writes it as JPEG.
pub fn save_capture_jpeg(
    path: &std::path::Path,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create captures dir failed: {e}"))?;
    }
    let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "Invalid RGBA capture buffer".to_owned())?;
    let dyn_img = image::DynamicImage::ImageRgba8(img);
    let scaled = if width > 1280 {
        let new_h = ((height as f64) * 1280.0 / (width as f64)).round().max(1.0) as u32;
        dyn_img.resize_exact(1280, new_h, FilterType::Triangle)
    } else {
        dyn_img
    };
    scaled
        .to_rgb8()
        .save_with_format(path, image::ImageFormat::Jpeg)
        .map_err(|e| format!("save capture jpeg failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaussian_kernel_is_normalized() {
        let k = gaussian_kernel(2.0, 5);
        let sum: f32 = k.iter().sum();
        assert!((sum - 1.0).abs() < 0.001);
        assert_eq!(k.len(), 11);
    }

    #[test]
    fn extracts_dominant_accent_from_solid_pixels() {
        let mut rgba = Vec::with_capacity(4 * 16);
        for _ in 0..16 {
            rgba.extend_from_slice(&[240, 80, 140, 255]);
        }
        let accent = extract_accent(&rgba);
        assert!(accent[0] > accent[2] && accent[2] > accent[1]);
    }

    #[test]
    fn thumbnail_64_box_downsamples_192_cover() {
        let art_rgba = [12u8, 120, 210, 255].repeat((ART_SIZE * ART_SIZE) as usize);
        let decoded = DecodedCover {
            art_rgba,
            small_rgba: Vec::new(),
            accent_rgb: [0.0; 3],
            palette: [[0; 3]; 3],
        };
        let (w, h, thumb) = decoded.thumbnail_64();
        assert_eq!((w, h), (64, 64));
        assert_eq!(thumb.len(), 64 * 64 * 4);
        assert_eq!(&thumb[0..4], &[12, 120, 210, 255]);
        assert_eq!(&thumb[thumb.len() - 4..], &[12, 120, 210, 255]);
    }
}
