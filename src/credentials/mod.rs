use anyhow::Result;
use std::path::Path;

mod file_store;
mod keyring_store;

pub use file_store::FileCredentialStore;
pub use keyring_store::KeyringCredentialStore;

/// Abstraction over credential storage backends.
/// macOS: Keychain; Windows: Credential Manager; Linux: Secret Service; Tests: files.
pub trait CredentialStore: Send + Sync {
    /// Read the currently active Claude Code credentials.
    fn read_active(&self) -> Result<String>;

    /// Write the currently active Claude Code credentials.
    fn write_active(&self, creds: &str) -> Result<()>;

    /// Read a backup credential for a named account slot.
    fn read_account(&self, num: u32, email: &str) -> Result<String>;

    /// Write a backup credential for a named account slot.
    fn write_account(&self, num: u32, email: &str, creds: &str) -> Result<()>;

    /// Delete the backup credential for a named account slot.
    fn delete_account(&self, num: u32, email: &str) -> Result<()>;
}

/// Build the appropriate CredentialStore based on CCSWITCH_CREDENTIAL_BACKEND.
pub fn build_store(backup_dir: &Path) -> Box<dyn CredentialStore> {
    let backend = crate::env_paths::credential_backend();
    match backend.as_str() {
        "file" => Box::new(FileCredentialStore::new(backup_dir)),
        _ => Box::new(KeyringCredentialStore::new()),
    }
}

/// In-memory store for unit tests. Never calls keyring or touches the filesystem.
#[cfg(test)]
pub mod in_memory {
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    #[derive(Default, Clone)]
    pub struct InMemoryCredentialStore {
        data: Arc<Mutex<HashMap<String, String>>>,
    }

    impl InMemoryCredentialStore {
        pub fn new() -> Self {
            Self::default()
        }

        fn active_key() -> String {
            "active".to_string()
        }

        fn account_key(num: u32, email: &str) -> String {
            format!("account-{num}-{email}")
        }
    }

    impl CredentialStore for InMemoryCredentialStore {
        fn read_active(&self) -> Result<String> {
            let map = self.data.lock().unwrap();
            map.get(&Self::active_key())
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("No active credentials stored"))
        }

        fn write_active(&self, creds: &str) -> Result<()> {
            let mut map = self.data.lock().unwrap();
            map.insert(Self::active_key(), creds.to_string());
            Ok(())
        }

        fn read_account(&self, num: u32, email: &str) -> Result<String> {
            let map = self.data.lock().unwrap();
            map.get(&Self::account_key(num, email))
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("No credentials for account {num} ({email})"))
        }

        fn write_account(&self, num: u32, email: &str, creds: &str) -> Result<()> {
            let mut map = self.data.lock().unwrap();
            map.insert(Self::account_key(num, email), creds.to_string());
            Ok(())
        }

        fn delete_account(&self, num: u32, email: &str) -> Result<()> {
            let mut map = self.data.lock().unwrap();
            map.remove(&Self::account_key(num, email));
            Ok(())
        }
    }
}
