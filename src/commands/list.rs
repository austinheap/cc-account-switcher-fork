use anyhow::Result;
use std::path::Path;

use crate::sequence::SequenceFile;

pub fn run(backup_dir: &Path, _claude_dir: &Path) -> Result<()> {
    let seq = SequenceFile::load(backup_dir)?;

    if seq.is_empty() {
        println!("No accounts configured.");
        println!("Use `ccswitch add-account` to add your first account.");
        return Ok(());
    }

    let active = seq.active_email().ok();

    println!("Configured accounts:");
    for account in &seq.accounts {
        let marker = if Some(&account.email) == active.as_ref() {
            "* "
        } else {
            "  "
        };
        println!("{}[{}] {}", marker, account.number, account.email);
    }

    if let Some(email) = active {
        println!("\nCurrently active: {email}");
    }

    Ok(())
}
