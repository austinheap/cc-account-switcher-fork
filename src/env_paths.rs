/// Centralized path resolution. All paths can be overridden via environment
/// variables, which integration tests use to avoid touching the real user home.
use std::path::PathBuf;

/// Returns the directory used instead of ~/.claude
/// Override with CCSWITCH_CLAUDE_DIR env var.
pub fn claude_dir() -> PathBuf {
    if let Ok(val) = std::env::var("CCSWITCH_CLAUDE_DIR") {
        return PathBuf::from(val);
    }
    dirs::home_dir()
        .expect("Cannot determine home directory")
        .join(".claude")
}

/// Returns the directory used instead of ~/.claude-switch-backup
/// Override with CCSWITCH_HOME env var.
pub fn backup_dir() -> PathBuf {
    if let Ok(val) = std::env::var("CCSWITCH_HOME") {
        return PathBuf::from(val);
    }
    dirs::home_dir()
        .expect("Cannot determine home directory")
        .join(".claude-switch-backup")
}

/// Returns the credential backend to use.
/// Override with CCSWITCH_CREDENTIAL_BACKEND=file for tests.
/// Valid values: "keyring" (default), "file"
pub fn credential_backend() -> String {
    std::env::var("CCSWITCH_CREDENTIAL_BACKEND").unwrap_or_else(|_| "keyring".to_string())
}
