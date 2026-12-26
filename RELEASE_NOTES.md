## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.6.1.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.6.1

### Fixes
- **Updater download limit (> 10 MB)**: Fixed `Download read failed: the response body is larger than request limit: 10485760` by streaming release downloads in 64 KB chunks with a 200 MB safety cap and 180s timeout.

### Improvements
- **Live download progress**: Added a progress bar and live percentage/size readout (`Downloading vX.Y.Z... 42% (5.2 / 12.4 MB)`) while downloading updates.
- **Formatted Changelog Modal**: Replaced raw inline Markdown inside the **Updates** card with a **`View Changelog`** button that opens a scrollable modal rendering headings, tables, bullets, bold text, and inline code cleanly.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.6.0...v0.6.1
