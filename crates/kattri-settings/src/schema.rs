//! Typed settings schema and defaults.
//!
//! Each field documents its legacy Neo key (`section.key` in
//! `legacy/qt-neo/resources/settings/settings_description.json`) so the M2 parity
//! work can cross-check. Defaults match the legacy defaults unless noted.
//!
//! Serialized names are snake_case TOML keys. Enum variants that carry a legacy
//! string value use explicit `serde(rename)` so the on-disk spelling is stable.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::SettingsError;

/// Schema version written by this build. Bump together with a migration step in
/// [`crate::migrate::MIGRATIONS`].
pub const CURRENT_SCHEMA_VERSION: u32 = 3;

/// Root settings document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    /// Future schema version that caused this read-only default snapshot, if any.
    #[serde(skip)]
    pub read_only_schema_version: Option<u32>,
    /// Unknown top-level fields preserved for forward compatibility.
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
    pub general: GeneralSettings,
    pub playback: PlaybackSettings,
    pub audio: AudioSettings,
    pub video: VideoSettings,
    pub subtitles: SubtitleSettings,
    pub window: WindowSettings,
    pub input: InputSettings,
    pub plugins: PluginSettings,
    pub updates: UpdateSettings,
    pub diagnostics: DiagnosticsSettings,
    pub parental: ParentalSettings,
    pub admin: AdminSettings,
    /// Per-series language choices (M2-10), never track IDs or paths.
    pub series_languages: Vec<SeriesLanguageSetting>,
    /// Local Home suppressions, scoped to one server, profile, and series GUID.
    pub home_hidden_series: Vec<HomeSeriesSuppressionSetting>,
}

/// One validated persisted per-series language preference (M2-10).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeriesLanguageSetting {
    pub series_id: String,
    pub audio_language: Option<String>,
    pub audio_title: Option<String>,
    pub subtitle_language: Option<String>,
    pub subtitle_title: Option<String>,
    pub subtitle_disabled: bool,
}

/// A locally hidden Home series. This stores identifiers only; titles and server URLs are not
/// persisted here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeSeriesSuppressionSetting {
    pub server_id: String,
    pub profile: String,
    pub series_id: String,
}

/// Maximum series-language records kept by the settings schema, matching client-core.
pub const MAX_SERIES_LANGUAGE_ENTRIES: usize = 500;
/// Maximum server/profile/series suppression records retained in one settings document.
pub const MAX_HOME_SERIES_SUPPRESSIONS: usize = 500;
/// Maximum per-item subtitle style overrides retained in one settings document.
pub const MAX_TITLE_STYLE_ENTRIES: usize = 500;
/// Longest accepted `item_id` in a per-item subtitle style override, in characters.
pub const MAX_TITLE_STYLE_ITEM_ID_CHARS: usize = 64;
/// Largest allowed idle time before the in-app screensaver starts, in seconds. Zero disables it.
pub const SCREENSAVER_IDLE_SECONDS_MAX: u32 = 3600;
/// Largest auto-rotation interval the settings schema accepts.
pub const HOME_HERO_ROTATION_SECONDS_MAX: u32 = 60;
/// Smallest auto-rotation interval the settings schema accepts.
pub const HOME_HERO_ROTATION_SECONDS_MIN: u32 = 3;

/// Smallest allowed playback cache, in MiB (M2-06).
///
/// Mirrors `kattri_client_core::cache`. This crate does not depend on client-core, so the
/// numbers are kept in step by hand. Changing one means changing the other.
pub const CACHE_MB_MIN: u32 = 16;
/// Largest allowed playback cache, in MiB (M2-06).
pub const CACHE_MB_MAX: u32 = 4096;
/// Largest allowed demuxer back-buffer, in MiB (M2-06).
pub const BACKBUFFER_MB_MAX: u32 = 1024;
/// Largest allowed read-ahead, in seconds (M2-06).
pub const READAHEAD_SECS_MAX: u32 = 600;
/// Largest allowed outro skip delay, in milliseconds (M2-08).
///
/// Mirrors `kattri_client_core::segments::MAX_OUTRO_DELAY_MS`; keep the two in step by hand.
pub const OUTRO_DELAY_MS_MAX: u32 = 60_000;
/// Allowed values for `audio.max_volume_percent` (M2-16). Mirrors
/// `kattri_client_core::volume::MAX_VOLUME_PERCENT_CHOICES`; keep the two in step by hand.
pub const MAX_VOLUME_PERCENT_CHOICES: [u32; 4] = [100, 150, 200, 300];

/// Stable identifiers for the configurable Home sections.
pub const HOME_SECTION_CONTINUE_WATCHING: &str = "continue_watching";
pub const HOME_SECTION_NEXT_UP: &str = "next_up";
pub const HOME_SECTION_LATEST: &str = "latest";
pub const HOME_SECTION_MY_MEDIA: &str = "my_media";
pub const HOME_SECTION_COLLECTIONS: &str = "collections";
/// Default display order for Home sections.
pub const DEFAULT_HOME_SECTION_ORDER: [&str; 5] = [
    HOME_SECTION_CONTINUE_WATCHING,
    HOME_SECTION_NEXT_UP,
    HOME_SECTION_LATEST,
    HOME_SECTION_MY_MEDIA,
    HOME_SECTION_COLLECTIONS,
];

