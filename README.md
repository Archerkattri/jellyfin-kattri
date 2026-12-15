<p align="center">
  <img src="packaging/linux/icons/kattri.svg" width="96" height="96" alt="Jetfin logo">
</p>

<h1 align="center">Jetfin</h1>

<p align="center">
  <a href="https://github.com/Archerkattri/jetfin/actions/workflows/rust-client-ci.yml"><img src="https://github.com/Archerkattri/jetfin/actions/workflows/rust-client-ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/Archerkattri/jetfin/releases"><img src="https://img.shields.io/github/v/release/Archerkattri/jetfin?include_prereleases&label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--only-blue" alt="License: GPL-3.0-only"></a>
</p>

<p align="center"><strong>Fast native Rust desktop client for Jellyfin — no WebView, libmpv playback.</strong></p>

<p align="center">
  <a href="https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/JellyfinKattri-1.0.11-x64.msi"><img src="https://img.shields.io/badge/Download-Windows%20(x64)-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows x64"></a>
  <a href="https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/kattri-1.0.11-macos-universal.dmg"><img src="https://img.shields.io/badge/Download-macOS%20(Universal)-111111?style=for-the-badge&logo=apple&logoColor=white" alt="macOS Universal"></a>
  <a href="https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/kattri-1.0.11-linux-x64.AppImage"><img src="https://img.shields.io/badge/Download-Linux%20(AppImage)-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Linux AppImage"></a>
  <a href="https://github.com/Archerkattri/jetfin/releases/download/v1.0.12-dev/Jetfin-TV-1.0.12-dev-arm64-v8a-debug.apk"><img src="https://img.shields.io/badge/Preview-Android%20TV%20(APK)-3DDC84?style=for-the-badge&logo=android&logoColor=black" alt="Android TV APK"></a>
</p>

<p align="center">
  <a href="#install">All installers</a>
  · <a href="assets/benchmark/jetfin-showcase.mp4">UI showcase video</a>
  · <a href="assets/benchmark/jetfin-vs-desktop.mp4">4K benchmark video</a>
  · <a href="https://github.com/Archerkattri/jetfin/releases">Releases</a>
</p>

<p align="center">
  <a href="assets/benchmark/jetfin-vs-desktop.mp4"><img src="assets/benchmark/jetfin-vs-desktop.gif" alt="Jetfin vs Jellyfin Desktop benchmark"></a>
</p>

## Highlights

- **Instant native UI** — Built in Rust with `egui` + OpenGL; launches in ~57 ms on Windows and ~39 ms on Linux with zero browser engine overhead.
- **libmpv playback & token isolation** — Hardware decoding, HDR-to-SDR tone mapping, audio/subtitle track memory, subtitle styling, and a loopback relay so `libmpv` never sees your Jellyfin token.
- **Complete Jellyfin workflow** — ClearLogo home hero, LAN + remote server failover, offline downloads with pause/resume, SyncPlay, Live TV guide & DVR, music queue, and Wasmtime plugins.
- **10-foot & desktop ready** — Standard, Large, and TV interface sizes with keyboard, mouse, and gamepad navigation, plus an optional `Jetfin` / `Jellyfin` display-brand toggle in Settings.

| Home | Movies Library |
| --- | --- |
| ![Home](assets/screenshots/home.jpg) | ![Library](assets/screenshots/library.jpg) |

| Series | Collections |
| --- | --- |
| ![Series](assets/screenshots/series.jpg) | ![Collections](assets/screenshots/collections.jpg) |

| Details | Player |
| --- | --- |
| ![Details](assets/screenshots/detail.jpg) | ![Player](assets/screenshots/player.jpg) |

### Themes

| Light | Warm Dark |
| --- | --- |
| ![Light theme](assets/screenshots/home-light.jpg) | ![Warm Dark theme](assets/screenshots/home-warm.jpg) |

| Custom Colors | Settings |
| --- | --- |
| ![Custom theme](assets/screenshots/settings-custom.jpg) | ![Settings](assets/screenshots/settings.jpg) |

## Benchmarks

Medians across 5 runs after 1 warmup launch against `Jellyfin Desktop 2.0.0-dev` (Windows/Linux) and `Jellyfin Media Player 1.12.0` (macOS):

| Platform | Metric | Jetfin | Official Jellyfin |
| --- | --- | ---: | ---: |
| **Windows x64** | Launch to first window | **57.4 ms** (`1` proc) | 5,418.5 ms (`2` procs) |
| **Windows x64** | Idle memory (WS / Private) | **238.4 / 214.6 MiB** | 440.2 / 364.9 MiB |
| **Linux x64** | Launch to first window | **39.2 ms** (`1` proc) | 577.5 ms (`8` procs) |
| **Linux x64** | Idle RSS | **230.3 MiB** | 641.7 MiB |
| **macOS ARM64** | Launch readiness | **73.5 ms** (`1` proc) | 721.2 ms (`2` procs) |
| **macOS ARM64** | Idle RSS | **63.9 MiB** | 206.0 MiB |

## Install

### Windows (Scoop)

```powershell
scoop bucket add jetfin https://github.com/Archerkattri/jetfin
scoop install jetfin/jetfin
```

### Direct Downloads (`v1.0.11`)

| Platform | Packages |
| --- | --- |
| **Windows x64** | [Installer (.msi)](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/JellyfinKattri-1.0.11-x64.msi) · [Portable (.zip)](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/JellyfinKattri-1.0.11-x64-portable.zip) |
| **Windows ARM64** | [Installer (.msi)](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/JellyfinKattri-1.0.11-arm64.msi) · [Portable (.zip)](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/JellyfinKattri-1.0.11-arm64-portable.zip) |
| **Windows Universal** | [Universal (.msi)](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/JellyfinKattri-1.0.11-universal.msi) |
| **macOS (Universal)** | [Disk Image (.dmg)](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/kattri-1.0.11-macos-universal.dmg) · [Installer (.pkg)](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/JellyfinKattri-1.0.11.pkg) |
| **Linux x64** | [AppImage](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/kattri-1.0.11-linux-x64.AppImage) · [.deb](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/kattri_1.0.11-1_amd64.deb) · [.rpm](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/kattri-1.0.11-1.x86_64.rpm) · [Flatpak](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/kattri-1.0.11-linux-x64.flatpak) · [.run](https://github.com/Archerkattri/jetfin/releases/download/v1.0.11/JellyfinKattri-1.0.11-linux.run) |
| **Android TV (`v1.0.12-dev`)** | [ARM64 Debug APK](https://github.com/Archerkattri/jetfin/releases/download/v1.0.12-dev/Jetfin-TV-1.0.12-dev-arm64-v8a-debug.apk) |

## Build from source

Requires the Rust toolchain pinned in `rust-toolchain.toml` (1.99.1):

```sh
cargo test --workspace --locked
cargo run -p egui-gl-host-proof --bin jellyfin-kattri
```

[Android TV preview build instructions](packaging/android-tv/README.md)

## License

`GPL-3.0-only` — see [LICENSE](LICENSE) and [NOTICE](NOTICE). Jetfin is an independent client and is not affiliated with the Jellyfin project.
