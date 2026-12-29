## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.8.0.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.8.0

### Redesigned Settings UI
- **Dynamic Album-Accent Theme**: Rebuilt the Settings interface with adaptive album-cover accents (WCAG AA button contrast) and a calm blue idle accent (`#5C9AE2`), supporting both dark and light modes.
- **Visual Mode & Style Tiles**: Added custom-drawn visual preview tiles for Display Mode (`Classic`, `Edit`, `Typewriter`), Interlude style, and Screen Saver backdrops, plus a redesigned Position editor grid.
- **Hero Gradient Stages**: Added matching radial accent gradients to the Romanization preview, Notch preview (docked cleanly at the top edge), Text FX stage, and sidebar Now Playing card with a gradient playback bar.
- **Typography & Controls Polish**: Switched UI fonts to `Segoe UI` and `Segoe UI Semibold`, pinned the Text FX preview column while scrolling settings, scrolled tab titles naturally on other tabs, hid idle scrollbars, and gated keyboard focus rings on `Tab`.

### Redesigned Windows System Tray Popup
- **Album-Aware Tray Card**: Replaced the flat GDI tray menu with a pure-Rust double-buffered 32-bit popup matching the Settings theme, complete with album art/idle app icon, hero radial gradient, live progress bar, playback status dot, custom vector icons, shortcut pills, and danger hover styling on Quit.
- **Stay-Open Toggle Switches**: Made the tray popup modeless so toggling `Show Lyrics`, `Pause Lyric Sync`, or `Run on Startup` updates inline without closing the menu.
- **Direct Update Link**: Clicking `Update available` in the tray popup now opens Settings directly on the `Updates & Logs` tab (whether Settings is closed or already open).

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.7.3...v0.8.0
