mod paint;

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
    SWP_SHOWWINDOW, SetCursor, SetForegroundWindow, SetWindowPos, TranslateMessage, WA_INACTIVE,
    WM_ACTIVATE, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR};

use crate::traits::TrayAction;
use crate::windows::overlay::{is_auto_start_enabled, system_prefers_dark};

use self::paint::paint_popup;

const MENU_HEADER: usize = 1000;

const MENU_UPDATE: usize = 1009;
const MENU_TOGGLE: usize = 1001;
const MENU_SYNC_PAUSE: usize = 1007;
const MENU_COPY_LYRIC: usize = 1008;
const MENU_SCREENSAVER: usize = 1006;
const MENU_PREVIEW_NOTCH: usize = 1002;
const MENU_AUTO_START: usize = 1003;
const MENU_SETTINGS: usize = 1004;
const MENU_QUIT: usize = 1005;

const WM_MOUSELEAVE_ID: u32 = 0x02A3;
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
    sep_before: bool,
}

struct PopupState {
    dark: bool,
    scale: f32,
    width: i32,
    height: i32,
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

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_selectable(item: &MenuItemSpec) -> bool {
    !item.is_header
}

fn hit_test(st: &PopupState, y: i32) -> Option<usize> {
    st.rects
        .iter()
        .enumerate()
        .find(|(idx, rc)| {
            y >= rc.top && y < rc.bottom && st.items.get(*idx).is_some_and(is_selectable)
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
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut repaint = false;
            let mut need_track = false;
            POPUP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if !st.tracking_leave {
                        st.tracking_leave = true;
                        need_track = true;
                    }
                    let next = hit_test(st, y);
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
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut close = false;
            POPUP.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut()
                    && let Some(idx) = hit_test(st, y)
                {
                    st.selected_id = Some(st.items[idx].id);
                    st.closed = true;
                    close = true;
                }
            });
            if close {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                    PostQuitMessage(0);
                }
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
                unsafe {
                    let _ = DestroyWindow(hwnd);
                    PostQuitMessage(0);
                }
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
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                        PostQuitMessage(0);
                    }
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
                unsafe {
                    let _ = DestroyWindow(hwnd);
                    PostQuitMessage(0);
                }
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
        sep_before: false,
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
            sep_before: false,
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
            sep_before: false,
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
            sep_before: false,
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
            sep_before: false,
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
            sep_before: false,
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
            sep_before: false,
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
            sep_before: false,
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
            sep_before: false,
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
            sep_before: true,
        },
    ]);

    let width = (264.0 * scale).round() as i32;
    let pad_y = (8.0 * scale).round() as i32;
    let sep_gap = (10.0 * scale).round() as i32;
    let mut y = pad_y;
    let mut rects = Vec::with_capacity(items.len());
    for item in &items {
        if item.sep_before {
            y += sep_gap;
        }
        let h = if item.is_header {
            (48.0 * scale).round() as i32
        } else {
            (32.0 * scale).round() as i32
        };
        rects.push(RECT {
            left: 0,
            top: y,
            right: width,
            bottom: y + h,
        });
        y += h;
        if item.is_header {
            y += (9.0 * scale).round() as i32;
        }
    }
    let height = y + pad_y;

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
                top = (pt.y).min(wa.bottom - height - margin).max(wa.top + margin);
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
            let r = (12.0 * scale).round() as i32;
            let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, r, r);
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
        let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let selected = POPUP.with(|cell| cell.borrow_mut().take().and_then(|st| st.selected_id));
        match selected? {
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
