## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.7.2.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.7.2

### Improvements
- **Vinyl Stage Romanization & Translation**: Placed Romanization above the active lyric line and Translation below it so both show together, removed the 1.5-line clipping limit so multi-line translations display cleanly, and balanced vertical spacing using actual glyph ink bounds with extra breathing room.
- **Vinyl Sub-line Caching**: Added separate 1-slot caches for Romanization and Translation in Vinyl mode to avoid per-frame text shaping allocations and re-rasterization when translations upgrade.
- **Album Color Extraction**: Tuned OKLab palette scoring and chroma limits to favor real album accents over muted beige backgrounds while keeping text colors restrained and cohesive.
- **Lower Minimum Scales**: Lowered **Text scale** minimum to `0.40x` and **Lyrics Translation** scale minimum to `15%` (with matching render floors).
- **Reopen Settings After Update**: **Update & Restart** now launches the updated app with `--open-settings` so the overlay, tray, and Settings window come back together.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.7.1...v0.7.2
