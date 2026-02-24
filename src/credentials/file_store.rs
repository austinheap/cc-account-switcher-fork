/// File-based credential store used in integration tests.
/// Stores credentials as plain files inside the backup directory.
/// NEVER use in production — no encryption.
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use super::CredentialStore;
use crate::config::atomic_write;

pub struct FileCredentialStore {
    base: PathBuf,
}

impl FileCredentialStore {
    pub fn new(base: &Path) -> Self {
        Self {
            base: base.to_path_buf(),
        }
    }

    fn active_path(&self) -> PathBuf {
        self.base.join("creds").join("active")
    }

    fn account_path(&self, num: u32, email: &str) -> PathBuf {
        // Sanitize email for use in filename
        let safe_email = email.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        self.base
            .join("creds")
            .join(format!("account-{num}-{safe_email}"))
    }

    fn ensure_creds_dir(&self) -> Result<()> {
        let dir = self.base.join("creds");
        fs::create_dir_all(&dir).with_context(|| format!("Failed to create {}", dir.display()))
    }
}

impl CredentialStore for FileCredentialStore {
    fn read_active(&self) -> Result<String> {
        let path = self.active_path();
        fs::read_to_string(&path)
            .with_context(|| format!("Failed to read active credentials from {}", path.display()))
    }

    fn write_active(&self, creds: &str) -> Result<()> {
        self.ensure_creds_dir()?;
        atomic_write(&self.active_path(), creds)
    }

    fn read_account(&self, num: u32, email: &str) -> Result<String> {
        let path = self.account_path(num, email);
        fs::read_to_string(&path).with_context(|| {
            format!(
                "Failed to read credentials for account {num} ({email}) from {}",
                path.display()
            )
        })
    }

    fn write_account(&self, num: u32, email: &str, creds: &str) -> Result<()> {
        self.ensure_creds_dir()?;
        atomic_write(&self.account_path(num, email), creds)
    }

    fn delete_account(&self, num: u32, email: &str) -> Result<()> {
        let path = self.account_path(num, email);
        if path.exists() {
            fs::remove_file(&path).with_context(|| {
                format!(
                    "Failed to delete credentials for account {num} ({email}) at {}",
                    path.display()
                )
            })?;
        }
        Ok(())
    }
}
