//! Normal overlapped Win32 window for the Screen Saver / Stage view.
//! Deliberately avoids `WS_EX_LAYERED` and `WS_EX_TOOLWINDOW` so Discord Screen
//! Share and OBS Window Capture discover and record it cleanly.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetMonitorInfoW,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ReleaseDC, ScreenToClient,
    SetDIBitsToDevice,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, LASTINPUTINFO, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_F11,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    GWL_STYLE, GetClientRect, GetCursorPos, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect,
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
    HTTOPRIGHT, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IsWindowVisible, IsZoomed,
    LoadCursorW, MF_CHECKED, MF_SEPARATOR, MF_STRING, NCCALCSIZE_PARAMS, RegisterClassW,
    SM_CXPADDEDBORDER, SM_CXSIZEFRAME, SM_CYSIZEFRAME, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOW, SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
    SWP_NOZORDER, SWP_SHOWWINDOW, SetCursor, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN, TrackPopupMenu, WM_CLOSE, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCMOUSEMOVE, WM_RBUTTONUP,
    WM_SETCURSOR, WM_SIZE, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
use windows::core::{HSTRING, PCWSTR};

use crate::traits::{PlatformEvent, ScreensaverAction, ScreensaverWindow};
use crate::windows::overlay::emit_platform_event;

const MENU_FULLSCREEN: usize = 2001;
const MENU_CYCLE_BG: usize = 2002;
const MENU_TOGGLE_CLOCK: usize = 2003;
const MENU_TOGGLE_TRACK: usize = 2004;
const MENU_EXIT_FS: usize = 2005;
const MENU_CLOSE: usize = 2006;
const MENU_TOGGLE_BEAT_PULSE: usize = 2007;

// Traffic-light chrome geometry matching `kr-ui/src/title_bar.rs`.
const TITLE_BAR_H: f32 = 38.0;
const DOT_D: f32 = 12.0;
const DOT_GAP: f32 = 8.0;
const RIGHT_PAD: f32 = 16.0;
const RESIZE_MARGIN: f32 = 6.0;

#[derive(Default)]
struct SharedState {
    fullscreen: bool,
    hide_cursor: bool,
    exit_on_input: bool,
    clock_checked: bool,
    track_checked: bool,
    beat_pulse_checked: bool,
    hover_button: u8,
    tracking_leave: bool,
}

fn hit_chrome_button(hwnd: HWND, cx: i32, cy: i32) -> u8 {
    let mut cr = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut cr) }.is_err() {
        return 0;
    }
    let scale = (unsafe { GetDpiForWindow(hwnd) }.max(96) as f32) / 96.0;
    let bar_h = TITLE_BAR_H * scale;
    if cy < 0 || (cy as f32) > bar_h {
        return 0;
    }
    let width = (cr.right - cr.left).max(1) as f32;
    let dot_d = DOT_D * scale;
    let dot_gap = DOT_GAP * scale;
    let group_w = dot_d * 3.0 + dot_gap * 2.0;
    let right = width - RIGHT_PAD * scale;
    let center_y = bar_h * 0.5;
    let hit_r = dot_d * 0.5 + 4.0 * scale;
    let min_x = right - group_w + dot_d * 0.5;
    let max_x = min_x + dot_d + dot_gap;
    let close_x = max_x + dot_d + dot_gap;
    let px = cx as f32;
    let py = cy as f32;
    for (id, bx) in [(1u8, min_x), (2u8, max_x), (3u8, close_x)] {
        let dx = px - bx;
        let dy = py - center_y;
        if dx * dx + dy * dy <= hit_r * hit_r {
            return id;
        }
    }
    0
}

fn update_hover(hwnd: HWND, btn: u8) {
    let changed = SS_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.hover_button != btn {
            st.hover_button = btn;
            true
        } else {
            false
        }
    });
    if changed {
        emit_platform_event(PlatformEvent::RedrawRequested);
    }
    let should_track = btn != 0
        && SS_STATE.with(|s| {
            let mut st = s.borrow_mut();
            if !st.tracking_leave {
                st.tracking_leave = true;
                true
            } else {
                false
            }
        });
    if should_track {
        unsafe {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
        }
    }
}