impl PlaybackSettings {
    /// Clamp the buffer fields into their M2-06 ranges. Returns the dotted names of the fields
    /// that changed, so the caller can log one warning per field.
    pub fn clamp_buffers(&mut self) -> Vec<&'static str> {
        let mut changed = Vec::new();
        clamp_into(
            &mut self.cache_mb,
            CACHE_MB_MIN,
            CACHE_MB_MAX,
            "playback.cache_mb",
            &mut changed,
        );
        clamp_into(
            &mut self.demuxer_backbuffer_mb,
            0,
            BACKBUFFER_MB_MAX,
            "playback.demuxer_backbuffer_mb",
            &mut changed,
        );
        clamp_into(
            &mut self.demuxer_readahead_secs,
            0,
            READAHEAD_SECS_MAX,
            "playback.demuxer_readahead_secs",
            &mut changed,
        );
        changed
    }
}

fn clamp_into(
    value: &mut u32,
    min: u32,
    max: u32,
    field: &'static str,
    changed: &mut Vec<&'static str>,
) {
    let clamped = (*value).clamp(min, max);
    if clamped != *value {
        *value = clamped;
        changed.push(field);
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            read_only_schema_version: None,
            unknown: toml::Table::new(),
            general: GeneralSettings::default(),
            playback: PlaybackSettings::default(),
            audio: AudioSettings::default(),
            video: VideoSettings::default(),
            subtitles: SubtitleSettings::default(),
            window: WindowSettings::default(),
            input: InputSettings::default(),
            plugins: PluginSettings::default(),
            updates: UpdateSettings::default(),
            diagnostics: DiagnosticsSettings::default(),
            parental: ParentalSettings::default(),
            admin: AdminSettings::default(),
            series_languages: Vec::new(),
            home_hidden_series: Vec::new(),
        }
    }
}

/// General presentation and accessibility preferences shown in the Settings screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub reduce_motion: bool,
    /// Display brand in the window title and top bar (`jetfin` by default; `jellyfin` optional).
    pub brand_display: BrandDisplay,
    /// UI color scheme. Missing keys in older settings documents use Jellyfin Dark.
    pub theme_preset: ThemePreset,
    /// Apply the optional RGB overrides below to this profile's theme.
    pub custom_theme_enabled: bool,
    /// Opaque sRGB channels, serialized as exactly three integers from 0 through 255.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_accent: Option<[u8; 3]>,
    /// Optional page background override for this profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_background: Option<[u8; 3]>,
    /// Optional panel/surface override for this profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_surface: Option<[u8; 3]>,
    /// Preferred layout for library catalogs.
    pub library_layout: LibraryLayout,
    /// Preferred poster size for library artwork.
    pub library_artwork_size: LibraryArtworkSize,
    pub backdrop: BackdropPreference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_backdrop_path: Option<PathBuf>,
    /// Extra root certificates (PEM) for a private CA.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_ca_path: Option<PathBuf>,
    /// Client certificate and key (PEM) for mutual TLS. Both are required together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_cert_path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_key_path: Option<PathBuf>,
    /// How large the interface is drawn (M6-17).
    pub interface_size: InterfaceSize,
    /// Home screen sections. Each is shown, and loaded, only when on.
    pub home_continue_watching: bool,
    pub home_next_up: bool,
    /// Combine Continue Watching and Next Up into one row. Off by default for compatibility.
    pub home_combine_continue_next_up: bool,
    pub home_latest: bool,
    pub home_my_media: bool,
    pub home_collections: bool,
    /// Stable section IDs in display order. Unknown IDs are retained for forward compatibility.
    pub home_section_order: Vec<String>,
    /// Seconds without input before the in-app screensaver starts. Zero turns it off.
    /// Clamped to 0..=[`SCREENSAVER_IDLE_SECONDS_MAX`] on load.
    pub screensaver_idle_seconds: u32,
    /// Whether the Home hero automatically rotates through its featured items.
    pub home_hero_auto_rotate: bool,
    /// Seconds between Home hero rotations. Clamped to
    /// 3..=[`HOME_HERO_ROTATION_SECONDS_MAX`] on load.
    pub home_hero_rotation_seconds: u32,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            reduce_motion: true,
            brand_display: BrandDisplay::default(),
            theme_preset: ThemePreset::default(),
            custom_theme_enabled: false,
            custom_accent: None,
            custom_background: None,
            custom_surface: None,
            library_layout: LibraryLayout::default(),
            library_artwork_size: LibraryArtworkSize::default(),
            backdrop: BackdropPreference::Server,
            custom_backdrop_path: None,
            custom_ca_path: None,
            client_cert_path: None,
            client_key_path: None,
            interface_size: InterfaceSize::Standard,
            home_continue_watching: true,
            home_next_up: true,
            home_combine_continue_next_up: false,
            home_latest: true,
            home_my_media: true,
            home_collections: true,
            home_section_order: DEFAULT_HOME_SECTION_ORDER
                .iter()
                .map(|section| (*section).to_owned())
                .collect(),
            screensaver_idle_seconds: 0,
            home_hero_auto_rotate: true,
            home_hero_rotation_seconds: 8,
            unknown: toml::Table::new(),
        }
    }
}

impl GeneralSettings {
    /// Clamp the numeric fields into their ranges. Returns the dotted names of the fields that
    /// changed, so the caller can log one warning per field.
    pub fn clamp_ranges(&mut self) -> Vec<&'static str> {
        let mut changed = Vec::new();
        clamp_into(
            &mut self.screensaver_idle_seconds,
            0,
            SCREENSAVER_IDLE_SECONDS_MAX,
            "general.screensaver_idle_seconds",
            &mut changed,
        );
        clamp_into(
            &mut self.home_hero_rotation_seconds,
            HOME_HERO_ROTATION_SECONDS_MIN,
            HOME_HERO_ROTATION_SECONDS_MAX,
            "general.home_hero_rotation_seconds",
            &mut changed,
        );
        changed
    }
}

