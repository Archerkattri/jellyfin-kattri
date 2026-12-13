//! Manual, informational GitHub Releases lookup; this is deliberately separate from updater.
use std::time::Duration;

use serde::Deserialize;

pub(crate) const API_URL: &str =
    "https://api.github.com/repos/Archerkattri/jellyfin-kattri/releases/latest";
pub(crate) const RELEASE_PAGE_URL: &str =
    "https://github.com/Archerkattri/jellyfin-kattri/releases";
const RELEASE_DOWNLOAD_PREFIX: &str =
    "https://github.com/Archerkattri/jellyfin-kattri/releases/download/";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
pub(crate) const MAX_RESPONSE_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReleaseCheckError {
    Network,
    HttpStatus,
    TooLarge,
    InvalidResponse,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReleaseCheckResult {
    Current {
        latest_version: String,
    },
    Newer {
        latest_version: String,
        download_url: Option<String>,
    },
}

#[derive(Deserialize)]
struct GithubReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    html_url: String,
    #[serde(default)]
    assets: Vec<GithubReleaseAsset>,
}

fn select_platform_asset_url(
    assets: &[GithubReleaseAsset],
    os: &str,
    arch: &str,
) -> Option<String> {
    let suffixes: &[&str] = match (os, arch) {
        ("windows", "x86_64") => &["-x64.msi", "-universal.msi", "-x64-portable.zip"],
        ("windows", "aarch64") => &["-arm64.msi", "-universal.msi", "-arm64-portable.zip"],
        ("macos", _) => &["-macos-universal.dmg", ".pkg"],
        ("linux", "x86_64") => &["-linux-x64.AppImage", ".deb", ".rpm", ".flatpak"],
        _ => return None,
    };
    for suffix in suffixes {
        if let Some(asset) = assets.iter().find(|asset| {
            !asset.name.ends_with(".sha256")
                && asset.name.ends_with(suffix)
                && asset
                    .browser_download_url
                    .starts_with(RELEASE_DOWNLOAD_PREFIX)
        }) {
            return Some(asset.browser_download_url.clone());
        }
    }
    None
}

pub(crate) fn parse_latest_release(
    bytes: &[u8],
    current_version: &str,
) -> Result<ReleaseCheckResult, ReleaseCheckError> {
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(ReleaseCheckError::TooLarge);
    }
    let release: GithubRelease =
        serde_json::from_slice(bytes).map_err(|_| ReleaseCheckError::InvalidResponse)?;
    if release.draft
        || release.prerelease
        || release.html_url != RELEASE_PAGE_URL
            && release.html_url != format!("{RELEASE_PAGE_URL}/tag/{}", release.tag_name)
    {
        return Err(ReleaseCheckError::InvalidResponse);
    }
    let Some(version) = release.tag_name.strip_prefix('v') else {
        return Err(ReleaseCheckError::InvalidResponse);
    };
    let parsed = semver::Version::parse(version).map_err(|_| ReleaseCheckError::InvalidResponse)?;
    if !parsed.pre.is_empty() {
        return Err(ReleaseCheckError::InvalidResponse);
    }
    let current =
        semver::Version::parse(current_version).map_err(|_| ReleaseCheckError::InvalidResponse)?;
    let latest_version = parsed.to_string();
    if parsed > current {
        let download_url = select_platform_asset_url(
            &release.assets,
            std::env::consts::OS,
            std::env::consts::ARCH,
        );
        Ok(ReleaseCheckResult::Newer {
            latest_version,
            download_url,
        })
    } else {
        Ok(ReleaseCheckResult::Current { latest_version })
    }
}

