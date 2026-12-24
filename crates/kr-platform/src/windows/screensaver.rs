//! Normal overlapped Win32 window for the Screen Saver / Stage view.
//! Deliberately avoids `WS_EX_LAYERED` and `WS_EX_TOOLWINDOW` so Discord Screen
//! Share and OBS Window Capture discover and record it cleanly.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetMonitorInfoW,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ReleaseDC, SetDIBitsToDevice,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, LASTINPUTINFO, VK_ESCAPE, VK_F11,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    GWL_STYLE, GetClientRect, GetCursorPos, GetWindowLongPtrW, GetWindowRect, HWND_TOP, IDC_ARROW,
    LoadCursorW, MF_CHECKED, MF_SEPARATOR, MF_STRING, RegisterClassW, SW_HIDE, SW_SHOW,
    SWP_FRAMECHANGED, SWP_NOOWNERZORDER, SWP_NOZORDER, SetCursor, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN,
    TrackPopupMenu, WM_CLOSE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE,
    WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR};

use crate::traits::{PlatformEvent, ScreensaverAction, ScreensaverWindow};
use crate::windows::overlay::emit_platform_event;

const MENU_FULLSCREEN: usize = 2001;
const MENU_CYCLE_BG: usize = 2002;
const MENU_TOGGLE_CLOCK: usize = 2003;
const MENU_TOGGLE_TRACK: usize = 2004;
const MENU_EXIT_FS: usize = 2005;
const MENU_CLOSE: usize = 2006;

#[derive(Default)]
struct SharedState {
    fullscreen: bool,
    hide_cursor: bool,
    exit_on_input: bool,
    clock_checked: bool,
    track_checked: bool,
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
        let (fs, clock_on, track_on) = SS_STATE.with(|s| {
            let st = s.borrow();
            (st.fullscreen, st.clock_checked, st.track_checked)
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
        WM_SIZE => {
            let width = (lparam.0 & 0xFFFF) as u32;
            let height = ((lparam.0 >> 16) & 0xFFFF) as u32;
            if width > 0 && height > 0 {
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
            let hide = SS_STATE.with(|s| {
                let st = s.borrow();
                st.fullscreen && st.hide_cursor
            });
            if hide && (lparam.0 as u16) == 1 {
                unsafe { SetCursor(None) };
                return LRESULT(1);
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
        }
        self.width = w as u32;
        self.height = h as u32;
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        if self.fullscreen == fullscreen {
            return;
        }
        unsafe {
            if fullscreen {
                self.saved_style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
                let _ = GetWindowRect(self.hwnd, &mut self.saved_rect);
                let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut mi).as_bool() {
                    let style = (WS_POPUP | WS_VISIBLE).0 as isize;
                    SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
                    let r = mi.rcMonitor;
                    let w = (r.right - r.left).max(1);
                    let h = (r.bottom - r.top).max(1);
                    let _ = SetWindowPos(
                        self.hwnd,
                        Some(HWND_TOP),
                        r.left,
                        r.top,
                        w,
                        h,
                        SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                    );
                    self.width = w as u32;
                    self.height = h as u32;
                }
            } else {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, self.saved_style);
                let r = self.saved_rect;
                let w = (r.right - r.left).max(320);
                let h = (r.bottom - r.top).max(200);
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    r.left,
                    r.top,
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
                let mut cr = RECT::default();
                let _ = GetClientRect(self.hwnd, &mut cr);
                self.width = (cr.right - cr.left).max(1) as u32;
                self.height = (cr.bottom - cr.top).max(1) as u32;
            }
            let dpi = GetDpiForWindow(self.hwnd).max(96);
            self.scale_factor = dpi as f32 / 96.0;
        }
        self.fullscreen = fullscreen;
        SS_STATE.with(|s| s.borrow_mut().fullscreen = fullscreen);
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