/// Display brand shown in the window title and shell header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrandDisplay {
    #[default]
    Jetfin,
    Jellyfin,
}

/// Persisted color scheme for the client interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreset {
    /// The existing dark interface, preserving its established palette.
    #[default]
    JellyfinDark,
    /// A dark brown and amber color scheme.
    WarmDark,
    /// Retired light preset, kept so older settings files still load. Resolves to
    /// [`Self::JellyfinDark`] and is no longer offered in Settings.
    Light,
    /// Retired follow-the-OS preset, kept so older settings files still load. Resolves to
    /// [`Self::JellyfinDark`] and is no longer offered in Settings.
    System,
}

/// Preferred catalog arrangement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LibraryLayout {
    #[default]
    Grid,
    List,
}

/// Preferred artwork size in library catalogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LibraryArtworkSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackdropPreference {
    #[default]
    Server,
    Custom,
    Off,
}

/// Overall size of the interface. `TenFoot` is the couch-distance layout: everything is drawn
/// 1.6 times larger so rows, focus rings and text read from a TV across the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InterfaceSize {
    #[default]
    Standard,
    Large,
    TenFoot,
}

impl InterfaceSize {
    /// Every size, in display order.
    pub const ALL: [Self; 3] = [Self::Standard, Self::Large, Self::TenFoot];

    /// The factor the whole interface is scaled by.
    pub const fn zoom_factor(self) -> f32 {
        match self {
            Self::Standard => 1.0,
            Self::Large => 1.25,
            Self::TenFoot => 1.6,
        }
    }
}

impl Settings {
    /// Check value ranges. Returns the first violation, naming the dotted field path.
    ///
    /// Enum-typed fields are already constrained by deserialization, so this covers
    /// numeric ranges and cross-field rules only.
    pub fn validate(&self) -> Result<(), SettingsError> {
        let invalid = |field: &'static str, reason: &str| SettingsError::Invalid {
            field,
            reason: reason.to_owned(),
        };

        let record = &self.parental.pin_record;
        if !record.is_empty()
            && (record.len() > MAX_PIN_RECORD_LEN
                || !record.bytes().all(|byte| byte.is_ascii_graphic()))
        {
            return Err(invalid(
                "parental.pin_record",
                "must be one Argon2id record without spaces",
            ));
        }

        if self.series_languages.len() > MAX_SERIES_LANGUAGE_ENTRIES {
            return Err(invalid(
                "series_languages",
                "must contain at most 500 entries",
            ));
        }
        let mut series_ids = BTreeSet::new();
        for record in &self.series_languages {
            if !valid_series_guid(&record.series_id) || !series_ids.insert(&record.series_id) {
                return Err(invalid(
                    "series_languages.series_id",
                    "must be a unique, non-zero Jellyfin GUID",
                ));
            }
            for (field, language) in [
                (
                    "series_languages.audio_language",
                    record.audio_language.as_deref(),
                ),
                (
                    "series_languages.subtitle_language",
                    record.subtitle_language.as_deref(),
                ),
            ] {
                if language.is_some_and(|value| {
                    !(2..=3).contains(&value.len())
                        || !value.bytes().all(|byte| byte.is_ascii_alphabetic())
                }) {
                    return Err(invalid(
                        field,
                        "must be a two- or three-letter ISO 639 code",
                    ));
                }
            }
            for (field, title) in [
                (
                    "series_languages.audio_title",
                    record.audio_title.as_deref(),
                ),
                (
                    "series_languages.subtitle_title",
                    record.subtitle_title.as_deref(),
                ),
            ] {
                if title.is_some_and(|value| {
                    value.trim().is_empty()
                        || value.chars().count() > 128
                        || value.chars().any(char::is_control)
                }) {
                    return Err(invalid(
                        field,
                        "must be printable text of at most 128 characters",
                    ));
                }
            }
            if record.audio_language.is_none() && record.audio_title.is_some() {
                return Err(invalid(
                    "series_languages.audio_title",
                    "requires an audio language",
                ));
            }
            if record.subtitle_disabled
                && (record.subtitle_language.is_some() || record.subtitle_title.is_some())
            {
                return Err(invalid(
                    "series_languages.subtitle_disabled",
                    "cannot be combined with a remembered subtitle track",
                ));
            }
            if record.subtitle_language.is_none() && record.subtitle_title.is_some() {
                return Err(invalid(
                    "series_languages.subtitle_title",
                    "requires a subtitle language",
                ));
            }
        }

        if self.home_hidden_series.len() > MAX_HOME_SERIES_SUPPRESSIONS {
            return Err(invalid(
                "home_hidden_series",
                "must contain at most 500 entries",
            ));
        }
        let mut suppression_scopes = BTreeSet::new();
        for record in &self.home_hidden_series {
            let Some(server_id) = canonical_guid_key(&record.server_id) else {
                return Err(invalid(
                    "home_hidden_series.server_id",
                    "must be a non-zero Jellyfin GUID",
                ));
            };
            let Some(series_id) = canonical_guid_key(&record.series_id) else {
                return Err(invalid(
                    "home_hidden_series.series_id",
                    "must be a non-zero Jellyfin GUID",
                ));
            };
            if record.profile.is_empty()
                || record.profile.len() > 32
                || !record
                    .profile
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            {
                return Err(invalid(
                    "home_hidden_series.profile",
                    "must be a profile identifier of at most 32 lowercase ASCII letters, digits, or hyphens",
                ));
            }
            if !suppression_scopes.insert((server_id, record.profile.as_str(), series_id)) {
                return Err(invalid(
                    "home_hidden_series",
                    "server, profile, and series scopes must be unique",
                ));
            }
        }

