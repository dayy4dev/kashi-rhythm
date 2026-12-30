## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.9.0.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.9.0

### Edit Mode Templates
- **Three New Lyric Templates**: Added `Block`, `Paper Cutout`, and `Editorial` templates under `Edit` mode with per-template customization controls in `General` and an informational banner in `Text FX`.
- **Sharper Rendering & Smooth Pacing**: Improved text sharpness (SSAA and pixel snapping), fixed torn-paper seams and washi tape alignment, prevented edge clipping with safe screen clamping, added album/white accent options for `Block`, and tuned animation pacing for smooth 60 fps playback.
- **Dedicated Template Position Editor**: Added anchor-only drag positioning for Edit templates without changing box size or overwriting `Classic`/`Typewriter` layout settings.

### Settings UI & UX Polish
- **Editable Slider Values & Reset Icons**: Made slider value badges directly editable across Settings and replaced text reset buttons with compact reset icons featuring two-click confirmation (including in `Hotkeys`).
- **Consistent Notch Naming & Keyboard Flow**: Standardized naming to `Notch` across the UI, translations, and README; prevented unhandled `Esc` from closing Settings; wired remaining translation strings; and added focus rings plus `Enter`/`Space` activation for zone chips and section toggles.
- **External Config Reload**: Settings now reloads external changes to `config.json` before saving so toggles changed outside the window are not overwritten.

### Fixes, Performance & Stability
- **Lyric & Rendering Fixes**: Used real track duration for the outro `Countdown Ring`, prevented multi-line Vinyl wipe bleed, strengthened the `Spark` beat pulse, cleared stale in-memory translations when switching target language, tightened LLM translation prompting, and fixed Amazon Music/browser site matching, Notch artist fade, right-aligned Screen Saver clock, and `gpu-wgpu` parity.
- **Updater & Resource Hygiene**: Added streaming update downloads with incremental SHA-256 verification, bounded the lyrics disk cache (`500` files / `32 MB`) with stale temp cleanup, added a 5-minute Discord negative-cache TTL, shared decoded album covers with exact 3x3 downsampling, cached template fonts, replaced `reg.exe` subprocess calls with native Win32 Registry APIs, and hardened panic/leak paths.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.8.0...v0.9.0
