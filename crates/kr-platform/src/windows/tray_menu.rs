//! Custom owner-drawn Win32 tray popup menu matching Kashi Rhythm's Neutral Studio theme.

use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CreateFontW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DT_END_ELLIPSIS,
    DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FONT_CLIP_PRECISION,
    FONT_OUTPUT_PRECISION, FW_NORMAL, FW_SEMIBOLD, FillRect, HFONT, LineTo, MoveToEx, PS_SOLID,
    RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, MENUINFO, MF_OWNERDRAW, MF_SEPARATOR,
    MIM_BACKGROUND, SetForegroundWindow, SetMenuInfo, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RETURNCMD, TrackPopupMenu,
};
use windows::core::PCWSTR;

use crate::traits::TrayAction;
use crate::windows::overlay::{is_auto_start_enabled, system_prefers_dark};

pub const MENU_HEADER: usize = 1000;
pub const MENU_UPDATE: usize = 1009;
pub const MENU_TOGGLE: usize = 1001;
pub const MENU_SYNC_PAUSE: usize = 1007;
pub const MENU_COPY_LYRIC: usize = 1008;
pub const MENU_SCREENSAVER: usize = 1006;
pub const MENU_PREVIEW_NOTCH: usize = 1002;
pub const MENU_AUTO_START: usize = 1003;
pub const MENU_SETTINGS: usize = 1004;
pub const MENU_QUIT: usize = 1005;

const CF_UNICODETEXT_ID: u32 = 13;

#[derive(Clone)]
struct MenuItemSpec {
    id: usize,
    label: String,
    shortcut: String,
    subtext: String,
    checked: bool,
    is_header: bool,
    is_update: bool,
    is_danger: bool,
}

#[derive(Default)]
struct MenuState {
    dark: bool,
    dpi_scale: f32,
    items: Vec<MenuItemSpec>,
}