        let speed = self.playback.default_speed;
        if !speed.is_finite() || !(0.25..=4.0).contains(&speed) {
            return Err(invalid(
                "playback.default_speed",
                "must be between 0.25 and 4.0",
            ));
        }
        if !(1..=120).contains(&self.playback.seek_step_seconds) {
            return Err(invalid(
                "playback.seek_step_seconds",
                "must be between 1 and 120",
            ));
        }
        if !(CACHE_MB_MIN..=CACHE_MB_MAX).contains(&self.playback.cache_mb) {
            return Err(invalid("playback.cache_mb", "must be between 16 and 4096"));
        }
        if self.playback.demuxer_backbuffer_mb > BACKBUFFER_MB_MAX {
            return Err(invalid(
                "playback.demuxer_backbuffer_mb",
                "must be at most 1024",
            ));
        }
        if self.playback.demuxer_readahead_secs > READAHEAD_SECS_MAX {
            return Err(invalid(
                "playback.demuxer_readahead_secs",
                "must be at most 600",
            ));
        }
        if self.playback.outro_delay_ms > OUTRO_DELAY_MS_MAX {
            return Err(invalid(
                "playback.outro_delay_ms",
                "must be between 0 and 60000",
            ));
        }
        if !MAX_VOLUME_PERCENT_CHOICES.contains(&self.audio.max_volume_percent) {
            return Err(invalid(
                "audio.max_volume_percent",
                "must be 100, 150, 200 or 300",
            ));
        }
        let gains = &self.audio.equalizer_gains_db;
        if !gains.is_empty()
            && (gains.len() != EQUALIZER_BANDS
                || gains
                    .iter()
                    .any(|gain| !gain.is_finite() || gain.abs() > EQUALIZER_GAIN_LIMIT_DB))
        {
            return Err(invalid(
                "audio.equalizer_gains_db",
                "must be empty or ten values from -12 to 12",
            ));
        }
        if !LOUDNESS_TARGET_LUFS_RANGE.contains(&self.audio.loudness_target_lufs) {
            return Err(invalid(
                "audio.loudness_target_lufs",
                "must be between -30 and -10",
            ));
        }
        if self.subtitles.secondary_position_percent > 100 {
            return Err(invalid(
                "subtitles.secondary_position_percent",
                "must be at most 100",
            ));
        }
        if self.general.screensaver_idle_seconds > SCREENSAVER_IDLE_SECONDS_MAX {
            return Err(invalid(
                "general.screensaver_idle_seconds",
                "must be at most 3600",
            ));
        }
        if self.general.home_hero_rotation_seconds < HOME_HERO_ROTATION_SECONDS_MIN
            || self.general.home_hero_rotation_seconds > HOME_HERO_ROTATION_SECONDS_MAX
        {
            return Err(invalid(
                "general.home_hero_rotation_seconds",
                "must be between 3 and 60",
            ));
        }
        if self.subtitles.title_styles.len() > MAX_TITLE_STYLE_ENTRIES {
            return Err(invalid(
                "subtitles.title_styles",
                "must contain at most 500 entries",
            ));
        }
        for style in &self.subtitles.title_styles {
            if !valid_title_style_item_id(&style.item_id) {
                return Err(invalid(
                    "subtitles.title_styles.item_id",
                    "must be 1 to 64 characters",
                ));
            }
        }
        if self.video.screenshot.template.trim().is_empty() {
            return Err(invalid("video.screenshot.template", "must not be empty"));
        }
        if let Some(geometry) = &self.window.geometry
            && (geometry.width == 0 || geometry.height == 0)
        {
            return Err(invalid(
                "window.geometry",
                "width and height must be non-zero",
            ));
        }
        Ok(())
    }
}

fn valid_title_style_item_id(item_id: &str) -> bool {
    !item_id.is_empty() && item_id.chars().count() <= MAX_TITLE_STYLE_ITEM_ID_CHARS
}

fn valid_series_guid(raw: &str) -> bool {
    let compact: String = match raw.len() {
        32 => raw.to_owned(),
        36 => {
            let bytes = raw.as_bytes();
            if ![8, 13, 18, 23]
                .iter()
                .all(|&index| bytes.get(index) == Some(&b'-'))
            {
                return false;
            }
            raw.chars().filter(|character| *character != '-').collect()
        }
        _ => return false,
    };
    compact.len() == 32
        && compact.bytes().all(|byte| byte.is_ascii_hexdigit())
        && compact.bytes().any(|byte| byte != b'0')
}

