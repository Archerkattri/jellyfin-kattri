<p align="center">
  <img src="packaging/linux/icons/kattri.svg" width="96" height="96" alt="Jetfin logo">
</p>

<h1 align="center">Jetfin</h1>

<p align="center">
  <a href="https://github.com/Archerkattri/jellyfin-kattri/actions/workflows/rust-client-ci.yml"><img src="https://github.com/Archerkattri/jellyfin-kattri/actions/workflows/rust-client-ci.yml/badge.svg" alt="Rust client CI"></a>
  <a href="https://github.com/Archerkattri/jellyfin-kattri/releases"><img src="https://img.shields.io/github/v/release/Archerkattri/jellyfin-kattri?include_prereleases&label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--only-blue" alt="License: GPL-3.0-only"></a>
</p>

<p align="center"><strong>Jetfin — a fast, native Rust desktop player for Jellyfin.</strong></p>
<p align="center">
  <a href="https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/JellyfinKattri-1.0.7-x64.msi"><img src="https://img.shields.io/badge/Download-Windows%20(x64)-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Download for Windows x64"></a>
  <a href="https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/kattri-1.0.7-macos-universal.dmg"><img src="https://img.shields.io/badge/Download-macOS%20(M%E2%80%91Chip%20%26%20Intel)-111111?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS Apple Silicon and Intel"></a>
  <a href="https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/kattri-1.0.7-linux-x64.AppImage"><img src="https://img.shields.io/badge/Download-Linux%20(AppImage)-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Download for Linux AppImage"></a>
</p>
<p align="center">
  <a href="#install">All installers &amp; portable builds</a>
  · <a href="assets/benchmark/kattri-vs-desktop.mp4">Watch the 4K showcase</a>
  · <a href="https://github.com/Archerkattri/jellyfin-kattri/releases/tag/v1.0.7">Release v1.0.7</a>
</p>
<p align="center">Windows · macOS · Linux · Works with your existing Jellyfin server</p>

[![Watch Kattri and Jellyfin Desktop side by side](assets/benchmark/kattri-vs-desktop.gif)](assets/benchmark/kattri-vs-desktop.mp4)

## Make yourself at home

![Jellyfin Kattri home screen with featured artwork and library rows](assets/screenshots/home.jpg)

- **Pick up where you left off.** Browse Continue Watching, Next Up, and Latest on a home screen you can arrange yourself.
- **Make the player yours.** Choose audio and subtitle tracks, adjust subtitle timing, or watch in picture-in-picture.
- **Use the controls that suit you.** Switch between Standard, Large, and TV layouts, and navigate with a keyboard, mouse, or gamepad.
- **Take your library offline.** Download titles and manage paused or resumed transfers, including external subtitles.

Kattri uses Rust, egui, and libmpv. No embedded browser, and no changes needed on your Jellyfin server.

## Performance vs Jellyfin Desktop

Cross-platform startup, memory, and playback benchmarks comparing Jellyfin Kattri against the official Jellyfin client (`Jellyfin Desktop 2.0.0-dev` on Windows/Linux and `Jellyfin Media Player 1.12.0` on macOS). All medians are across 5 measured runs after 1 warmup launch.

