# Voltrex TV — Desktop Edition

**Voltrex TV Desktop Edition** is a native, lightweight, hardware-accelerated live television streaming desktop application written entirely in Rust. It connects to the public **TV Garden** dataset (`famelack/famelack-data`, MIT License) to let you discover and watch publicly available television channels from around the world.

## Key Features

- **100% Native Rust Architecture**: Built with `eframe` / `egui` (`glow` OpenGL backend), `tokio`, `reqwest`, `rusqlite` (bundled SQLite), `gilrs`, and `libmpv` via isolated dynamic FFI. No Electron, WebView, Chromium, or JavaScript.
- **Zero-Copy Embedded Video Playback**: Uses `libmpv`'s OpenGL render API (`mpv_render_context_render`) inside `egui_glow::CallbackFn` so decoded video frames stay on the GPU without CPU readback.
- **Hardware-Accelerated Decoding**:
  - **Windows**: `d3d11va`, `dxva2`, `nvdec`, `vulkan`
  - **Linux**: `vaapi` (AMD / Intel), `nvdec` (NVIDIA), `vulkan`
  - **macOS**: `videotoolbox`
  - Includes `auto-safe`, backend preference, copy-back fallback, and software-only mode, plus live diagnostics showing the *actual* active `hwdec-current` decoder.
- **TV Garden Provider & Local Persistence**:
  - Modular `ChannelProvider` trait decoupled from the UI.
  - Preserves favourites across metadata updates using stable `nanoid` identifiers.
  - Caches countries, channels, playback history, and stream availability in SQLite (`WAL` mode).
- **Desktop + Gamepad Ready**:
  - Virtualized channel list (`show_rows`) for smooth scrolling across thousands of channels.
  - Keyboard shortcuts, mouse navigation, and `gilrs` gamepad support (Xbox, PlayStation, Steam Deck, generic USB/BT controllers) with analog dead zones and debouncing.
- **Resilient Stream Recovery**: Categorizes failures, retries temporary errors with bounded exponential backoff, and falls back across multiple authorized stream sources.

## Workspace Structure

- `crates/voltrex-core` — Domain models, `ChannelProvider` trait, `TvGardenProvider`, SQLite `Storage`, `StreamRecoveryController`.
- `crates/voltrex-input` — Centralized `InputAction` abstraction and `GamepadManager` (`gilrs`).
- `crates/voltrex-player` — Isolated dynamic `libmpv` FFI (`libloading`) and safe `MpvPlayer` wrapper.
- `crates/voltrex-app` — Native `eframe` desktop GUI, centralized theme (`VoltrexTheme`), `Design` library, and `IconsManager`.
- `crates/voltrex-android-jni` — Rust `cdylib` (`libvoltrex_android.so`) exposing `voltrex-core` over JNI.
- `android/` — Lightweight Android TV shell (Jetpack Compose for TV + Media3/ExoPlayer) tuned for **Dialog ViU Hub 2.0** (`arm64-v8a` / `armeabi-v7a`).

## Runtime Requirements (`libmpv`)

Voltrex TV loads `libmpv` dynamically at runtime so there is no compile-time C SDK requirement:

- **Windows 10/11 x64**: Place `libmpv-2.dll` (from `shinchiro/mpv-winbuild-cmake` `mpv-dev-x86_64`) next to `voltrex-tv.exe` or in `PATH`.
- **Arch Linux / CachyOS / SteamOS**: `sudo pacman -S mpv`
- **Ubuntu / Debian**: `sudo apt install libmpv2`
- **Fedora**: `sudo dnf install mpv-libs`

### SteamOS Gaming Mode / Wayland / X11

- Supports both **X11** and **Wayland** natively via `eframe`/`winit`/`glutin`.
- Works in **SteamOS Gaming Mode** as a non-Steam app; `gilrs` handles Steam Deck controls and Steam Input without requiring Steam Input.

## Build & Run

```bash
cargo test --workspace
cargo build --release --bin voltrex-tv
```

## Keyboard & Gamepad Shortcuts

| Keyboard | Gamepad | Action |
|---|---|---|
| Arrow keys | D-Pad / Left Stick | Navigate |
| Enter | A / Cross | Select |
| Escape | B / Circle | Back / Exit Fullscreen |
| Space | — | Play / Pause |
| F11 | Select / View | Toggle Fullscreen |
| Ctrl+F | — | Search Channels |
| Ctrl+Shift+F | — | Search Countries |
| Ctrl+R | — | Refresh TV Garden Metadata |
| Ctrl+D | X / Square | Toggle Favourite |
| Ctrl+M | — | Toggle Mute |
| Page Up / Down | LB / RB | Previous / Next Channel |
| + / - | — | Volume Up / Down |
| — | Start | Toggle Player Controls / Settings |
| — | Y / Triangle | Toggle Diagnostics |
| Ctrl+Q | — | Exit |

## Data Attribution & Limitations

- Channel and country metadata is sourced from **TV Garden / Famelack Data** (`https://github.com/famelack/famelack-data`, MIT License).
- Direct IPTV streams (HLS `.m3u8`, MPEG-DASH `.mpd`, MPEG-TS `.ts`, HTTP/HTTPS) play natively via `libmpv`. Entries that only provide YouTube embed URLs require `yt-dlp` in `PATH` for `libmpv` to resolve, or may not be directly playable without it.
- Voltrex TV does not bypass DRM, authentication, or geographic restrictions.
