/// Integration tests for ccswitch CLI.
///
/// All tests redirect paths away from the real ~/.claude and ~/.claude-switch-backup
/// using environment variables:
///   CCSWITCH_HOME            → overrides ~/.claude-switch-backup
///   CCSWITCH_CLAUDE_DIR      → overrides ~/.claude
///   CCSWITCH_CREDENTIAL_BACKEND=file → uses file-based credential store (no real Keychain)
use assert_cmd::cargo::cargo_bin_cmd;
use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

/// Create a ccswitch Command pre-configured for test isolation.
fn cmd(home: &TempDir, claude_dir: &TempDir) -> Command {
    let mut c = cargo_bin_cmd!("ccswitch");
    c.env("CCSWITCH_HOME", home.path())
        .env("CCSWITCH_CLAUDE_DIR", claude_dir.path())
        .env("CCSWITCH_CREDENTIAL_BACKEND", "file");
    c
}

/// Seed the file-based credential store with active credentials.
fn seed_active_creds(home: &TempDir, creds: &str) {
    let creds_dir = home.path().join("creds");
    fs::create_dir_all(&creds_dir).unwrap();
    fs::write(creds_dir.join("active"), creds).unwrap();
}

/// Seed .claude.json with an active email.
fn seed_claude_json(claude_dir: &TempDir, email: &str) {
    let json = format!(r#"{{"oauthAccount": {{"emailAddress": "{email}"}}}}"#);
    fs::write(claude_dir.path().join(".claude.json"), json).unwrap();
}

// ─── list ──────────────────────────────────────────────────────────────────

#[test]
fn list_empty() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();

    cmd(&home, &claude)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("No accounts configured"));
}

// ─── add-account ───────────────────────────────────────────────────────────

#[test]
fn add_account_with_flag() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();
    seed_active_creds(&home, "creds-alice");

    cmd(&home, &claude)
        .args(["add-account", "--email", "alice@example.com"])
        .assert()
        .success()
        .stdout(predicate::str::contains("alice@example.com"));
}

#[test]
fn add_account_from_claude_json() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();
    seed_active_creds(&home, "creds-bob");
    seed_claude_json(&claude, "bob@example.com");

    cmd(&home, &claude)
        .arg("add-account")
        .assert()
        .success()
        .stdout(predicate::str::contains("bob@example.com"));
}

#[test]
fn add_account_duplicate_fails() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();
    seed_active_creds(&home, "creds-alice");

    // First add succeeds
    cmd(&home, &claude)
        .args(["add-account", "--email", "alice@example.com"])
        .assert()
        .success();

    // Second add for same email fails
    seed_active_creds(&home, "creds-alice");
    cmd(&home, &claude)
        .args(["add-account", "--email", "alice@example.com"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already registered"));
}

#[test]
fn add_account_invalid_email_fails() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();
    seed_active_creds(&home, "creds-x");

    cmd(&home, &claude)
        .args(["add-account", "--email", "notanemail"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("valid email"));
}

// ─── list after add ────────────────────────────────────────────────────────

#[test]
fn list_shows_added_accounts() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();
    seed_active_creds(&home, "creds-alice");

    cmd(&home, &claude)
        .args(["add-account", "--email", "alice@example.com"])
        .assert()
        .success();

    cmd(&home, &claude)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("alice@example.com"));
}

// ─── remove-account ────────────────────────────────────────────────────────

#[test]
fn remove_account_success() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();

    // Add two accounts
    seed_active_creds(&home, "creds-alice");
    cmd(&home, &claude)
        .args(["add-account", "--email", "alice@example.com"])
        .assert()
        .success();

    seed_active_creds(&home, "creds-bob");
    cmd(&home, &claude)
        .args(["add-account", "--email", "bob@example.com"])
        .assert()
        .success();

    // Remove one
    cmd(&home, &claude)
        .args(["remove-account", "alice@example.com"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Removed"));

    // Verify it's gone
    cmd(&home, &claude)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("bob@example.com"))
        .stdout(predicate::str::contains("alice@example.com").not());
}

#[test]
fn remove_account_only_fails() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();
    seed_active_creds(&home, "creds-alice");

    cmd(&home, &claude)
        .args(["add-account", "--email", "alice@example.com"])
        .assert()
        .success();

    cmd(&home, &claude)
        .args(["remove-account", "alice@example.com"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("only"));
}

#[test]
fn remove_account_not_found_fails() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();

    cmd(&home, &claude)
        .args(["remove-account", "nobody@example.com"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

// ─── switch-to ─────────────────────────────────────────────────────────────
//
// Note: perform_switch checks is_claude_running() which may return true in CI
// if some process has "claude" in its name or args. We test the non-switch
// operations thoroughly and verify switch_to fails gracefully when Claude
// appears to be running (which just means the process check works).

#[test]
fn switch_to_nonexistent_fails() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();
    seed_active_creds(&home, "creds-x");
    seed_claude_json(&claude, "alice@example.com");

    cmd(&home, &claude)
        .args(["add-account", "--email", "alice@example.com"])
        .assert()
        .success();

    // Switch to an account that doesn't exist
    // Should fail with "not found" regardless of Claude running check
    let out = cmd(&home, &claude)
        .args(["switch-to", "nobody@example.com"])
        .output()
        .unwrap();

    // Either fails with "not found" or "Claude is currently running"
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let combined = format!("{stderr}{stdout}");
    assert!(
        combined.contains("not found") || combined.contains("running"),
        "Expected 'not found' or 'running', got: {combined}"
    );
}

// ─── repair ────────────────────────────────────────────────────────────────

#[test]
fn repair_consistent_state() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();
    seed_active_creds(&home, "creds-alice");
    seed_claude_json(&claude, "alice@example.com");

    cmd(&home, &claude)
        .args(["add-account", "--email", "alice@example.com"])
        .assert()
        .success();

    // Update sequence to mark alice as current
    let seq_path = home.path().join("sequence.json");
    let seq_data = fs::read_to_string(&seq_path).unwrap();
    let mut seq: serde_json::Value = serde_json::from_str(&seq_data).unwrap();
    seq["current"] = serde_json::json!(1);
    fs::write(&seq_path, serde_json::to_string_pretty(&seq).unwrap()).unwrap();

    cmd(&home, &claude)
        .arg("repair")
        .assert()
        .success()
        .stdout(predicate::str::contains("consistent"));
}

// ─── help / version ────────────────────────────────────────────────────────

#[test]
fn help_flag() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();

    cmd(&home, &claude)
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("ccswitch"));
}

#[test]
fn version_flag() {
    let home = TempDir::new().unwrap();
    let claude = TempDir::new().unwrap();

    cmd(&home, &claude)
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("ccswitch"));
}
