## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.4.2.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.4.2

### Fixes
- **Keep line-synced LRC lyrics visible longer**: Fixed an issue where held or CJK lyric lines (such as *I CAN'T STOP THE LONELINESS*) faded out several seconds early. Line-synced LRC lines without end timestamps now stay visible until the next line begins (capped at 12s for long unannotated instrumental breaks). Word-synced lines keep using their exact end timestamp plus `HIDE_AFTER_SECS`.
- **Windows icon rebuild reliability**: Added `cargo:rerun-if-changed` for `assets/icon.ico` in `kr-app/build.rs` so executable icon resources always update when the icon changes.

### Assets & Docs
- **New application icon**: Updated `icon.png`, `icon_64.png`, and multi-size `icon.ico` with the new Kashi Rhythm logo.
- **Redesigned README**: Added a user-friendly centered hero, `FollowTheLyrics` credit, Settings screenshot, **How to Use** guide (including system tray controls), **Lightweight by Design**, **Safety & Privacy**, and the full customizable hotkeys table.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.4.1...v0.4.2
