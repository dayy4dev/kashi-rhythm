## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.6.0.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.6.0

### New Features
- **Vinyl Mode for Kashi Rhythm Stage (Screen Saver)**: A glossy rotating vinyl record with micro-grooves, circular album cover center label, metallic spindle ring, soft angular room sheen, and smooth pause inertia.
  - Features its own dedicated clean right-side lyric column (independent of overlay mode, tilt, depth, or alignment settings).
  - Apple-Music-style multi-line reading highlight sweep, smooth bottom-to-top scroll transitions, subtle blur on inactive lines, dynamic height-aware spacing, and interlude indicators during instrumental breaks.
  - Selectable in **Settings > Screen Saver** and the Stage right-click menu.
- **Chorus Mood Shift & Dynamic Palette Flow**: Automatically shifts glow intensity and flows across your album cover's 3-color palette between Verse, Chorus/Title Drop, and Interlude states with zero extra sprite-cache thrashing.

### Performance & Memory
- **Free Stage renderer and caches on close**: Closing **Kashi Rhythm Stage** now drops `SoftwareRenderer` and all cached buffers (`bg_base`, `frame_buf`, vinyl textures, line cache, fonts) so RAM drops back down immediately.
- **Shared sprite cache via `Arc<Pixmap>`**: Eliminated full bitmap cloning on every sprite cache hit.
- **1-byte alpha mask cache for Vinyl Mode**: Replaced 4-byte RGBA line cache entries with 1-byte alpha masks (and capped at 16 nearby lines), precomputed static shadow/sheen layers, and tuned frame pacing for smoother, lighter playback.
- **Reduced background polling**: Doubled IPC/config polling interval from `0.25s` to `0.5s` to cut idle disk activity.

### Refactor
- Split `vinyl.rs`, `discord.rs`, and `kr-ui/src/lib.rs` confirm modal logic into focused, maintainable submodules.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.5.0...v0.6.0
