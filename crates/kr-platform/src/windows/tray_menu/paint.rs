use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CLEARTYPE_QUALITY, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DEFAULT_CHARSET, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION,
    FW_NORMAL, FW_SEMIBOLD, FillRect, HFONT, LineTo, MoveToEx, PS_SOLID, RoundRect, SRCCOPY,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::core::PCWSTR;

use super::{PopupState, is_selectable};

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

struct Palette {
    bg: COLORREF,
    border: COLORREF,
    hover: COLORREF,
    text: COLORREF,
    muted: COLORREF,
    sep: COLORREF,
    accent: COLORREF,
    update: COLORREF,
    danger: COLORREF,
}

impl Palette {
    // Matches `crates/kr-ui/src/theme.rs` Neutral Studio Dark & Light tokens.
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: rgb(0x1B, 0x1B, 0x1B),
                border: rgb(0x2E, 0x2E, 0x2E),
                hover: rgb(0x26, 0x26, 0x26),
                text: rgb(0xED, 0xED, 0xED),
                muted: rgb(0x94, 0x94, 0x94),
                sep: rgb(0x2C, 0x2C, 0x2C),
                accent: rgb(0xED, 0xED, 0xED),
                update: rgb(0xE5, 0xA9, 0x3D),
                danger: rgb(0xE0, 0x6C, 0x75),
            }
        } else {
            Self {
                bg: rgb(0xFF, 0xFF, 0xFF),
                border: rgb(0xE2, 0xDF, 0xDA),
                hover: rgb(0xF0, 0xED, 0xE8),
                text: rgb(0x14, 0x14, 0x14),
                muted: rgb(0x66, 0x66, 0x66),
                sep: rgb(0xE6, 0xE3, 0xDE),
                accent: rgb(0x14, 0x14, 0x14),
                update: rgb(0x8F, 0x5D, 0x0A),
                danger: rgb(0xB4, 0x23, 0x18),
            }
        }
    }
}

