use thiserror::Error;

#[derive(Debug, Error)]
pub enum CcswitchError {
    #[error("State desync: sequence.json says '{seq_email}' but .claude.json says '{config_email}'. Run `ccswitch repair` to reconcile.")]
    StateDesync {
        seq_email: String,
        config_email: String,
    },

    #[error("Claude is currently running. Please close Claude Code before switching accounts.")]
    ClaudeRunning,

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}
