//! Named Win32 mutex for single-instance enforcement.

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

use crate::traits::InstanceLock;

pub struct Win32InstanceLock {
    handle: HANDLE,
}

// A Win32 mutex handle can be closed on any thread once released.
unsafe impl Send for Win32InstanceLock {}

impl Drop for Win32InstanceLock {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

impl InstanceLock for Win32InstanceLock {}

pub fn acquire(name: &str) -> Option<Box<dyn InstanceLock>> {
    let mutex_name = HSTRING::from(format!("Local\\{name}"));
    unsafe {
        let handle = CreateMutexW(None, false, &mutex_name).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return None;
        }
        Some(Box::new(Win32InstanceLock { handle }))
    }
}