fn make_font(height_px: i32, semibold: bool) -> HFONT {
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    unsafe {
        CreateFontW(
            -height_px,
            0,
            0,
            0,
            if semibold { FW_SEMIBOLD.0 } else { FW_NORMAL.0 } as i32,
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

pub(super) fn paint_popup(hdc: windows::Win32::Graphics::Gdi::HDC, st: &PopupState) {
    unsafe {
        let mem_dc = CreateCompatibleDC(Some(hdc));
        let mem_bmp = CreateCompatibleBitmap(hdc, st.width, st.height);
        let old_bmp = SelectObject(mem_dc, mem_bmp.into());
        paint_popup_inner(mem_dc, st);
        let _ = BitBlt(hdc, 0, 0, st.width, st.height, Some(mem_dc), 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(mem_bmp.into());
        let _ = DeleteDC(mem_dc);
    }
}

fn paint_popup_inner(hdc: windows::Win32::Graphics::Gdi::HDC, st: &PopupState) {
    let pal = Palette::for_theme(st.dark);
    let scale = st.scale;
    let pad_x = (14.0 * scale).round() as i32;
    let hover_margin = (6.0 * scale).round() as i32;
    let hover_rad = (8.0 * scale).round() as i32;

    unsafe {
        let full = RECT {
            left: 0,
            top: 0,
            right: st.width,
            bottom: st.height,
        };
        let bg_brush = CreateSolidBrush(pal.bg);
        FillRect(hdc, &full, bg_brush);
        let _ = DeleteObject(bg_brush.into());

        let border_pen = CreatePen(PS_SOLID, 1, pal.border);
        let null_brush = CreateSolidBrush(pal.bg);
        let old_b = SelectObject(hdc, null_brush.into());
        let old_p = SelectObject(hdc, border_pen.into());
        let outer_rad = (12.0 * scale).round() as i32;
        let _ = RoundRect(hdc, 0, 0, st.width, st.height, outer_rad, outer_rad);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        let _ = DeleteObject(border_pen.into());
        let _ = DeleteObject(null_brush.into());

        SetBkMode(hdc, TRANSPARENT);

        for (idx, item) in st.items.iter().enumerate() {
            let rc = st.rects[idx];
            let selected = st.hover_idx == Some(idx) && is_selectable(item);

            if item.sep_before {
                let sep_y = rc.top - (5.0 * scale).round() as i32;
                let sep_pen = CreatePen(PS_SOLID, 1, pal.sep);
                let old_p = SelectObject(hdc, sep_pen.into());
                let _ = MoveToEx(hdc, pad_x, sep_y, None);
                let _ = LineTo(hdc, st.width - pad_x, sep_y);
                SelectObject(hdc, old_p);
                let _ = DeleteObject(sep_pen.into());
            }

            if selected {
                let hb = CreateSolidBrush(pal.hover);
                let hp = CreatePen(PS_SOLID, 1, pal.hover);
                let ob = SelectObject(hdc, hb.into());
                let op = SelectObject(hdc, hp.into());
                let _ = RoundRect(
                    hdc,
                    hover_margin,
                    rc.top + 1,
                    st.width - hover_margin,
                    rc.bottom - 1,
                    hover_rad,
                    hover_rad,
                );
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                let _ = DeleteObject(hb.into());
                let _ = DeleteObject(hp.into());
            }

            if item.is_header {
                let title_font = make_font((12.5 * scale).round() as i32, true);
                let sub_font = make_font((11.0 * scale).round() as i32, false);
                let mut tr = RECT {
                    left: pad_x,
                    top: rc.top + (6.0 * scale).round() as i32,
                    right: st.width - pad_x,
                    bottom: rc.top + (25.0 * scale).round() as i32,
                };
                let mut sr = RECT {
                    left: pad_x,
                    top: rc.top + (24.0 * scale).round() as i32,
                    right: st.width - pad_x,
                    bottom: rc.bottom - (6.0 * scale).round() as i32,
                };
                let old_f = SelectObject(hdc, title_font.into());
                SetTextColor(hdc, pal.text);
                let mut t_wide: Vec<u16> = item.label.encode_utf16().collect();
                DrawTextW(
                    hdc,
                    &mut t_wide,
                    &mut tr,
                    DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                );
                SelectObject(hdc, sub_font.into());
                SetTextColor(hdc, pal.muted);
                let mut s_wide: Vec<u16> = item.subtext.encode_utf16().collect();
                DrawTextW(
                    hdc,
                    &mut s_wide,
                    &mut sr,
                    DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                );
                SelectObject(hdc, old_f);
                let _ = DeleteObject(title_font.into());
                let _ = DeleteObject(sub_font.into());

                let sep_pen = CreatePen(PS_SOLID, 1, pal.sep);
                let old_p = SelectObject(hdc, sep_pen.into());
                let _ = MoveToEx(hdc, pad_x, rc.bottom + (4.0 * scale).round() as i32, None);
                let _ = LineTo(
                    hdc,
                    st.width - pad_x,
                    rc.bottom + (4.0 * scale).round() as i32,
                );
                SelectObject(hdc, old_p);
                let _ = DeleteObject(sep_pen.into());
                continue;
            }

            let dot_size = (6.0 * scale).round() as i32;
            let mid_y = (rc.top + rc.bottom) / 2;
            if item.checked || item.is_update {
                let color = if item.is_update {
                    pal.update
                } else {
                    pal.accent
                };
                let db = CreateSolidBrush(color);
                let dp = CreatePen(PS_SOLID, 1, color);
                let ob = SelectObject(hdc, db.into());
                let op = SelectObject(hdc, dp.into());
                let _ = RoundRect(
                    hdc,
                    pad_x,
                    mid_y - dot_size / 2,
                    pad_x + dot_size,
                    mid_y + dot_size / 2 + 1,
                    dot_size,
                    dot_size,
                );
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                let _ = DeleteObject(db.into());
                let _ = DeleteObject(dp.into());
            }

            let text_left = pad_x + (14.0 * scale).round() as i32;
            let shortcut_w = if item.shortcut.is_empty() {
                0
            } else {
                (78.0 * scale).round() as i32
            };
            let mut lr = RECT {
                left: text_left,
                top: rc.top,
                right: st.width - pad_x - shortcut_w,
                bottom: rc.bottom,
            };
            let font = make_font((12.5 * scale).round() as i32, item.is_update);
            let old_f = SelectObject(hdc, font.into());
            let color = if item.is_update {
                pal.update
            } else if item.is_danger && selected {
                pal.danger
            } else {
                pal.text
            };
            SetTextColor(hdc, color);
            let mut l_wide: Vec<u16> = item.label.encode_utf16().collect();
            DrawTextW(
                hdc,
                &mut l_wide,
                &mut lr,
                DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );

            if !item.shortcut.is_empty() {
                let mut kr = RECT {
                    left: st.width - pad_x - shortcut_w,
                    top: rc.top,
                    right: st.width - pad_x,
                    bottom: rc.bottom,
                };
                let sf = make_font((11.0 * scale).round() as i32, false);
                SelectObject(hdc, sf.into());
                SetTextColor(hdc, pal.muted);
                let mut k_wide: Vec<u16> = item.shortcut.encode_utf16().collect();
                DrawTextW(
                    hdc,
                    &mut k_wide,
                    &mut kr,
                    DT_RIGHT | DT_SINGLELINE | DT_VCENTER,
                );
                SelectObject(hdc, font.into());
                let _ = DeleteObject(sf.into());
            }
            SelectObject(hdc, old_f);
            let _ = DeleteObject(font.into());
        }
    }
}