thread_local! {
    static SS_STATE: RefCell<SharedState> = RefCell::new(SharedState::default());
}

pub fn system_idle_secs() -> u64 {
    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if !GetLastInputInfo(&mut info).as_bool() {
            return 0;
        }
        let now = GetTickCount();
        now.wrapping_sub(info.dwTime) as u64 / 1000
    }
}

pub fn local_time_hh_mm() -> String {
    let st = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", st.wHour, st.wMinute)
}

fn show_context_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let (fs, clock_on, track_on, pulse_on) = SS_STATE.with(|s| {
            let st = s.borrow();
            (
                st.fullscreen,
                st.clock_checked,
                st.track_checked,
                st.beat_pulse_checked,
            )
        });
        let fs_flags = if fs {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let clock_flags = if clock_on {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let track_flags = if track_on {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let pulse_flags = if pulse_on {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(
            menu,
            fs_flags,
            MENU_FULLSCREEN,
            &HSTRING::from("Fullscreen (F11)"),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            MENU_CYCLE_BG,
            &HSTRING::from("Switch Background Mode"),
        );
        let _ = AppendMenuW(
            menu,
            clock_flags,
            MENU_TOGGLE_CLOCK,
            &HSTRING::from("Show Clock"),
        );
        let _ = AppendMenuW(
            menu,
            track_flags,
            MENU_TOGGLE_TRACK,
            &HSTRING::from("Show Track Info"),
        );
        let _ = AppendMenuW(
            menu,
            pulse_flags,
            MENU_TOGGLE_BEAT_PULSE,
            &HSTRING::from("Beat-reactive Pulse"),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        if fs {
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_EXIT_FS,
                &HSTRING::from("Exit Fullscreen (Esc)"),
            );
        }
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            MENU_CLOSE,
            &HSTRING::from("Close Screen Saver"),
        );

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let selected = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);

        let action = match selected.0 as usize {
            MENU_FULLSCREEN => Some(ScreensaverAction::ToggleFullscreen),
            MENU_CYCLE_BG => Some(ScreensaverAction::CycleBgMode),
            MENU_TOGGLE_CLOCK => Some(ScreensaverAction::ToggleClock),
            MENU_TOGGLE_TRACK => Some(ScreensaverAction::ToggleTrackInfo),
            MENU_TOGGLE_BEAT_PULSE => Some(ScreensaverAction::ToggleBeatPulse),
            MENU_EXIT_FS => Some(ScreensaverAction::ExitFullscreen),
            MENU_CLOSE => Some(ScreensaverAction::Close),
            _ => None,
        };
        if let Some(act) = action {
            emit_platform_event(PlatformEvent::Screensaver(act));
        }
    }
}

