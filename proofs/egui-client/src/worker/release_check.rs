//! GitHub Releases lookup and self-update download/launch.
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

pub(crate) const API_URL: &str = "https://api.github.com/repos/Archerkattri/jetfin/releases/latest";
pub(crate) const RELEASE_PAGE_URL: &str = "https://github.com/Archerkattri/jetfin/releases";
const RELEASE_DOWNLOAD_PREFIX: &str = "https://github.com/Archerkattri/jetfin/releases/download/";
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
        sha256_url: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReleaseInstallError {
    InvalidUrl,
    Network,
    HttpStatus,
    TooLarge,
    ChecksumMismatch,
    Io,
    LaunchFailed,
}

impl ReleaseInstallError {
    pub(crate) fn message(&self) -> &'static str {
        match self {
            Self::InvalidUrl => "The release download address was rejected.",
            Self::Network => "Could not download the update from GitHub.",
            Self::HttpStatus => "GitHub returned an error while downloading the update.",
            Self::TooLarge => "The downloaded update exceeded the size limit.",
            Self::ChecksumMismatch => "The downloaded update failed SHA-256 verification.",
            Self::Io => "Could not save the downloaded update to disk.",
            Self::LaunchFailed => "Could not start the downloaded installer.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReleaseInstallOutcome {
    pub(crate) version: String,
    pub(crate) should_exit: bool,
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
) -> (Option<String>, Option<String>) {
    let suffixes: &[&str] = match (os, arch) {
        ("windows", "x86_64") => &["-x64.msi", "-universal.msi", "-x64-portable.zip"],
        ("windows", "aarch64") => &["-arm64.msi", "-universal.msi", "-arm64-portable.zip"],
        ("macos", _) => &["-macos-universal.dmg", ".pkg"],
        ("linux", "x86_64") => &["-linux-x64.AppImage", ".deb", ".rpm", ".flatpak"],
        _ => return (None, None),
    };
    for suffix in suffixes {
        if let Some(asset) = assets.iter().find(|asset| {
            !asset.name.ends_with(".sha256")
                && asset.name.ends_with(suffix)
                && asset
                    .browser_download_url
                    .starts_with(RELEASE_DOWNLOAD_PREFIX)
        }) {
            let sha_name = format!("{}.sha256", asset.name);
            let sha_url = assets
                .iter()
                .find(|candidate| {
                    candidate.name == sha_name
                        && candidate
                            .browser_download_url
                            .starts_with(RELEASE_DOWNLOAD_PREFIX)
                })
                .map(|candidate| candidate.browser_download_url.clone());
            return (Some(asset.browser_download_url.clone()), sha_url);
        }
    }
    (None, None)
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
        let (download_url, sha256_url) = select_platform_asset_url(
            &release.assets,
            std::env::consts::OS,
            std::env::consts::ARCH,
        );
        Ok(ReleaseCheckResult::Newer {
            latest_version,
            download_url,
            sha256_url,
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

const MAX_SHA256_SIDECAR_BYTES: usize = 4 * 1024;
const MAX_INSTALLER_BYTES: usize = 256 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);

fn build_download_client() -> Result<reqwest::Client, ReleaseInstallError> {
    let redirect = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            attempt.error("too many redirects")
        } else if attempt.url().scheme() == "https" {
            attempt.follow()
        } else {
            attempt.error("non-https redirect refused")
        }
    });
    reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .redirect(redirect)
        .user_agent(concat!("Jetfin/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| ReleaseInstallError::Network)
}

fn sanitize_asset_filename(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let segment = parsed.path_segments()?.next_back()?;
    let clean: String = segment
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if clean.is_empty() || clean.starts_with('.') || clean.contains("..") {
        None
    } else {
        Some(clean)
    }
}

fn parse_sha256_digest(text: &str) -> Option<[u8; 32]> {
    let token = text.split_whitespace().next()?;
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (idx, chunk) in token.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let pair = std::str::from_utf8(chunk).ok()?;
        out[idx] = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(out)
}

async fn fetch_expected_sha256(
    client: &reqwest::Client,
    sha256_url: &str,
) -> Result<[u8; 32], ReleaseInstallError> {
    if !sha256_url.starts_with(RELEASE_DOWNLOAD_PREFIX) {
        return Err(ReleaseInstallError::InvalidUrl);
    }
    let mut response = client
        .get(sha256_url)
        .send()
        .await
        .map_err(|_| ReleaseInstallError::Network)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(ReleaseInstallError::HttpStatus);
    }
    let mut body = Vec::with_capacity(128);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| ReleaseInstallError::Network)?
    {
        if body.len().saturating_add(chunk.len()) > MAX_SHA256_SIDECAR_BYTES {
            return Err(ReleaseInstallError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    let text = std::str::from_utf8(&body).map_err(|_| ReleaseInstallError::ChecksumMismatch)?;
    parse_sha256_digest(text).ok_or(ReleaseInstallError::ChecksumMismatch)
}

pub(crate) async fn download_and_launch_release(
    version: &str,
    download_url: &str,
    sha256_url: Option<&str>,
) -> Result<ReleaseInstallOutcome, ReleaseInstallError> {
    if !download_url.starts_with(RELEASE_DOWNLOAD_PREFIX) {
        return Err(ReleaseInstallError::InvalidUrl);
    }
    let filename = sanitize_asset_filename(download_url).ok_or(ReleaseInstallError::InvalidUrl)?;
    let client = build_download_client()?;
    let expected_sha256 = match sha256_url {
        Some(url) => Some(fetch_expected_sha256(&client, url).await?),
        None => None,
    };
    let mut response = client
        .get(download_url)
        .send()
        .await
        .map_err(|_| ReleaseInstallError::Network)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(ReleaseInstallError::HttpStatus);
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_INSTALLER_BYTES as u64)
    {
        return Err(ReleaseInstallError::TooLarge);
    }
    let dest_dir = std::env::temp_dir().join("jetfin-updates");
    tokio::fs::create_dir_all(&dest_dir)
        .await
        .map_err(|_| ReleaseInstallError::Io)?;
    let dest_path = dest_dir.join(&filename);
    let partial_path = dest_dir.join(format!("{filename}.part"));
    let mut file = tokio::fs::File::create(&partial_path)
        .await
        .map_err(|_| ReleaseInstallError::Io)?;
    let mut hasher = Sha256::new();
    let mut total: usize = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| ReleaseInstallError::Network)?
    {
        total = total
            .checked_add(chunk.len())
            .ok_or(ReleaseInstallError::TooLarge)?;
        if total > MAX_INSTALLER_BYTES {
            drop(file);
            let _ = tokio::fs::remove_file(&partial_path).await;
            return Err(ReleaseInstallError::TooLarge);
        }
        hasher.update(&chunk);
        if tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
            .await
            .is_err()
        {
            drop(file);
            let _ = tokio::fs::remove_file(&partial_path).await;
            return Err(ReleaseInstallError::Io);
        }
    }
    if tokio::io::AsyncWriteExt::flush(&mut file).await.is_err() {
        drop(file);
        let _ = tokio::fs::remove_file(&partial_path).await;
        return Err(ReleaseInstallError::Io);
    }
    drop(file);
    let digest: [u8; 32] = hasher.finalize().into();
    if let Some(expected) = expected_sha256
        && digest != expected
    {
        let _ = tokio::fs::remove_file(&partial_path).await;
        return Err(ReleaseInstallError::ChecksumMismatch);
    }
    if tokio::fs::rename(&partial_path, &dest_path).await.is_err() {
        let _ = tokio::fs::remove_file(&partial_path).await;
        return Err(ReleaseInstallError::Io);
    }
    let should_exit = launch_downloaded_installer(&dest_path)?;
    Ok(ReleaseInstallOutcome {
        version: version.to_owned(),
        should_exit,
    })
}

fn launch_downloaded_installer(path: &Path) -> Result<bool, ReleaseInstallError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    #[cfg(target_os = "windows")]
    {
        if ext == "msi" {
            std::process::Command::new("msiexec.exe")
                .args(["/i"])
                .arg(path)
                .arg("/passive")
                .spawn()
                .map_err(|_| ReleaseInstallError::LaunchFailed)?;
            return Ok(true);
        }
        std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map_err(|_| ReleaseInstallError::LaunchFailed)?;
        Ok(false)
    }
    #[cfg(target_os = "macos")]
    {
        if ext == "dmg"
            && let Ok(exe) = std::env::current_exe()
            && let Some(app_bundle) = exe
                .parent()
                .and_then(|p| p.parent())
                .and_then(|p| p.parent())
                .filter(|p| p.extension().is_some_and(|e| e == "app"))
        {
            let pid = std::process::id().to_string();
            let script = r#"
pid="$1"
dmg="$2"
dest_app="$3"
while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
mnt=$(mktemp -d /tmp/jetfin-dmg.XXXXXX)
cleanup() {
  hdiutil detach "$mnt" >/dev/null 2>&1 || true
  rm -rf "$mnt"
}
trap cleanup EXIT
if hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$dmg" >/dev/null 2>&1; then
  src_app=$(find "$mnt" -maxdepth 2 -name "*.app" | head -n 1)
  if [ -n "$src_app" ]; then
    rm -rf "$dest_app"
    ditto "$src_app" "$dest_app"
    rm -f "$dmg"
    open -a "$dest_app"
  fi
fi
"#;
            std::process::Command::new("sh")
                .args(["-c", script, "jetfin-update"])
                .arg(pid)
                .arg(path)
                .arg(app_bundle)
                .spawn()
                .map_err(|_| ReleaseInstallError::LaunchFailed)?;
            return Ok(true);
        }
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|_| ReleaseInstallError::LaunchFailed)?;
        Ok(false)
    }
    #[cfg(target_os = "linux")]
    {
        if ext == "appimage"
            && let Some(appimage_target) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty())
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(path)
                .map_err(|_| ReleaseInstallError::Io)?
                .permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(path, perms).map_err(|_| ReleaseInstallError::Io)?;
            let target = std::path::PathBuf::from(appimage_target);
            if std::fs::rename(path, &target).is_err() {
                std::fs::copy(path, &target).map_err(|_| ReleaseInstallError::Io)?;
                let _ = std::fs::remove_file(path);
            }
            std::process::Command::new(&target)
                .spawn()
                .map_err(|_| ReleaseInstallError::LaunchFailed)?;
            return Ok(true);
        }
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|_| ReleaseInstallError::LaunchFailed)?;
        Ok(false)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = (path, ext);
        Err(ReleaseInstallError::LaunchFailed)
    }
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
                sha256_url: None,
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
            (
                Some(format!(
                    "{RELEASE_DOWNLOAD_PREFIX}v1.0.7/JellyfinKattri-1.0.7-x64.msi"
                )),
                Some(format!(
                    "{RELEASE_DOWNLOAD_PREFIX}v1.0.7/JellyfinKattri-1.0.7-x64.msi.sha256"
                )),
            )
        );
        assert_eq!(
            select_platform_asset_url(&assets, "macos", "aarch64"),
            (
                Some(format!(
                    "{RELEASE_DOWNLOAD_PREFIX}v1.0.7/kattri-1.0.7-macos-universal.dmg"
                )),
                None,
            )
        );
        assert_eq!(
            select_platform_asset_url(&assets, "linux", "x86_64"),
            (None, None)
        );
    }

    #[test]
    fn parses_sha256_sidecar_and_sanitizes_filename() {
        let digest = parse_sha256_digest(
            "7186d6a674363ce2e90f130d28cba2bc484544fffec1a1e9f408725673e2bdd2  JellyfinKattri-1.0.8-x64.msi\n",
        )
        .expect("valid sha256");
        assert_eq!(digest[0], 0x71);
        assert_eq!(digest[31], 0xd2);
        assert_eq!(parse_sha256_digest("not-hex"), None);
        assert_eq!(
            sanitize_asset_filename(
                "https://github.com/Archerkattri/jetfin/releases/download/v1.0.8/JellyfinKattri-1.0.8-x64.msi"
            ).as_deref(),
            Some("JellyfinKattri-1.0.8-x64.msi")
        );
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
