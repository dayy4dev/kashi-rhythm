## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.4.0.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.4.0

### Discord Rich Presence (Native Local IPC)
- Added a clean-room native Rust Discord Rich Presence integration with zero extra dependencies and zero background threads when disabled.
- New **Integrations** tab in Settings with live connection status (`Off`, `Starting`, `Waiting for Discord`, `Connected`).
- Shows current track title, artist, playback progress bar (with Deezer/iTunes duration fallback when SMTC reports 0s), hover text matching the active song, and up to two buttons: a song link button (direct Deezer/Apple Music link or Spotify/YouTube search) and the Kashi Rhythm repository button.
- Added **Hide Presence on Sites** toggles to suppress Discord status on selected browser sites (YouTube, YouTube Music, Spotify, etc.).
- Added custom **small icon URL** input with image guidelines and a confirmation warning modal before applying custom URLs.
- Improved Deezer and iTunes cover lookup scoring for mixed CJK/romaji metadata, with automatic fallback to `country=JP` on iTunes.

### Text FX & Customization
- Added **Custom** text color mode with a color picker (`Album colors`, `White`, `Custom`) across overlay, Screen Saver, and live preview.
- Added **Text Depth (3D)** effect with configurable layers, X/Y step offsets, and color.
- Added **Hotkey Remapping UI** in the General tab with conflict detection and live reload.
- Added **JSON Export/Import Backup** for config and presets directly inside the Presets card.
- Timing offset badges are now clickable for manual keyboard input, with a dedicated **Reset** button requiring a 2-click confirmation within 3 seconds.

### Screen Saver (Kashi Rhythm Stage)
- Replaced the native white caption bar with a seamless custom title bar featuring centered **Kashi Rhythm Stage** text and macOS-style traffic-light controls matching Settings.
- Added a **Beat-reactive Pulse** toggle in the Screen Saver right-click context menu.
- Fixed frozen/leftover particles in Screen Saver by ticking and animating `screensaver.stage.particles` every frame.
- Cached Screen Saver background (with smooth bilinear scaling for blurred covers), clock, track label, title bar text, and traffic-light buttons to eliminate per-frame full-screen allocations and CPU resampling.

### Fixes & Polish
- Fixed the Dynamic Island notch triggering multiple times during the same track.
- Tightened LiriQo and LRCLIB title and duration matching so long videos and livestreams do not match incorrect lyrics.
- Fixed sidebar Now Playing card height and symmetric 12px left/right/bottom padding.
- Fixed timing offset badge spacing so it never overlaps the Reset button.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.3.1...v0.4.0
