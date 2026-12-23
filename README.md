# Kashi Rhythm

Desktop lyrics overlay written in Rust, targeting Windows first with a modular `Platform`
trait architecture prepared for a future Linux backend.

## Workspace

- `crates/kr-core`: pure Rust domain logic, `config.json` storage, LRC/YRC/TTML parsing, lyric cache, NetEase/LRCLIB/LiriQo providers, translation, contextual Japanese romaji (`lindera` IPADIC via `mmap` + `wana_kana` fallback), Korean Hangul romanization, animation curves, notch morph math, file IPC, and GitHub Releases updater.
- `crates/kr-platform`: OS abstraction traits, Win32/WinRT backend (`windows`: SMTC, `UpdateLayeredWindow` software layers, hidden event/tray host, optional DX12 overlay, global hotkeys, foreground monitor, single-instance lock, Run on Startup), Linux backend stub (`linux`), and `noop` test backend.
- `crates/kr-render`: default `software` renderer (`tiny-skia` + targeted `cosmic-text` fonts + 3-pass box blur on tight bounding boxes, with cached static notch backdrop) plus optional `gpu-wgpu` DX12 `DirectComposition` renderer with Dual Kawase WGSL blur/shadow/glow/outline and SDF Dynamic Island notch card.
- `crates/kr-ui`: lazy-spawned `egui`/`eframe` settings panel (`--settings` child process; closing releases 100% of UI memory) with integrated borderless title bar, light/dark modes, presets, and i18n.
- `crates/kr-app`: single binary entrypoint (`kashi-rhythm`).

See [PLAN.md](PLAN.md) for the architectural notes and roadmap.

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

Built with `cargo build --release --bin kashi-rhythm` (`opt-level = "s"`, `lto = "fat"`, `strip = true`):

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
