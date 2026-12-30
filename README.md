<p align="center">
  <img src="assets/icon.png" alt="Kashi Rhythm logo" width="96" height="96" />
</p>

<h1 align="center">Kashi Rhythm</h1>

<h3 align="center">Pure Rust desktop lyrics. Right over your music and games.</h3>

<p align="center">
  <strong>Synced word-by-word lyrics, romaji, translation, Dynamic Island notch, Vinyl Mode stage, and Discord Rich Presence.</strong>
</p>

<p align="center">
  Built in pure Rust for Windows, working automatically with Spotify, YouTube Music, and other players.<br />
  Tiny, quiet in the background, and stays out of your way until music plays.
</p>

<p align="center">
  <a href="https://github.com/dayy4dev/kashi-rhythm/releases/latest"><img src="https://img.shields.io/github/v/release/dayy4dev/kashi-rhythm?label=release&style=flat-square" alt="Release" /></a>
  <a href="https://github.com/dayy4dev/kashi-rhythm/stargazers"><img src="https://img.shields.io/github/stars/dayy4dev/kashi-rhythm?style=flat-square" alt="Stars" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/Windows-0078D6?style=flat-square&logo=windows&logoColor=white" alt="Windows" />
  <img src="https://img.shields.io/badge/Built%20with-Rust-000000?style=flat-square&logo=rust&logoColor=white" alt="Built with Rust" />
</p>

<p align="center">
  Inspired by <a href="https://github.com/War3l/FollowTheLyrics"><strong>FollowTheLyrics</strong></a> by War3l.
</p>

<p align="center">
  <img src="assets/vinyl-preview.jpg" alt="Kashi Rhythm Stage in Vinyl Mode showing Remember Summer Days with spinning cover art, clean karaoke wipe, and blurred scrolling lyrics" width="820" />
</p>

<p align="center">
  <img src="assets/settings-preview.jpg" alt="Kashi Rhythm Settings panel on the Text FX tab with album-accent blue gradient theme, pinned live preview, and hero Now Playing card" width="820" />
</p>

## Interlude Styles

Visual indicators rendered directly by Kashi Rhythm during instrumental intros, breaks, and outros:

<table>
  <thead>
    <tr>
      <th width="20%" align="center">Dots</th>
      <th width="20%" align="center">Countdown Ring</th>
      <th width="20%" align="center">Waveform</th>
      <th width="20%" align="center">Spectrum</th>
      <th width="20%" align="center">Spark</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td width="20%" align="center"><img src="assets/interlude-dots.png" alt="Dots interlude style" width="144" /></td>
      <td width="20%" align="center"><img src="assets/interlude-ring.png" alt="Countdown Ring interlude style" width="144" /></td>
      <td width="20%" align="center"><img src="assets/interlude-waveform.png" alt="Waveform interlude style" width="144" /></td>
      <td width="20%" align="center"><img src="assets/interlude-spectrum.png" alt="Spectrum interlude style" width="144" /></td>
      <td width="20%" align="center"><img src="assets/interlude-spark.png" alt="Spark interlude style" width="144" /></td>
    </tr>
    <tr>
      <td width="20%" align="center">Bouncing accent dots</td>
      <td width="20%" align="center">Synced progress ring</td>
      <td width="20%" align="center">Layered audio wave</td>
      <td width="20%" align="center">7-bar live spectrum</td>
      <td width="20%" align="center">Star with beat pulse</td>
    </tr>
  </tbody>
</table>

## Download

