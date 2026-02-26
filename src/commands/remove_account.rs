use anyhow::{bail, Result};
use std::io::{self, Write};
use std::path::Path;

use crate::credentials::CredentialStore;
use crate::sequence::SequenceFile;

pub fn run(
    email: &str,
    backup_dir: &Path,
    _claude_dir: &Path,
    store: &dyn CredentialStore,
) -> Result<()> {
    let mut seq = SequenceFile::load(backup_dir)?;

    // Find the account
    let entry = seq
        .find_by_email(email)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Account '{}' not found. Use `ccswitch list` to see registered accounts.",
                email
            )
        })?
        .clone();

    if seq.accounts.len() == 1 {
        bail!(
            "Cannot remove the only registered account. \
             Add another account first with `ccswitch add-account`."
        );
    }

    let number = entry.number;

    // Remove from sequence
    seq.remove_account(email)?;
    seq.save(backup_dir)?;

    // Delete stored credentials
    if let Err(e) = store.delete_account(number, email) {
        eprintln!("Warning: Failed to delete credentials for {email}: {e}");
    }

    println!("Removed account [{}] {}", number, email);
    let _ = io::stdout().flush();
    Ok(())
}