| Platform | Metric | Kattri | Official Jellyfin |
| --- | --- | ---: | ---: |
| **Windows x64** (idle PC) | Launch to first window (median) | **57.4 ms** (`1` proc) | **5,418.5 ms** (`2` procs) |
| **Windows x64** (idle PC) | Idle memory after 5s (Working Set / Private) | **238.4 / 214.6 MiB** | **440.2 / 364.9 MiB** |
| **Windows x64** (CPU decode) | Video-only playback (`decode_mode = "off"`) | **8.8% CPU · 95.4 MiB WS** | — |
| **Linux x64** (Ubuntu 24.04, RTX 4060) | Launch to first window (median) | **39.2 ms** (`1` proc) | **577.5 ms** (`8` procs) |
| **Linux x64** (Ubuntu 24.04, RTX 4060) | Idle RSS after 5s (median) | **230.3 MiB** | **641.7 MiB** |
| **Linux x64** (video-only, muted) | Playback CPU vs GPU (`nvdec`) | **8.6% CPU (271.1 MiB) · 7.4% GPU (270.8 MiB)** | — |
| **macOS Apple Silicon** (macOS 14.6.1) | Launch readiness (median) | **73.5 ms** (`1` proc) | **721.2 ms** to WebEngine (`2` procs) |
| **macOS Apple Silicon** (macOS 14.6.1) | Idle RSS after 5s (median) | **63.9 MiB** | **206.0 MiB** |
| **macOS Apple Silicon** (video-only) | Playback (`fixture-video-only.mp4`) | **25.2% CPU · 66.5 MiB RSS** | — |

<details>
<summary>See individual platform runs &amp; test notes</summary>

- **Windows x64** (gated on `< 8%` total CPU before each launch; Kattri `target/release/jellyfin-kattri.exe` vs `Jellyfin Desktop 2.0.0-dev`):
  - Kattri runs 1–5: `57.4 ms`, `51.9 ms`, `95.9 ms`, `72.4 ms`, `55.4 ms`
  - Jellyfin Desktop runs 1–5: `4,264.3 ms`, `5,418.5 ms`, `9,425.1 ms`, `4,546.3 ms`, `7,796.8 ms`
- **Linux x64** (Intel i7-14700K + RTX 4060, X11, extracted `AppRun` vs `org.jellyfin.JellyfinDesktop` Flatpak `--platform xcb`):
  - Kattri runs 1–5: `39.1 ms`, `39.2 ms`, `39.7 ms`, `39.3 ms`, `38.8 ms`
  - Jellyfin Desktop runs 1–5: `587.6 ms`, `575.5 ms`, `566.6 ms`, `596.6 ms`, `577.5 ms`
- **macOS Apple Silicon** (MacBook Air `arm64`, `macOS 14.6.1`, vs `Jellyfin Media Player 1.12.0`):
  - Kattri runs 1–5 (process RSS > 20 MiB): `66.9 ms`, `78.1 ms`, `73.5 ms`, `119.9 ms`, `69.4 ms`
  - Jellyfin Media Player runs 1–5 (WebEngine spawn): `923.6 ms`, `675.9 ms`, `710.7 ms`, `741.2 ms`, `721.2 ms`

</details>

## Explore the app

| Movies and series | Item details |
| --- | --- |
| ![Movies and series](assets/screenshots/library.jpg) | ![Item details](assets/screenshots/detail.jpg) |

| Player | Settings |
| --- | --- |
| ![Player controls](assets/screenshots/player.jpg) | ![Settings](assets/screenshots/settings.jpg) |

| Series | All items |
| --- | --- |
| ![Series](assets/screenshots/series.jpg) | ![All items](assets/screenshots/items.jpg) |

## Full feature list

