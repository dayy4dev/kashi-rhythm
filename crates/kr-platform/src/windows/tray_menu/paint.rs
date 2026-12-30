use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CLEARTYPE_QUALITY, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW,
    FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FW_NORMAL, FW_SEMIBOLD, GetTextExtentPoint32W, HDC,
    HFONT, SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::core::PCWSTR;

use super::raster::{Canvas, mix_rgb};
use super::{PopupState, is_selectable};

fn cref(c: [u8; 3]) -> COLORREF {
    COLORREF((c[0] as u32) | ((c[1] as u32) << 8) | ((c[2] as u32) << 16))
}

struct Palette {
    bg: [u8; 3],
    field_bg: [u8; 3],
    elev_bg: [u8; 3],
    strong: [u8; 3],
    border: [u8; 3],
    border_a: f32,
    border_strong: [u8; 3],
    border_strong_a: f32,
    hover: [u8; 3],
    hover_a: f32,
    text_1: [u8; 3],
    text_2: [u8; 3],
    text_3: [u8; 3],
    warn: [u8; 3],
    warn_bg: [u8; 3],
    warn_bg_a: f32,
    warn_border: [u8; 3],
    warn_border_a: f32,
    danger: [u8; 3],
    danger_bg: [u8; 3],
    danger_border: [u8; 3],
}

impl Palette {
    // Matches `crates/kr-ui/src/theme/palette.rs` v3 Dark & Light tokens.
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: [0x1C, 0x1C, 0x1F],
                field_bg: [0x14, 0x14, 0x18],
                elev_bg: [0x2A, 0x2A, 0x2E],
                strong: [0x38, 0x38, 0x3D],
                border: [255, 255, 255],
                border_a: 0.09,
                border_strong: [255, 255, 255],
                border_strong_a: 0.16,
                hover: [255, 255, 255],
                hover_a: 0.075,
                text_1: [0xFF, 0xFF, 0xFF],
                text_2: [0xD6, 0xD6, 0xDE],
                text_3: [0xA8, 0xA8, 0xB3],
                warn: [0xD9, 0x9B, 0x38],
                warn_bg: [0xD9, 0x9B, 0x38],
                warn_bg_a: 0.14,
                warn_border: [0xD9, 0x9B, 0x38],
                warn_border_a: 0.34,
                danger: [0xFF, 0x94, 0x8E],
                danger_bg: [0x3C, 0x22, 0x24],
                danger_border: [0x7C, 0x38, 0x37],
            }
        } else {
            Self {
                bg: [0xFF, 0xFF, 0xFF],
                field_bg: [0xF7, 0xF7, 0xFA],
                elev_bg: [0xFF, 0xFF, 0xFF],
                strong: [0xE5, 0xE5, 0xEA],
                border: [0, 0, 0],
                border_a: 0.09,
                border_strong: [0, 0, 0],
                border_strong_a: 0.15,
                hover: [0, 0, 0],
                hover_a: 0.055,
                text_1: [0x11, 0x11, 0x14],
                text_2: [0x3A, 0x3A, 0x42],
                text_3: [0x57, 0x57, 0x61],
                warn: [0x8F, 0x5D, 0x0A],
                warn_bg: [0xD9, 0x9B, 0x38],
                warn_bg_a: 0.13,
                warn_border: [0x8F, 0x5D, 0x0A],
                warn_border_a: 0.28,
                danger: [0xB4, 0x23, 0x18],
                danger_bg: [0xFD, 0xF1, 0xF0],
                danger_border: [0xDF, 0xA9, 0xA4],
            }
        }
    }
}

// Use explicit Segoe UI Semibold face so GDI matches kr-ui's seguisb.ttf instead of bold 700.
fn make_font(height_px: i32, semibold: bool) -> HFONT {
    let face: Vec<u16> = if semibold {
        "Segoe UI Semibold\0".encode_utf16().collect()
    } else {
        "Segoe UI\0".encode_utf16().collect()
    };
    let weight = if semibold { FW_SEMIBOLD.0 } else { FW_NORMAL.0 };
    unsafe {
        CreateFontW(
            -height_px,
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            CLEARTYPE_QUALITY,
            0,
            PCWSTR(face.as_ptr()),
        )
    }
}