fn canonical_guid_key(raw: &str) -> Option<String> {
    if !valid_series_guid(raw) {
        return None;
    }
    Some(
        raw.bytes()
            .filter(|byte| *byte != b'-')
            .map(|byte| byte.to_ascii_lowercase() as char)
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Playback
// ---------------------------------------------------------------------------

/// Playback behaviour that is not specific to audio or video output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaybackSettings {
    /// Legacy `video.sync_mode`. Default `display-resample` (`audio` stutters on some panels).
    pub sync_mode: SyncMode,
    /// Drop late video frames to keep audio and video aligned, instead of stalling.
    /// Maps to mpv `framedrop`. Default on.
    pub frame_drop: bool,
    /// Legacy `video.default_playback_speed`. Validated to 0.25..=4.0.
    pub default_speed: f32,
    /// Jump interval for the on-screen transport controls, in seconds.
    pub seek_step_seconds: u32,
    /// Legacy `video.cache`, in MiB (enum 10 / 75 / 150 / 500). Maps to `demuxer-max-bytes`.
    /// Range 16..=4096 (M2-06). Out-of-range values are clamped on load.
    pub cache_mb: u32,
    /// Legacy `video.demuxer_backbuffer`, in MiB (enum 10 / 25 / 50 / 100). Maps to
    /// `demuxer-max-back-bytes`. Range 0..=1024 (M2-06).
    pub demuxer_backbuffer_mb: u32,
    /// Legacy `video.demuxer_readahead` in seconds (enum 1 / 5 / 10 / 20). Maps to
    /// `demuxer-readahead-secs`. Range 0..=600 (M2-06).
    pub demuxer_readahead_secs: u32,
    /// Legacy `video.skip_intro`. Shows a skip button for server intro segments (M2-08).
    /// Segments are requested only when this or `skip_outro` is on.
    pub skip_intro: bool,
    /// Legacy `video.skip_outro`. Shows a skip button for server outro segments (M2-08).
    pub skip_outro: bool,
    /// Offer manual skip actions for server-marked recaps, previews, and ads.
    pub show_extra_skip_buttons: bool,
    /// Seek past an intro without a press. Applies only when `skip_intro` is also on (M2-08).
    pub auto_skip_intro: bool,
    /// Seek past an outro without a press. Applies only when `skip_outro` is also on (M2-08).
    pub auto_skip_outro: bool,
    /// Milliseconds into an outro before its skip is offered. Range 0..=60000 (M2-08).
    /// Replaces the seconds key `skip_outro_delay_secs`; see `migrate::MIGRATIONS` (version 3).
    pub outro_delay_ms: u32,
    /// Seconds to rewind from a saved resume point, so playback restarts slightly earlier.
    /// Zero keeps the exact position.
    pub resume_rewind_seconds: u32,
    /// When an episode ends, start the next episode of the series.
    pub auto_play_next_episode: bool,
    /// Legacy `video.external_player`: hand video off to an external player.
    pub external_player: bool,
    /// Legacy `video.max_streaming_bitrate` in bits per second. 0 means no cap.
    pub max_streaming_bitrate: u64,
    /// Play a server theme intro/theme video/theme song when an item detail page opens, when
    /// the server has one.
    pub theme_media: bool,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

impl Default for PlaybackSettings {
    fn default() -> Self {
        Self {
            sync_mode: SyncMode::DisplayResample,
            frame_drop: true,
            default_speed: 1.0,
            seek_step_seconds: 10,
            cache_mb: 32,
            demuxer_backbuffer_mb: 16,
            demuxer_readahead_secs: 5,
            skip_intro: false,
            skip_outro: false,
            show_extra_skip_buttons: false,
            auto_skip_intro: false,
            auto_skip_outro: false,
            outro_delay_ms: 0,
            resume_rewind_seconds: 0,
            auto_play_next_episode: true,
            external_player: false,
            max_streaming_bitrate: 0,
            theme_media: true,
            unknown: toml::Table::new(),
        }
    }
}

/// Legacy `video.sync_mode`. The on-disk spellings are the mpv `video-sync` values accepted by
/// the player: `audio`, `display-resample` and `display-adrop`. Any other spelling is refused
/// on load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SyncMode {
    Audio,
    DisplayResample,
    DisplayAdrop,
}

// ---------------------------------------------------------------------------
// Audio and passthrough
// ---------------------------------------------------------------------------

/// Audio output settings, including bitstream passthrough.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// Legacy `audio.devicetype`.
    pub output: AudioOutput,
    /// Legacy `audio.channels`.
    pub channels: ChannelLayout,
    /// Legacy `audio.device`. `"auto"` lets the backend choose.
    pub device: String,
    /// Legacy `audio.normalize`.
    pub normalize: bool,
    /// Legacy `audio.gapless` (maps to mpv `gapless-audio`).
    pub gapless: bool,
    /// Legacy `audio.max_volume` (enum 100 / 125 / 150 / 200). M2-16 allows only
    /// 100, 150, 200 or 300 (see [`MAX_VOLUME_PERCENT_CHOICES`]); the legacy 125 is dropped.
    /// The 300 choice was approved by the owner on 2026-10-15.
    /// Maps to mpv `volume-max`.
    pub max_volume_percent: u32,
    /// Legacy `audio.exclusive` (osx and windows only).
    pub exclusive: bool,
    /// Legacy `audio.passthrough.*`.
    pub passthrough: Passthrough,
    /// Ten-band equalizer gains in dB, from the 31 Hz band to the 16 kHz band. Empty means flat
    /// (no filter); otherwise exactly ten values from -12 to 12 (M6-08).
    pub equalizer_gains_db: Vec<f32>,
    /// Even out loudness between titles with mpv's `loudnorm` filter (M6-09).
    pub loudness_normalization: bool,
    /// Loudness target for `loudness_normalization`, in LUFS. Range -30..=-10 (M6-09).
    pub loudness_target_lufs: i32,
    /// Reduce the gap between quiet and loud passages (mpv `acompressor`, M6-09).
    pub dynamic_range_compression: bool,
    /// Keep the pitch when the playback speed changes (mpv `audio-pitch-correction`, M6-09).
    pub pitch_correction: bool,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

/// Number of equalizer bands in `audio.equalizer_gains_db`.
pub const EQUALIZER_BANDS: usize = 10;

/// Largest equalizer gain, up or down, in dB.
pub const EQUALIZER_GAIN_LIMIT_DB: f32 = 12.0;

/// Loudness target range for `audio.loudness_target_lufs`, in LUFS.
pub const LOUDNESS_TARGET_LUFS_RANGE: std::ops::RangeInclusive<i32> = -30..=-10;

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            output: AudioOutput::Basic,
            channels: ChannelLayout::Stereo,
            device: "auto".to_owned(),
            normalize: true,
            gapless: true,
            max_volume_percent: 100,
            exclusive: false,
            passthrough: Passthrough::default(),
            equalizer_gains_db: Vec::new(),
            loudness_normalization: false,
            loudness_target_lufs: -16,
            dynamic_range_compression: false,
            pitch_correction: true,
            unknown: toml::Table::new(),
        }
    }
}

