mod items;
mod paint;
mod raster;

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateRoundRectRgn, EndPaint, GetMonitorInfoW, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, PAINTSTRUCT, SetWindowRgn,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, LoadCursorW, MSG, PostQuitMessage, RegisterClassW, SW_SHOW,
    SWP_SHOWWINDOW, SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow, TranslateMessage,
    WA_INACTIVE, WM_ACTIVATE, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR};

use crate::traits::TrayAction;
use crate::windows::overlay::{is_auto_start_enabled, system_prefers_dark};

use self::items::{MenuItemSpec, action_for_id, build_items, compute_layout};
use self::paint::paint_popup;

const WM_MOUSELEAVE_ID: u32 = 0x02A3;
const CF_UNICODETEXT_ID: u32 = 13;

const DEFAULT_ACCENT: [u8; 3] = [0x5C, 0x9A, 0xE2];
const DEFAULT_ACCENT_BTN: [u8; 3] = [0x2F, 0x69, 0xB2];
const DEFAULT_ACCENT_2: [u8; 3] = [0x1D, 0x2F, 0x4A];

struct PopupState {
    dark: bool,
    scale: f32,
    width: i32,
    height: i32,
    accent: [u8; 3],
    accent_btn: [u8; 3],
    accent_2: [u8; 3],
    progress: f32,
    playing: bool,
    cover: Option<(u32, u32, Vec<u8>)>,
    app_icon: Option<(u32, u32, Vec<u8>)>,
    items: Vec<MenuItemSpec>,
    rects: Vec<RECT>,
    hover_idx: Option<usize>,
    selected_id: Option<usize>,
    tracking_leave: bool,
    closed: bool,
}

