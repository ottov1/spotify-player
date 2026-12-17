//! Refresh token storage: a file only the user can read (mode 600) in the app data dir.
//!
//! Not the Keychain: unsigned dev builds get a new code identity on every rebuild,
//! so the Keychain re-prompts each time. Soloist's own key sits in a plain file too.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use crate::StoreError;

const REFRESH_TOKEN_FILE: &str = "refresh_token";
const TEMP_SUFFIX: &str = ".tmp";

/// Owner read/write only.
const PRIVATE_MODE: u32 = 0o600;

pub struct Secrets {
    path: PathBuf,
}

impl Secrets {
    /// `dir` is the app data dir, e.g. `~/Library/Application Support/spotify-player`.
    pub fn open(dir: &Path) -> Result<Self, StoreError> {
        fs::create_dir_all(dir)?;
        Ok(Self {
            path: dir.join(REFRESH_TOKEN_FILE),
        })
    }

    /// `None` when nothing is stored yet (first run).
    pub fn refresh_token(&self) -> Result<Option<String>, StoreError> {
        match fs::read_to_string(&self.path) {
            Ok(token) if !token.trim().is_empty() => Ok(Some(token.trim().to_string())),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Write-then-rename, so a crash never leaves half a token.
    pub fn set_refresh_token(&self, token: &str) -> Result<(), StoreError> {
        let mut temp_name = self.path.clone().into_os_string();
        temp_name.push(TEMP_SUFFIX);
        let temp = PathBuf::from(temp_name);

        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(PRIVATE_MODE)
            .open(&temp)?;
        file.write_all(token.as_bytes())?;
        file.sync_all()?;

        fs::rename(&temp, &self.path)?;
        Ok(())
    }

    pub fn clear(&self) -> Result<(), StoreError> {
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn stores_privately() {
        let dir = std::env::temp_dir().join(format!("store-secrets-{}", std::process::id()));
        let secrets = Secrets::open(&dir).unwrap();
        assert_eq!(secrets.refresh_token().unwrap(), None);

        secrets.set_refresh_token("abc").unwrap();
        assert_eq!(secrets.refresh_token().unwrap().as_deref(), Some("abc"));

        let mode = fs::metadata(dir.join(REFRESH_TOKEN_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, PRIVATE_MODE);

        secrets.clear().unwrap();
        assert_eq!(secrets.refresh_token().unwrap(), None);
        fs::remove_dir_all(&dir).unwrap();
    }
}
