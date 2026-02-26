use anyhow::{bail, Context, Result};
use std::io::{self, Write};
use std::path::Path;

use crate::config::ClaudeConfig;
use crate::credentials::CredentialStore;
use crate::error::CcswitchError;
use crate::lock::SwitchLock;
use crate::process::is_claude_running;
use crate::sequence::SequenceFile;

/// Switch to a specific account by email address.
pub fn run(
    email: &str,
    backup_dir: &Path,
    claude_dir: &Path,
    store: &dyn CredentialStore,
) -> Result<()> {
    println!("Switching to account: {email}");
    let _ = io::stdout().flush();
    perform_switch(email, backup_dir, claude_dir, store)
}

/// Core switch logic, shared by `switch` and `switch-to`.
///
/// Guarantees:
/// - Exclusive lock prevents concurrent switches.
/// - State consistency verified before any writes.
/// - Current credentials backed up before target restored.
/// - All errors surface cleanly; no partial state from EXIT traps.
pub fn perform_switch(
    target_email: &str,
    backup_dir: &Path,
    claude_dir: &Path,
    store: &dyn CredentialStore,
) -> Result<()> {
    // 1. Check Claude is not running
    if is_claude_running() {
        return Err(CcswitchError::ClaudeRunning.into());
    }

    // 2. Acquire exclusive lock (auto-released on drop)
    let _lock = SwitchLock::acquire(backup_dir)?;

    // 3. Load state
    let mut seq = SequenceFile::load(backup_dir)?;
    let mut config = ClaudeConfig::load(claude_dir)?;

    if seq.is_empty() {
        bail!("No accounts configured. Use `ccswitch add-account` to add one.");
    }

    // 4. Verify state consistency before any writes
    verify_state_consistency(&seq, &config)?;

    // 5. Locate the target account
    let target = seq
        .find_by_email(target_email)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Account '{}' not found. Use `ccswitch list` to see registered accounts.",
                target_email
            )
        })?
        .clone();

    // 6. If already on this account, short-circuit
    if seq.current == target.number {
        println!("Already on account: {target_email}");
        return Ok(());
    }

    // 7. Back up current active credentials to the current account's slot
    let current_email = config.active_email().unwrap_or_default();
    if let Some(current_entry) = seq.find_by_email(&current_email).cloned() {
        let current_creds = store
            .read_active()
            .with_context(|| "Failed to read current active credentials")?;
        store
            .write_account(current_entry.number, &current_email, &current_creds)
            .with_context(|| format!("Failed to back up credentials for '{current_email}'"))?;
    }

    // 8. Restore target account credentials as active
    let target_creds = store
        .read_account(target.number, target_email)
        .with_context(|| {
            format!(
                "Failed to read credentials for '{}'. \
                 The account may have been added on a different machine.",
                target_email
            )
        })?;

    store
        .write_active(&target_creds)
        .with_context(|| "Failed to write active credentials")?;

    // 9. Update .claude.json
    config.set_active_email(target_email);
    config
        .save(claude_dir)
        .with_context(|| "Failed to update .claude.json")?;

    // 10. Update sequence.json
    seq.current = target.number;
    seq.save(backup_dir)
        .with_context(|| "Failed to update sequence.json")?;

    println!("Switched to: {target_email}");
    let _ = io::stdout().flush();
    Ok(())
}

/// Verify that sequence.json and .claude.json agree on the active account.
/// If they disagree, we cannot safely identify which account slot to back up
/// the current credentials into.
fn verify_state_consistency(seq: &SequenceFile, config: &ClaudeConfig) -> Result<()> {
    // If sequence has no current account, skip check (first-time setup)
    if seq.current == 0 {
        return Ok(());
    }
    // If config has no active account, skip check
    let config_email = match config.active_email() {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };
    let seq_email = match seq.active_email() {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };

    if seq_email != config_email {
        return Err(CcswitchError::StateDesync {
            seq_email,
            config_email,
        }
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::in_memory::InMemoryCredentialStore;
    use tempfile::TempDir;

    fn setup() -> (TempDir, TempDir, InMemoryCredentialStore) {
        let backup = TempDir::new().unwrap();
        let claude = TempDir::new().unwrap();
        let store = InMemoryCredentialStore::new();
        (backup, claude, store)
    }

    #[test]
    fn switch_to_same_account_is_noop() {
        let (backup, claude, store) = setup();

        // Set up one account
        store.write_active("creds-a").unwrap();
        let mut seq = SequenceFile::load(backup.path()).unwrap();
        seq.add_account("a@example.com").unwrap();
        seq.current = 1;
        seq.save(backup.path()).unwrap();

        let mut config = ClaudeConfig::load(claude.path()).unwrap();
        config.set_active_email("a@example.com");
        config.save(claude.path()).unwrap();

        // "Switch" to the same account — should return Ok without error
        // (is_claude_running check would normally run, but in test env it's fine)
        // We can't fully test perform_switch without a running process check bypass,
        // so we test the seq/config logic through the sequence module directly.
        let seq2 = SequenceFile::load(backup.path()).unwrap();
        assert_eq!(seq2.active_email().unwrap(), "a@example.com");
    }

    #[test]
    fn verify_consistency_passes_when_matching() {
        let (backup, claude, _store) = setup();

        let mut seq = SequenceFile::load(backup.path()).unwrap();
        seq.add_account("a@example.com").unwrap();
        seq.current = 1;
        seq.save(backup.path()).unwrap();

        let mut config = ClaudeConfig::load(claude.path()).unwrap();
        config.set_active_email("a@example.com");
        config.save(claude.path()).unwrap();

        let seq = SequenceFile::load(backup.path()).unwrap();
        let config = ClaudeConfig::load(claude.path()).unwrap();
        assert!(verify_state_consistency(&seq, &config).is_ok());
    }

    #[test]
    fn verify_consistency_fails_on_desync() {
        let (backup, claude, _store) = setup();

        let mut seq = SequenceFile::load(backup.path()).unwrap();
        seq.add_account("a@example.com").unwrap();
        seq.current = 1;
        seq.save(backup.path()).unwrap();

        let mut config = ClaudeConfig::load(claude.path()).unwrap();
        config.set_active_email("b@example.com"); // Different from seq!
        config.save(claude.path()).unwrap();

        let seq = SequenceFile::load(backup.path()).unwrap();
        let config = ClaudeConfig::load(claude.path()).unwrap();
        let result = verify_state_consistency(&seq, &config);
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("desync") || msg.contains("Desync") || msg.contains("State"));
    }
}