/// Legacy `audio.devicetype`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioOutput {
    Basic,
    Spdif,
    Hdmi,
}

/// Legacy `audio.channels`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelLayout {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "2.0")]
    Stereo,
    #[serde(rename = "5.1")]
    Surround51,
    #[serde(rename = "7.1")]
    Surround71,
}

/// Per-codec bitstream passthrough toggles (legacy `audio.passthrough.*`).
/// All default to off. Passthrough falls back to PCM when the device cannot accept the codec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Passthrough {
    pub ac3: bool,
    pub eac3: bool,
    pub dts: bool,
    pub dts_hd: bool,
    pub truehd: bool,
}

// ---------------------------------------------------------------------------
// Video, zoom and screenshot
// ---------------------------------------------------------------------------

/// Video output, decoding, transcode preferences, zoom and screenshots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoSettings {
    /// Hardware decode backend (mpv `hwdec`). `auto` lets the player choose, `off` decodes in
    /// software, and the named values pin one backend. Unknown names are refused on load.
    pub decode_mode: DecodeMode,
    /// Legacy `video.deinterlace`.
    pub deinterlace: bool,
    /// Legacy `video.refreshrate.auto_switch`. Not supported on every platform.
    pub refresh_rate_auto_switch: bool,
    /// Legacy `video.refreshrate.avoid_25hz_30hz`.
    pub refresh_rate_avoid_25_30_hz: bool,
    /// Legacy `video.hdr_preference`.
    pub hdr_preference: HdrPreference,
    /// Legacy `video.hdr_passthrough`. HDR output is M6; this is only the setting.
    pub hdr_passthrough: bool,
    /// How HDR video is mapped to an SDR display (M6-03).
    pub tone_mapping: ToneMapping,
    /// Legacy `video.aspect`.
    pub aspect: AspectMode,
    /// Legacy `video.allow_zoom`: Ctrl+wheel and pinch video zoom (0.5x to 4x).
    pub allow_zoom: bool,
    /// Transcode preferences (legacy `video.prefer_transcode_to_h265`,
    /// `video.force_transcode_*`, `video.always_force_transcode`, ...).
    pub transcode: TranscodePreferences,
    /// Screenshot output (legacy `video.screenshot.*`).
    pub screenshot: ScreenshotSettings,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            decode_mode: DecodeMode::Auto,
            deinterlace: false,
            refresh_rate_auto_switch: false,
            refresh_rate_avoid_25_30_hz: true,
            hdr_preference: HdrPreference::Auto,
            hdr_passthrough: false,
            tone_mapping: ToneMapping::Auto,
            aspect: AspectMode::Normal,
            allow_zoom: true,
            transcode: TranscodePreferences::default(),
            screenshot: ScreenshotSettings::default(),
            unknown: toml::Table::new(),
        }
    }
}

/// Hardware decode backend selection. `Auto` and `Off` are general modes; the other variants
/// name one platform backend. Spellings are lowercase, so `d3d11va` is written as `"d3d11va"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DecodeMode {
    Auto,
    Off,
    D3d11va,
    Nvdec,
    Vaapi,
    Videotoolbox,
    Vulkan,
}

/// Legacy `video.hdr_preference`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HdrPreference {
    Auto,
    Dovi,
    Hdr10,
}

/// The curve that squeezes HDR brightness into an SDR display's range (mpv `tone-mapping`).
/// `Auto` lets the player choose its current default (BT.2390 in recent libplacebo); it has no
/// effect on SDR video or on a display that shows HDR itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToneMapping {
    #[default]
    Auto,
    #[serde(rename = "bt-2390")]
    Bt2390,
    Mobius,
    Hable,
    Reinhard,
    Clip,
}

impl ToneMapping {
    /// Every curve, in display order.
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::Bt2390,
        Self::Mobius,
        Self::Hable,
        Self::Reinhard,
        Self::Clip,
    ];

    /// The value written to mpv's `tone-mapping` option.
    pub const fn mpv_value(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Bt2390 => "bt.2390",
            Self::Mobius => "mobius",
            Self::Hable => "hable",
            Self::Reinhard => "reinhard",
            Self::Clip => "clip",
        }
    }
}

/// Legacy `video.aspect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AspectMode {
    #[serde(rename = "custom")]
    Custom,
    #[serde(rename = "normal")]
    Normal,
    #[serde(rename = "zoom")]
    Zoom,
    #[serde(rename = "force_4_3")]
    Force4x3,
    #[serde(rename = "force_16_9")]
    Force16x9,
    #[serde(rename = "force_16_9_if_4_3")]
    Force16x9IfFourByThree,
    #[serde(rename = "stretch")]
    Stretch,
    #[serde(rename = "noscaling")]
    NoScaling,
}

