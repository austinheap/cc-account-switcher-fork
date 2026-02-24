use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

/// Represents ~/.claude/.claude.json
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaudeConfig {
    /// The OAuth account email currently active
    #[serde(rename = "oauthAccount", default)]
    pub oauth_account: Option<OAuthAccount>,

    /// Preserve all other fields we don't care about
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthAccount {
    #[serde(rename = "emailAddress", default)]
    pub email_address: String,

    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl ClaudeConfig {
    pub fn load(claude_dir: &Path) -> Result<Self> {
        let path = config_path(claude_dir);
        if !path.exists() {
            return Ok(Self {
                oauth_account: None,
                extra: serde_json::Map::new(),
            });
        }
        let data = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        let config: Self = serde_json::from_str(&data)
            .with_context(|| format!("Failed to parse {}", path.display()))?;
        Ok(config)
    }

    pub fn save(&self, claude_dir: &Path) -> Result<()> {
        let path = config_path(claude_dir);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        atomic_write(&path, &serde_json::to_string_pretty(self)?)
    }

    /// Returns the active account email, or an error if not set.
    pub fn active_email(&self) -> Result<String> {
        self.oauth_account
            .as_ref()
            .map(|a| a.email_address.clone())
            .filter(|e| !e.is_empty())
            .with_context(|| "No active OAuth account in .claude.json")
    }

    /// Update the active email in the config.
    pub fn set_active_email(&mut self, email: &str) {
        match &mut self.oauth_account {
            Some(acct) => acct.email_address = email.to_string(),
            None => {
                self.oauth_account = Some(OAuthAccount {
                    email_address: email.to_string(),
                    extra: serde_json::Map::new(),
                })
            }
        }
    }
}

pub fn config_path(claude_dir: &Path) -> PathBuf {
    claude_dir.join(".claude.json")
}

/// Write data atomically using a temp file + rename.
pub fn atomic_write(path: &Path, data: &str) -> Result<()> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;

    let mut tmp = NamedTempFile::new_in(parent)?;
    use std::io::Write;
    tmp.write_all(data.as_bytes())?;
    tmp.flush()?;
    tmp.persist(path)
        .map_err(|e| e.error)
        .with_context(|| format!("Failed to persist to {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn roundtrip_config() {
        let dir = TempDir::new().unwrap();
        let claude_dir = dir.path();

        let mut config = ClaudeConfig {
            oauth_account: None,
            extra: serde_json::Map::new(),
        };
        config.set_active_email("test@example.com");
        config.save(claude_dir).unwrap();

        let loaded = ClaudeConfig::load(claude_dir).unwrap();
        assert_eq!(loaded.active_email().unwrap(), "test@example.com");
    }

    #[test]
    fn load_missing_returns_empty() {
        let dir = TempDir::new().unwrap();
        let config = ClaudeConfig::load(dir.path()).unwrap();
        assert!(config.active_email().is_err());
    }
}
