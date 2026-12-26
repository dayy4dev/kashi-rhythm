## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.5.0.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.5.0

### New Features
- **Selectable Interlude Styles**: Choose how instrumental breaks appear in **Settings > General > Interlude style**:
  - **Dots**: Classic three bouncing circles.
  - **Ring (`CountdownRing`)**: Progress arc sweeping toward the next lyric line with a beat-reactive center dot.
  - **Wave (`Waveform`)**: Dual-layer glowing sine wave that pulses with the beat.
  - **Spectrum**: 7 rounded vertical equalizer bars tinted across the album art palette.
  - **Spark**: Kashi Rhythm's 4-point star emblem with a faceted inner highlight and two orbiting mini-stars.
- **Pre-lyric Anticipation**: Interlude indicators smoothly shrink and fade out shortly before the next vocal line enters.
- **Korean Word Segmentation (`ko-dic` mmap)**: Added optional lazy `mmap` segmentation for spaceless Korean lyrics (`KR_KO_DICT_DIR`, `%APPDATA%\KashiRhythm\dict\ko-dic`, or `<exe_dir>\dict\ko-dic`), giving accurate per-word romanization spans with 0 MB binary bloat and 0 MB idle RAM.

### Fixes
- **Clear lyrics reliably during long instrumental breaks**: Added `Line::sanitize_tail()` to clamp inflated trailing punctuation/character durations from upstream providers (applied on both fetch and cache load), and improved line-synced LRC pause detection so lyrics clear promptly and hand off to the interlude indicator.
- **Discord Rich Presence small icon**: Switched the default `small_image` to the Discord Developer Portal asset key `kashi_rhythm` so it loads directly from Discord's CDN without relying on raw GitHub URLs.
- **Higher-resolution app icons**: Updated `icon.png` (512x512), `icon_64.png`, and multi-size `icon.ico` (16 to 256 px).
- **Clippy CI**: Resolved `clippy::needless_bool` in `discord::is_track_hidden`.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.4.2...v0.5.0
