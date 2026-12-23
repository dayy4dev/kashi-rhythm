use std::collections::BTreeSet;

use windows::Win32::Graphics::Gdi::{
    DEFAULT_CHARSET, ENUMLOGFONTEXW, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC, TEXTMETRICW,
};

unsafe extern "system" fn enum_font_proc(
    lf: *const windows::Win32::Graphics::Gdi::LOGFONTW,
    _tm: *const TEXTMETRICW,
    _font_type: u32,
    lparam: windows::Win32::Foundation::LPARAM,
) -> i32 {
    if lf.is_null() || lparam.0 == 0 {
        return 1;
    }
    unsafe {
        let elf = &*(lf as *const ENUMLOGFONTEXW);
        let raw = &elf.elfLogFont.lfFaceName;
        let len = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
        let name = String::from_utf16_lossy(&raw[..len]);
        let trimmed = name.trim();
        if !trimmed.is_empty() && !trimmed.starts_with('@') {
            let set = &mut *(lparam.0 as *mut BTreeSet<String>);
            set.insert(trimmed.to_owned());
        }
    }
    1
}

pub fn list_installed_fonts() -> Vec<String> {
    let mut set = BTreeSet::<String>::new();
    unsafe {
        let hdc = GetDC(None);
        if hdc.is_invalid() {
            return Vec::new();
        }
        let lf = LOGFONTW {
            lfCharSet: DEFAULT_CHARSET,
            ..Default::default()
        };
        let ptr = (&mut set as *mut BTreeSet<String>) as isize;
        EnumFontFamiliesExW(
            hdc,
            &lf,
            Some(enum_font_proc),
            windows::Win32::Foundation::LPARAM(ptr),
            0,
        );
        let _ = ReleaseDC(None, hdc);
    }
    set.into_iter().collect()
}