pub(crate) async fn fetch_latest(
    current_version: &str,
) -> Result<ReleaseCheckResult, ReleaseCheckError> {
    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("Kattri/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| ReleaseCheckError::Network)?;
    let response = client
        .get(API_URL)
        .send()
        .await
        .map_err(|_| ReleaseCheckError::Network)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(ReleaseCheckError::HttpStatus);
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(ReleaseCheckError::TooLarge);
    }
    let mut response = response;
    let mut body = Vec::with_capacity(4096);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| ReleaseCheckError::Network)?
    {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(ReleaseCheckError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    parse_latest_release(&body, current_version)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(tag: &str, draft: bool, prerelease: bool, url: &str) -> Vec<u8> {
        serde_json::json!({"tag_name":tag,"draft":draft,"prerelease":prerelease,"html_url":url})
            .to_string()
            .into_bytes()
    }

    #[test]
    fn detects_current_and_newer_release() {
        assert_eq!(
            parse_latest_release(&response("v1.0.1", false, false, RELEASE_PAGE_URL), "1.0.1"),
            Ok(ReleaseCheckResult::Current {
                latest_version: "1.0.1".into()
            })
        );
        assert_eq!(
            parse_latest_release(&response("v1.0.1", false, false, RELEASE_PAGE_URL), "1.0.0"),
            Ok(ReleaseCheckResult::Newer {
                latest_version: "1.0.1".into(),
                download_url: None,
            })
        );
    }

    #[test]
    fn selects_matching_platform_asset_and_rejects_foreign_urls() {
        let assets = vec![
            GithubReleaseAsset {
                name: "JellyfinKattri-1.0.7-x64.msi.sha256".into(),
                browser_download_url: format!(
                    "{RELEASE_DOWNLOAD_PREFIX}v1.0.7/JellyfinKattri-1.0.7-x64.msi.sha256"
                ),
            },
            GithubReleaseAsset {
                name: "JellyfinKattri-1.0.7-x64.msi".into(),
                browser_download_url: format!(
                    "{RELEASE_DOWNLOAD_PREFIX}v1.0.7/JellyfinKattri-1.0.7-x64.msi"
                ),
            },
            GithubReleaseAsset {
                name: "kattri-1.0.7-macos-universal.dmg".into(),
                browser_download_url: format!(
                    "{RELEASE_DOWNLOAD_PREFIX}v1.0.7/kattri-1.0.7-macos-universal.dmg"
                ),
            },
            GithubReleaseAsset {
                name: "kattri-1.0.7-linux-x64.AppImage".into(),
                browser_download_url: "https://evil.example/kattri.AppImage".into(),
            },
        ];
        assert_eq!(
            select_platform_asset_url(&assets, "windows", "x86_64"),
            Some(format!(
                "{RELEASE_DOWNLOAD_PREFIX}v1.0.7/JellyfinKattri-1.0.7-x64.msi"
            ))
        );
        assert_eq!(
            select_platform_asset_url(&assets, "macos", "aarch64"),
            Some(format!(
                "{RELEASE_DOWNLOAD_PREFIX}v1.0.7/kattri-1.0.7-macos-universal.dmg"
            ))
        );
        assert_eq!(select_platform_asset_url(&assets, "linux", "x86_64"), None);
    }

    #[test]
    fn rejects_oversized_invalid_tag_repository_url_draft_and_prerelease() {
        assert_eq!(
            parse_latest_release(&vec![b' '; MAX_RESPONSE_BYTES + 1], "1.0.0"),
            Err(ReleaseCheckError::TooLarge)
        );
        assert_eq!(
            parse_latest_release(b"not json", "1.0.0"),
            Err(ReleaseCheckError::InvalidResponse)
        );
        for bytes in [
            response("1.0.1", false, false, RELEASE_PAGE_URL),
            response("v1.0.1-rc.1", false, false, RELEASE_PAGE_URL),
            response("v1.0.1", true, false, RELEASE_PAGE_URL),
            response("v1.0.1", false, true, RELEASE_PAGE_URL),
            response(
                "v1.0.1",
                false,
                false,
                "https://github.com/other/repo/releases",
            ),
        ] {
            assert_eq!(
                parse_latest_release(&bytes, "1.0.0"),
                Err(ReleaseCheckError::InvalidResponse)
            );
        }
    }
}
