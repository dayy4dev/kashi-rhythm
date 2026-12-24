//! Borderless click-through topmost Win32 overlay window with tray icon and
//! event-driven foreground hook.

use std::cell::RefCell;
use std::num::NonZeroIsize;
use std::sync::mpsc::{self, Receiver, Sender};

use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GetCursorPos, GetSystemMetrics,
    GetWindowLongPtrW, HTTRANSPARENT, HWND_TOPMOST, IDI_APPLICATION, LoadIconW, MF_STRING, MSG,
    MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, PostMessageW,
    PostQuitMessage, QS_ALLINPUT, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RETURNCMD, TrackPopupMenu, TranslateMessage, WM_APP, WM_DESTROY,
    WM_DPICHANGED, WM_NCHITTEST, WM_PAINT, WM_RBUTTONUP, WM_SIZE, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR};

use crate::traits::{OverlayWindow, PlatformEvent, TrayAction, WindowRect};

const WM_TRAY_ICON: u32 = WM_APP + 1;
const WM_FOREGROUND_EVENT: u32 = WM_APP + 2;
const WM_USER_QUIT: u32 = WM_APP + 3;

const MENU_TOGGLE: usize = 1001;
const MENU_SCREENSAVER: usize = 1006;
const MENU_PREVIEW_NOTCH: usize = 1002;
const MENU_AUTO_START: usize = 1003;
const MENU_SETTINGS: usize = 1004;
const MENU_QUIT: usize = 1005;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "KashiRhythm";

pub fn is_auto_start_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(["query", RUN_KEY, "/v", RUN_VALUE])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Reads Windows app theme preference (`AppsUseLightTheme`: 0 = dark, 1 = light).
pub fn system_prefers_dark() -> Option<bool> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "AppsUseLightTheme",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    if text.contains("0x0") {
        Some(true)
    } else if text.contains("0x1") {
        Some(false)
    } else {
        None
    }
}

