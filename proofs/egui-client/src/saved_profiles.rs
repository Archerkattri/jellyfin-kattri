//! Non-secret per-user profile metadata (username, server URL, and chosen avatar preset or
//! local photo path) for the Netflix-style profile switcher. Never stores passwords or tokens.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const PROFILES_FILE_NAME: &str = "user_profiles.json";
const MAX_SAVED_PROFILES: usize = 16;

/// Avatar choice for a saved user profile.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub(crate) enum ProfileAvatar {
    Preset(u8),
    CustomPath(String),
}

impl Default for ProfileAvatar {
    fn default() -> Self {
        Self::Preset(0)
    }
}

/// Non-secret saved user entry for a server.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedUserProfile {
    pub(crate) server_url: String,
    pub(crate) username: String,
    #[serde(default)]
    pub(crate) avatar: ProfileAvatar,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredProfiles {
    #[serde(default)]
    profiles: Vec<SavedUserProfile>,
    #[serde(default)]
    auto_resume_server: Option<String>,
    #[serde(default)]
    auto_resume_user: Option<String>,
}

/// Default per-user config path for `user_profiles.json`.
pub(crate) fn default_profiles_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "Jellyfin", "Kattri")
        .map(|dirs| dirs.config_dir().join(PROFILES_FILE_NAME))
}

fn normalize_server_url(url: &str) -> String {
    url.trim().trim_end_matches('/').to_ascii_lowercase()
}

pub(crate) struct SavedProfiles {
    path: Option<PathBuf>,
    profiles: Vec<SavedUserProfile>,
    auto_resume_server: Option<String>,
    auto_resume_user: Option<String>,
}

impl SavedProfiles {
    pub(crate) fn open(path: Option<PathBuf>) -> Self {
        let stored = match path.as_deref() {
            None => StoredProfiles::default(),
            Some(file) => match fs::read_to_string(file) {
                Ok(text) => match serde_json::from_str::<StoredProfiles>(&text) {
                    Ok(stored) => stored,
                    Err(error) => {
                        tracing::warn!(%error, "saved user profiles are invalid; preserving the file");
                        return Self::open(None);
                    }
                },
                Err(error) if error.kind() == ErrorKind::NotFound => StoredProfiles::default(),
                Err(error) => {
                    tracing::warn!(%error, "saved user profiles could not be read");
                    StoredProfiles::default()
                }
            },
        };
        Self {
            path,
            profiles: stored.profiles,
            auto_resume_server: stored.auto_resume_server,
            auto_resume_user: stored.auto_resume_user,
        }
    }

    pub(crate) fn auto_resume_for(&self, server_url: &str) -> Option<&str> {
        let target = normalize_server_url(server_url);
        let saved_server = self.auto_resume_server.as_deref()?;
        if normalize_server_url(saved_server) == target {
            self.auto_resume_user.as_deref().filter(|u| !u.is_empty())
        } else {
            None
        }
    }

    pub(crate) fn clear_auto_resume(&mut self) {
        if self.auto_resume_user.is_some() || self.auto_resume_server.is_some() {
            self.auto_resume_server = None;
            self.auto_resume_user = None;
            self.save();
        }
    }

    pub(crate) fn for_server(&self, server_url: &str) -> Vec<&SavedUserProfile> {
        let target = normalize_server_url(server_url);
        self.profiles
            .iter()
            .filter(|entry| normalize_server_url(&entry.server_url) == target)
            .collect()
    }

    pub(crate) fn avatar_for(&self, server_url: &str, username: &str) -> ProfileAvatar {
        let target_url = normalize_server_url(server_url);
        let target_user = username.trim();
        self.profiles
            .iter()
            .find(|entry| {
                normalize_server_url(&entry.server_url) == target_url
                    && entry.username.eq_ignore_ascii_case(target_user)
            })
            .map(|entry| entry.avatar.clone())
            .unwrap_or_else(|| ProfileAvatar::Preset(default_preset_for_name(target_user)))
    }

