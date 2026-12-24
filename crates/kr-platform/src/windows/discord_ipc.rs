//! Native Win32 named-pipe transport for Discord Local IPC.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};

use crate::traits::DiscordIpcTransport;

pub struct Win32DiscordPipe {
    file: File,
}

impl Win32DiscordPipe {
    /// Connects to the first available `\\?\pipe\discord-ipc-{0..9}` pipe.
    pub fn connect() -> Result<Self, String> {
        let mut last_err = None;
        for index in 0..10 {
            let path = format!(r"\\?\pipe\discord-ipc-{index}");
            match OpenOptions::new().read(true).write(true).open(&path) {
                Ok(file) => return Ok(Self { file }),
                Err(err) => last_err = Some(err),
            }
        }
        Err(last_err.map_or_else(
            || "Discord IPC pipe not found".to_owned(),
            |e| format!("Discord IPC pipe unavailable: {e}"),
        ))
    }
}

impl DiscordIpcTransport for Win32DiscordPipe {
    fn write_all(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.file
            .write_all(bytes)
            .and_then(|()| self.file.flush())
            .map_err(|e| format!("Discord IPC write failed: {e}"))
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), String> {
        self.file
            .read_exact(buf)
            .map_err(|e| format!("Discord IPC read failed: {e}"))
    }
}
