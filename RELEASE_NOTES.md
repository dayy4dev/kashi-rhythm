## What to Download

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-v0.7.0.exe`** | **Recommended.** Windows installer with shortcuts and optional startup entry. |
| `kashi-rhythm.exe` | Portable standalone executable (no installer required). |
| `SHA256SUMS.txt` | SHA-256 checksums for verifying downloaded files. |

> **Windows SmartScreen:** If Windows shows *"Windows protected your PC"*, click **More info** -> **Run anyway**. See the [README](https://github.com/dayy4dev/kashi-rhythm#download) for details.

## What's New in v0.7.0

### Context-Aware Translation
- **Improved Google Translate Pipeline**: Preserves original song line order instead of deduplicating before sending, detects dominant scripts on mixed-language tracks (such as J-pop or K-pop with English choruses), clears stale translations on same-language songs, and bisects mismatched chunks instead of failing the whole song.
- **Optional Multi-Mode LLM Translation**: Bring your own API key in **Settings > Language > Lyrics Translation** with support for `Auto-detect`, `Chat Completions`, `Responses API`, and `Anthropic Messages`.
- **Provider Presets & Model Tools**: Quick presets for `OpenAI`, `Gemini`, `OpenRouter`, `Anthropic`, `DeepSeek`, `Groq`, `OpenCode`, `Ollama`, and `Custom` (enter base URL up to `/v1` only). Includes a **Fetch** button for live model lists, a searchable full-width **Model** dropdown, a **Test** button, and **Saved models** (dropdown with `Update`, `Save As...`, `Rename`, and `Delete`).
- **Instant Preview & Background Upgrade**: Lyrics appear immediately without blocking on translation. For new uncached songs in LLM mode, Google Translate renders immediately first, then swaps automatically to the LLM translation as soon as it finishes and writes to cache. Translation preview and upgrade events are logged in **Updates & Logs**.
- **Secure API Key Storage**: LLM API keys are encrypted in **Windows Credential Manager** (migrating any legacy plaintext key automatically) and are never written to `config.json`, backups, presets, or logs.

### Settings UI Polish
- **Layout & Minimum Window Size**: Raised Settings minimum size to `980x640` (default `1040x700`), fixed `form_row` and `toggle_row` spacing, added responsive slider/ComboBox widths, and prevented buttons from wrapping character-by-character.
- **Clearer Text Selection**: Added higher-contrast theme-matched `selection_bg()` colors for both Light and Dark modes.
- **Live Config Reload**: Updating LLM engine, endpoint, API mode, model, or saved API key now immediately refreshes the background lyrics worker without restarting.

**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/compare/v0.6.7...v0.7.0