    pub(crate) fn remember(&mut self, server_url: &str, username: &str) {
        let url = server_url.trim().trim_end_matches('/').to_owned();
        let user = username.trim().to_owned();
        if url.is_empty() || user.is_empty() {
            return;
        }
        let target_url = normalize_server_url(&url);
        if let Some(existing) = self.profiles.iter_mut().find(|entry| {
            normalize_server_url(&entry.server_url) == target_url
                && entry.username.eq_ignore_ascii_case(&user)
        }) {
            existing.username = user.clone();
        } else {
            if self.profiles.len() >= MAX_SAVED_PROFILES {
                self.profiles.remove(0);
            }
            let avatar = ProfileAvatar::Preset(default_preset_for_name(&user));
            self.profiles.push(SavedUserProfile {
                server_url: url.clone(),
                username: user.clone(),
                avatar,
            });
        }
        self.auto_resume_server = Some(url);
        self.auto_resume_user = Some(user);
        self.save();
    }

    pub(crate) fn set_avatar(&mut self, server_url: &str, username: &str, avatar: ProfileAvatar) {
        let url = server_url.trim().trim_end_matches('/').to_owned();
        let user = username.trim().to_owned();
        if url.is_empty() || user.is_empty() {
            return;
        }
        let target_url = normalize_server_url(&url);
        if let Some(existing) = self.profiles.iter_mut().find(|entry| {
            normalize_server_url(&entry.server_url) == target_url
                && entry.username.eq_ignore_ascii_case(&user)
        }) {
            existing.avatar = avatar;
        } else {
            if self.profiles.len() >= MAX_SAVED_PROFILES {
                self.profiles.remove(0);
            }
            self.profiles.push(SavedUserProfile {
                server_url: url,
                username: user,
                avatar,
            });
        }
        self.save();
    }

    #[cfg(test)]
    pub(crate) fn remove(&mut self, server_url: &str, username: &str) {
        let target_url = normalize_server_url(server_url);
        let target_user = username.trim();
        let before = self.profiles.len();
        self.profiles.retain(|entry| {
            !(normalize_server_url(&entry.server_url) == target_url
                && entry.username.eq_ignore_ascii_case(target_user))
        });
        if self.profiles.len() != before {
            self.save();
        }
    }

    fn save(&self) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        if let Some(parent) = path.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            tracing::warn!(%error, "could not create profiles folder");
            return;
        }
        let stored = StoredProfiles {
            profiles: self.profiles.clone(),
            auto_resume_server: self.auto_resume_server.clone(),
            auto_resume_user: self.auto_resume_user.clone(),
        };
        match serde_json::to_string_pretty(&stored) {
            Ok(json) => {
                if let Err(error) = kattri_settings::profile::write_atomic(path, json.as_bytes()) {
                    tracing::warn!(%error, "could not write user_profiles.json");
                }
            }
            Err(error) => tracing::warn!(%error, "could not serialize user profiles"),
        }
    }
}

fn default_preset_for_name(username: &str) -> u8 {
    let sum = username
        .bytes()
        .fold(0u32, |acc, b| acc.wrapping_add(u32::from(b)));
    (sum % 8) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_updates_avatars_per_server_without_secrets() {
        let mut store = SavedProfiles::open(None);
        store.remember("http://10.50.0.10:8096/", "krishi");
        store.remember("http://10.50.0.10:8096", "alex");
        assert_eq!(store.for_server("http://10.50.0.10:8096").len(), 2);

        store.set_avatar("http://10.50.0.10:8096", "krishi", ProfileAvatar::Preset(3));
        assert_eq!(
            store.avatar_for("http://10.50.0.10:8096/", "KRISHI"),
            ProfileAvatar::Preset(3)
        );
        store.remove("http://10.50.0.10:8096", "alex");
        assert_eq!(store.for_server("http://10.50.0.10:8096").len(), 1);
    }
}
