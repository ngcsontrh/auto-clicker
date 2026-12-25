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
