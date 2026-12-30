## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.9.1.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.9.1

### Template Sublines & Typography
- **Romaji & Translation Across All Edit Templates**: Added embedded per-scrap romaji and contoured translation notes (`Note` and `Clean` styles) for `Paper Cutout`, camera-aligned 2x SSAA sublines for `Block`, and crisp 1:1 header/footer sublines for `Editorial`.
- **Subline Outline & Outro Fade**: Added independent outline toggle, width, and color controls for Romanization and Translation across Classic, Typewriter, and Edit templates, plus automatic outro fade-out during instrumental endings.
- **On-Demand User Fonts & Weight Controls**: Lazy-loaded selected system and user fonts from the Windows Registry (fixing font selection in the overlay), kept the `Font family` search dropdown open when clicking inside the search box, and added `Regular`/`Bold` controls for main lyrics, romaji, and translations.
- **Startup Toggle & UI Cleanup**: Added the `Run on Startup` toggle under `Updates & Logs`, tightened `Paper Cutout` collage spacing and contoured translation notes, aligned outline slider precision to `0.25 px`, and cleaned up redundant controls in `Sources`.

### Major RAM & CPU Optimization
- **Idle Working Set Under 15 MB**: Trimmed working set after startup, hide, pause, cover decode, and template switch; released hidden Win32 DIBs and raw cover buffers; capped sprite cache dimensions; reset `SwashCache` on hide; and parked the WASAPI beat listener when inactive.
- **Lazy CJK Fonts, Shared Renderer & Evictable Dicts**: Lazy-loaded CJK fallback fonts per script (~42 MB saved when unused), shared a single `SoftwareRenderer`/`FontSystem` between the overlay and Screen Saver, evicted Lindera dictionaries when romaji is disabled, and merged JP/KR segmentation into a single pass.
- **Render & Background Efficiency**: Capped background enrichment workers to a single thread, reused a shared `ureq::Agent`, lazy-initialized Settings previews with reusable RGBA buffers, switched moving sprite draws to `Bilinear`, and eliminated redundant per-frame calculations.

### Reliability & Bug Fixes
- **Screen Saver & Overlay Isolation**: Prevented stale Screen Saver `WM_SIZE` events from shrinking the shared overlay renderer (fixing off-center lyrics), and ensured hidden Screen Saver windows stay hidden when exiting fullscreen.
- **Updater, Visual & Safety Fixes**: Verified `SHA256SUMS.txt` before downloading update binaries, fixed the `Paper Cutout` wipe-in wedge artifact, kept `Editorial` crisp on beats, prevented unstretched upright pillars from squashing in `Block`, synchronized `Block` dirty rects with camera bounds, added mutex-protected log rotation with tail seeking, and fixed SMTC timestamp subtraction and hotkey recv timeouts.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.9.0...v0.9.1
