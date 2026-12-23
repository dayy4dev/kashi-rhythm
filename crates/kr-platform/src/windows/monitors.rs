//! Display monitor enumeration via Win32 `EnumDisplayMonitors`.

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::core::BOOL;

use crate::traits::{MonitorInfo, WindowRect};

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let out = unsafe { &mut *(lparam.0 as *mut Vec<MonitorInfo>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(hmonitor, &mut info.monitorInfo) }.as_bool() {
        return BOOL(1);
    }

    let r = info.monitorInfo.rcMonitor;
    let width = (r.right - r.left).max(1) as u32;
    let height = (r.bottom - r.top).max(1) as u32;
    let primary = (info.monitorInfo.dwFlags & 1) != 0;

    let end = info
        .szDevice
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(info.szDevice.len());
    let key = String::from_utf16_lossy(&info.szDevice[..end]);

    let mut dpi_x = 96u32;
    let mut dpi_y = 96u32;
    let _ = unsafe { GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    let scale_factor = dpi_x.max(96) as f32 / 96.0;

    let label = format!(
        "{} ({}x{}{})",
        key.trim_start_matches(r"\\.\"),
        width,
        height,
        if primary { ", Primary" } else { "" }
    );

    out.push(MonitorInfo {
        key,
        label,
        rect: WindowRect {
            x: r.left,
            y: r.top,
            width,
            height,
        },
        scale_factor,
        primary,
    });
    BOOL(1)
}

pub fn enumerate() -> Vec<MonitorInfo> {
    let mut out = Vec::<MonitorInfo>::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_proc),
            LPARAM((&mut out as *mut Vec<MonitorInfo>) as isize),
        );
    }
    out.sort_by_key(|m| !m.primary);
    out
}
