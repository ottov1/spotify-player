//! Fetches the official Soloist build from Spotify's CDN and stores its API key.
//!
//! Builds expire 90 days after their build date (exit code 10), so a fresh
//! download is the update path. Spotify forbids redistributing the binary:
//! each machine downloads its own.

use std::{
    fs::File,
    path::{Path, PathBuf},
    process::Stdio,
};

use flate2::read::GzDecoder;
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

pub(crate) fn supported() -> bool {
    ARCHIVE.is_some()
}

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

    // The old binary is read-only: remove it so the new one can be written.
    let binary = binary_path(bin_dir);
    if binary.exists() {
        std::fs::remove_file(&binary)?;
    }

    // Decompressing is blocking work: keep it off the async threads.
    let (from, to) = (archive.clone(), binary.clone());
    let extracted = tokio::task::spawn_blocking(move || extract_binary(&from, &to))
        .await
        .map_err(|e| EngineError::Install(format!("extract task: {e}")))?;
    std::fs::remove_file(&archive)?;

    extracted?;
    Ok(binary)
}

/// Unpacks only the `soloist` entry of a `.tar.gz` to `to`, keeping its executable mode.
fn extract_binary(archive: &Path, to: &Path) -> Result<(), EngineError> {
    let mut tar = tar::Archive::new(GzDecoder::new(File::open(archive)?));

    for entry in tar.entries()? {
        let mut entry = entry?;
        if entry.path()?.as_os_str() != BINARY {
            continue;
        }

        entry.unpack(to)?;
        return Ok(());
    }

    Err(EngineError::Install(format!(
        "{BINARY} missing from archive"
    )))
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

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use flate2::{Compression, write::GzEncoder};

    use super::*;

    const EXECUTABLE: u32 = 0o755;

    /// A release-shaped archive: the binary plus files we must skip.
    fn write_archive(path: &Path) {
        let gz = GzEncoder::new(File::create(path).unwrap(), Compression::fast());
        let mut tar = tar::Builder::new(gz);

        for (name, mode) in [("CHANGELOG.md", 0o644), (BINARY, EXECUTABLE)] {
            let data = format!("contents of {name}");
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(mode);
            header.set_cksum();
            tar.append_data(&mut header, name, data.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn extracts_only_the_binary() {
        let dir = std::env::temp_dir().join(format!("engine-install-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (archive, binary) = (dir.join("release.tar.gz"), dir.join(BINARY));
        write_archive(&archive);

        extract_binary(&archive, &binary).unwrap();

        assert_eq!(
            std::fs::read_to_string(&binary).unwrap(),
            "contents of soloist"
        );
        let mode = std::fs::metadata(&binary).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, EXECUTABLE);
        assert!(!dir.join("CHANGELOG.md").exists());

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
