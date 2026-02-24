use sysinfo::{ProcessRefreshKind, RefreshKind, System};

/// Returns true if Claude Code appears to be running.
///
/// Checks both the process name and full command line arguments, because
/// Claude Code runs as a Node.js process (name = "node") with "claude" in
/// its command-line arguments — checking name alone is insufficient.
pub fn is_claude_running() -> bool {
    let sys = System::new_with_specifics(
        RefreshKind::new()
            .with_processes(ProcessRefreshKind::new().with_cmd(sysinfo::UpdateKind::Always)),
    );

    sys.processes().values().any(|p| {
        let name = p.name().to_string_lossy().to_lowercase();
        if name.contains("claude") {
            return true;
        }
        // Check argv for "claude" — catches Node.js-wrapped Claude Code
        p.cmd()
            .iter()
            .any(|arg| arg.to_string_lossy().to_lowercase().contains("claude"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_claude_running_returns_bool() {
        // We can't control whether Claude is running in test environment,
        // but the function must not panic.
        let _ = is_claude_running();
    }
}
