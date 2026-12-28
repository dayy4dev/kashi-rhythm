use windows::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME};
use windows::Win32::Security::Credentials::{
    CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW,
    CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{PCWSTR, PWSTR};

const TARGET_PREFIX: &str = "KashiRhythm/";

fn target_utf16(name: &str) -> Vec<u16> {
    format!("{TARGET_PREFIX}{name}")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

pub fn get_secret(name: &str) -> Option<String> {
    let target = target_utf16(name);
    let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        if CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut ptr).is_err()
            || ptr.is_null()
        {
            return None;
        }
        let cred = &*ptr;
        let len = cred.CredentialBlobSize as usize;
        let out = if len == 0 || cred.CredentialBlob.is_null() {
            None
        } else {
            let bytes = std::slice::from_raw_parts(cred.CredentialBlob, len);
            String::from_utf8(bytes.to_vec())
                .ok()
                .filter(|s| !s.is_empty())
        };
        CredFree(ptr.cast());
        out
    }
}

pub fn set_secret(name: &str, value: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return delete_secret(name);
    }
    let blob = trimmed.as_bytes();
    if blob.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
        return Err("API key is too long for Windows Credential Manager.".to_owned());
    }
    let mut target = target_utf16(name);
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        LastWritten: FILETIME::default(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe {
        CredWriteW(&cred, 0)
            .map_err(|e| format!("Failed to store key in Windows Credential Manager: {e}"))
    }
}

pub fn delete_secret(name: &str) -> Result<(), String> {
    let target = target_utf16(name);
    unsafe {
        match CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(()),
            Err(e) => Err(format!(
                "Failed to remove key from Windows Credential Manager: {e}"
            )),
        }
    }
}
