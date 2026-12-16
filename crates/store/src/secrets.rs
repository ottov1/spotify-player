//! Refresh token storage in the OS keychain.

use keyring::Entry;

use crate::StoreError;

const SERVICE: &str = "spotify-player";
const REFRESH_TOKEN_KEY: &str = "web-api-refresh-token";

pub struct Secrets {
    entry: Entry,
}

impl Secrets {
    pub fn open() -> Result<Self, StoreError> {
        Ok(Self {
            entry: Entry::new(SERVICE, REFRESH_TOKEN_KEY)?,
        })
    }

    /// `None` when nothing is stored yet (first run).
    pub fn refresh_token(&self) -> Result<Option<String>, StoreError> {
        match self.entry.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn set_refresh_token(&self, token: &str) -> Result<(), StoreError> {
        Ok(self.entry.set_password(token)?)
    }

    pub fn clear(&self) -> Result<(), StoreError> {
        match self.entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
