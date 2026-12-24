# Kashi Rhythm

Desktop lyrics overlay written in Rust for Windows, with a modular `Platform` trait architecture prepared for a future Linux backend.

[![Release](https://img.shields.io/github/v/release/dayy4dev/kashi-rhythm)](https://github.com/dayy4dev/kashi-rhythm/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

## Download

Grab the latest Windows x64 build from [GitHub Releases](https://github.com/dayy4dev/kashi-rhythm/releases/latest):

- `KashiRhythm-Setup-vX.Y.Z.exe`: Windows installer (recommended, includes optional startup task and desktop shortcut).
- `kashi-rhythm.exe`: Portable single-file executable.

## Features

- **Real-time desktop lyrics** synced via Windows SMTC, supporting LRC, YRC (word-by-word karaoke), and TTML sources with local cache.
- **Multiple lyric providers**: NetEase, LRCLIB, LiriQo, and local sidecar/embedded lyrics (`.lrc`, ID3v2 `USLT`/`TXXX`, FLAC Vorbis comments).
- **Romanization & translation**: Contextual Japanese romaji (`lindera` IPADIC via `mmap` with `wana_kana` fallback), Korean Hangul romanization, and lyrics translation.
- **Dynamic Island Notch**: Album-art accent extraction with OKLab 2-stop gradients, audio-reactive waveform, and an independent scale setting (`Notch` tab).
- **Screen Saver stage window**: Standard window accessible from the system tray with right-click controls (`Fullscreen`/`F11`, `Solid`/`Gradient`/`Cover` backgrounds, OLED drift, clock, track info, and idle auto-open). The desktop overlay hides automatically while Screen Saver is open.
- **Settings panel**: Neutral Studio Dark and Light themes (following the Windows OS theme preference by default), live previews for Text FX, Notch, and Romanization, preset dirty-state tracking with save/discard confirmations, confirmation modals for destructive actions, and 7 UI languages.
- **Game Zones & hotkeys**: Deadzone positioning enforced in Edit mode only, automatic fullscreen/topmost handling for games, and global keyboard shortcuts.
- **Built-in updater**: Checks GitHub Releases (`dayy4dev/kashi-rhythm`) and supports both portable self-replace and silent installer updates.

## Workspace

- `crates/kr-core`: pure Rust domain logic, `config.json` storage, LRC/YRC/TTML parsing, lyric cache, NetEase/LRCLIB/LiriQo providers, translation, Japanese romaji, Korean romanization, presets, profiles, animation curves, notch morph math, file IPC, and updater.
- `crates/kr-platform`: OS abstraction traits, Win32/WinRT backend (`windows`: SMTC, `UpdateLayeredWindow` software layers, hidden event/tray host, Screen Saver host window, optional DX12 overlay, global hotkeys, OS theme detection, single-instance lock, Run on Startup), Linux stub (`linux`), and `noop` test backend.
- `crates/kr-render`: default `software` renderer (`tiny-skia` + targeted `cosmic-text` fonts + 3-pass box blur on tight bounding boxes, with cached static notch backdrop) plus optional `gpu-wgpu` DX12 `DirectComposition` renderer with Dual Kawase WGSL blur/shadow/glow/outline and SDF Dynamic Island notch card.
- `crates/kr-ui`: lazy-spawned `egui`/`eframe` settings panel (`--settings` child process; closing releases UI memory) with integrated borderless title bar, OS-synced light/dark modes, presets, live previews, and i18n.
- `crates/kr-app`: single binary entrypoint (`kashi-rhythm`).

## Usage

```powershell
# Run overlay daemon (reads %APPDATA%\KashiRhythm\config.json if present)
.\target\release\kashi-rhythm.exe

# Open standalone settings panel (also accessible from tray -> Settings...)
.\target\release\kashi-rhythm.exe --settings

# Preview Dynamic Island notch and Japanese under-ruby + Indonesian translation
.\target\release\kashi-rhythm.exe --preview-notch --demo-line "早く君に伝えなきゃね" --demo-romaji --demo-translation "Aku harus segera memberitahumu"
```

### Default Hotkeys

| Action | Shortcut |
| :--- | :--- |
| Toggle overlay | `Ctrl+Alt+L` |
| Cycle display mode (`Classic` / `Edit` / `Typewriter`) | `Ctrl+Alt+D` |
| Toggle album / white color | `Ctrl+Alt+T` |
| Cycle animation style (`Kinetic` / `Karaoke` / `Simple`) | `Ctrl+Alt+S` |
| Timing offset `+0.2 s` / `-0.2 s` | `Ctrl+Alt+Up` / `Ctrl+Alt+Down` |

### Data Location & Environment Variables

User data is stored in `%APPDATA%\KashiRhythm` (`config.json`, `presets.json`, `profiles.json`, `kashi-rhythm.log`, `cache`, `dict`).

- `KR_DATA_DIR`: override the data directory.
- `KR_DICT_DIR`: override the IPADIC dictionary directory.

### External IPADIC Dictionary & Feature Flags

By default, `kashi-rhythm` loads Lindera's IPADIC dictionary via OS `mmap` instead of embedding ~45 MB inside the executable. It checks these locations in order and falls back to `wana_kana` for kana-only runs if none are present:

1. `KR_DICT_DIR` environment variable
2. `%APPDATA%\KashiRhythm\dict\ipadic`
3. `<exe_dir>\dict\ipadic`

Optional Cargo features on `kashi-rhythm`:

- Default (`software-render`): `tiny-skia` + `cosmic-text` + Win32 `UpdateLayeredWindow` (`ULW_ALPHA`), zero DX12 driver DLLs in the daemon.
- `--no-default-features --features gpu-wgpu`: optional `wgpu` DX12 `DirectComposition` + `glyphon` backend.
- `--features romaji-embed`: embeds IPADIC directly inside the binary.

## Measured Release Metrics (Windows, Intel UHD Graphics iGPU, 16 logical CPUs)

Measured with `cargo build --release --bin kashi-rhythm` (`opt-level = "s"`, `lto = "fat"`, `strip = true`):

| Metric | Before (DX12 + `embed-ipadic`) | After (`software-render` + `mmap`) |
| :--- | :--- | :--- |
| Release binary size | 57.53 MB | **12.55 MB** (-78.2%) |
| Idle daemon | WS 200.89 MB / Priv 176.55 MB / CPU 1.17% (0.07% sys) | **WS 25.99 MB / Priv 5.21 MB / CPU 0.00% (0.00% sys)** |
| Settled Japanese + romaji + translation | WS 203.19 MB / Priv 189.00 MB / CPU 0.39% (0.02% sys) | **WS 14.53 MB / Priv 3.24 MB / CPU 0.00% (0.00% sys)** |
| Active notch + 5-bar waveform | WS 192.89 MB / Priv 187.07 MB / CPU 5.21% (0.33% sys) | **WS 15.27 MB / Priv 3.58 MB / CPU 3.51% (0.22% sys)** |
| DX12 shader compiler DLLs (daemon) | `igc64.dll` + `igd12um64xel.dll` (~117 MB) | **0 loaded** (only `dxgi.dll`) |
| Settings panel while open (`--settings`) | WS 255.86 MB / Priv 455.20 MB (0 MB closed) | WS 222.65 MB / Priv 430.89 MB (0 MB closed) |

## Verification

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p kr-core --features romaji-ipadic-mmap --all-targets -- -D warnings
cargo clippy -p kashi-rhythm --no-default-features --features gpu-wgpu -- -D warnings
cargo test --workspace
cargo test -p kr-core --features romaji-ipadic-mmap
```

## License

MIT License. See [LICENSE](LICENSE).
