## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.6.3.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.6.3

### Fixes
- **Consistent 2-column Settings alignment**: Fixed `form_row` label column width across all Settings tabs so controls (segmented bars, dropdowns, sliders, and color swatches) align cleanly regardless of label length.
- **Forbidden HUD Zones toolbar layout**: Separated the profile selector and action buttons (`Capture Screen`, `Reload Profiles`, `+ Add Zone`, `Save Zones`) into two clean rows with consistent spacing.
- **Fullscreen Screen Saver z-order**: Promoted **Kashi Rhythm Stage** to `HWND_TOPMOST` with `SetForegroundWindow` when entering fullscreen (and restored `HWND_NOTOPMOST` on exit) so auto-idle opens cleanly in front of the Settings window and taskbar.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.6.2...v0.6.3
