//! Fetches the official Soloist build from Spotify's CDN and stores its API key.
//!
//! Builds expire 90 days after their build date (exit code 10), so a fresh
//! download is the update path. Spotify forbids redistributing the binary:
//! each machine downloads its own.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

use tokio::{io::AsyncWriteExt, process::Command};

use crate::EngineError;

const CDN_URL: &str = "https://soloist-builds.spotifycdn.com";

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const ARCHIVE: Option<&str> = Some("soloist_release_osx_arm64.tar.gz");
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const ARCHIVE: Option<&str> = Some("soloist_release_arm64.tar.gz");
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const ARCHIVE: Option<&str> = Some("soloist_release_x86_64.tar.gz");
#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(
        target_os = "linux",
        any(target_arch = "aarch64", target_arch = "x86_64")
    )
)))]
const ARCHIVE: Option<&str> = None;

pub(crate) const BINARY: &str = "soloist";

/// Where `setup-api-key` stores the key (observed in Soloist 2.0).
const API_KEY_FILE: &str = "credentials/api_key";

pub(crate) fn binary_path(bin_dir: &Path) -> PathBuf {
    bin_dir.join(BINARY)
}

/// Downloads and unpacks the latest build into `bin_dir`, replacing any old one.
pub(crate) async fn install(bin_dir: &Path) -> Result<PathBuf, EngineError> {
    let archive_name = ARCHIVE.ok_or(EngineError::Unsupported)?;
    std::fs::create_dir_all(bin_dir)?;

    log::info!("downloading {archive_name}");
    let url = format!("{CDN_URL}/{archive_name}");
    let bytes = reqwest::get(&url)
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    let archive = bin_dir.join(archive_name);
    std::fs::write(&archive, &bytes)?;

    // The old binary is read-only: remove it so tar can write the new one.
    let binary = binary_path(bin_dir);
    if binary.exists() {
        std::fs::remove_file(&binary)?;
    }

    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(bin_dir)
        .arg(BINARY)
        .status()
        .await?;
    std::fs::remove_file(&archive)?;

    if !status.success() {
        return Err(EngineError::Install(format!("tar exited with {status}")));
    }
    Ok(binary)
}

pub(crate) fn has_api_key(data_dir: &Path) -> bool {
    data_dir.join(API_KEY_FILE).exists()
}

/// `soloist setup-api-key` reads the key from stdin, keeping it out of `ps` output.
pub(crate) async fn save_api_key(
    binary: &Path,
    data_dir: &Path,
    key: &str,
) -> Result<(), EngineError> {
    let mut child = Command::new(binary)
        .arg("setup-api-key")
        .arg("--data-dir")
        .arg(data_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let mut stdin = child.stdin.take().expect("stdin is piped");
    stdin.write_all(key.trim().as_bytes()).await?;
    stdin.write_all(b"\n").await?;
    drop(stdin);

    let output = child.wait_with_output().await?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(EngineError::Install(format!(
            "saving API key failed: {}",
            stderr.trim()
        )));
    }
    Ok(())
}
