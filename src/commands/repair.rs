use anyhow::Result;
use std::path::Path;

use crate::config::ClaudeConfig;
use crate::sequence::SequenceFile;

/// Check for and attempt to repair state desync between sequence.json and .claude.json.
pub fn run(backup_dir: &Path, claude_dir: &Path) -> Result<()> {
    let seq = SequenceFile::load(backup_dir)?;
    let config = ClaudeConfig::load(claude_dir)?;

    let seq_email = seq.active_email();
    let config_email = config.active_email();

    match (seq_email, config_email) {
        (Ok(seq_e), Ok(cfg_e)) if seq_e == cfg_e => {
            println!("State is consistent: active account is '{seq_e}'");
            Ok(())
        }
        (Ok(seq_e), Ok(cfg_e)) => {
            eprintln!("State desync detected:");
            eprintln!("  sequence.json says: '{seq_e}'");
            eprintln!("  .claude.json says:  '{cfg_e}'");
            eprintln!();
            eprintln!(
                "To repair, switch to the account you want to be active:\n  ccswitch switch-to <email>"
            );
            std::process::exit(1);
        }
        (Err(e), _) => {
            eprintln!("sequence.json error: {e}");
            std::process::exit(1);
        }
        (_, Err(e)) => {
            eprintln!(".claude.json error: {e}");
            std::process::exit(1);
        }
    }
}
