## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.7.3.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.7.3

### Fixes
- **Longer LLM Translation Timeout**: Raised the background LLM translation timeout from `25s` to `90s` (`45s` for connection tests) so slower models and proxies finish upgrading translations instead of falling back early.
- **Preset Switching Preserves LLM Config**: Treated LLM endpoint, API mode, and model as global settings alongside the API key and saved models so switching visual presets no longer clears them or triggers false `Modified` badges.
- **Saved Models Auto-Apply**: Selecting a saved LLM model now applies its endpoint, mode, and model right away, and the status hint clearly distinguishes unsaved draft changes from unconfigured LLM settings.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.7.2...v0.7.3