pub fn set_auto_start_enabled(enabled: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let out = if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("Locate exe failed: {e}"))?;
        let val = format!("\"{}\"", exe.display());
        std::process::Command::new("reg")
            .args([
                "add", RUN_KEY, "/v", RUN_VALUE, "/t", "REG_SZ", "/d", &val, "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    } else {
        std::process::Command::new("reg")
            .args(["delete", RUN_KEY, "/v", RUN_VALUE, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    }
    .map_err(|e| format!("Registry update failed: {e}"))?;
    if out.status.success() || !enabled {
        Ok(())
    } else {
        Err("Failed to update Windows startup entry".to_owned())
    }
}

thread_local! {
    static EVENT_TX: RefCell<Option<Sender<PlatformEvent>>> = const { RefCell::new(None) };
    static TRAY_VISIBLE_LABEL: RefCell<bool> = const { RefCell::new(true) };
    static TRAY_SCREENSAVER_OPEN: RefCell<bool> = const { RefCell::new(false) };
    static HOOK_HWND: RefCell<Option<HWND>> = const { RefCell::new(None) };
}

pub(crate) fn emit_platform_event(event: PlatformEvent) {
    push_event(event);
}

fn push_event(event: PlatformEvent) {
    EVENT_TX.with(|cell| {
        if let Some(tx) = cell.borrow().as_ref() {
            let _ = tx.send(event);
        }
    });
}

fn copy_wide_fixed<const N: usize>(dst: &mut [u16; N], text: &str) {
    let encoded: Vec<u16> = text.encode_utf16().take(N.saturating_sub(1)).collect();
    dst.fill(0);
    dst[..encoded.len()].copy_from_slice(&encoded);
}

unsafe extern "system" fn foreground_hook_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    HOOK_HWND.with(|cell| {
        if let Some(overlay_hwnd) = *cell.borrow() {
            unsafe {
                let _ = PostMessageW(
                    Some(overlay_hwnd),
                    WM_FOREGROUND_EVENT,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    });
}

unsafe extern "system" fn wnd_proc(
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
                let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
                push_event(PlatformEvent::Resized {
                    width,
                    height,
                    scale_factor: dpi as f32 / 96.0,
                });
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            push_event(PlatformEvent::Resized {
                width: 0,
                height: 0,
                scale_factor: dpi.max(96) as f32 / 96.0,
            });
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_PAINT => {
            push_event(PlatformEvent::RedrawRequested);
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_FOREGROUND_EVENT => {
            push_event(PlatformEvent::ForegroundChanged);
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            if (lparam.0 as u32 & 0xFFFF) == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_USER_QUIT => {
            push_event(PlatformEvent::Quit);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_DESTROY => {
            push_event(PlatformEvent::Quit);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn show_tray_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let is_visible = TRAY_VISIBLE_LABEL.with(|c| *c.borrow());
        let toggle_label = if is_visible {
            HSTRING::from("Hide Lyrics")
        } else {
            HSTRING::from("Show Lyrics")
        };
        let ss_open = TRAY_SCREENSAVER_OPEN.with(|c| *c.borrow());
        let ss_label = if ss_open {
            HSTRING::from("Close Screen Saver")
        } else {
            HSTRING::from("Open Screen Saver")
        };
        let preview_label = HSTRING::from("Preview Notch");
        let auto_start_on = is_auto_start_enabled();
        let auto_start_label = HSTRING::from("Run on Startup");
        let auto_start_flags = if auto_start_on {
            MF_STRING | windows::Win32::UI::WindowsAndMessaging::MF_CHECKED
        } else {
            MF_STRING
        };
        let settings_label = HSTRING::from("Settings...");
        let quit_label = HSTRING::from("Quit");

        let _ = AppendMenuW(menu, MF_STRING, MENU_TOGGLE, &toggle_label);
        let _ = AppendMenuW(menu, MF_STRING, MENU_SCREENSAVER, &ss_label);
        let _ = AppendMenuW(menu, MF_STRING, MENU_PREVIEW_NOTCH, &preview_label);
        let _ = AppendMenuW(menu, auto_start_flags, MENU_AUTO_START, &auto_start_label);
        let _ = AppendMenuW(menu, MF_STRING, MENU_SETTINGS, &settings_label);
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, &quit_label);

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

        let action = match selected.0 as usize {
            MENU_TOGGLE => Some(TrayAction::ToggleOverlay),
            MENU_SCREENSAVER => Some(TrayAction::ToggleScreensaver),
            MENU_PREVIEW_NOTCH => Some(TrayAction::PreviewNotch),
            MENU_AUTO_START => Some(TrayAction::ToggleAutoStart),
            MENU_SETTINGS => Some(TrayAction::OpenSettings),
            MENU_QUIT => Some(TrayAction::Quit),
            _ => None,
        };
        if let Some(act) = action {
            push_event(PlatformEvent::Tray(act));
        }
    }
}

pub struct Win32OverlayWindow {
    hwnd: HWND,
    hinstance: HINSTANCE,
    width: u32,
    height: u32,
    scale_factor: f32,
    events_rx: Receiver<PlatformEvent>,
    tray_attached: bool,
    fg_hook: Option<HWINEVENTHOOK>,
}

impl Win32OverlayWindow {
    pub fn create(title: &str) -> Result<Self, String> {
        Self::create_inner(title, true)
    }

    /// Creates a hidden message/tray/event host window with no full-screen surface
    /// for software-rendered `UpdateLayeredWindow` layers.
    pub fn create_host(title: &str) -> Result<Self, String> {
        Self::create_inner(title, false)
    }

    fn create_inner(title: &str, full_screen: bool) -> Result<Self, String> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let hmodule =
                GetModuleHandleW(None).map_err(|err| format!("GetModuleHandleW failed: {err}"))?;
            let hinstance = HINSTANCE(hmodule.0);

            let class_name = HSTRING::from("KashiRhythmOverlay");
            let window_title = HSTRING::from(title);

            let wnd_class = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance,
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            // Re-registering returns 0 if already registered in this process; safe to ignore.
            let _ = RegisterClassW(&wnd_class);

            let (tx, rx) = mpsc::channel();
            EVENT_TX.with(|cell| *cell.borrow_mut() = Some(tx));

            let width = GetSystemMetrics(SM_CXSCREEN).max(1) as u32;
            let height = GetSystemMetrics(SM_CYSCREEN).max(1) as u32;
            let (ex_style, style, win_w, win_h) = if full_screen {
                // WS_EX_LAYERED is required alongside WS_EX_TRANSPARENT for cross-process click-through.
                (
                    WS_EX_NOREDIRECTIONBITMAP
                        | WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOPMOST,
                    WS_POPUP | WS_VISIBLE,
                    width as i32,
                    height as i32,
                )
            } else {
                (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, WS_POPUP, 0, 0)
            };

            let hwnd = CreateWindowExW(
                ex_style,
                &class_name,
                &window_title,
                style,
                0,
                0,
                win_w,
                win_h,
                None,
                None,
                Some(hinstance),
                None,
            )
            .map_err(|err| format!("CreateWindowExW failed: {err}"))?;

            let dpi = GetDpiForWindow(hwnd).max(96);
            HOOK_HWND.with(|cell| *cell.borrow_mut() = Some(hwnd));
            let hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_hook_proc),
                0,
                0,
                0,
            );
            let fg_hook = if hook.is_invalid() { None } else { Some(hook) };

            Ok(Self {
                hwnd,
                hinstance,
                width,
                height,
                scale_factor: dpi as f32 / 96.0,
                events_rx: rx,
                tray_attached: false,
                fg_hook,
            })
        }
    }

    fn drain_messages(&self) -> bool {
        let mut quit = false;
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    quit = true;
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        quit
    }
}

impl OverlayWindow for Win32OverlayWindow {
    fn set_click_through(&mut self, enabled: bool) {
        unsafe {
            let current = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let mask = (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize;
            let next = if enabled {
                current | mask
            } else {
                current & !(WS_EX_TRANSPARENT.0 as isize)
            };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, next);
        }
    }

    fn set_visible(&mut self, visible: bool) {
        unsafe {
            let cmd = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
            let _ = ShowWindow(self.hwnd, cmd);
        }
    }

    fn raise_topmost(&mut self) {
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }

    fn set_bounds(&mut self, rect: WindowRect) {
        self.width = rect.width.max(1);
        self.height = rect.height.max(1);
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                rect.x,
                rect.y,
                self.width as i32,
                self.height as i32,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }

    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    fn raw_window_handle(&self) -> RawWindowHandle {
        let mut handle = Win32WindowHandle::new(
            NonZeroIsize::new(self.hwnd.0 as isize).expect("overlay HWND must be non-null"),
        );
        handle.hinstance = NonZeroIsize::new(self.hinstance.0 as isize);
        RawWindowHandle::Win32(handle)
    }

    fn raw_display_handle(&self) -> RawDisplayHandle {
        RawDisplayHandle::Windows(WindowsDisplayHandle::new())
    }

    fn wait_events(&mut self, timeout_ms: Option<u32>) -> Vec<PlatformEvent> {
        let mut events = Vec::new();
        if self.drain_messages() {
            events.push(PlatformEvent::Quit);
            return events;
        }
        while let Ok(ev) = self.events_rx.try_recv() {
            events.push(ev);
        }
        if !events.is_empty() {
            return events;
        }

        // Sleep in the kernel until Windows input/messages arrive or the timeout expires.
        let wait = timeout_ms.unwrap_or(u32::MAX);
        unsafe {
            let _ = MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
        if self.drain_messages() {
            events.push(PlatformEvent::Quit);
        }
        while let Ok(ev) = self.events_rx.try_recv() {
            if let PlatformEvent::Resized {
                width,
                height,
                scale_factor,
            } = ev
            {
                if width > 0 && height > 0 {
                    self.width = width;
                    self.height = height;
                }
                self.scale_factor = scale_factor;
            }
            events.push(ev);
        }
        events
    }

    fn attach_tray(&mut self, tooltip: &str) -> Result<(), String> {
        if self.tray_attached {
            return Ok(());
        }
        unsafe {
            let png = include_bytes!("../../../../assets/icon_64.png");
            let icon = windows::Win32::UI::WindowsAndMessaging::CreateIconFromResourceEx(
                png,
                true,
                0x0003_0000,
                32,
                32,
                windows::Win32::UI::WindowsAndMessaging::LR_DEFAULTCOLOR,
            )
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .map_err(|err| format!("LoadIconW failed: {err}"))?;
            let mut data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAY_ICON,
                hIcon: icon,
                ..Default::default()
            };
            copy_wide_fixed(&mut data.szTip, tooltip);
            if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                return Err("Shell_NotifyIconW(NIM_ADD) failed".to_owned());
            }
        }
        self.tray_attached = true;
        Ok(())
    }

    fn set_tray_visible_label(&mut self, overlay_visible: bool) {
        TRAY_VISIBLE_LABEL.with(|c| *c.borrow_mut() = overlay_visible);
    }

    fn set_tray_screensaver_open(&mut self, open: bool) {
        TRAY_SCREENSAVER_OPEN.with(|c| *c.borrow_mut() = open);
    }

    fn request_quit(&mut self) {
        unsafe {
            let _ = PostMessageW(Some(self.hwnd), WM_USER_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

impl Drop for Win32OverlayWindow {
    fn drop(&mut self) {
        unsafe {
            if self.tray_attached {
                let data = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
            if let Some(hook) = self.fg_hook.take() {
                let _ = UnhookWinEvent(hook);
            }
            HOOK_HWND.with(|cell| *cell.borrow_mut() = None);
            if !self.hwnd.is_invalid() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
        let mut msg = MSG::default();
        unsafe { while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {} }
    }
}