thread_local! {
    static MENU_STATE: RefCell<MenuState> = RefCell::new(MenuState::default());
    static TRAY_TRACK: RefCell<(String, String)> = const { RefCell::new((String::new(), String::new())) };
    static TRAY_SYNC_PAUSED: RefCell<bool> = const { RefCell::new(false) };
    static TRAY_UPDATE_TAG: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn set_tray_track(title: &str, artist: &str) {
    TRAY_TRACK.with(|c| *c.borrow_mut() = (title.to_owned(), artist.to_owned()));
}

pub fn set_tray_sync_paused(paused: bool) {
    TRAY_SYNC_PAUSED.with(|c| *c.borrow_mut() = paused);
}

pub fn set_tray_update(tag: Option<&str>) {
    TRAY_UPDATE_TAG.with(|c| *c.borrow_mut() = tag.map(str::to_owned));
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

struct Palette {
    bg: COLORREF,
    hover: COLORREF,
    text: COLORREF,
    muted: COLORREF,
    sep: COLORREF,
    accent: COLORREF,
    update: COLORREF,
    danger: COLORREF,
}

impl Palette {
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: rgb(0x1B, 0x1B, 0x1B),
                hover: rgb(0x2A, 0x2A, 0x2A),
                text: rgb(0xED, 0xED, 0xED),
                muted: rgb(0x94, 0x94, 0x94),
                sep: rgb(0x2F, 0x2F, 0x2F),
                accent: rgb(0xED, 0xED, 0xED),
                update: rgb(0xE5, 0xA9, 0x3D),
                danger: rgb(0xE0, 0x6C, 0x75),
            }
        } else {
            Self {
                bg: rgb(0xF8, 0xF7, 0xF5),
                hover: rgb(0xEA, 0xE7, 0xE1),
                text: rgb(0x1A, 0x1A, 0x1A),
                muted: rgb(0x66, 0x66, 0x66),
                sep: rgb(0xE0, 0xDC, 0xD5),
                accent: rgb(0x1A, 0x1A, 0x1A),
                update: rgb(0xB8, 0x7A, 0x14),
                danger: rgb(0xC2, 0x3B, 0x45),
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

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn handle_measure_item(mis: &mut MEASUREITEMSTRUCT) -> bool {
    let id = mis.itemID as usize;
    let found = MENU_STATE.with(|cell| {
        let st = cell.borrow();
        let item = st.items.iter().find(|it| it.id == id)?;
        let scale = st.dpi_scale.max(1.0);
        let width = (252.0 * scale).round() as u32;
        let height = if item.is_header {
            (46.0 * scale).round() as u32
        } else {
            (32.0 * scale).round() as u32
        };
        Some((width, height))
    });
    if let Some((w, h)) = found {
        mis.itemWidth = w;
        mis.itemHeight = h;
        return true;
    }
    false
}

pub fn handle_draw_item(dis: &DRAWITEMSTRUCT) -> bool {
    let id = dis.itemID as usize;
    let info = MENU_STATE.with(|cell| {
        let st = cell.borrow();
        let item = st.items.iter().find(|it| it.id == id)?.clone();
        Some((item, st.dark, st.dpi_scale.max(1.0)))
    });
    let Some((item, dark, scale)) = info else {
        return false;
    };

    let pal = Palette::for_theme(dark);
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let selected = (dis.itemState.0 & ODS_SELECTED.0) != 0 && !item.is_header;
    let pad_x = (12.0 * scale).round() as i32;
    let radius = (6.0 * scale).round() as i32;

    unsafe {
        let bg_brush = CreateSolidBrush(pal.bg);
        FillRect(hdc, &rc, bg_brush);
        let _ = DeleteObject(bg_brush.into());

        if selected {
            let hover_rc = RECT {
                left: rc.left + (4.0 * scale).round() as i32,
                top: rc.top + (2.0 * scale).round() as i32,
                right: rc.right - (4.0 * scale).round() as i32,
                bottom: rc.bottom - (2.0 * scale).round() as i32,
            };
            let hover_brush = CreateSolidBrush(pal.hover);
            let hover_pen = CreatePen(PS_SOLID, 1, pal.hover);
            let old_b = SelectObject(hdc, hover_brush.into());
            let old_p = SelectObject(hdc, hover_pen.into());
            let _ = RoundRect(
                hdc,
                hover_rc.left,
                hover_rc.top,
                hover_rc.right,
                hover_rc.bottom,
                radius,
                radius,
            );
            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            let _ = DeleteObject(hover_brush.into());
            let _ = DeleteObject(hover_pen.into());
        }

        SetBkMode(hdc, TRANSPARENT);

        if item.is_header {
            let title_font = make_font((12.5 * scale).round() as i32, true);
            let sub_font = make_font((11.0 * scale).round() as i32, false);
            let mut tr = RECT {
                left: rc.left + pad_x,
                top: rc.top + (6.0 * scale).round() as i32,
                right: rc.right - pad_x,
                bottom: rc.top + (24.0 * scale).round() as i32,
            };
            let mut sr = RECT {
                left: rc.left + pad_x,
                top: rc.top + (23.0 * scale).round() as i32,
                right: rc.right - pad_x,
                bottom: rc.bottom - (7.0 * scale).round() as i32,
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
            let _ = MoveToEx(hdc, rc.left + pad_x, rc.bottom - 1, None);
            let _ = LineTo(hdc, rc.right - pad_x, rc.bottom - 1);
            SelectObject(hdc, old_p);
            let _ = DeleteObject(sep_pen.into());
            return true;
        }

        let dot_x = rc.left + pad_x;
        let dot_size = (6.0 * scale).round() as i32;
        let mid_y = (rc.top + rc.bottom) / 2;
        if item.checked || item.is_update {
            let color = if item.is_update {
                pal.update
            } else {
                pal.accent
            };
            let dot_brush = CreateSolidBrush(color);
            let dot_pen = CreatePen(PS_SOLID, 1, color);
            let old_b = SelectObject(hdc, dot_brush.into());
            let old_p = SelectObject(hdc, dot_pen.into());
            let _ = RoundRect(
                hdc,
                dot_x,
                mid_y - dot_size / 2,
                dot_x + dot_size,
                mid_y + dot_size / 2 + 1,
                dot_size,
                dot_size,
            );
            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            let _ = DeleteObject(dot_brush.into());
            let _ = DeleteObject(dot_pen.into());
        }

        let text_left = rc.left + pad_x + (14.0 * scale).round() as i32;
        let shortcut_w = if item.shortcut.is_empty() {
            0
        } else {
            (78.0 * scale).round() as i32
        };
        let mut lr = RECT {
            left: text_left,
            top: rc.top,
            right: rc.right - pad_x - shortcut_w,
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
                left: rc.right - pad_x - shortcut_w,
                top: rc.top,
                right: rc.right - pad_x,
                bottom: rc.bottom,
            };
            let small_font = make_font((11.0 * scale).round() as i32, false);
            SelectObject(hdc, small_font.into());
            SetTextColor(hdc, pal.muted);
            let mut k_wide: Vec<u16> = item.shortcut.encode_utf16().collect();
            DrawTextW(
                hdc,
                &mut k_wide,
                &mut kr,
                DT_RIGHT | DT_SINGLELINE | DT_VCENTER,
            );
            SelectObject(hdc, font.into());
            let _ = DeleteObject(small_font.into());
        }

        SelectObject(hdc, old_f);
        let _ = DeleteObject(font.into());
    }
    true
}

pub fn show_styled_tray_menu(
    hwnd: HWND,
    overlay_visible: bool,
    screensaver_open: bool,
) -> Option<TrayAction> {
    let dark = system_prefers_dark().unwrap_or(true);
    let pal = Palette::for_theme(dark);
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    let dpi_scale = dpi as f32 / 96.0;
    let (track_title, track_artist) = TRAY_TRACK.with(|c| c.borrow().clone());
    let sync_paused = TRAY_SYNC_PAUSED.with(|c| *c.borrow());
    let update_tag = TRAY_UPDATE_TAG.with(|c| c.borrow().clone());
    let auto_start_on = is_auto_start_enabled();

    let header_title = if track_title.trim().is_empty() {
        "Kashi Rhythm".to_owned()
    } else {
        track_title
    };
    let header_sub = if track_artist.trim().is_empty() {
        if header_title == "Kashi Rhythm" {
            "Idle".to_owned()
        } else {
            "Now playing".to_owned()
        }
    } else {
        track_artist
    };

    let mut items = vec![MenuItemSpec {
        id: MENU_HEADER,
        label: header_title,
        shortcut: String::new(),
        subtext: header_sub,
        checked: false,
        is_header: true,
        is_update: false,
        is_danger: false,
    }];

    if let Some(tag) = update_tag {
        items.push(MenuItemSpec {
            id: MENU_UPDATE,
            label: format!("Update available: {tag}"),
            shortcut: String::new(),
            subtext: String::new(),
            checked: false,
            is_header: false,
            is_update: true,
            is_danger: false,
        });
    }

    items.extend([
        MenuItemSpec {
            id: MENU_TOGGLE,
            label: if overlay_visible {
                "Hide Lyrics".to_owned()
            } else {
                "Show Lyrics".to_owned()
            },
            shortcut: "Ctrl+Alt+L".to_owned(),
            subtext: String::new(),
            checked: overlay_visible,
            is_header: false,
            is_update: false,
            is_danger: false,
        },
        MenuItemSpec {
            id: MENU_SYNC_PAUSE,
            label: if sync_paused {
                "Resume Lyric Sync".to_owned()
            } else {
                "Pause Lyric Sync".to_owned()
            },
            shortcut: String::new(),
            subtext: String::new(),
            checked: sync_paused,
            is_header: false,
            is_update: false,
            is_danger: false,
        },
        MenuItemSpec {
            id: MENU_COPY_LYRIC,
            label: "Copy Lyric Line".to_owned(),
            shortcut: String::new(),
            subtext: String::new(),
            checked: false,
            is_header: false,
            is_update: false,
            is_danger: false,
        },
        MenuItemSpec {
            id: MENU_SCREENSAVER,
            label: if screensaver_open {
                "Close Screen Saver".to_owned()
            } else {
                "Open Screen Saver".to_owned()
            },
            shortcut: "Ctrl+Alt+F".to_owned(),
            subtext: String::new(),
            checked: screensaver_open,
            is_header: false,
            is_update: false,
            is_danger: false,
        },
        MenuItemSpec {
            id: MENU_PREVIEW_NOTCH,
            label: "Preview Notch".to_owned(),
            shortcut: String::new(),
            subtext: String::new(),
            checked: false,
            is_header: false,
            is_update: false,
            is_danger: false,
        },
        MenuItemSpec {
            id: MENU_AUTO_START,
            label: "Run on Startup".to_owned(),
            shortcut: String::new(),
            subtext: String::new(),
            checked: auto_start_on,
            is_header: false,
            is_update: false,
            is_danger: false,
        },
        MenuItemSpec {
            id: MENU_SETTINGS,
            label: "Settings...".to_owned(),
            shortcut: String::new(),
            subtext: String::new(),
            checked: false,
            is_header: false,
            is_update: false,
            is_danger: false,
        },
        MenuItemSpec {
            id: MENU_QUIT,
            label: "Quit".to_owned(),
            shortcut: String::new(),
            subtext: String::new(),
            checked: false,
            is_header: false,
            is_update: false,
            is_danger: true,
        },
    ]);

    MENU_STATE.with(|cell| {
        *cell.borrow_mut() = MenuState {
            dark,
            dpi_scale,
            items: items.clone(),
        };
    });

    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return None;
        };
        let bg_brush = CreateSolidBrush(pal.bg);
        let mi = MENUINFO {
            cbSize: std::mem::size_of::<MENUINFO>() as u32,
            fMask: MIM_BACKGROUND,
            hbrBack: bg_brush,
            ..Default::default()
        };
        let _ = SetMenuInfo(menu, &mi);

        for item in &items {
            if item.id == MENU_QUIT {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            }
            let _ = AppendMenuW(menu, MF_OWNERDRAW, item.id, PCWSTR::null());
        }

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let selected = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let _ = DeleteObject(bg_brush.into());

        match selected.0 as usize {
            MENU_TOGGLE => Some(TrayAction::ToggleOverlay),
            MENU_SYNC_PAUSE => Some(TrayAction::ToggleSyncPause),
            MENU_COPY_LYRIC => Some(TrayAction::CopyLyricLine),
            MENU_SCREENSAVER => Some(TrayAction::ToggleScreensaver),
            MENU_PREVIEW_NOTCH => Some(TrayAction::PreviewNotch),
            MENU_AUTO_START => Some(TrayAction::ToggleAutoStart),
            MENU_SETTINGS => Some(TrayAction::OpenSettings),
            MENU_UPDATE => Some(TrayAction::OpenUpdate),
            MENU_QUIT => Some(TrayAction::Quit),
            _ => None,
        }
    }
}

pub fn copy_text_to_clipboard(hwnd: HWND, text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let wide = to_wide(text);
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let res = SetClipboardData(
            CF_UNICODETEXT_ID,
            Some(windows::Win32::Foundation::HANDLE(hmem.0)),
        );
        let _ = CloseClipboard();
        res.is_ok()
    }
}
