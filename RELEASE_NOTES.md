## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.6.5.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.6.5

### Highlights
- **Direct Discord Song Links via Odesli**: Listening on Spotify, YouTube Music, or YouTube now resolves direct song URLs (`open.spotify.com/track/...`, `music.youtube.com/watch?v=...`) lazily and caches them in memory, with automatic fallback to search links if unavailable.
- **Tighter Beat Detection**: Focused kick/bass detection band (`40-105 Hz`), longer refractory period (`0.36s`), stricter flux threshold, and relative energy filtering so beat-reactive effects stay locked to real bass/kick hits.
- **Lower Memory Footprint**: Trimmed duplicate CJK font fallbacks, lowered sprite cache cap (`96 -> 32`), and added Windows working-set trimming when closing **Kashi Rhythm Stage**.
- **Direct Hex Editing in Color Pickers**: Every color picker in Settings now includes a vertically centered editable hex input (`#RRGGBB` or `RRGGBB`).
- **Updated First-Run Defaults**: Tuned out-of-the-box defaults (`scale: 0.7`, `held_style: stretch`, `interlude_style: spectrum`, `title_drop: never`, `depth: on / 2 / #616280`, `romaji: on`, `card_scale: 0.6`, `screensaver_bg_mode: vinyl`, `screensaver_beat_pulse: off`).

### Fixes
- **Late SMTC Cover Art Retry**: Media worker now retries fetching album thumbnails every 2 seconds (up to 5 attempts) when players like Spotify publish track metadata before cover art is ready.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.6.4...v0.6.5
