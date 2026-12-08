# Voltrex TV — Desktop & Android TV Edition

**Voltrex TV** is a native, lightweight, hardware-accelerated live television streaming application powered by a shared Rust core (`voltrex-core`) and the public **TV Garden** dataset (`famelack/famelack-data`, MIT License).

It ships two native targets from a single workspace:
- **Desktop Edition** (`voltrex-app`) — 100% Rust GUI (`eframe` / `egui` + `glow`) with embedded `libmpv` OpenGL rendering for Windows 10/11 and Linux (X11, Wayland, SteamOS).
- **Android TV Edition** (`android/` + `voltrex-android-jni`) — Lightweight Jetpack Compose for TV + Media3/ExoPlayer shell backed by `voltrex-core` over JNI, tuned for **Dialog ViU Hub 2.0** (`arm64-v8a` / `armeabi-v7a`) and Android TV devices.

---

## Key Features

### Shared Rust Core (`voltrex-core`)
- **TV Garden Provider**: Discovers countries, channels, stream sources, and 30+ genres from `famelack/famelack-data` (`countries_metadata.json`, `countries/{code}.json`, `categories/{slug}.json`).
- **SQLite Persistence**: Bundled `rusqlite` (`WAL` mode) storing countries, channels, channel favourites (by stable `nanoid`), **country favourites**, playback history, and cached stream availability (`LIVE` / `DOWN` / `GEO`).
- **Resilient Stream Recovery**: Failure categorization, bounded exponential backoff retries, and automatic fallback across multiple stream sources.

### Desktop Edition (`crates/voltrex-app`)
- **Zero-Copy Embedded Playback**: `libmpv` renders via `mpv_render_context_render` into an offscreen OpenGL FBO texture painted directly by `egui_glow`.
- **Hardware-Accelerated Decoding**: D3D11VA / DXVA2 / NVDEC / Vulkan on Windows; VA-API / NVDEC / Vulkan on Linux; VideoToolbox on macOS, with live `hwdec-current` diagnostics.
- **Native UI & Brand Identity**: Custom `Design` component library, `IconsManager` (`egui-phosphor` + disk-cached country flags), splash screen, embedded Windows `.exe` icon, application & channel media fullscreen modes, and `gilrs` gamepad support.

### Android TV Edition (`android/` + `crates/voltrex-android-jni`)
- **10-Foot Leanback UI**: Splash screen, clean header, two-panel country & channel browser with country flags, **Country Favourites** (long-press OK to star, pinned to top, `★` filter), **All Channels** page with 60-item infinite-scroll pagination, **Genre** & **Language** modal pickers, and Settings/About modal.
- **Media3 / ExoPlayer Playback**: Hardware `MediaCodec` decoding, `AudioAttributes` media routing, `LoudnessEnhancer` volume boost (`0%–200%`), D-Pad remote controls, OK-to-wake overlay (auto-focusing Pause), and Back-button exit confirmation.

---

## Workspace Structure

- `crates/voltrex-core` — Domain models, `ChannelProvider` trait, `TvGardenProvider`, SQLite `Storage`, `StreamRecoveryController`.
- `crates/voltrex-input` — Centralized `InputAction` abstraction and `GamepadManager` (`gilrs`).
- `crates/voltrex-player` — Isolated dynamic `libmpv` FFI (`libloading`) and safe `MpvPlayer` wrapper.
- `crates/voltrex-app` — Native `eframe` desktop GUI, centralized theme (`VoltrexTheme`), `Design` library, and `IconsManager`.
- `crates/voltrex-android-jni` — Rust `cdylib` (`libvoltrex_android.so`) exposing `voltrex-core` over JNI (with `webpki-roots` TLS on Android).
- `android/` — Android TV app (Jetpack Compose for TV + Media3/ExoPlayer) with custom Leanback banner (`tv_banner.png`) and adaptive icon.

---

## Desktop Build & Runtime

### Runtime Requirements (`libmpv`)
Voltrex TV loads `libmpv` dynamically at runtime so there is no compile-time C SDK requirement:
- **Windows 10/11 x64**: Place `libmpv-2.dll` (from `shinchiro/mpv-winbuild-cmake`) next to `voltrex-tv.exe` or in `PATH`.
- **Arch Linux / CachyOS / SteamOS**: `sudo pacman -S mpv`
- **Ubuntu / Debian**: `sudo apt install libmpv2`
- **Fedora**: `sudo dnf install mpv-libs`

### Build & Test
```bash
cargo test --workspace
cargo build --release --bin voltrex-tv
```

### Desktop Keyboard & Gamepad Shortcuts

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

---

## Android TV Build & Sideloading (Dialog ViU Hub 2.0)

1. **Build Rust JNI Libraries** (`arm64-v8a`, `armeabi-v7a`, `x86`):
   ```powershell
   .\android\build-rust-jni.ps1
   ```
2. **Build APK in Android Studio**:
   - Open `android/` in Android Studio (use JetBrains Runtime JDK 17+ for Gradle).
   - Select **Build → Select Build Variant → `release`** (or `debug`) and run **Build → Build APK(s)**.
3. **Install via ADB**:
   ```powershell
   adb connect <ANDROID_TV_IP>:5555
   adb install -r android\app\build\outputs\apk\release\app-release.apk
   ```

---

## Data Attribution & Limitations

- Channel, country, and category metadata is sourced from **TV Garden / Famelack Data** (`https://github.com/famelack/famelack-data`, MIT License).
- Direct IPTV streams (HLS `.m3u8`, MPEG-DASH `.mpd`, MPEG-TS `.ts`, HTTP/HTTPS) play natively. YouTube embed entries require `yt-dlp` on Desktop and are filtered out on Android TV.
- Voltrex TV does not bypass DRM, authentication, or geographic restrictions.

---

**Developed by Mohomed Ziard | Voltrex Digital**
