# Changelog

All notable changes to Jellyfin Kattri are recorded here. The project follows
[Semantic Versioning](https://semver.org/). Dates are release dates on GitHub.
Everything before 0.7.0 was published as a prerelease.

## 1.0.3 - 2026-12-01

Patch and parity release with DirectPlay quality switching, PGS/subtitle runtime probes, UI performance optimizations, and dependency updates.

### Added

- DirectPlay quality switching in the player bar and worker, reusing the active loopback relay when the proven DirectPlay source stays unchanged and restoring pause/position across reloads.
- Runtime probe coverage for PGS/bitmap subtitle switching, secondary subtitle rendering, track identity, reload pause restoration, and repeated playback retention.
- Library pages and search results render poster cards with two-line titles, year, runtime and rating, matching the Home shelves. Search keeps its grouped layout and the card context menu.
- The About page reports the runtime the host actually loaded: libmpv and FFmpeg versions and the GPU identity, alongside the app version, build target, device-ID file and log folder.
- The profile menu now offers signed-in Quick Connect, a server account panel with an explicit
  save action for the Latest watched-items preference, and an administrator-only Metadata Manager.
  The manager searches and pages through items and opens the existing metadata editor.

### Fixed

- UI: Escape dismisses popups; TLS settings save correctly and expose AccessKit labels; stale shuffle
  results are discarded; Live TV pages can be retried.
- Security: update the `url` dependency to 2.5.9 for the applicable advisory; this is separate from
  updater verification or any completed update path.

### Changed

- Update notification is manual-only and reports a version from GitHub release metadata. It is not
  the signed-manifest updater and does not download or install a release.
- Updater: staged-file downloads use incremental hashing and a bounded asynchronous write queue.
  Cancellation releases the temporary file. Unix builds use `statvfs` for staging space checks;
  the probe was tested under Ubuntu on WSL, not on macOS. The desktop worker streams signed
  payloads into the local install store and verifies the staged copy before switching slots.
  The offline test covers download, apply, and rollback; production HTTPS and OS-installed
  package replacement have not been demonstrated.
- Packaging smoke and documentation contract checks were strengthened; Linux/macOS runtime execution
  remains unvalidated on this Windows host.

### Removed

- The high-contrast appearance toggle was removed; theme presets and the interface-size setting
  cover appearance now. A settings file that still contains `general.high_contrast` keeps that key
  through a load and save, so downgrading to 1.0.1 restores the old preference.

### Not yet provisioned / validated

- No production signing key or endpoint is configured. No actual installed-package replacement has
  been validated, and no actual HTTPS transport acceptance has been completed.

### Changed

- Refactor: screen state lives in its own state machines with explicit transitions, the app owns
  that state instead of passing it through handlers, and an epoch boundary discards results that
  arrive after a state change. Evidence: historical `scripts/check.ps1` run passed with 3,083 tests.

## 1.0.1 - 2026-11-21

### Fixed

- Security: bump `wasmtime` to 50.0.3, which clears RUSTSEC-2026-0566 through RUSTSEC-2026-0569:
  unbounded host memory growth through empty writes to `AsyncWriteStream`, an abort in builds
  without the `threads` feature, a stale GC heap base pointer that let a Wasm guest abort the host
  process, and a panic in `Caller::get_module_export`. Evidence:
  `cargo deny check advisories` reports `advisories ok`; `scripts/check.ps1` PASS.

### Added

- A code-rendered benchmark comparison against Jellyfin Desktop in the README, with a 4K video and
  a 1080p GIF. The figures come from driving both clients against the same server and episode.
- The debug harness can dump presented frames as raw RGBA, so a capture run records the application
  correctly even when another window covers it. Debug-only, inert without `KATTRI_DEBUG_DIR`.

## 1.0.0 - 2026-11-16

First stable release. The owner redefined the launch gates for this release (ADR 0011); the
security, credential-isolation and honesty rules are unchanged, and the owner's production server
remains read-only apart from the previously authorized stream-only and test-only scope.

### Added

- Debug-only SyncPlay group diagnostics for the play action, queue updates and command send/receive.

### Fixed

- SyncPlay group commands (pause, unpause, seek) now reach the group while ordinary playback
  reporting is disabled, so stream-only validation no longer silently prevents group control.
- Starting playback from a SyncPlay queue now puts the group into a playing state with a real
  position, so a client joining later lands at the current position instead of the queue start.

### Validation

- Two-client SyncPlay drift measured over a 600 s window on the local SyncPlay simulator: median
  58 ms, p95 77 ms, max 321 ms, zero samples over the 500 ms threshold; pause/unpause/seek
  propagate; a third client joined the same group within ~125 ms
  (`docs/validation/syncplay-mock-drift-20261116.md`).
- Bounded runtime resource measurement on the reference Windows machine: launch to window 0.235 s,
  private memory median 85 MiB, no upward leak trend, zero window hangs, clean shutdown
  (`docs/validation/runtime-perf-20261116.md`).

## 0.8.0 - 2026-11-16

### Added

- Row cards expose their title, media kind and optional progress to accessibility tools, and the
  open-stream-address field has an accessible name.
- Bounded episode pages (48 per page) with Previous/Next and a paginated API fallback.
- Local video files open in the theater player surface, with startup and mid-stream source recovery
  that keeps the current playback generation.
- Acceptance helpers for a two-client SyncPlay run, a Live TV lineup preflight, and a music-queue
  smoke run against the loopback mock; release-validation runtime measurement is more robust.
- A debug-only per-client position-trace emitter writes the CSV schema the SyncPlay analyzer reads,
  so a two-client drift measurement can now be collected; the gate also parses every acceptance
  helper and checks it carries no private address.
- Upgrade-path regression tests: a 0.7.0 settings file keeps every value and unknown key, and a
  newer-schema file is refused read-only with its bytes preserved.
- Typed Dolby Vision handling policy, typed ASS/SSA subtitle override policy (authored styles are
  the default, an explicit user style still wins), and a gated disc-input detector that stays
  closed until a rights decision is recorded.
- More German pilot strings for the connect, browse, media-kind and accessibility labels.

### Changed

- Download transport enforces its own plain-HTTP policy (loopback and private networks by default,
  explicit opt-in for public HTTP) and returns typed containment errors before any rename.
- A disabled Home shelf cancels its in-flight read and rejects a late result instead of applying it.
- Debug builds can give each acceptance process its own device identity and opt into SyncPlay
  status reporting while ordinary playback reporting stays disabled.

### Fixed

- The release profile of the native host now compiles again: the playback-reporting accessor is no
  longer debug-gated even though the release player UI reads it, and the debug-only device-identity
  and SyncPlay-status helpers compile out without unused-item warnings.
- The German pilot catalog registers its expanded message set in `ids::ALL`, so the localization
  consistency tests pass.

## 0.7.0 - 2026-11-05

### Added

- Library tabs for Movies and Shows: Suggestions, and for Shows also Upcoming and
  Episodes, matching Jellyfin Web's library navigation. Suggestions and Upcoming are
  one bounded page; Episodes pages newest first.
- Download all on album pages, through the same bounded batch queue as playlists and
  multi-select.
- Per-title subtitle style overrides, so one movie or show can keep its own font,
  size, colors, outline, background and placement.
- Subtitle burn-in for server transcodes (Settings > Subtitles). Direct play and
  direct stream are not affected.
- Idle screensaver, off by default, with a configurable delay.
- Theme media: an item's server theme video or theme song can be played from its
  detail page.
- Settings keys for the features above, all additive and backward compatible.
- `CHANGELOG.md` and a source security review for 0.7.0.

### Changed

- Subtitle style changes now apply to the running player instead of only the next
  file.
- Mutual-TLS identity buffers are zeroized on drop.
- Download requests bypass system proxies, like the credentialed API client.
- Wasmtime trap diagnostics are redacted and bounded like guest error strings.
- Fullscreen playback hides the mouse cursor after a short idle period.

### Fixed

- Plugin guest diagnostics could quote unredacted text.

## 0.6.0 - 2026-11-02

### Added

- LAN server discovery and `jellyfin://` links on Windows, Linux and macOS.
- Administrator user listing, creation, rename and access-policy editing in the app.
- SyncPlay shared queues and native player status.
- Origin-bound custom request headers for reverse proxies.
- Optional combined Continue Watching/Next Up shelf, per-series hiding from those
  shelves, and custom accent, background and surface colors.
- Signed update manifest fetching with bounded transport.
- Batched download worker that follows the server's download permission policy.
- Playlist Download all and optional Windows-wide playback shortcuts.
- Multi-select with bulk watched, favorite, queue and download actions; `Ctrl+1`
  1:1 window sizing and `Ctrl+2` direct 2x speed.

### Changed

- Wasmtime security advisories patched.
- Plain HTTP to `.local` names refused; only `.localhost` and literal loopback or
  private addresses are trusted.
- Playback redraw, controls and group-speed hardening.

## 0.5.1 - 2026-10-30

### Added

- SF Pro Display typeface, with Inter as the open fallback.
- Automated click-through QA (`scripts/qa_clickthrough.ps1`): every top-level page,
  every settings category, item details, the item menu, search, playback and player
  controls, with a screenshot and report per run.

## 0.5.0 - 2026-10-30

### Added

- Private CA bundles and mutual-TLS client certificates in Settings > Server.
- Window opens maximized instead of fullscreen.
- Redesigned player bar with a loop icon for A-B.

### Changed

- Bundled Inter typeface as the open fallback for the Apple TV look.

## 0.4.1 - 2026-10-30

### Added

- Red Kattri mark and wordmark in the top bar.
- Optional resume rewind before the saved playback position.

## 0.4.0 - 2026-10-30

### Added

- Sleep and display inhibition during playback (Windows first).
- Bold subtitles setting.
- Product README with screenshots, install steps and an honest status section.

## 0.3.1 - 2026-10-30

### Fixed

- Parental controls fail closed for unrated media and cover every media list.
- Expired sessions, paging, card-menu toggles, artwork, episode stills and
  neighbours recover after transient failures.
- Download progress is persisted per job after every synced chunk, so an interrupted
  transfer resumes instead of restarting, and a legal short range response continues
  with the next range.
- Provider thumbnails require public HTTPS by default; the credentialed API client
  bypasses system proxies; HLS rewriting is classified by URL and content type.
- Resize reuses the video texture instead of leaking one per frame.

## 0.2.0 - 2026-10-28

### Added

- Ambient movie and show artwork on Home and library screens with a 300 ms,
  reduced-motion-aware crossfade.
- Server artwork, a local custom JPEG/PNG backdrop, or no backdrop.
- Real-server Home, Movies and item-detail screenshots in the README.