| | |
| --- | --- |
| **Sign-in** | Password sign-in, Quick Connect, saved servers, LAN discovery, separate settings profiles per `--profile`, stay signed in, forgot-password flow |
| **Home** | Continue Watching, Next Up, Latest, My Media and Collections shelves, hero banner, per-section visibility and ordering, optional combined Continue Watching/Next Up shelf, local show hiding |
| **Library** | Paging, sorting, play state, favorites, genre and studio filters, alphabet picker, poster grid or list, adjustable poster size, 1,000-item photo grids, music All/Albums/Songs views, and Jellyfin-style tabs: Suggestions for movies, plus Upcoming and Episodes for shows |
| **Details** | Metadata, overview, cast, similar titles, seasons and episodes, series Next Up, media info, version picker, trailers and extras, synchronized lyrics for the playing track, theme media, play and download |
| **Search** | Debounced cross-type search grouped by movies, series, episodes, music, playlists, photos, people and channels; subtitle search |
| **Playback** | Direct play, direct stream and transcode through the relay; resume with optional rewind; playback reporting; audio and subtitle tracks; subtitle delay; subtitle burn-in for transcodes; chapters; speed; segment skip; bounded mid-stream recovery |
| **Player** | Transport bar, 10-second seek, frame step, chapter step and menu, volume and mute, speed, A-B loop, picture-in-picture, fullscreen; previous/next; Up Next card and auto-play; fullscreen mouse-wheel seek (`Ctrl+1` 1:1 window, `Ctrl+2` 2x speed); track menus; media info (`I`); equalizer and loudness filters; HDR-to-SDR tone mapping; refresh-rate matching on Windows; open a stream address |
| **Music** | Album and playlist browsing, queue with shuffle and repeat, queue restored after restart, Download all for an album |
| **Live TV** | Channel list, 24-hour guide, tune through the relay, record the current program, recordings and scheduled recordings |
| **Offline** | Download manager with pause, resume, range fallback, checksum verification and external subtitles |
| **Extras** | Item menu (play, mark watched, favorite, download, add to playlist or queue), multi-select toolbar with bulk watched/favorite/queue/download, playlists, collections, favorites, photo slideshow, admin-lite dashboard, parental PIN |
| **Administration** | Edit metadata, Identify, Edit images, Add to collection, Refresh metadata and confirmed Delete; administrator user listing, creation, rename and access-policy editing with confirmation |
| **Settings** | General, playback, audio, subtitles (style, per-title overrides, burn-in), video, input, server (private CA and client certificate), About; versioned TOML per profile |
| **Input** | Rebindable keyboard map, gamepad menus and player control, full focus navigation, optional Windows-wide playback shortcuts (Ctrl+Alt+Space / Left / Right / M) |
| **Interface** | Two dark themes, Jellyfin Dark and Warm Dark (saved Light/System values load as Jellyfin Dark); optional custom accent, background and surface colors; bundled Inter typeface; ambient backdrops with poster fallback, optional local backdrop, reduced-motion support, Standard/Large/TV sizes, narrow-window More menu, idle screensaver, cursor auto-hide in fullscreen |

## Install

