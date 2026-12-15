//! Private storage locations used by the native client.

use std::path::{Path, PathBuf};

pub struct AppDirs {
    config: PathBuf,
    config_local: PathBuf,
    data_local: PathBuf,
    cache: PathBuf,
}

#[cfg(target_os = "android")]
static ANDROID_FILES: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Installs the private application directory obtained from NativeActivity.
#[cfg(target_os = "android")]
pub fn initialize_android(files: PathBuf) {
    let _ = ANDROID_FILES.set(files);
}

impl AppDirs {
    pub fn get() -> Option<Self> {
        #[cfg(target_os = "android")]
        {
            let files = ANDROID_FILES.get()?;
            Some(Self {
                config: files.join("config"),
                config_local: files.join("config"),
                data_local: files.join("data"),
                cache: files.join("cache"),
            })
        }
        #[cfg(not(target_os = "android"))]
        {
            #[cfg(debug_assertions)]
            if let Some(root) = std::env::var_os("KATTRI_DEBUG_APP_DIR").map(PathBuf::from) {
                return Some(Self {
                    config: root.join("config"),
                    config_local: root.join("config_local"),
                    data_local: root.join("data_local"),
                    cache: root.join("cache"),
                });
            }
            let dirs = directories::ProjectDirs::from("org", "Jellyfin", "Kattri")?;
            Some(Self {
                config: dirs.config_dir().into(),
                config_local: dirs.config_local_dir().into(),
                data_local: dirs.data_local_dir().into(),
                cache: dirs.cache_dir().into(),
            })
        }
    }

    pub fn config_dir(&self) -> &Path {
        &self.config
    }

    pub fn config_local_dir(&self) -> &Path {
        &self.config_local
    }

    pub fn data_local_dir(&self) -> &Path {
        &self.data_local
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache
    }
}
