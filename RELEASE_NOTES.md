## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.4.1.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

## What's New in v0.4.1

### Fixes
- **Updater HTTP 403/429 fallback**: Automatically falls back to the public `releases/latest` redirect when `api.github.com` hits unauthenticated rate limits, and shows a clearer error message if both fail.
- **Live Text Color & Text Depth (3D) preview**: Added `text_color` and all `depth` settings to the live preview cache key so changes appear immediately without tweaking another slider.
- **Browser site detection & Discord RPC hiding**: Enumerates visible Windows window titles via `EnumWindows` for browser media sessions (including Helium) so both **Browser Site Filters** and **Hide Presence on Sites** accurately detect YouTube Music, YouTube, SoundCloud, and other sites.
- **Browser playback safety**: Avoids classifying unknown browser sessions as `other` when no host domain or window title is available, preventing false blocking of YouTube Music tracks.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.4.0...v0.4.1
