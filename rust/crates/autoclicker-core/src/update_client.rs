use std::str::FromStr;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::models::{ReleaseVersion, UpdateCheckResult, UpdateReleaseInfo};

pub const REPOSITORY_OWNER: &str = "ngcsontrh";
pub const REPOSITORY_NAME: &str = "auto-clicker";
pub const CHECKSUMS_ASSET_NAME: &str = "SHA256SUMS.txt";

#[derive(Debug, Deserialize)]
pub struct GitHubReleaseDto {
    pub tag_name: String,
    pub html_url: Option<String>,
    pub assets: Option<Vec<GitHubAssetDto>>,
}

#[derive(Debug, Deserialize)]
pub struct GitHubAssetDto {
    pub name: String,
    pub browser_download_url: String,
}

pub fn current_runtime_identifier() -> String {
    let os = if cfg!(windows) {
        "win"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "unknown"
    };

    let arch = if cfg!(target_arch = "x86_64") {
        "x64"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else if cfg!(target_arch = "x86") {
        "x86"
    } else {
        "unknown"
    };

    format!("{os}-{arch}")
}

pub fn parse_release_response(
    json: &str,
    current_version: ReleaseVersion,
    rid: &str,
) -> Result<UpdateCheckResult, String> {
    let dto: GitHubReleaseDto =
        serde_json::from_str(json).map_err(|e| format!("Invalid GitHub release JSON: {e}"))?;
    let latest_version = ReleaseVersion::from_str(&dto.tag_name)?;
    let release_url = dto.html_url.unwrap_or_else(|| {
        format!("https://github.com/{REPOSITORY_OWNER}/{REPOSITORY_NAME}/releases/latest")
    });

    let expected_zip = format!("-{rid}.zip");
    let expected_targz = format!("-{rid}.tar.gz");
    let mut package_url = None;
    let mut package_name = None;
    let mut checksums_url = None;

    if let Some(assets) = dto.assets {
        for asset in assets {
            if package_url.is_none()
                && (asset.name.ends_with(&expected_zip) || asset.name.ends_with(&expected_targz))
            {
                package_url = Some(asset.browser_download_url);
                package_name = Some(asset.name);
            } else if checksums_url.is_none()
                && asset.name.eq_ignore_ascii_case(CHECKSUMS_ASSET_NAME)
            {
                checksums_url = Some(asset.browser_download_url);
            }
        }
    }

    Ok(UpdateCheckResult {
        current_version,
        latest_release: UpdateReleaseInfo {
            tag_name: dto.tag_name,
            version: latest_version,
            release_url,
            package_download_url: package_url,
            checksums_download_url: checksums_url,
            package_asset_name: package_name,
        },
    })
}

pub fn find_checksum_for_asset(checksums_content: &str, asset_name: &str) -> Option<String> {
    for line in checksums_content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file_part) = parts.next() else {
            continue;
        };
        let normalized = file_part.trim_start_matches('*');
        if normalized.eq_ignore_ascii_case(asset_name) && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    let digest = Sha256::digest(bytes);
    let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    actual.eq_ignore_ascii_case(expected_hex.trim())
}

pub const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/ngcsontrh/auto-clicker/releases/latest";

pub fn updater_executable_name() -> &'static str {
    if cfg!(windows) {
        "autoclicker-updater.exe"
    } else {
        "autoclicker-updater"
    }
}

pub fn desktop_executable_name() -> &'static str {
    if cfg!(windows) {
        "autoclicker-desktop.exe"
    } else {
        "autoclicker-desktop"
    }
}

/// Checks GitHub Releases API for the latest version matching the current platform RID.
pub fn fetch_latest_release(current_version: ReleaseVersion) -> Result<UpdateCheckResult, String> {
    let user_agent = format!("AutoClicker/{current_version}");
    let body = ureq::get(LATEST_RELEASE_API_URL)
        .header("User-Agent", &user_agent)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Network error: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Failed to read response: {e}"))?;

    parse_release_response(&body, current_version, &current_runtime_identifier())
}

/// Downloads the release package into a temp directory and verifies its SHA-256 when checksums exist.
pub fn download_and_verify_update(
    release: &UpdateReleaseInfo,
    current_version: ReleaseVersion,
) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let package_url = release
        .package_download_url
        .as_deref()
        .ok_or_else(|| "Release does not include a package for this platform.".to_string())?;
    let asset_name = release
        .package_asset_name
        .as_deref()
        .ok_or_else(|| "Release asset name is missing.".to_string())?;

    let user_agent = format!("AutoClicker/{current_version}");
    let bytes = ureq::get(package_url)
        .header("User-Agent", &user_agent)
        .call()
        .map_err(|e| format!("Download failed: {e}"))?
        .body_mut()
        .read_to_vec()
        .map_err(|e| format!("Failed to read downloaded package: {e}"))?;

    if let Some(checksums_url) = release.checksums_download_url.as_deref() {
        let checksums = ureq::get(checksums_url)
            .header("User-Agent", &user_agent)
            .call()
            .map_err(|e| format!("Failed to fetch SHA256SUMS.txt: {e}"))?
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("Failed to read SHA256SUMS.txt: {e}"))?;
        if let Some(expected) = find_checksum_for_asset(&checksums, asset_name) {
            if !verify_sha256(&bytes, &expected) {
                return Err("SHA-256 checksum mismatch for downloaded package.".to_string());
            }
        }
    }

    let staging_dir = std::env::temp_dir().join(format!(
        "autoclicker-update-{}-{}",
        release.version,
        std::process::id()
    ));
    std::fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Failed to create staging directory: {e}"))?;
    let package_path = staging_dir.join(asset_name);
    std::fs::write(&package_path, &bytes)
        .map_err(|e| format!("Failed to save downloaded package: {e}"))?;

    Ok((package_path, staging_dir))
}

/// Spawns the standalone updater binary next to the running executable.
pub fn launch_updater(
    package_path: &std::path::Path,
    cleanup_dir: &std::path::Path,
) -> Result<(), String> {
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Could not resolve current executable path: {e}"))?;
    let target_dir = current_exe
        .parent()
        .ok_or_else(|| "Current executable has no parent directory.".to_string())?;
    let updater_path = target_dir.join(updater_executable_name());
    if !updater_path.exists() {
        return Err(format!(
            "Updater binary not found next to app: {}",
            updater_path.display()
        ));
    }

    let exe_name = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_else(|| desktop_executable_name());

    std::process::Command::new(&updater_path)
        .arg("--pid")
        .arg(std::process::id().to_string())
        .arg("--zip")
        .arg(package_path)
        .arg("--target")
        .arg(target_dir)
        .arg("--exe")
        .arg(exe_name)
        .arg("--cleanup")
        .arg(cleanup_dir)
        .spawn()
        .map_err(|e| format!("Failed to launch updater: {e}"))?;

    Ok(())
}