Download the installer for your platform from the
[releases page](https://github.com/Archerkattri/jellyfin-kattri/releases). The current
release is **v1.0.7**.

| Platform | Direct Download (`v1.0.7`) | Notes |
| --- | --- | --- |
| **Windows (x64)** | [Installer (.msi)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/JellyfinKattri-1.0.7-x64.msi) · [Portable (.zip)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/JellyfinKattri-1.0.7-x64-portable.zip) | Recommended for most Windows PCs; libmpv bundled |
| **Windows (ARM64)** | [Installer (.msi)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/JellyfinKattri-1.0.7-arm64.msi) · [Portable (.zip)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/JellyfinKattri-1.0.7-arm64-portable.zip) | For Snapdragon / ARM64 Windows PCs; libmpv bundled |
| **Windows (Universal)** | [Universal Installer (.msi)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/JellyfinKattri-1.0.7-universal.msi) | Single installer with both x64 and ARM64 payloads |
| **macOS (Apple Silicon & Intel)** | [Disk Image (.dmg)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/kattri-1.0.7-macos-universal.dmg) · [Installer (.pkg)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/JellyfinKattri-1.0.7.pkg) | Universal binary (`arm64` M-series + `x86_64`); ad-hoc signed, not notarized |
| **Linux (x64)** | [AppImage](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/kattri-1.0.7-linux-x64.AppImage) · [.deb (Debian/Ubuntu)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/kattri_1.0.7-1_amd64.deb) · [.rpm (Fedora)](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/kattri-1.0.7-1.x86_64.rpm) · [Flatpak](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/kattri-1.0.7-linux-x64.flatpak) · [.run](https://github.com/Archerkattri/jellyfin-kattri/releases/download/v1.0.7/JellyfinKattri-1.0.7-linux.run) | Bundles libmpv; `.deb`/`.rpm` declare distro-native dependencies |

Linux ARM64 has CI build/test coverage but no published release package.

Verify downloaded files against checksum sidecars when they are published with the release; otherwise compute a local digest and compare it with a separately trusted value. Do not assume a `SHA256SUMS` manifest is attached. SBOM and asset-binding evidence may be uploaded separately as a GitHub Actions artifact; no reproducible-build record is published with the release.

```powershell
# Windows (Scoop)
scoop bucket add jetfin https://github.com/Archerkattri/jellyfin-kattri
scoop install jetfin/jetfin
```

```sh
# Debian / Ubuntu
sudo apt install ./kattri_1.0.7-1_amd64.deb

# Fedora
sudo dnf install ./kattri-1.0.7-1.x86_64.rpm

# AppImage, no install needed
chmod +x kattri-1.0.7-linux-x64.AppImage
./kattri-1.0.7-linux-x64.AppImage

# Flatpak
flatpak install --user --bundle kattri-1.0.7-linux-x64.flatpak
```

Windows SmartScreen and macOS Gatekeeper will warn because the packages are not
code-signed. The macOS app is ad-hoc signed and not notarized. Code signing needs an owner
certificate and is not part of this release.

### System requirements

| Platform | Requirement |
| --- | --- |
| Windows x64 / ARM64 | Windows 10 (1809) or Windows 11; OpenGL 3.3 capable GPU driver |
| macOS | macOS 13 or newer; Apple Silicon or Intel (universal); OpenGL 4.1 |
| Linux x64 | glibc 2.35 or newer (Ubuntu 22.04+, Debian 12+, Fedora 36+); X11 or Wayland through XWayland; OpenGL 3.3 |
| All | A Jellyfin 10.9+ server; disk use varies by package (some packages bundle libmpv) |

### First run

1. Enter your server address. Plain HTTP is accepted for loopback and private-network
   addresses; public servers must use HTTPS unless you explicitly allow otherwise.
2. Sign in with a password or Quick Connect. "Stay signed in" keeps the access token in the
   OS credential store.
3. Use `--profile <name>` to keep separate settings and queues for another profile. The name
   selects an existing settings profile; an unknown name starts the active profile with a
   notice, and a profile whose folder is missing falls back to `default` with a notice.

Settings, profiles and logs live in the platform config directory; the About screen shows
the exact log folder. `KATTRI_LOG` overrides the log level for one run. Logs redact
credentials and server addresses and are never uploaded.

## Keyboard and gamepad

Every action can be rebound in Settings → Input. A gamepad can drive menus and the player.

| Action | Keys |
| --- | --- |
| Navigate | Arrow keys or `W` `A` `S` `D` |
| Confirm / back | `Enter` · `Esc`, `Backspace` |
| Home / search / settings | `H` · `Ctrl+F` · `M` |
| Play, pause, stop | `Space` or `P` · `Ctrl+P` · `X` |
| Seek and step | `PgUp` / `PgDn` · `Home` / `End` |
| Audio, subtitles, mute | `E` / `Ctrl+A` · `L` / `Ctrl+L`, `C` · `N` |
| Volume and speed | `=` / `-` · `Ctrl+Up` / `Ctrl+Down` |
| Subtitle delay | `Alt+S` / `Alt+Shift+S`, reset with `Alt+R` |
| Fullscreen, screenshot, close | `F11` · `Ctrl+S` · `Ctrl+Q` |

## Security and privacy

- Access tokens are zeroized in memory and stored only in the OS credential store, bound to
  the profile, server and exact base address.
- The playback relay listens on loopback only, uses a random capability, enforces the
  upstream origin, refuses redirects and copies only allow-listed response headers.
- JSON, image, manifest and stream inputs are bounded; logs and error messages are redacted.
- Remote plain HTTP requires an explicit opt-in. No telemetry is collected.
- A source security review for 0.7.0 (the newest one written), including its accepted risks, is
  kept with the project's private documentation.

## Status and limitations

Kattri 1.0.7 is the current release. The checked-in workflows target Windows x64/ARM64, macOS and Linux x64/ARM64. On this Windows
x64 host, the December 1 local workspace gate recorded 3,246 tests passed, none failed, and 32
ignored. It uses local fixtures and in-process test doubles, with no server required. This result
covers the then-current development checkout, not a fresh CI pass on every target.

Validated so far:

- Real-server browsing against Jellyfin 12.x: sign-in, Home rows, libraries, item details,
  search, people, similar items and PlaybackInfo negotiation.
- Stream-only playback through the relay on Windows x64: a 10-minute DirectPlay run and a
  30-second Transcode run with software/null outputs.
- A Windows x64 native-window DirectPlay check on November 2: decoded video was visible,
  pause and seek changed the real player, and stop returned to browsing.
- A Windows RTX 4060 run using NVDEC with an HDR10 source tone-mapped to SDR.
- A Windows x64 local-file run on November 15, 2026: the H.264/AAC fixture opened in the theater
  player surface, the captured video framebuffer was 1887x1062 with 185,630 distinct colours (not
  black, not white), pause and seek changed the player, and the app closed normally. Audible output
  was not asserted.
- Release packages cover Windows x64/ARM64, macOS universal, and Linux x64. Clean-runner
  install, launch and normal close are recorded for the 0.7.0 macOS DMG and all four Linux
  formats. The 1.0.1 Windows MSI smoke passed for x64 and ARM64, per-user and per-machine.
  The 1.0.1 Linux and macOS smoke workflows did not pass.

A rebuilt Linux x64 Flatpak application tree opened and closed a window under Ubuntu WSL
with Xvfb. Loader tracing confirmed initialization of the bundled libmpv and JPEG 8 libraries;
this did not exercise clean bundle installation or playback. A Windows x64 portable ZIP built
from the local debug executable loaded a local clip
with its bundled libmpv and responded to Pause; this was not an MSI or an audio-output check.

The v1.0.6 Linux x64 `.deb` payload passed `--window-smoke` on Ubuntu 24.04 with an NVIDIA RTX 4060. Its published libmpv fell back to software on a local H.264 clip. A locally rebuilt libmpv with NVIDIA codec support reported `hwdec-current=nvdec-copy` while playing the same clip in a standalone libmpv probe. Kattri also passed `--window-smoke` with the rebuilt library. The published package has not changed.

Not yet validated: visible and audible playback on macOS and Linux, GPU decode across
hardware, HDR passthrough, long HLS sessions, physical controllers, and screen-reader walks
on each platform. The clean-runner installation smoke is configured to check Windows MSI
installs (including window creation, normal close and clean uninstall), Linux package/app
startup paths, and macOS DMG payload/signature/process startup and quit. The v1.0.1 macOS smoke
failed before launch on an incorrect bundled-license filename assertion; these configured
checks do not prove real-server playback, audible output, or sustained rendering behavior.

Known gaps: in-app automatic updates (signed-manifest verification and local install-store
support bounded file-backed apply and rollback in a local slot store, but the release keyring
is empty, no update host is configured, and the local store does not replace OS-installed
packages, so updates remain manual). A manual button in Settings reads public GitHub release
metadata only; it does not verify, download or install anything. Code
signing and notarization, Microsoft Store and Flathub distribution, native macOS window
menus and Wayland refresh-rate switching. Synchronized lyrics and the new Linux deb/rpm
runtime packaging have unit or static checks, with live visual and clean-install validation
pending. Theme media plays on request from the item page rather than automatically as
ambient audio. Two-client SyncPlay drift was measured and passing on 2026-11-16 on the local
SyncPlay simulator: median 58 ms over a 600 s window, zero samples over the 500 ms threshold;
a repeat against a real Jellyfin server remains optional. The owner's remaining platform,
hardware and accessibility acceptance checks are listed above.

## Troubleshooting

- **"libmpv could not be loaded"**: Windows MSI and portable zip, macOS DMG/pkg, and Linux
  AppImage, Flatpak and `.run` packages include libmpv. For a source build, install or build a
  compatible libmpv and make it discoverable to the executable (for example beside it or on
  `PATH`). The Debian and RPM package dependency declarations apply to those installations.
- **A blank window or a GL error**: the client needs OpenGL 3.3 or newer. Update the GPU
  driver or switch off a remote-desktop session that lacks OpenGL.
- **SmartScreen or Gatekeeper warning**: the packages are unsigned for this release.
  Verify the `.sha256` file before running.
- **Login fails on a private CA**: add the CA bundle in Settings → Server; client
  certificates are supported for mutual TLS.
- **Nothing plays**: check the server's transcode settings and the log folder shown in
  About. `KATTRI_LOG=debug` raises log detail for one run.

## Build from source

Install Rust through rustup; the toolchain is pinned in `rust-toolchain.toml` and
dependencies in `Cargo.lock`.

```sh
cargo build --workspace --locked
cargo run --locked -p egui-gl-host-proof --bin jellyfin-kattri
```

The executable is `jellyfin-kattri`. libmpv is loaded at run time, so it is not needed to
build.

```sh
# Linux: gamepad input headers, X11 keyboard library and libmpv
sudo apt-get install pkg-config libudev-dev libxkbcommon-x11-0 libmpv2

# macOS: only needed for source development; release packages carry a libmpv build
brew install mpv

# Windows: place libmpv-2.dll beside jellyfin-kattri.exe or on PATH
```

## Development checks

The default suite needs no server, libmpv, display or stored credentials.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

The full gate also runs credential-helper, live-runner, release-target, development
runtime-selection, window-smoke contract and offline QA-harness checks:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check.ps1
```

The window-smoke contract check executes the Linux launch script with stubbed window tools, so
the gate needs an MSYS/Git Bash on a Windows machine; the WSL launcher under `System32` is
rejected because the repository path is not visible inside it. Linux and macOS use the system
`bash`.

The automated click-through QA drives the real window through Windows UI Automation, clicks
every top-level page and settings category, opens item details and the player, and checks
accessible state changes before recording screenshots. It requires an interactive desktop, a
debug build and locally encrypted test credentials. Set `JELLYFIN_TEST_URL` explicitly for a
nonloopback test server; playback runs in stream-only mode with session reporting disabled:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/qa_clickthrough.ps1
```

Live-server tests are opt-in and ignored by default; point them at a test server with
`JELLYFIN_TEST_URL`, `JELLYFIN_TEST_USER` and `JELLYFIN_TEST_PASSWORD`. Never commit
credentials, tokens or live output.

Windows development QA can resolve architecture-matching libmpv from `KATTRI_LIBMPV_DIR`,
beside the executable, or a private `.local/libmpv/` installation. Keeping the runtime
outside `target/` lets it survive `cargo clean`. No runtime binary is downloaded by the QA
launcher.

Windows and Linux packages register Kattri-specific links of the form
`jellyfin://kattri/v1/item/<item-guid>?server=<percent-encoded-server-base>`. Links prefill
the server and require manual sign-in before opening details; they never carry credentials
or start playback automatically. This is not a universal link format shared by all Jellyfin
clients.

## Contributing

Issues and pull requests are welcome. Run the development checks above before sending a
change; formatting, strict Clippy and the workspace tests must pass. Release history is in
[CHANGELOG.md](CHANGELOG.md).

## Acknowledgements

- [CrustyFin](https://github.com/denindavis01/CrustyFin) (`MIT` license) — native Rust Jellyfin client whose UI patterns inspired ClearLogo display and server failover.

## License

GPL-3.0-only. See `LICENSE` and `NOTICE`. The bundled Inter typeface is under the SIL Open
Font License (`assets/fonts/OFL.txt`). Bundled native libraries and codecs keep their own
licenses; the libmpv packaging notice is under `packaging/libmpv/NOTICE.txt`. Jetfin is an
independent client and is not affiliated with the Jellyfin project.