unsafe fn measure_width(hdc: HDC, text: &str) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut sz = SIZE::default();
    let _ = unsafe { GetTextExtentPoint32W(hdc, &wide, &mut sz) };
    sz.cx
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    rect: &mut RECT,
    color: [u8; 3],
    flags: DRAW_TEXT_FORMAT,
) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        SetTextColor(hdc, cref(color));
        DrawTextW(hdc, &mut wide, rect, DT_SINGLELINE | DT_VCENTER | flags);
    }
}

pub(super) fn paint_popup(hdc: HDC, st: &PopupState) {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: st.width,
            // Negative height creates a top-down DIB so canvas coordinates match GDI.
            biHeight: -st.height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    unsafe {
        let mem_dc = CreateCompatibleDC(Some(hdc));
        if mem_dc.is_invalid() {
            return;
        }
        let Ok(dib) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            return;
        };
        if bits_ptr.is_null() {
            let _ = DeleteObject(dib.into());
            let _ = DeleteDC(mem_dc);
            return;
        }
        let old_bmp = SelectObject(mem_dc, dib.into());
        let len = (st.width as usize) * (st.height as usize) * 4;
        let bits = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, len);
        paint_popup_inner(mem_dc, bits, st);
        let _ = BitBlt(hdc, 0, 0, st.width, st.height, Some(mem_dc), 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(mem_dc);
    }
}

