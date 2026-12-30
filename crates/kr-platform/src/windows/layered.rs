//! Per-pixel alpha click-through Win32 layer backed by `UpdateLayeredWindow`
//! and a reusable top-down 32-bit DIB section. Avoids GPU swapchains and DX12
//! shader compiler DLLs completely.

use std::ffi::c_void;
use std::ptr;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HTTRANSPARENT, HWND_TOPMOST, RegisterClassW,
    SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_NCHITTEST, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR};

use crate::traits::SoftwareLayer;

unsafe extern "system" fn layered_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub struct Win32LayeredWindow {
    hwnd: HWND,
    mem_dc: HDC,
    dib: HBITMAP,
    old_obj: HGDIOBJ,
    dib_bits: *mut u8,
    buf_w: u32,
    buf_h: u32,
    visible: bool,
}

impl Win32LayeredWindow {
    pub fn create(title: &str) -> Result<Self, String> {
        unsafe {
            let hmodule =
                GetModuleHandleW(None).map_err(|err| format!("GetModuleHandleW failed: {err}"))?;
            let hinstance = HINSTANCE(hmodule.0);

            let class_name = HSTRING::from("KashiRhythmLayered");
            let window_title = HSTRING::from(title);

            let wnd_class = WNDCLASSW {
                lpfnWndProc: Some(layered_wnd_proc),
                hInstance: hinstance,
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wnd_class);

            // Omit WS_EX_NOREDIRECTIONBITMAP: UpdateLayeredWindow owns the layered surface.
            let ex_style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_TOPMOST;

            let hwnd = CreateWindowExW(
                ex_style,
                &class_name,
                &window_title,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinstance),
                None,
            )
            .map_err(|err| format!("CreateWindowExW (layered) failed: {err}"))?;

            let mem_dc = CreateCompatibleDC(None);
            if mem_dc.is_invalid() {
                let _ = DestroyWindow(hwnd);
                return Err("CreateCompatibleDC failed".to_owned());
            }

            Ok(Self {
                hwnd,
                mem_dc,
                dib: HBITMAP::default(),
                old_obj: HGDIOBJ::default(),
                dib_bits: ptr::null_mut(),
                buf_w: 0,
                buf_h: 0,
                visible: false,
            })
        }
    }

    fn ensure_dib(&mut self, width: u32, height: u32) -> bool {
        if self.buf_w == width && self.buf_h == height && !self.dib_bits.is_null() {
            return true;
        }
        unsafe {
            self.release_dib();
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    // Negative height selects top-down scanline order matching tiny-skia.
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = ptr::null_mut();
            let Ok(dib) =
                CreateDIBSection(Some(self.mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                return false;
            };
            if dib.is_invalid() || bits.is_null() {
                if !dib.is_invalid() {
                    let _ = DeleteObject(dib.into());
                }
                return false;
            }
            let prev = SelectObject(self.mem_dc, dib.into());
            self.dib = dib;
            self.old_obj = prev;
            self.dib_bits = bits as *mut u8;
            self.buf_w = width;
            self.buf_h = height;
            true
        }
    }

    fn release_dib(&mut self) {
        unsafe {
            if !self.old_obj.is_invalid() {
                SelectObject(self.mem_dc, self.old_obj);
                self.old_obj = HGDIOBJ::default();
            }
            if !self.dib.is_invalid() {
                let _ = DeleteObject(self.dib.into());
                self.dib = HBITMAP::default();
            }
            self.dib_bits = ptr::null_mut();
            self.buf_w = 0;
            self.buf_h = 0;
        }
    }
}

impl SoftwareLayer for Win32LayeredWindow {
    fn present_bgra(
        &mut self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        bgra_premul: &[u8],
        global_alpha: u8,
    ) {
        let needed = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .unwrap_or(0);
        if width == 0 || height == 0 || needed == 0 || bgra_premul.len() < needed {
            self.hide();
            return;
        }
        if !self.ensure_dib(width, height) {
            return;
        }
        unsafe {
            ptr::copy_nonoverlapping(bgra_premul.as_ptr(), self.dib_bits, needed);
            let pt_dst = POINT { x, y };
            let size = SIZE {
                cx: width as i32,
                cy: height as i32,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: global_alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&pt_dst),
                Some(&size),
                Some(self.mem_dc),
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if !self.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    fn move_alpha(&mut self, x: i32, y: i32, global_alpha: u8) {
        if !self.visible || self.buf_w == 0 || self.buf_h == 0 {
            return;
        }
        unsafe {
            let pt_dst = POINT { x, y };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: global_alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&pt_dst),
                None,
                None,
                None,
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
            self.release_dib();
        } else if !self.dib.is_invalid() {
            self.release_dib();
        }
    }

    fn raise_topmost(&mut self) {
        if !self.visible {
            return;
        }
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
}

impl Drop for Win32LayeredWindow {
    fn drop(&mut self) {
        self.release_dib();
        unsafe {
            if !self.mem_dc.is_invalid() {
                let _ = DeleteDC(self.mem_dc);
            }
            if !self.hwnd.is_invalid() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
