## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.6.2.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.6.2

### Fixes
- **No console flash on Update & Restart / Open URL**: Added `CREATE_NO_WINDOW` (`0x0800_0000`) when launching the Windows updater PowerShell script and browser URL commands so no terminal window briefly pops up.
- **Full release notes in Changelog modal**: Removed the 6-line truncation when fetching GitHub release notes so the entire changelog displays inside the modal.
- **Changelog modal close button alignment**: Locked modal header width and wrapped Markdown table cells so the **`Close`** button stays flush in the top-right corner.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.6.1...v0.6.2
