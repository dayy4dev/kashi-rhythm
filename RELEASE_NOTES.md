> **Hotfix Release** for `v0.6.6`: fixes inline Chinese translations slipping through on fresh LiriQo fetches and background word-sync upgrades.

## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.6.7.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.6.7 (Hotfix)

### Hotfix
- **Inline Chinese Translation Cleanup on LiriQo Fetches**: Routed `fetch_liriqo` through the full `tidy` pipeline so inline Chinese translations appended to English lyrics (including space-separated translations on fresh fetches and background word-sync upgrades) are stripped immediately before displaying or caching.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.6.6...v0.6.7
