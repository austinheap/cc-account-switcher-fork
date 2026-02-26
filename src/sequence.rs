use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::atomic_write;

/// Represents ~/.claude-switch-backup/sequence.json
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequenceFile {
    /// The account number currently active (1-based)
    pub current: u32,

    /// Ordered list of registered accounts
    pub accounts: Vec<AccountEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AccountEntry {
    /// Account number (1-based, stable identifier)
    pub number: u32,

    /// Email address for this account
    pub email: String,
}

impl SequenceFile {
    pub fn load(backup_dir: &Path) -> Result<Self> {
        let path = sequence_path(backup_dir);
        if !path.exists() {
            return Ok(Self {
                current: 0,
                accounts: Vec::new(),
            });
        }
        let data = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        let seq: Self = serde_json::from_str(&data)
            .with_context(|| format!("Failed to parse {}", path.display()))?;
        Ok(seq)
    }

    pub fn save(&self, backup_dir: &Path) -> Result<()> {
        let path = sequence_path(backup_dir);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        atomic_write(&path, &serde_json::to_string_pretty(self)?)
    }

    /// Returns the email of the currently active account.
    pub fn active_email(&self) -> Result<String> {
        if self.current == 0 {
            anyhow::bail!("No active account in sequence.json");
        }
        self.accounts
            .iter()
            .find(|a| a.number == self.current)
            .map(|a| a.email.clone())
            .with_context(|| {
                format!(
                    "Active account #{} not found in sequence.json accounts list",
                    self.current
                )
            })
    }

    /// Returns the next account number in rotation (wraps around).
    /// Returns None if there are 0 or 1 accounts.
    pub fn next_account(&self) -> Option<&AccountEntry> {
        if self.accounts.len() <= 1 {
            return None;
        }
        let current_idx = self
            .accounts
            .iter()
            .position(|a| a.number == self.current)
            .unwrap_or(0);
        let next_idx = (current_idx + 1) % self.accounts.len();
        self.accounts.get(next_idx)
    }

    /// Returns the next unused account number.
    pub fn next_number(&self) -> u32 {
        self.accounts.iter().map(|a| a.number).max().unwrap_or(0) + 1
    }

    /// Adds an account. Returns an error if the email is already registered.
    pub fn add_account(&mut self, email: &str) -> Result<u32> {
        if self.accounts.iter().any(|a| a.email == email) {
            anyhow::bail!("Account '{}' is already registered", email);
        }
        let number = self.next_number();
        self.accounts.push(AccountEntry {
            number,
            email: email.to_string(),
        });
        Ok(number)
    }

    /// Removes an account by email. Returns its number.
    pub fn remove_account(&mut self, email: &str) -> Result<u32> {
        let pos = self
            .accounts
            .iter()
            .position(|a| a.email == email)
            .with_context(|| format!("Account '{}' not found", email))?;
        let number = self.accounts[pos].number;
        self.accounts.remove(pos);
        // If we removed the current account, reset current
        if self.current == number {
            self.current = self.accounts.first().map(|a| a.number).unwrap_or(0);
        }
        Ok(number)
    }

    /// Find an account entry by email.
    pub fn find_by_email(&self, email: &str) -> Option<&AccountEntry> {
        self.accounts.iter().find(|a| a.email == email)
    }

    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }
}

pub fn sequence_path(backup_dir: &Path) -> PathBuf {
    backup_dir.join("sequence.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn make_seq() -> SequenceFile {
        SequenceFile {
            current: 0,
            accounts: Vec::new(),
        }
    }

    #[test]
    fn add_and_find() {
        let mut seq = make_seq();
        let num = seq.add_account("a@example.com").unwrap();
        assert_eq!(num, 1);
        assert!(seq.find_by_email("a@example.com").is_some());
    }

    #[test]
    fn add_duplicate_fails() {
        let mut seq = make_seq();
        seq.add_account("a@example.com").unwrap();
        assert!(seq.add_account("a@example.com").is_err());
    }

    #[test]
    fn next_account_wraps() {
        let mut seq = make_seq();
        seq.add_account("a@example.com").unwrap();
        seq.add_account("b@example.com").unwrap();
        seq.current = 1;

        let next = seq.next_account().unwrap();
        assert_eq!(next.email, "b@example.com");

        seq.current = 2;
        let next = seq.next_account().unwrap();
        assert_eq!(next.email, "a@example.com");
    }

    #[test]
    fn remove_current_resets() {
        let mut seq = make_seq();
        seq.add_account("a@example.com").unwrap();
        seq.add_account("b@example.com").unwrap();
        seq.current = 1;

        seq.remove_account("a@example.com").unwrap();
        assert_eq!(seq.current, 2); // reset to first remaining
    }

    #[test]
    fn roundtrip_sequence() {
        let dir = TempDir::new().unwrap();
        let mut seq = make_seq();
        seq.add_account("a@example.com").unwrap();
        seq.current = 1;
        seq.save(dir.path()).unwrap();

        let loaded = SequenceFile::load(dir.path()).unwrap();
        assert_eq!(loaded.current, 1);
        assert_eq!(loaded.active_email().unwrap(), "a@example.com");
    }
}
