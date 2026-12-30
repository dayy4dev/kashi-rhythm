use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionEnumerator, IAudioSessionManager2,
    IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Interface, PWSTR};

pub fn app_matches(app_id: &str, exe: &str) -> bool {
    let app_lower = app_id.to_ascii_lowercase();
    let exe_lower = exe.to_ascii_lowercase();
    if app_lower.is_empty() || exe_lower.is_empty() {
        return false;
    }
    if app_lower.ends_with(".exe") {
        let base = app_lower.rsplit(['\\', '/']).next().unwrap_or(&app_lower);
        return base == exe_lower;
    }
    let stem = exe_lower.strip_suffix(".exe").unwrap_or(&exe_lower);
    let compact: String = app_lower
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect();
    stem.len() >= 3 && compact.contains(stem)
}

fn process_name(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or(&full).to_owned()
    }
}

fn device_volumes(device: &IMMDevice, app_id: &str) -> Vec<ISimpleAudioVolume> {
    let mut out = Vec::new();
    unsafe {
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return out;
        };
        let Ok(sessions): Result<IAudioSessionEnumerator, _> = manager.GetSessionEnumerator()
        else {
            return out;
        };
        let Ok(count) = sessions.GetCount() else {
            return out;
        };
        for i in 0..count {
            let Ok(control) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(pid) = control2.GetProcessId() else {
                continue;
            };
            if pid == 0 {
                continue;
            }
            let exe = process_name(pid);
            if !app_matches(app_id, &exe) {
                continue;
            }
            if let Ok(volume) = control.cast::<ISimpleAudioVolume>() {
                out.push(volume);
            }
        }
    }
    out
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn matching_volumes(app_id: &str) -> Vec<ISimpleAudioVolume> {
    if app_id.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    unsafe {
        let _com = ComGuard(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };
        let Ok(devices) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
            return out;
        };
        let Ok(count) = devices.GetCount() else {
            return out;
        };
        for i in 0..count {
            let Ok(device) = devices.Item(i) else {
                continue;
            };
            out.extend(device_volumes(&device, app_id));
        }
    }
    out
}

pub fn get_volume(app_id: &str) -> Option<f32> {
    let volumes = matching_volumes(app_id);
    let first = volumes.first()?;
    let level = unsafe { first.GetMasterVolume().ok()? };
    Some((level.clamp(0.0, 1.0) * 1000.0).round() / 1000.0)
}

pub fn set_volume(app_id: &str, value: f32) -> Option<f32> {
    let clamped = value.clamp(0.0, 1.0);
    let volumes = matching_volumes(app_id);
    if volumes.is_empty() {
        return None;
    }
    let mut updated = false;
    for volume in volumes {
        if unsafe { volume.SetMasterVolume(clamped, std::ptr::null()).is_ok() } {
            updated = true;
        }
    }
    updated.then_some(clamped)
}

#[cfg(test)]
mod tests {
    use super::app_matches;

    #[test]
    fn matches_exe_and_aumid_variants() {
        assert!(app_matches("Spotify.exe", "spotify.exe"));
        assert!(app_matches(r"C:\Apps\Spotify.exe", "Spotify.exe"));
        assert!(app_matches(
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
            "Spotify.exe"
        ));
        assert!(app_matches("MSEdge", "msedge.exe"));
        assert!(!app_matches("Chrome", "Spotify.exe"));
        assert!(!app_matches("", "Spotify.exe"));
        assert!(!app_matches("app", "ab.exe"));
    }
}