impl AspectMode {
    /// The next mode in the quick playback cycle: Normal, 16:9, 4:3, Zoom, Stretch, then back to
    /// Normal. Modes outside that ring (Custom, the conditional 16:9, NoScaling) enter it at 16:9
    /// so a cycle always lands on a distinct, predictable picture shape.
    pub fn cycle(self) -> Self {
        match self {
            Self::Normal => Self::Force16x9,
            Self::Force16x9 => Self::Force4x3,
            Self::Force4x3 => Self::Zoom,
            Self::Zoom => Self::Stretch,
            Self::Stretch => Self::Normal,
            Self::Custom | Self::Force16x9IfFourByThree | Self::NoScaling => Self::Force16x9,
        }
    }

    /// Short English label for the player chrome, which is not localized.
    pub fn label(self) -> &'static str {
        match self {
            Self::Custom => "Custom",
            Self::Normal => "Normal",
            Self::Zoom => "Zoom",
            Self::Force4x3 => "4:3",
            Self::Force16x9 => "16:9",
            Self::Force16x9IfFourByThree => "16:9 if 4:3",
            Self::Stretch => "Stretch",
            Self::NoScaling => "No scaling",
        }
    }
}

/// Transcode preferences: which client-side conditions make the device profile
/// ask the server to transcode. Defaults follow the legacy defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranscodePreferences {
    pub prefer_h265: bool,
    pub allow_hevc: bool,
    pub force_hevc: bool,
    pub force_4k: bool,
    pub force_av1: bool,
    pub force_hdr: bool,
    pub force_hi10p: bool,
    pub force_dovi: bool,
    pub always_force: bool,
}

impl Default for TranscodePreferences {
    fn default() -> Self {
        Self {
            prefer_h265: false,
            allow_hevc: false,
            force_hevc: false,
            force_4k: false,
            force_av1: false,
            force_hdr: false,
            force_hi10p: false,
            force_dovi: true,
            always_force: false,
        }
    }
}

/// Screenshot output (legacy `video.screenshot.*`). The key itself is an input binding (`host:screenshot`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenshotSettings {
    /// Empty means the platform pictures folder chosen by the platform crate.
    pub directory: String,
    /// Legacy `screenshot.template`. `%n` is replaced by a counter.
    pub template: String,
    /// Legacy `screenshot.format`.
    pub format: ImageFormat,
}

impl Default for ScreenshotSettings {
    fn default() -> Self {
        Self {
            directory: String::new(),
            template: "jellyfin-shot%n".to_owned(),
            format: ImageFormat::Png,
        }
    }
}

/// Screenshot image format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    Png,
    Jpg,
    Webp,
}

// ---------------------------------------------------------------------------
// Subtitles
// ---------------------------------------------------------------------------

/// Subtitle rendering (legacy `subtitles.*`).
///
/// Colour and style fields are `Option` because the legacy UI uses an empty string
/// to mean "player default". `None` is omitted from the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SubtitleSettings {
    /// Legacy `subtitles.font`.
    pub font: String,
    /// Render subtitles in bold (`sub-bold`). Off by default.
    pub bold: bool,
    /// Legacy `subtitles.size`. -1 means player default.
    pub size: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_color: Option<String>,
    /// Legacy `subtitles.border_size`. -1 means player default.
    pub border_size: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_transparency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<String>,
    /// Legacy `subtitles.ass_style_override`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ass_style_override: Option<String>,
    /// Legacy `subtitles.ass_scale_border_and_shadow`.
    pub ass_scale_border_and_shadow: bool,
    /// Legacy `subtitles.secondary_pos`, in percent of screen height (enum 5 / 10 / 25 / 50).
    pub secondary_position_percent: u32,
    /// Legacy `subtitles.resync_on_start`.
    pub resync_on_start: bool,
    /// Burn the selected subtitle into a server transcode instead of rendering it in the player.
    /// Only applies when the source is transcoded.
    pub burn_in: bool,
    /// Per-item (movie or series) subtitle style overrides, so one show can keep its own style.
    /// Invalid entries are dropped and duplicates keep the last occurrence on load.
    pub title_styles: Vec<TitleSubtitleStyleSetting>,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

impl Default for SubtitleSettings {
    fn default() -> Self {
        Self {
            font: "sans-serif".to_owned(),
            bold: false,
            size: -1,
            color: None,
            border_color: None,
            border_size: -1,
            background_color: None,
            background_transparency: None,
            placement: None,
            ass_style_override: None,
            ass_scale_border_and_shadow: true,
            secondary_position_percent: 10,
            resync_on_start: true,
            burn_in: false,
            title_styles: Vec::new(),
            unknown: toml::Table::new(),
        }
    }
}

impl SubtitleSettings {
    /// Drop malformed per-item overrides, keep the last override per item, and cap the list to
    /// [`MAX_TITLE_STYLE_ENTRIES`]. Returns the number of entries removed, so a caller can count
    /// them without logging item IDs.
    pub fn normalize_title_styles(&mut self) -> usize {
        let original_len = self.title_styles.len();
        let styles = std::mem::take(&mut self.title_styles);
        let mut seen = BTreeSet::new();
        let mut kept = Vec::with_capacity(styles.len().min(MAX_TITLE_STYLE_ENTRIES));
        // Walk backwards so a later record wins; the reverse restores the file order.
        for style in styles.into_iter().rev() {
            if !valid_title_style_item_id(&style.item_id) || !seen.insert(style.item_id.clone()) {
                continue;
            }
            kept.push(style);
        }
        kept.reverse();
        kept.truncate(MAX_TITLE_STYLE_ENTRIES);
        let kept_len = kept.len();
        self.title_styles = kept;
        original_len.saturating_sub(kept_len)
    }
}