Get the latest Windows x64 version from [GitHub Releases](https://github.com/dayy4dev/kashi-rhythm/releases/latest):

| File | Description |
| :--- | :--- |
| **`KashiRhythm-Setup-vX.Y.Z.exe`** | **Recommended.** Standard Windows installer with shortcuts and optional startup option. |
| `kashi-rhythm.exe` | Portable single-file app (no installation needed). |
| `SHA256SUMS.txt` | Checksums to verify your download has not been modified. |

> **Windows SmartScreen note:** Because Kashi Rhythm is an unsigned open-source app (no paid code-signing certificate), Windows may show *"Windows protected your PC"* on first launch. Click **More info** -> **Run anyway**. You can verify file integrity anytime using `SHA256SUMS.txt`.

## How to Use

1. **Launch Kashi Rhythm** using the installer shortcut or by opening `kashi-rhythm.exe`. It runs quietly in the background with no main window.
2. **Play music** in Spotify, YouTube Music, Apple Music, or any supported media player/browser. Synced lyrics and the Dynamic Island notch appear automatically.
3. **Open the System Tray icon**:
   - Look at the **bottom-right corner of the Windows taskbar** (click the small **`^`** arrow if hidden icons are collapsed).
   - **Left-click** the Kashi Rhythm icon to open **Settings**.
   - **Right-click** the icon for an album-aware popup with a live progress bar, stay-open toggle switches (`Show Lyrics`, `Pause Lyric Sync`, `Run on Startup`), Copy Lyric Line, Open Screen Saver, Preview Notch, a direct `Update available` link to **Updates & Logs**, Settings, and Quit.
4. **Customize your look** in the redesigned **Settings** panel (dynamic album-accent theme with `#5C9AE2` calm blue idle accent, dark and light modes, `Segoe UI` typography, hidden idle scrollbars, `Tab`-gated focus rings, and native **`Ctrl+Z` / `Ctrl+Y`** undo/redo while focused):
   - **General**: Presets, JSON backup Export/Import, visual preview tiles for display mode (`Classic` / `Edit` / `Typewriter`) and interlude style (`Dots` / `Countdown Ring` / `Waveform` / `Spectrum` / `Spark`), **Perspective tilt** strength & rotation sliders, font selector, timing offset (`0.05s` step, click the number to type manually, click **Reset** twice within 3 seconds), and custom hotkeys with conflict warnings and 2-click reset confirmations.
   - **Text FX**: Pinned live preview stage with hero radial gradients for Text Color (`Album colors` / `White` / `Custom`), direct `#RRGGBB` hex editing in every color picker, Shadow, Glow, Outline, and **Text Depth (3D)**.
   - **Language**: App UI language (7 languages), Japanese/Korean romanization with hero gradient preview, and lyrics translation with order-preserving Google Translate plus optional context-aware LLM translation (`OpenAI`, `Gemini`, `OpenRouter`, `Anthropic`, `DeepSeek`, `Groq`, `OpenCode`, `Ollama`, or `Custom` `/v1` endpoint), searchable **Model** dropdown, **Saved models**, natural-tone prompt rules (no em/en dashes, strict line-count matching), automatic stale-language cache refresh on target switch, and instant Google preview upgraded automatically when LLM finishes.
   - **Notch**: Dynamic Island card preview docked at the top edge with scale, blur, frost, opacity, and duration controls.
   - **Screen Saver**: Dedicated full-screen lyric stage (`Ctrl+Alt+K`) featuring **Vinyl Mode** (default), Solid, Gradient, and Cover preview tiles, clean multi-line wipe without row bleed, `Spark` beat pulse, right-click controls that auto-sync with an open Settings window, and matching title bar.
   - **Sources**: Browser site filters, blocked apps, live-synced per-track timing offset (`0.05s` step) with player vs provider duration diff (**Apply**), quick nudges, **Line starts now** sync helper, cache **Re-fetch**, and manual lyrics search/paste.
   - **Integrations**: Optional **Discord Rich Presence** with cover art, progress bar, direct song links via **Odesli**, repo button, custom small icon URL, and per-site hiding.
   - **Game Zones**: 3-step HUD editor with **Pick Running App**, profile renaming, quick corner presets, auto-save, delete confirmations, percentage-based Advanced controls, and **Allow bottom half in Edit mode**.
   - **Updates & Logs**: Automatic update prompt modal (`Update & Restart`, `View Changelog`, `Maybe Later`), always-visible formatted changelog viewer, streaming download progress bar, diagnostic logs, and **Uninstall Kashi Rhythm** with an option to keep or remove app data.

> **Tip:** Close the **Settings** window once you are done adjusting. Settings runs as a separate process, so closing it immediately frees all UI memory and CPU while the lyrics overlay stays lightweight in the background.

## Highlights

- **Synced desktop lyrics** via Windows media controls with word-by-word karaoke timing, **Chorus Mood Shift**, and **Dynamic Palette Flow**.
- **Multiple lyric sources**: NetEase, LRCLIB, LiriQo, and local `.lrc` / embedded lyric files.
- **Interlude visuals**: Choose between `Dots`, `Countdown Ring`, `Waveform`, `Spectrum`, and `Spark` during instrumental breaks (see [Interlude Styles](#interlude-styles) above). Outro countdown rings track the real song duration and fall back to an indeterminate arc if duration is unknown.
- **Romanization & translation** for Japanese (`IPADIC`), Korean (`ko-dic`), and context-aware multi-language lyric translation (order-preserving Google Translate plus optional multi-mode LLM API with **Windows Credential Manager** key storage and natural-tone output without em/en dashes).
- **Dynamic Island Notch** tinted from the active album cover with an audio-reactive waveform.
- **Screen Saver (`Kashi Rhythm Stage`)** with **Vinyl Mode** (spinning disc with cover art, pause inertia, smooth scrolling, clean multi-line karaoke wipe, and blurred inactive lines), plus Solid, Gradient, and blurred Cover modes.
- **Discord Rich Presence** *(optional)* with progress bar, cover art, direct song links for Spotify / YouTube Music / YouTube via Odesli, repo button, and per-site hiding.

## Lightweight by Design

Kashi Rhythm is built natively in Rust with a small background footprint:

- Uses a lightweight software renderer by default instead of keeping a heavy GPU/DirectX 12 shader compiler loaded in the background.
- **Loads only essential UI and bold single-per-script CJK fallback fonts**, keeps a compact sprite cache, and trims the Windows working set when closing the Stage window.
- Stays asleep when no music is playing and wakes only when playback, animations, or hotkeys need it.
- **Tip: Close Settings when finished:** the Settings panel runs as a separate process, so closing it immediately frees all UI memory and keeps background RAM/CPU usage low.
- Optional features like **Discord Rich Presence** spawn zero background threads when turned off.
- External Japanese (`IPADIC`) and Korean (`ko-dic`) dictionaries load via memory mapping only when needed, keeping the executable small.

## Safety & Privacy

- **Open source (MIT)**: Anyone can inspect the full source code and build it themselves.
- **Verified downloads**: Every GitHub Release includes `SHA256SUMS.txt`, and the built-in updater checks the SHA-256 hash before applying updates.
- **No accounts, no tracking**: Kashi Rhythm has no login, no ads, no analytics, and sends zero telemetry.
- **Local settings**: All configuration, presets, caches, and logs stay inside `%APPDATA%\KashiRhythm` on your own computer.
- **Network access only when needed**:
  - Fetching lyrics from NetEase, LRCLIB, or LiriQo.
  - Translating lyrics only if you turn on **Lyrics Translation** (LLM API keys are stored encrypted in **Windows Credential Manager**, never in `config.json`, backups, or presets).
  - Checking GitHub Releases for updates (can be turned off in **Updates & Logs**).
  - Looking up album covers, resolving direct song links via **Odesli (`api.song.link`)**, or sending status to Discord desktop only if you enable **Discord Rich Presence**.

## Keyboard Shortcuts

Every shortcut below can be customized or remapped in **Settings > General > Hotkeys** (with conflict detection and live reload).

| Action | Default Shortcut |
| :--- | :--- |
| Toggle overlay on/off | `Ctrl+Alt+L` |
| Cycle display mode (`Classic` / `Edit` / `Typewriter`) | `Ctrl+Alt+D` |
| Cycle color mode (`Album` / `White` / `Custom`) | `Ctrl+Alt+T` |
| Cycle animation style (`Kinetic` / `Karaoke` / `Simple`) | `Ctrl+Alt+S` |
| Shift track offset earlier (`+0.25s`, or global when idle) | `Ctrl+Alt+Up` |
| Shift track offset later (`-0.25s`, or global when idle) | `Ctrl+Alt+Down` |
| Preview Game Zones | `Ctrl+Alt+Z` |
| Capture HUD zone | `Ctrl+Alt+E` |
| Toggle Screen Saver (`Kashi Rhythm Stage`) | `Ctrl+Alt+K` |
| Re-fetch lyrics for current track | `Ctrl+Alt+R` |

## Data Location

Your settings and cache are stored in `%APPDATA%\KashiRhythm`:

- `config.json`: app settings and hotkeys
- `presets.json`: saved presets
- `profiles.json`: Game Zones profiles
- `track_offsets.json`: per-track timing offsets
- `logs/kashi-rhythm.log`: diagnostic log file
- `cache/`: cached lyrics
- `dict/`: optional external Japanese (`IPADIC`) and Korean (`ko-dic`) dictionaries

<details>
<summary><strong>For Developers (Build & Architecture)</strong></summary>

### Workspace

- `crates/kr-core`: pure Rust domain logic (config, LRC/YRC/TTML parsing, providers, romanization, Discord IPC framing, Odesli link lookup, presets, profiles, backup, updater).
- `crates/kr-platform`: OS abstraction traits with Windows backend (SMTC, `UpdateLayeredWindow`, tray host, Screen Saver window, hotkeys, Discord named pipe IPC, Windows Credential Manager secrets) and Linux stub.
- `crates/kr-render`: default software renderer (`tiny-skia` + `cosmic-text`) and optional `gpu-wgpu` DX12 backend.
- `crates/kr-ui`: standalone `egui`/`eframe` settings panel (`--settings`).
- `crates/kr-app`: `kashi-rhythm` binary entrypoint and event loop.

### Run & Verify

```powershell
# Run overlay daemon
.\target\release\kashi-rhythm.exe

# Open standalone settings panel
.\target\release\kashi-rhythm.exe --settings

# Preview notch and romaji/translation
.\target\release\kashi-rhythm.exe --preview-notch --demo-line "早く君に伝えなきゃね" --demo-romaji --demo-translation "Aku harus segera memberitahumu"

# Environment overrides
# KR_DATA_DIR - custom data directory
# KR_DICT_DIR - custom dictionary directory (IPADIC / ko-dic)

# Verification
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p kr-core --features romaji-ipadic-mmap --all-targets -- -D warnings
cargo clippy -p kr-core --features ko-dic-mmap --all-targets -- -D warnings
cargo clippy -p kashi-rhythm --no-default-features --features gpu-wgpu -- -D warnings
cargo test --workspace
cargo test -p kr-core --features romaji-ipadic-mmap
```

</details>

## License

MIT License. See [LICENSE](LICENSE).
