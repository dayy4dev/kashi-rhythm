//! Foreground window inspection and fullscreen game detection on Windows.

use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::BOOL;
use windows::core::PWSTR;

use crate::traits::{ForegroundApp, ForegroundMonitor};

#[derive(Debug, Default)]
pub struct Win32ForegroundMonitor;

impl ForegroundMonitor for Win32ForegroundMonitor {
    fn current(&mut self) -> ForegroundApp {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return ForegroundApp::default();
            }

            let title_len = GetWindowTextLengthW(hwnd);
            let title = if title_len > 0 {
                let mut buf = vec![0u16; title_len as usize + 1];
                let copied = GetWindowTextW(hwnd, &mut buf);
                String::from_utf16_lossy(&buf[..copied.max(0) as usize])
            } else {
                String::new()
            };

            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let exe_path = if pid != 0 {
                process_image_path(pid)
            } else {
                None
            };
            let exe_name = exe_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();

            let mut win_rect = RECT::default();
            let mut fullscreen = false;
            if GetWindowRect(hwnd, &mut win_rect).is_ok() {
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut info).as_bool() {
                    let m = info.rcMonitor;
                    fullscreen = win_rect.left <= m.left
                        && win_rect.top <= m.top
                        && win_rect.right >= m.right
                        && win_rect.bottom >= m.bottom;
                }
            }

            ForegroundApp {
                exe_name,
                exe_path,
                title,
                fullscreen,
            }
        }
    }

    fn exclusive_fullscreen(&mut self) -> bool {
        unsafe {
            matches!(
                SHQueryUserNotificationState(),
                Ok(QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_BUSY)
            )
        }
    }
}

fn process_image_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if ok && size > 0 {
            Some(PathBuf::from(String::from_utf16_lossy(
                &buf[..size as usize],
            )))
        } else {
            None
        }
    }
}

pub fn list_running_apps() -> Vec<(String, String)> {
    const IGNORED: &[&str] = &[
        "kashi-rhythm.exe",
        "explorer.exe",
        "textinputhost.exe",
        "applicationframehost.exe",
        "shellexperiencehost.exe",
        "startmenuexperiencehost.exe",
        "searchhost.exe",
        "lockapp.exe",
        "systemsettings.exe",
    ];

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; len as usize + 1];
            let copied = GetWindowTextW(hwnd, &mut buf);
            if copied <= 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&buf[..copied as usize]);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return BOOL(1);
            }
            let Some(exe) = process_image_path(pid)
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            else {
                return BOOL(1);
            };
            let out = &mut *(lparam.0 as *mut Vec<(String, String)>);
            out.push((exe, title));
            BOOL(1)
        }
    }

    let mut raw: Vec<(String, String)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut raw as *mut _ as isize));
    }

    let mut seen = std::collections::HashSet::new();
    let mut apps: Vec<(String, String)> = Vec::new();
    for (exe, title) in raw {
        let lower = exe.to_ascii_lowercase();
        if IGNORED.contains(&lower.as_str()) || !seen.insert(lower) {
            continue;
        }
        apps.push((exe, title));
    }
    apps.sort_by_key(|(exe, _)| exe.to_ascii_lowercase());
    apps
}