fn paint_popup_inner(hdc: HDC, bits: &mut [u8], st: &PopupState) {
    let pal = Palette::for_theme(st.dark);
    let scale = st.scale;
    let outer_pad = (8.0 * scale).round();
    let pad_line = outer_pad as i32;
    let mut canvas = Canvas::new(bits, st.width, st.height);
    canvas.clear(pal.bg);
    canvas.stroke_rounded_rect(
        0.0,
        0.0,
        st.width as f32,
        st.height as f32,
        14.0 * scale,
        scale.max(1.0),
        pal.border_strong,
        pal.border_strong_a,
    );

    let title_font = make_font((13.0 * scale).round() as i32, true);
    let sub_font = make_font((11.5 * scale).round() as i32, false);
    let update_font = make_font((12.0 * scale).round() as i32, true);
    let tag_font = make_font((11.0 * scale).round() as i32, true);
    let item_font = make_font((12.5 * scale).round() as i32, false);
    let kbd_font = make_font((10.5 * scale).round() as i32, false);

    struct PillLayout {
        idx: usize,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        is_tag: bool,
    }
    let mut pills = Vec::with_capacity(4);
    let orig_font = unsafe { SelectObject(hdc, kbd_font.into()) };
    for (idx, item) in st.items.iter().enumerate() {
        let rc = st.rects[idx];
        let mid_y = (rc.top + rc.bottom) as f32 * 0.5;
        if item.is_update && !item.update_tag.is_empty() {
            unsafe {
                SelectObject(hdc, tag_font.into());
            }
            let tw = unsafe { measure_width(hdc, &item.update_tag) } as f32;
            let pw = tw + 12.0 * scale;
            let ph = 18.0 * scale;
            let x1 = rc.right as f32 - 10.0 * scale;
            pills.push(PillLayout {
                idx,
                x0: x1 - pw,
                y0: mid_y - ph * 0.5,
                x1,
                y1: mid_y + ph * 0.5,
                is_tag: true,
            });
            unsafe {
                SelectObject(hdc, kbd_font.into());
            }
        } else if !item.shortcut.is_empty() {
            let tw = unsafe { measure_width(hdc, &item.shortcut) } as f32;
            let pw = tw + 12.0 * scale;
            let ph = 18.0 * scale;
            let right_reserve = if item.has_switch {
                9.0 * scale + 30.0 * scale + 8.0 * scale
            } else {
                9.0 * scale
            };
            let x1 = rc.right as f32 - right_reserve;
            pills.push(PillLayout {
                idx,
                x0: x1 - pw,
                y0: mid_y - ph * 0.5,
                x1,
                y1: mid_y + ph * 0.5,
                is_tag: false,
            });
        }
    }

    for (idx, item) in st.items.iter().enumerate() {
        let rc = st.rects[idx];
        let selected = st.hover_idx == Some(idx) && is_selectable(item);
        let x0 = rc.left as f32;
        let y0 = rc.top as f32;
        let x1 = rc.right as f32;
        let y1 = rc.bottom as f32;

        if item.sep_before {
            let sep_y = rc.top - (7.0 * scale).round() as i32;
            canvas.fill_rect(
                pad_line + (8.0 * scale).round() as i32,
                sep_y,
                st.width - pad_line - (8.0 * scale).round() as i32,
                sep_y + 1,
                pal.border,
                pal.border_a,
            );
        }

        if item.is_header {
            let r = 10.0 * scale;
            canvas.fill_header_card(x0, y0, x1, y1, r, st.dark, st.accent, st.accent_2);
            canvas.stroke_rounded_rect(x0, y0, x1, y1, r, scale.max(1.0), pal.border, pal.border_a);

            let cov_s = 38.0 * scale;
            let cx0 = x0 + 10.0 * scale;
            let cy0 = y0 + 10.0 * scale;
            let cr = 8.0 * scale;
            canvas.fill_rounded_rect(cx0, cy0, cx0 + cov_s, cy0 + cov_s, cr, pal.elev_bg, 1.0);
            if let Some((sw, sh, ref rgba)) = st.cover {
                canvas.blit_rounded_rgba(cx0, cy0, cx0 + cov_s, cy0 + cov_s, cr, sw, sh, rgba);
            } else if let Some((sw, sh, ref rgba)) = st.app_icon {
                canvas.blit_rounded_rgba(cx0, cy0, cx0 + cov_s, cy0 + cov_s, cr, sw, sh, rgba);
            }
            canvas.stroke_rounded_rect(
                cx0,
                cy0,
                cx0 + cov_s,
                cy0 + cov_s,
                cr,
                scale.max(1.0),
                pal.border,
                pal.border_a,
            );

            canvas.draw_status_dot(x1 - 14.0 * scale, cy0 + cov_s * 0.5, scale, st.playing);

            let bar_y0 = cy0 + cov_s + 9.0 * scale;
            let bar_y1 = bar_y0 + 3.0 * scale;
            canvas.fill_progress_bar(
                x0 + 10.0 * scale,
                bar_y0,
                x1 - 10.0 * scale,
                bar_y1,
                st.progress,
                pal.strong,
                st.accent,
                st.accent_2,
            );
            continue;
        }

        if item.is_update {
            let r = 9.0 * scale;
            let bg_a = if selected {
                (pal.warn_bg_a * 1.45).min(0.28)
            } else {
                pal.warn_bg_a
            };
            canvas.fill_rounded_rect(x0, y0, x1, y1, r, pal.warn_bg, bg_a);
            canvas.stroke_rounded_rect(
                x0,
                y0,
                x1,
                y1,
                r,
                scale.max(1.0),
                pal.warn_border,
                pal.warn_border_a,
            );
            let mid_y = (y0 + y1) * 0.5;
            canvas.draw_icon(item.icon, x0 + 17.0 * scale, mid_y, 14.0 * scale, pal.warn);
            if let Some(p) = pills.iter().find(|p| p.idx == idx && p.is_tag) {
                canvas.fill_rounded_rect(p.x0, p.y0, p.x1, p.y1, 5.0 * scale, pal.warn, 0.18);
            }
            continue;
        }

        if selected {
            let r = 8.0 * scale;
            if item.is_danger {
                canvas.fill_rounded_rect(x0, y0, x1, y1, r, pal.danger_bg, 1.0);
                canvas.stroke_rounded_rect(
                    x0,
                    y0,
                    x1,
                    y1,
                    r,
                    scale.max(1.0),
                    pal.danger_border,
                    1.0,
                );
            } else {
                canvas.fill_rounded_rect(x0, y0, x1, y1, r, pal.hover, pal.hover_a);
            }
        }

        let mid_y = (y0 + y1) * 0.5;
        let icon_col = if item.is_danger && selected {
            pal.danger
        } else if item.active_icon {
            st.accent
        } else if selected {
            pal.text_1
        } else {
            pal.text_3
        };
        canvas.draw_icon(item.icon, x0 + 16.5 * scale, mid_y, 15.0 * scale, icon_col);

        if let Some(p) = pills.iter().find(|p| p.idx == idx && !p.is_tag) {
            canvas.fill_rounded_rect(p.x0, p.y0, p.x1, p.y1, 5.0 * scale, pal.field_bg, 1.0);
            canvas.stroke_rounded_rect(
                p.x0,
                p.y0,
                p.x1,
                p.y1,
                5.0 * scale,
                scale.max(1.0),
                pal.border,
                pal.border_a,
            );
        }

        if item.has_switch {
            let sw_x0 = x1 - 9.0 * scale - 30.0 * scale;
            let track_on = if selected {
                mix_rgb(st.accent_btn, [255, 255, 255], 0.12)
            } else {
                st.accent_btn
            };
            canvas.draw_mini_switch(
                sw_x0,
                mid_y,
                scale,
                item.checked,
                track_on,
                pal.strong,
                pal.border,
                pal.border_a,
            );
        }
    }

    unsafe {
        SetBkMode(hdc, TRANSPARENT);
    }

    for (idx, item) in st.items.iter().enumerate() {
        let rc = st.rects[idx];
        let selected = st.hover_idx == Some(idx) && is_selectable(item);

        if item.is_header {
            let text_l = rc.left + (58.0 * scale).round() as i32;
            let text_r = rc.right - (26.0 * scale).round() as i32;
            let mut tr = RECT {
                left: text_l,
                top: rc.top + (11.0 * scale).round() as i32,
                right: text_r,
                bottom: rc.top + (30.0 * scale).round() as i32,
            };
            let mut sr = RECT {
                left: text_l,
                top: rc.top + (29.0 * scale).round() as i32,
                right: text_r,
                bottom: rc.top + (47.0 * scale).round() as i32,
            };
            unsafe {
                SelectObject(hdc, title_font.into());
                draw_text(
                    hdc,
                    &item.label,
                    &mut tr,
                    pal.text_1,
                    DT_LEFT | DT_END_ELLIPSIS,
                );
                SelectObject(hdc, sub_font.into());
                draw_text(
                    hdc,
                    &item.subtext,
                    &mut sr,
                    pal.text_3,
                    DT_LEFT | DT_END_ELLIPSIS,
                );
            }
            continue;
        }

        if item.is_update {
            let tag_pill = pills.iter().find(|p| p.idx == idx && p.is_tag);
            let right = tag_pill.map_or(rc.right - (10.0 * scale).round() as i32, |p| {
                p.x0.round() as i32 - (8.0 * scale).round() as i32
            });
            let mut lr = RECT {
                left: rc.left + (32.0 * scale).round() as i32,
                top: rc.top,
                right,
                bottom: rc.bottom,
            };
            unsafe {
                SelectObject(hdc, update_font.into());
                draw_text(
                    hdc,
                    &item.label,
                    &mut lr,
                    pal.warn,
                    DT_LEFT | DT_END_ELLIPSIS,
                );
                if let Some(p) = tag_pill {
                    let mut pr = RECT {
                        left: p.x0.round() as i32,
                        top: p.y0.round() as i32,
                        right: p.x1.round() as i32,
                        bottom: p.y1.round() as i32,
                    };
                    SelectObject(hdc, tag_font.into());
                    draw_text(hdc, &item.update_tag, &mut pr, pal.warn, DT_CENTER);
                }
            }
            continue;
        }

        let kbd_pill = pills.iter().find(|p| p.idx == idx && !p.is_tag);
        let right = if let Some(p) = kbd_pill {
            p.x0.round() as i32 - (8.0 * scale).round() as i32
        } else if item.has_switch {
            rc.right - (47.0 * scale).round() as i32
        } else {
            rc.right - (9.0 * scale).round() as i32
        };
        let mut lr = RECT {
            left: rc.left + (33.0 * scale).round() as i32,
            top: rc.top,
            right,
            bottom: rc.bottom,
        };
        let label_col = if item.is_danger && selected {
            pal.danger
        } else if selected {
            pal.text_1
        } else {
            pal.text_2
        };
        unsafe {
            SelectObject(hdc, item_font.into());
            draw_text(
                hdc,
                &item.label,
                &mut lr,
                label_col,
                DT_LEFT | DT_END_ELLIPSIS,
            );
            if let Some(p) = kbd_pill {
                let mut pr = RECT {
                    left: p.x0.round() as i32,
                    top: p.y0.round() as i32,
                    right: p.x1.round() as i32,
                    bottom: p.y1.round() as i32,
                };
                SelectObject(hdc, kbd_font.into());
                draw_text(hdc, &item.shortcut, &mut pr, pal.text_3, DT_CENTER);
            }
        }
    }

    unsafe {
        SelectObject(hdc, orig_font);
        let _ = DeleteObject(title_font.into());
        let _ = DeleteObject(sub_font.into());
        let _ = DeleteObject(update_font.into());
        let _ = DeleteObject(tag_font.into());
        let _ = DeleteObject(item_font.into());
        let _ = DeleteObject(kbd_font.into());
    }
}
