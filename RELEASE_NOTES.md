## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.9.2.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.9.2

### Bug Fixes
- **Slow Line-Synced Lyrics Timing**: Raised line-synced hold thresholds in `Stage::sung_end` (`20.0s` before an empty interlude marker, `18.0s` before another lyric line) and adjusted the fallback duration estimate for unannotated long gaps (`(chars * 0.12).clamp(4.5, 9.0)`), so slow songs without word-level timestamps no longer fade out early.
- **Stale Faded Frame Clearing**: Added `stage_settled` and `alpha_settled` transitions in the main render loop to draw one final frame when fade animations reach `0.0`, ensuring `lyrics_layer.hide()` always clears the last faint frame instead of leaving ghosted lyrics on screen.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.9.1...v0.9.2
