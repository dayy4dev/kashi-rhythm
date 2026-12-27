## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.6.4.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.6.4

### Highlights
- **Overhauled Game Zones UX**: Streamlined 3-step toolbar, **Pick Running App** dropdown, inline profile renaming (keeping `.exe` unchanged), confirmation modals for **Delete Profile** and **Clear All**, auto-save on every change, quick HUD corner presets, wrapping zone chips with red hover delete icons, `Delete`/`Backspace` removal, and collapsible percentage-based **Advanced** controls with chevron indicators.
- **Allow bottom half in Edit mode**: New toggle letting Edit mode place lyrics below the midpoint line, with a live preview guide line matching the active boundary.
- **Focused `Ctrl+Z` / `Ctrl+Y` Undo & Redo**: Native undo/redo across Settings and Game Zones that only triggers when the Settings window is focused and no text field is active.
- **Update Prompt Modal & Always-Visible Changelog**: Opening Settings now displays a clean update notification modal (`Update & Restart`, `View Changelog`, `Maybe Later`). The **View Changelog** button is always visible and falls back to the installed version's release notes offline.

### Fixes & Polish
- Refined download progress bar height (`20px`) with percentage text following the filled bar edge.
- Added **Segoe UI Semibold** font family for crisp inline bold emphasis while keeping modal and section headings regular weight.
- Updated application icon artwork across PNG and multi-size ICO assets.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.6.3...v0.6.4
