use anyhow::{bail, Context, Result};
use std::io::{self, Write};
use std::path::Path;

use crate::commands::switch_to;
use crate::sequence::SequenceFile;

/// Switch to the next account in the rotation.
pub fn run(
    backup_dir: &Path,
    claude_dir: &Path,
    store: &dyn crate::credentials::CredentialStore,
) -> Result<()> {
    let seq = SequenceFile::load(backup_dir)?;

    if seq.is_empty() {
        bail!("No accounts configured. Use `ccswitch add-account` to add one.");
    }

    if seq.accounts.len() == 1 {
        bail!("Only one account is configured. Add more with `ccswitch add-account`.");
    }

    let next = seq
        .next_account()
        .with_context(|| "Failed to determine next account in rotation")?;

    let target_email = next.email.clone();
    println!("Switching to next account: {target_email}");
    let _ = io::stdout().flush();

    switch_to::perform_switch(&target_email, backup_dir, claude_dir, store)
}