unsafe extern "system" fn ss_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 != 0 {
                let fs = SS_STATE.with(|s| s.borrow().fullscreen);
                if !fs && unsafe { IsZoomed(hwnd) }.as_bool() {
                    let params = lparam.0 as *mut NCCALCSIZE_PARAMS;
                    if !params.is_null() {
                        unsafe {
                            let pad = GetSystemMetrics(SM_CXPADDEDBORDER);
                            let fx = GetSystemMetrics(SM_CXSIZEFRAME) + pad;
                            let fy = GetSystemMetrics(SM_CYSIZEFRAME) + pad;
                            (*params).rgrc[0].left += fx;
                            (*params).rgrc[0].top += fy;
                            (*params).rgrc[0].right -= fx;
                            (*params).rgrc[0].bottom -= fy;
                        }
                    }
                }
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_NCHITTEST => {
            let fs = SS_STATE.with(|s| s.borrow().fullscreen);
            if fs {
                return LRESULT(HTCLIENT as isize);
            }
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: sx, y: sy };
            let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
            let mut cr = RECT::default();
            let _ = unsafe { GetClientRect(hwnd, &mut cr) };
            let scale = (unsafe { GetDpiForWindow(hwnd) }.max(96) as f32) / 96.0;
            let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
            if !zoomed {
                let m = (RESIZE_MARGIN * scale).round() as i32;
                let left = pt.x < m;
                let right = pt.x >= cr.right - m;
                let top = pt.y < m;
                let bottom = pt.y >= cr.bottom - m;
                let edge = match (left, right, top, bottom) {
                    (true, false, true, false) => Some(HTTOPLEFT),
                    (false, true, true, false) => Some(HTTOPRIGHT),
                    (true, false, false, true) => Some(HTBOTTOMLEFT),
                    (false, true, false, true) => Some(HTBOTTOMRIGHT),
                    (true, false, false, false) => Some(HTLEFT),
                    (false, true, false, false) => Some(HTRIGHT),
                    (false, false, true, false) => Some(HTTOP),
                    (false, false, false, true) => Some(HTBOTTOM),
                    _ => None,
                };
                if let Some(hit) = edge {
                    return LRESULT(hit as isize);
                }
            }
            let bar_h = (TITLE_BAR_H * scale).round() as i32;
            if pt.y >= 0 && pt.y < bar_h {
                if hit_chrome_button(hwnd, pt.x, pt.y) != 0 {
                    return LRESULT(HTCLIENT as isize);
                }
                return LRESULT(HTCAPTION as isize);
            }
            LRESULT(HTCLIENT as isize)
        }
        WM_MOUSEMOVE => {
            let fs = SS_STATE.with(|s| s.borrow().fullscreen);
            if !fs {
                let cx = (lparam.0 & 0xFFFF) as i16 as i32;
                let cy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                update_hover(hwnd, hit_chrome_button(hwnd, cx, cy));
            }
            LRESULT(0)
        }
        WM_NCMOUSEMOVE => {
            update_hover(hwnd, 0);
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSELEAVE_MSG => {
            SS_STATE.with(|s| s.borrow_mut().tracking_leave = false);
            update_hover(hwnd, 0);
            LRESULT(0)
        }
        WM_SIZE => {
            let width = (lparam.0 & 0xFFFF) as u32;
            let height = ((lparam.0 >> 16) & 0xFFFF) as u32;
            if width > 0 && height > 0 && unsafe { IsWindowVisible(hwnd).as_bool() } {
                emit_platform_event(PlatformEvent::Screensaver(ScreensaverAction::Resized {
                    width,
                    height,
                }));
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            show_context_menu(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let fs = SS_STATE.with(|s| s.borrow().fullscreen);
            if !fs {
                let cx = (lparam.0 & 0xFFFF) as i16 as i32;
                let cy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                match hit_chrome_button(hwnd, cx, cy) {
                    1 => {
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_MINIMIZE);
                        }
                        return LRESULT(0);
                    }
                    2 => {
                        unsafe {
                            let cmd = if IsZoomed(hwnd).as_bool() {
                                SW_RESTORE
                            } else {
                                SW_MAXIMIZE
                            };
                            let _ = ShowWindow(hwnd, cmd);
                        }
                        return LRESULT(0);
                    }
                    3 => {
                        emit_platform_event(PlatformEvent::Screensaver(ScreensaverAction::Close));
                        return LRESULT(0);
                    }
                    _ => {}
                }
            }
            let exit_on_input = SS_STATE.with(|s| s.borrow().exit_on_input);
            if exit_on_input {
                emit_platform_event(PlatformEvent::Screensaver(ScreensaverAction::InputExit));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_F11.0 {
                emit_platform_event(PlatformEvent::Screensaver(
                    ScreensaverAction::ToggleFullscreen,
                ));
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0 {
                let (fs, exit_on_input) = SS_STATE.with(|s| {
                    let st = s.borrow();
                    (st.fullscreen, st.exit_on_input)
                });
                if fs && !exit_on_input {
                    emit_platform_event(PlatformEvent::Screensaver(
                        ScreensaverAction::ExitFullscreen,
                    ));
                } else {
                    emit_platform_event(PlatformEvent::Screensaver(ScreensaverAction::Close));
                }
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let (hide, over_btn) = SS_STATE.with(|s| {
                let st = s.borrow();
                (
                    st.fullscreen && st.hide_cursor,
                    !st.fullscreen && st.hover_button != 0,
                )
            });
            if (lparam.0 as u16) == 1 {
                if hide {
                    unsafe { SetCursor(None) };
                    return LRESULT(1);
                }
                if over_btn {
                    if let Ok(hand) = unsafe { LoadCursorW(None, IDC_HAND) } {
                        unsafe { SetCursor(Some(hand)) };
                    }
                    return LRESULT(1);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CLOSE => {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            emit_platform_event(PlatformEvent::Screensaver(ScreensaverAction::Closed));
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub struct Win32ScreensaverWindow {
    hwnd: HWND,
    visible: bool,
    fullscreen: bool,
    saved_style: isize,
    saved_rect: RECT,
    width: u32,
    height: u32,
    scale_factor: f32,
}

impl Win32ScreensaverWindow {
    pub fn create(title: &str) -> Result<Self, String> {
        unsafe {
            let hmodule =
                GetModuleHandleW(None).map_err(|err| format!("GetModuleHandleW failed: {err}"))?;
            let hinstance = HINSTANCE(hmodule.0);
            let class_name = HSTRING::from("KashiRhythmStage");
            let window_title = HSTRING::from(title);

            let cursor = LoadCursorW(None, IDC_ARROW).ok();
            let wnd_class = WNDCLASSW {
                lpfnWndProc: Some(ss_wnd_proc),
                hInstance: hinstance,
                hCursor: cursor.unwrap_or_default(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wnd_class);

            let hwnd = CreateWindowExW(
                Default::default(),
                &class_name,
                &window_title,
                WS_OVERLAPPEDWINDOW,
                120,
                80,
                1280,
                720,
                None,
                None,
                Some(hinstance),
                None,
            )
            .map_err(|err| format!("CreateWindowExW(Stage) failed: {err}"))?;

            let mut cr = RECT::default();
            let _ = GetClientRect(hwnd, &mut cr);
            let width = (cr.right - cr.left).max(1) as u32;
            let height = (cr.bottom - cr.top).max(1) as u32;
            let dpi = GetDpiForWindow(hwnd).max(96);

            let mut saved_rect = RECT::default();
            let _ = GetWindowRect(hwnd, &mut saved_rect);
            let saved_style = GetWindowLongPtrW(hwnd, GWL_STYLE);

            Ok(Self {
                hwnd,
                visible: false,
                fullscreen: false,
                saved_style,
                saved_rect,
                width,
                height,
                scale_factor: dpi as f32 / 96.0,
            })
        }
    }
}

impl ScreensaverWindow for Win32ScreensaverWindow {
    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOW } else { SW_HIDE });
            if visible {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
    }

    fn is_visible(&self) -> bool {
        self.visible
    }

    fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn set_bounds(&mut self, rect: crate::traits::WindowRect) {
        if self.fullscreen {
            return;
        }
        let w = rect.width.max(320) as i32;
        let h = rect.height.max(200) as i32;
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                rect.x,
                rect.y,
                w,
                h,
                SWP_NOZORDER | SWP_NOOWNERZORDER,
            );
            let mut cr = RECT::default();
            if GetClientRect(self.hwnd, &mut cr).is_ok() {
                self.width = (cr.right - cr.left).max(1) as u32;
                self.height = (cr.bottom - cr.top).max(1) as u32;
            } else {
                self.width = w as u32;
                self.height = h as u32;
            }
        }
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        if self.fullscreen == fullscreen {
            return;
        }
        // Update state before SetWindowPos so synchronous WM_WINDOWPOSCHANGING sees the target mode.
        self.fullscreen = fullscreen;
        SS_STATE.with(|s| s.borrow_mut().fullscreen = fullscreen);
        unsafe {
            if fullscreen {
                self.saved_style =
                    GetWindowLongPtrW(self.hwnd, GWL_STYLE) & !(WS_VISIBLE.0 as isize);
                let _ = GetWindowRect(self.hwnd, &mut self.saved_rect);
                let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                    let style = if self.visible {
                        (WS_POPUP | WS_VISIBLE).0 as isize
                    } else {
                        WS_POPUP.0 as isize
                    };
                    SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
                    let r = mi.rcMonitor;
                    let w = (r.right - r.left).max(1);
                    let h = (r.bottom - r.top).max(1);
                    let mut flags = SWP_NOOWNERZORDER | SWP_FRAMECHANGED;
                    if self.visible {
                        flags |= SWP_SHOWWINDOW;
                    } else {
                        flags |= SWP_NOACTIVATE | SWP_HIDEWINDOW;
                    }
                    let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), r.left, r.top, w, h, flags);
                    if self.visible {
                        let _ = SetForegroundWindow(self.hwnd);
                    }
                    self.width = w as u32;
                    self.height = h as u32;
                }
            } else {
                let restore_style = if self.visible {
                    self.saved_style | (WS_VISIBLE.0 as isize)
                } else {
                    self.saved_style & !(WS_VISIBLE.0 as isize)
                };
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, restore_style);
                let r = self.saved_rect;
                let w = (r.right - r.left).max(320);
                let h = (r.bottom - r.top).max(200);
                let mut flags = SWP_NOOWNERZORDER | SWP_FRAMECHANGED;
                if !self.visible {
                    flags |= SWP_NOACTIVATE | SWP_HIDEWINDOW;
                }
                let _ = SetWindowPos(self.hwnd, Some(HWND_NOTOPMOST), r.left, r.top, w, h, flags);
                let mut cr = RECT::default();
                let _ = GetClientRect(self.hwnd, &mut cr);
                self.width = (cr.right - cr.left).max(1) as u32;
                self.height = (cr.bottom - cr.top).max(1) as u32;
            }
            let dpi = GetDpiForWindow(self.hwnd).max(96);
            self.scale_factor = dpi as f32 / 96.0;
        }
    }

    fn set_hide_cursor(&mut self, hide: bool) {
        SS_STATE.with(|s| s.borrow_mut().hide_cursor = hide);
    }

    fn set_exit_on_input(&mut self, enabled: bool) {
        SS_STATE.with(|s| s.borrow_mut().exit_on_input = enabled);
    }

    fn set_clock_checked(&mut self, checked: bool) {
        SS_STATE.with(|s| s.borrow_mut().clock_checked = checked);
    }

    fn set_track_checked(&mut self, checked: bool) {
        SS_STATE.with(|s| s.borrow_mut().track_checked = checked);
    }

    fn set_beat_pulse_checked(&mut self, checked: bool) {
        SS_STATE.with(|s| s.borrow_mut().beat_pulse_checked = checked);
    }

    fn is_maximized(&self) -> bool {
        unsafe { IsZoomed(self.hwnd).as_bool() }
    }

    fn hovered_chrome_button(&self) -> u8 {
        if self.fullscreen {
            0
        } else {
            SS_STATE.with(|s| s.borrow().hover_button)
        }
    }

    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    fn present_opaque_bgra(&mut self, width: u32, height: u32, bgra: &[u8]) {
        if width == 0 || height == 0 || bgra.len() < (width as usize * height as usize * 4) {
            return;
        }
        self.width = width;
        self.height = height;
        unsafe {
            let hdc = GetDC(Some(self.hwnd));
            if hdc.is_invalid() {
                return;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    // Negative height indicates top-down scanlines matching our framebuffer.
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let _ = SetDIBitsToDevice(
                hdc,
                0,
                0,
                width,
                height,
                0,
                0,
                0,
                height,
                bgra.as_ptr() as *const _,
                &bmi,
                DIB_RGB_COLORS,
            );
            let _ = ReleaseDC(Some(self.hwnd), hdc);
        }
    }
}

impl Drop for Win32ScreensaverWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_invalid() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
