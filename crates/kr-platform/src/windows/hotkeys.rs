//! Global hotkey registration using a dedicated Win32 message-loop thread.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_HOTKEY, WM_QUIT,
};

use crate::traits::{HotkeyBinding, HotkeyManager};

const WM_RELOAD_HOTKEYS: u32 = WM_APP + 10;

/// Parsed Win32 hotkey modifier mask and virtual-key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedShortcut {
    pub modifiers: u32,
    pub vk: u32,
}

/// Parses human-readable shortcuts like `"Ctrl+Alt+L"` or `"Ctrl+Alt+Up"`.
pub fn parse_shortcut(shortcut: &str) -> Option<ParsedShortcut> {
    let mut modifiers = 0u32;
    let mut vk: Option<u32> = None;

    for raw in shortcut.split('+') {
        let token = raw.trim();
        if token.is_empty() {
            return None;
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= MOD_CONTROL.0,
            "alt" => modifiers |= MOD_ALT.0,
            "shift" => modifiers |= MOD_SHIFT.0,
            "win" | "super" | "meta" => modifiers |= MOD_WIN.0,
            "up" => vk = Some(0x26),
            "down" => vk = Some(0x28),
            "left" => vk = Some(0x25),
            "right" => vk = Some(0x27),
            "space" => vk = Some(0x20),
            "enter" | "return" => vk = Some(0x0D),
            "esc" | "escape" => vk = Some(0x1B),
            "tab" => vk = Some(0x09),
            other if other.starts_with('f') => {
                let num: u32 = other[1..].parse().ok()?;
                if (1..=24).contains(&num) {
                    vk = Some(0x6F + num);
                } else {
                    return None;
                }
            }
            other if other.len() == 1 => {
                let ch = other.as_bytes()[0].to_ascii_uppercase();
                if ch.is_ascii_alphanumeric() {
                    vk = Some(ch as u32);
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }

    Some(ParsedShortcut { modifiers, vk: vk? })
}

struct SharedState {
    bindings: Mutex<Vec<HotkeyBinding>>,
    pressed_tx: Sender<String>,
    failed_tx: Sender<Vec<String>>,
}

pub struct Win32HotkeyManager {
    shared: Arc<SharedState>,
    pressed_rx: Receiver<String>,
    failed_rx: Receiver<Vec<String>>,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Win32HotkeyManager {
    pub fn new() -> Self {
        let (pressed_tx, pressed_rx) = mpsc::channel();
        let (failed_tx, failed_rx) = mpsc::channel();
        let shared = Arc::new(SharedState {
            bindings: Mutex::new(Vec::new()),
            pressed_tx,
            failed_tx,
        });
        let (ready_tx, ready_rx) = mpsc::channel();
        let shared_thread = Arc::clone(&shared);

        let thread = thread::Builder::new()
            .name("kr-hotkeys".to_owned())
            .spawn(move || hotkey_loop(shared_thread, ready_tx))
            .ok();

        let thread_id = ready_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap_or(0);
        Self {
            shared,
            pressed_rx,
            failed_rx,
            thread_id,
            thread,
        }
    }
}

impl Default for Win32HotkeyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl HotkeyManager for Win32HotkeyManager {
    fn bind(&mut self, bindings: &[HotkeyBinding]) -> Vec<String> {
        if let Ok(mut guard) = self.shared.bindings.lock() {
            *guard = bindings.to_vec();
        }
        if self.thread_id != 0 {
            let posted = unsafe {
                PostThreadMessageW(self.thread_id, WM_RELOAD_HOTKEYS, WPARAM(0), LPARAM(0)).is_ok()
            };
            if !posted {
                return bindings.iter().map(|b| b.id.clone()).collect();
            }
            self.failed_rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .unwrap_or_default()
        } else {
            bindings.iter().map(|b| b.id.clone()).collect()
        }
    }

    fn poll_pressed(&mut self) -> Option<String> {
        self.pressed_rx.try_recv().ok()
    }
}

impl Drop for Win32HotkeyManager {
    fn drop(&mut self) {
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn register_all(bindings: &[HotkeyBinding]) -> (HashMap<i32, String>, Vec<String>) {
    let mut ids = HashMap::new();
    let mut failed = Vec::new();
    for (idx, binding) in bindings.iter().enumerate() {
        let Some(parsed) = parse_shortcut(&binding.shortcut) else {
            failed.push(binding.id.clone());
            continue;
        };
        let id = (idx + 1) as i32;
        let mods = HOT_KEY_MODIFIERS(parsed.modifiers | MOD_NOREPEAT.0);
        let ok = unsafe { RegisterHotKey(None, id, mods, parsed.vk).is_ok() };
        if ok {
            ids.insert(id, binding.id.clone());
        } else {
            failed.push(binding.id.clone());
        }
    }
    (ids, failed)
}

fn unregister_all(ids: &HashMap<i32, String>) {
    for &id in ids.keys() {
        unsafe {
            let _ = UnregisterHotKey(None, id);
        }
    }
}

fn hotkey_loop(shared: Arc<SharedState>, ready_tx: Sender<u32>) {
    let mut msg = MSG::default();
    unsafe {
        // Force creation of the thread message queue before advertising the thread ID.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let tid = GetCurrentThreadId();
        let _ = ready_tx.send(tid);

        let mut registered: HashMap<i32, String> = HashMap::new();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            match msg.message {
                WM_HOTKEY => {
                    let id = msg.wParam.0 as i32;
                    if let Some(name) = registered.get(&id) {
                        let _ = shared.pressed_tx.send(name.clone());
                    }
                }
                WM_RELOAD_HOTKEYS => {
                    unregister_all(&registered);
                    let bindings = shared
                        .bindings
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    let (next_ids, failed) = register_all(&bindings);
                    registered = next_ids;
                    let _ = shared.failed_tx.send(failed);
                }
                _ => {}
            }
        }
        unregister_all(&registered);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_shortcuts() {
        let toggle = parse_shortcut("Ctrl+Alt+L").expect("valid shortcut");
        assert_eq!(toggle.modifiers, MOD_CONTROL.0 | MOD_ALT.0);
        assert_eq!(toggle.vk, b'L' as u32);

        let up = parse_shortcut("Ctrl+Alt+Up").expect("valid arrow shortcut");
        assert_eq!(up.vk, 0x26);

        let f12 = parse_shortcut("Shift+F12").expect("valid function key");
        assert_eq!(f12.modifiers, MOD_SHIFT.0);
        assert_eq!(f12.vk, 0x7B);

        assert!(parse_shortcut("Ctrl+InvalidKey").is_none());
        assert!(parse_shortcut("Ctrl+Alt").is_none());
    }
}