/// One per-item (movie or series) subtitle style override. Every style field is optional so an
/// override changes only what it needs. Unknown fields are preserved in `_unknown`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TitleSubtitleStyleSetting {
    /// Jellyfin item ID this override applies to. Unique within the settings file.
    pub item_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_size: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<String>,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

// ---------------------------------------------------------------------------
// Window
// ---------------------------------------------------------------------------

/// Window state and behaviour (legacy `main.fullscreen`, `main.alwaysOnTop`,
/// `main.minimizeOnDefocus`, and the hidden `state.geometry`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    pub fullscreen: bool,
    /// Also used for picture-in-picture (M2).
    pub always_on_top: bool,
    /// Legacy `main.minimizeOnDefocus` (Windows only).
    pub minimize_on_defocus: bool,
    /// Last known window placement. `None` on first run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geometry: Option<WindowGeometry>,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

/// Remembered window placement, including the monitor it was on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Monitor identifier as reported by the platform crate. Restores to the primary if absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitor: Option<String>,
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

/// Input device settings. Bindings themselves live in the keymap files owned by `kattri-input`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputSettings {
    /// Legacy `main.sdlEnabled`.
    pub sdl_gamepad_enabled: bool,
    /// Legacy `main.enableWebGamepad`.
    pub web_gamepad_enabled: bool,
    /// Register system-wide playback shortcuts. Off by default.
    pub global_shortcuts: bool,
    /// Legacy `main.enableInputRepeat`.
    pub key_repeat: bool,
    /// Optional user keymap file that overrides the bundled defaults.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keymap_path: Option<PathBuf>,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            sdl_gamepad_enabled: true,
            web_gamepad_enabled: true,
            global_shortcuts: false,
            key_repeat: true,
            keymap_path: None,
            unknown: toml::Table::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Plugins and updates
// ---------------------------------------------------------------------------

/// Plugin host switch (legacy `plugins.enabled`). Off by default; the runtime is M4.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginSettings {
    pub enabled: bool,
    /// Discord Rich Presence (M4-09). Off until the user turns it on, because it shows what
    /// is playing to other people.
    pub discord_presence: bool,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

/// Update checks (legacy `main.checkForUpdates`). The updater itself is M4.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettings {
    pub check_for_updates: bool,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check_for_updates: true,
            unknown: toml::Table::new(),
        }
    }
}

/// Longest accepted PIN record. A record from `kattri-parental` is about 150 bytes.
pub const MAX_PIN_RECORD_LEN: usize = 256;

/// Local crash reports (M4-21). Off by default. Nothing is uploaded either way.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagnosticsSettings {
    pub crash_reporting: bool,
    /// How much `kattri.log` records. Applied while the app runs. The `KATTRI_LOG` environment
    /// variable, when set to a level, takes precedence.
    pub log_level: LogDetail,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

/// Log detail choices offered in Settings. `Trace` and `Off` are left to `KATTRI_LOG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogDetail {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
}

/// Admin-lite read-only dashboard (M4-22). The dashboard is shown to admin accounts; the server
/// still decides who may read each call.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AdminSettings {
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

/// Parental controls (M4-20). The PIN is kept only as a salted Argon2id record, written by
/// `kattri-parental`. A plain PIN is never stored here.
#[derive(Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ParentalSettings {
    /// Empty when no PIN is set.
    pub pin_record: String,
    /// Highest server rating shown. `None` means no limit.
    pub max_rating: Option<u32>,
    #[serde(rename = "_unknown", skip_serializing_if = "toml::Table::is_empty")]
    pub unknown: toml::Table,
}

impl std::fmt::Debug for ParentalSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The record is a hash, but it is still credential material: keep it out of logs.
        f.debug_struct("ParentalSettings")
            .field(
                "pin_record",
                &if self.pin_record.is_empty() {
                    "<unset>"
                } else {
                    "<redacted>"
                },
            )
            .field("max_rating", &self.max_rating)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod aspect_tests {
    use super::AspectMode;

    #[test]
    fn the_quick_cycle_visits_each_shape_and_wraps() {
        let ring = [
            AspectMode::Normal,
            AspectMode::Force16x9,
            AspectMode::Force4x3,
            AspectMode::Zoom,
            AspectMode::Stretch,
        ];
        for (index, mode) in ring.iter().enumerate() {
            let next = ring[(index + 1) % ring.len()];
            assert_eq!(mode.cycle(), next, "{mode:?} should cycle to {next:?}");
        }
    }

    #[test]
    fn modes_outside_the_ring_enter_it_predictably() {
        for mode in [
            AspectMode::Custom,
            AspectMode::Force16x9IfFourByThree,
            AspectMode::NoScaling,
        ] {
            assert_eq!(mode.cycle(), AspectMode::Force16x9);
        }
    }

    #[test]
    fn every_mode_has_a_non_empty_label() {
        for mode in [
            AspectMode::Custom,
            AspectMode::Normal,
            AspectMode::Zoom,
            AspectMode::Force4x3,
            AspectMode::Force16x9,
            AspectMode::Force16x9IfFourByThree,
            AspectMode::Stretch,
            AspectMode::NoScaling,
        ] {
            assert!(!mode.label().is_empty(), "{mode:?} has no label");
        }
    }
}
