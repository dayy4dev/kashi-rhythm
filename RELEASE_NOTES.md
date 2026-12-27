## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.6.6.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.6.6

### Highlights
- **Per-Track Sync Helper & Live Offset Slider**: **Sources > Timing Offset** now shows player vs provider duration diff with a 1-click **Apply** button, quick nudges (`-0.5s` / `+0.5s`), a **Line starts now** sync helper, and a **Re-fetch** button when provider duration is missing. Offset sliders now use `0.05s` steps (2 decimals) and sync live with hotkey changes.
- **Per-Track Offset Hotkeys**: `Ctrl+Alt+Up` / `Ctrl+Alt+Down` now adjust the active song's offset in `0.25s` steps (`+0.25s` earlier / `-0.25s` later), or global offset when no track is playing.
- **Configurable Edit Mode Perspective Tilt**: Added **Tilt strength** (`0%-200%`) and **Tilt rotation** (`0%-250%`) sliders under **General > Edit Animations** with stronger, clearer 2D affine skew at zero extra CPU or RAM overhead (`Center` lines stay flat).
- **Safer Shortcut Management**: Switched default Screen Saver hotkey from `Ctrl+Alt+F` to `Ctrl+Alt+K`, added live `"In use by another app"` conflict warnings, fixed offset hotkey labels, and added 2-click confirmation to **Reset** and **Reset All Shortcuts**.
- **Built-in Uninstall Flow**: Added an **Uninstall Kashi Rhythm** card in **Updates & Logs** with a confirmation modal and an option to keep or delete `%APPDATA%\KashiRhythm` data (also supported in the Windows installer uninstaller).

### Fixes
- **Bold CJK Fallback Fonts**: Switched Japanese, Korean, and Chinese fallback fonts to Bold weights (`YuGothB`, `malgunbd`, `msyhbd`) for clearer lyric legibility.
- **Inline Chinese Translation Stripping**: Automatically strips inline Chinese translations appended to Latin lyric lines (such as LiriQo tracks) while preserving genuine CJK songs.
- **Flicker-Free Tray Menu**: Added double-buffered painting and `WM_ERASEBKGND` handling to eliminate hover flicker in the Windows tray menu.
- **Shortcut Button Spacing**: Added spacing beside **Reset All Shortcuts** so the button and helper label no longer sit flush together.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.6.5...v0.6.6