thread_local! {
    static POPUP: RefCell<Option<PopupState>> = const { RefCell::new(None) };
    static TRAY_TRACK: RefCell<(String, String)> = const { RefCell::new((String::new(), String::new())) };
    static TRAY_SYNC_PAUSED: RefCell<bool> = const { RefCell::new(false) };
    static TRAY_UPDATE_TAG: RefCell<Option<String>> = const { RefCell::new(None) };
    static TRAY_DARK: RefCell<Option<bool>> = const { RefCell::new(None) };
    static TRAY_APP_ICON: RefCell<Option<(u32, u32, Vec<u8>)>> = const { RefCell::new(None) };
    static TRAY_COVER: RefCell<Option<(u32, u32, Vec<u8>)>> = const { RefCell::new(None) };
    static TRAY_ACCENT: RefCell<([u8; 3], [u8; 3], [u8; 3])> = const {
        RefCell::new((DEFAULT_ACCENT, DEFAULT_ACCENT_BTN, DEFAULT_ACCENT_2))
    };
    static TRAY_PROGRESS: RefCell<f32> = const { RefCell::new(0.0) };
    static TRAY_PLAYING: RefCell<bool> = const { RefCell::new(false) };
    static CLASS_REGISTERED: RefCell<bool> = const { RefCell::new(false) };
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

pub fn set_tray_dark(dark: bool) {
    TRAY_DARK.with(|c| *c.borrow_mut() = Some(dark));
}

pub fn set_tray_app_icon(width: u32, height: u32, rgba: Vec<u8>) {
    TRAY_APP_ICON.with(|c| *c.borrow_mut() = Some((width, height, rgba)));
}

pub fn set_tray_cover(cover: Option<(u32, u32, Vec<u8>)>) {
    TRAY_COVER.with(|c| *c.borrow_mut() = cover);
}

pub fn set_tray_accent(accent: [u8; 3], accent_btn: [u8; 3], accent_2: [u8; 3]) {
    TRAY_ACCENT.with(|c| *c.borrow_mut() = (accent, accent_btn, accent_2));
}

pub fn set_tray_playback(progress_frac: f32, playing: bool) {
    let frac = progress_frac.clamp(0.0, 1.0);
    TRAY_PROGRESS.with(|c| *c.borrow_mut() = frac);
    TRAY_PLAYING.with(|c| *c.borrow_mut() = playing);
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_selectable(item: &MenuItemSpec) -> bool {
    !item.is_header
}

fn hit_test(st: &PopupState, x: i32, y: i32) -> Option<usize> {
    st.rects
        .iter()
        .enumerate()
        .find(|(idx, rc)| {
            x >= rc.left
                && x < rc.right
                && y >= rc.top
                && y < rc.bottom
                && st.items.get(*idx).is_some_and(is_selectable)
        })
        .map(|(idx, _)| idx)
}

fn move_hover(st: &mut PopupState, dir: i32) {
    let selectable: Vec<usize> = st
        .items
        .iter()
        .enumerate()
        .filter(|(_, it)| is_selectable(it))
        .map(|(i, _)| i)
        .collect();
    if selectable.is_empty() {
        return;
    }
    let next = match st
        .hover_idx
        .and_then(|cur| selectable.iter().position(|&i| i == cur))
    {
        Some(pos) => {
            let len = selectable.len() as i32;
            let idx = (pos as i32 + dir).rem_euclid(len) as usize;
            selectable[idx]
        }
        None => {
            if dir >= 0 {
                selectable[0]
            } else {
                selectable[selectable.len() - 1]
            }
        }
    };
    st.hover_idx = Some(next);
}

fn close_popup(hwnd: HWND) {
    unsafe {
        let _ = DestroyWindow(hwnd);
        PostQuitMessage(0);
    }
}

unsafe extern "system" fn popup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SETCURSOR => {
            let over_item = POPUP.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .is_some_and(|st| st.hover_idx.is_some())
            });
            let id = if over_item { IDC_HAND } else { IDC_ARROW };
            unsafe {
                if let Ok(cursor) = LoadCursorW(None, id) {
                    SetCursor(Some(cursor));
                }
            }
            LRESULT(1)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            POPUP.with(|cell| {
                if let Some(st) = cell.borrow().as_ref() {
                    paint_popup(hdc, st);
                }
            });
            let _ = unsafe { EndPaint(hwnd, &ps) };
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut repaint = false;
            let mut need_track = false;
            POPUP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if !st.tracking_leave {
                        st.tracking_leave = true;
                        need_track = true;
                    }
                    let next = hit_test(st, x, y);
                    if next != st.hover_idx {
                        st.hover_idx = next;
                        repaint = true;
                    }
                }
            });
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut tme);
                }
            }
            if repaint {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_ID => {
            let mut repaint = false;
            POPUP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.tracking_leave = false;
                    if st.hover_idx.is_some() {
                        st.hover_idx = None;
                        repaint = true;
                    }
                }
            });
            if repaint {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut close = false;
            POPUP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut()
                    && let Some(idx) = hit_test(st, x, y)
                {
                    st.selected_id = Some(st.items[idx].id);
                    st.closed = true;
                    close = true;
                }
            });
            if close {
                close_popup(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let mut close = false;
            let mut repaint = false;
            POPUP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if vk == VK_ESCAPE.0 {
                        st.closed = true;
                        close = true;
                    } else if vk == VK_RETURN.0 {
                        if let Some(idx) = st.hover_idx {
                            st.selected_id = Some(st.items[idx].id);
                        }
                        st.closed = true;
                        close = true;
                    } else if vk == VK_DOWN.0 {
                        move_hover(st, 1);
                        repaint = true;
                    } else if vk == VK_UP.0 {
                        move_hover(st, -1);
                        repaint = true;
                    }
                }
            });
            if close {
                close_popup(hwnd);
            } else if repaint {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                let mut close = false;
                POPUP.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut()
                        && !st.closed
                    {
                        st.closed = true;
                        close = true;
                    }
                });
                if close {
                    close_popup(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            let mut close = false;
            POPUP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut()
                    && !st.closed
                {
                    st.closed = true;
                    close = true;
                }
            });
            if close {
                close_popup(hwnd);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP | WM_MOUSEWHEEL => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn show_styled_tray_menu(
    owner: HWND,
    overlay_visible: bool,
    screensaver_open: bool,
) -> Option<TrayAction> {
    let dark = TRAY_DARK
        .with(|c| *c.borrow())
        .or_else(system_prefers_dark)
        .unwrap_or(true);
    let dpi = unsafe { GetDpiForWindow(owner) }.max(96);
    let scale = dpi as f32 / 96.0;
    let (track_title, track_artist) = TRAY_TRACK.with(|c| c.borrow().clone());
    let sync_paused = TRAY_SYNC_PAUSED.with(|c| *c.borrow());
    let update_tag = TRAY_UPDATE_TAG.with(|c| c.borrow().clone());
    let (accent, accent_btn, accent_2) = TRAY_ACCENT.with(|c| *c.borrow());
    let progress = TRAY_PROGRESS.with(|c| *c.borrow());
    let playing = TRAY_PLAYING.with(|c| *c.borrow());
    let cover = TRAY_COVER.with(|c| c.borrow().clone());
    let app_icon = TRAY_APP_ICON.with(|c| c.borrow().clone());
    let auto_start_on = is_auto_start_enabled();

    let items = build_items(
        overlay_visible,
        screensaver_open,
        sync_paused,
        auto_start_on,
        track_title,
        track_artist,
        update_tag,
    );
    let (width, height, rects) = compute_layout(&items, scale);

    let class_name = HSTRING::from("KashiRhythmTrayPopup");
    unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        CLASS_REGISTERED.with(|cell| {
            if !*cell.borrow() {
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(popup_wnd_proc),
                    hInstance: hinstance,
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    lpszClassName: PCWSTR(class_name.as_ptr()),
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);
                *cell.borrow_mut() = true;
            }
        });

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut x, mut top) = (pt.x, pt.y - height);
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let wa = mi.rcWork;
            let margin = (8.0 * scale).round() as i32;
            if x + width > wa.right - margin {
                x = wa.right - width - margin;
            }
            if x < wa.left + margin {
                x = wa.left + margin;
            }
            if top < wa.top + margin {
                top = pt.y.min(wa.bottom - height - margin).max(wa.top + margin);
            }
            if top + height > wa.bottom - margin {
                top = wa.bottom - height - margin;
            }
        }

        POPUP.with(|cell| {
            *cell.borrow_mut() = Some(PopupState {
                dark,
                scale,
                width,
                height,
                accent,
                accent_btn,
                accent_2,
                progress,
                playing,
                cover,
                app_icon,
                items,
                rects,
                hover_idx: None,
                selected_id: None,
                tracking_leave: false,
                closed: false,
            });
        });

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            x,
            top,
            width,
            height,
            Some(owner),
            None,
            Some(hinstance),
            None,
        ) else {
            return None;
        };

        let pref = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
        let dwm_ok = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        )
        .is_ok();
        if !dwm_ok {
            let d = (28.0 * scale).round() as i32;
            let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, d, d);
            let _ = SetWindowRgn(hwnd, Some(rgn), true);
        }

        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            top,
            width,
            height,
            SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let selected = POPUP.with(|cell| cell.borrow_mut().take().and_then(|st| st.selected_id));
        action_for_id(selected?)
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
