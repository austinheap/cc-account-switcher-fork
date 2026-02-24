use anyhow::{bail, Context, Result};
use std::io::{self, Write};
use std::path::Path;

use crate::config::ClaudeConfig;
use crate::credentials::CredentialStore;
use crate::sequence::SequenceFile;

pub fn run(
    email: Option<String>,
    backup_dir: &Path,
    claude_dir: &Path,
    store: &dyn CredentialStore,
) -> Result<()> {
    // Determine email — use provided arg or read from active .claude.json
    let email = match email {
        Some(e) => e,
        None => {
            let config = ClaudeConfig::load(claude_dir)?;
            config.active_email().with_context(|| {
                "Could not determine account email. \
                 Pass --email <address> or ensure .claude.json has an active account."
            })?
        }
    };

    if email.is_empty() {
        bail!("Email address cannot be empty");
    }

    // Validate minimal email format
    if !email.contains('@') {
        bail!("'{}' does not look like a valid email address", email);
    }

    let mut seq = SequenceFile::load(backup_dir)?;

    // Check for duplicate
    if seq.find_by_email(&email).is_some() {
        bail!(
            "Account '{}' is already registered. Use `ccswitch list` to see all accounts.",
            email
        );
    }

    // Read current active credentials
    let creds = store
        .read_active()
        .with_context(|| "Failed to read active Claude Code credentials")?;

    // Register in sequence
    let number = seq.add_account(&email)?;

    // Save credentials for this account slot
    store
        .write_account(number, &email, &creds)
        .with_context(|| format!("Failed to save credentials for {email}"))?;

    // If this is the first account, make it current
    if seq.accounts.len() == 1 {
        seq.current = number;
    }

    seq.save(backup_dir)?;

    println!("Added account [{}] {}", number, email);
    if seq.accounts.len() == 1 {
        println!("This is now the active account.");
    }

    // Flush stdout so tests capture output
    let _ = io::stdout().flush();
    Ok(())
}
