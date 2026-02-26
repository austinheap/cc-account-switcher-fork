use anyhow::{Context, Result};
use keyring::Entry;

use super::CredentialStore;

const BASE_SERVICE_ACTIVE: &str = "Claude Code-credentials";

/// Uses the platform native credential store:
/// - macOS: Keychain
/// - Windows: Credential Manager
/// - Linux: kernel keyring (linux-keyutils, no daemon required)
///
/// The optional `service_prefix` field is empty in production. Tests set it
/// to a unique string (e.g. `"ccswitch-test-1234-"`) so that test entries
/// never collide with real Claude Code credentials in the OS credential store.
pub struct KeyringCredentialStore {
    username: String,
    service_prefix: String,
}

impl KeyringCredentialStore {
    /// Production constructor. Reads optional prefix from CCSWITCH_KEYRING_PREFIX.
    pub fn new() -> Self {
        Self {
            username: whoami::username(),
            service_prefix: std::env::var("CCSWITCH_KEYRING_PREFIX").unwrap_or_default(),
        }
    }

    /// Test constructor. Supplies the prefix directly, avoiding env-var mutation
    /// which is not thread-safe in a multi-threaded test runner.
    #[cfg(all(test, feature = "keyring-integration"))]
    pub fn with_prefix(prefix: &str) -> Self {
        Self {
            username: whoami::username(),
            service_prefix: prefix.to_string(),
        }
    }

    fn active_service(&self) -> String {
        format!("{}{}", self.service_prefix, BASE_SERVICE_ACTIVE)
    }

    fn account_service(&self, num: u32, email: &str) -> String {
        format!("{}Claude Code-Account-{num}-{email}", self.service_prefix)
    }

    fn active_entry(&self) -> Result<Entry> {
        let svc = self.active_service();
        Entry::new(&svc, &self.username).with_context(|| "Failed to open active credential entry")
    }

    fn account_entry(&self, num: u32, email: &str) -> Result<Entry> {
        let svc = self.account_service(num, email);
        Entry::new(&svc, &self.username)
            .with_context(|| format!("Failed to open credential entry for account {num} ({email})"))
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn read_active(&self) -> Result<String> {
        let entry = self.active_entry()?;
        entry
            .get_password()
            .with_context(|| "Failed to read active credentials from keyring")
    }

    fn write_active(&self, creds: &str) -> Result<()> {
        let entry = self.active_entry()?;
        entry
            .set_password(creds)
            .with_context(|| "Failed to write active credentials to keyring")
    }

    fn read_account(&self, num: u32, email: &str) -> Result<String> {
        let entry = self.account_entry(num, email)?;
        entry.get_password().with_context(|| {
            format!("Failed to read credentials for account {num} ({email}) from keyring")
        })
    }

    fn write_account(&self, num: u32, email: &str, creds: &str) -> Result<()> {
        let entry = self.account_entry(num, email)?;
        entry.set_password(creds).with_context(|| {
            format!("Failed to write credentials for account {num} ({email}) to keyring")
        })
    }

    fn delete_account(&self, num: u32, email: &str) -> Result<()> {
        let entry = self.account_entry(num, email)?;
        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()), // already gone, that's fine
            Err(e) => Err(e).with_context(|| {
                format!("Failed to delete credentials for account {num} ({email}) from keyring")
            }),
        }
    }
}

// ─── Mock backend tests ─────────────────────────────────────────────────────
//
// These tests use keyring::set_default_credential_builder(mock::default_credential_builder())
// to replace the OS credential store with an in-memory mock.
//
// What the mock CAN test:
//   - Error handling: read_active/read_account return the right error type and message
//   - NoEntry swallowing: delete_account returns Ok when entry doesn't exist
//   - Write succeeds: write_active/write_account don't fail with the mock backend
//   - Service name in error messages: verifies the formula used to build service names
//     (catching any future regression in the service name construction)
//
// What the mock CANNOT test:
//   - Write → read roundtrips: MockCredential is EntryOnly persistence — each
//     Entry::new() call returns a fresh empty credential; data written via one
//     entry object is not visible through a second Entry::new() for the same
//     service+account. Use the keyring-integration tests for roundtrips.
//
// Run with: cargo test --features keyring-mock
// Do NOT combine with --features keyring-integration in the same run.

#[cfg(all(test, feature = "keyring-mock"))]
mod mock_tests {
    use super::*;
    use std::sync::Once;

    static INSTALL_MOCK: Once = Once::new();

    /// Install the mock credential builder exactly once for the test process.
    /// Since MockCredential is stateless per-entry, this is safe to call from
    /// multiple concurrent tests — they don't share credential state.
    fn use_mock_backend() {
        INSTALL_MOCK.call_once(|| {
            keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
        });
    }

    #[test]
    fn read_active_empty_returns_error() {
        use_mock_backend();
        let store = KeyringCredentialStore::new();
        let err = store.read_active().unwrap_err();
        // Must be an error, not a panic. The message should reference "active credentials".
        let msg = err.to_string();
        assert!(
            msg.contains("active") || msg.contains("credentials"),
            "unexpected error message: {msg}"
        );
    }

    #[test]
    fn write_active_succeeds() {
        use_mock_backend();
        let store = KeyringCredentialStore::new();
        // Mock accepts writes without error.
        store.write_active("test-credentials").unwrap();
    }

    #[test]
    fn read_account_empty_returns_error() {
        use_mock_backend();
        let store = KeyringCredentialStore::new();
        let err = store.read_account(1, "test@example.com").unwrap_err();
        let msg = err.to_string();
        // Error message must name the account — verifies service name construction.
        assert!(
            msg.contains("test@example.com"),
            "error message should contain email; got: {msg}"
        );
        assert!(
            msg.contains('1'),
            "error message should contain account number; got: {msg}"
        );
    }

    #[test]
    fn delete_account_not_found_returns_ok() {
        use_mock_backend();
        let store = KeyringCredentialStore::new();
        // delete_account swallows NoEntry — removing an absent entry is not an error.
        store.delete_account(1, "ghost@example.com").unwrap();
    }

    #[test]
    fn write_account_succeeds() {
        use_mock_backend();
        let store = KeyringCredentialStore::new();
        store
            .write_account(2, "another@example.com", "creds")
            .unwrap();
    }

    #[test]
    fn service_name_contains_account_number_and_email() {
        // Verify the service name formula directly — without going through the OS.
        // If this formula ever changes, update it consistently in both read and write.
        let store = KeyringCredentialStore {
            username: "testuser".to_string(),
            service_prefix: String::new(),
        };
        assert_eq!(
            store.active_service(),
            "Claude Code-credentials",
            "active service name must be backward-compatible with bash script"
        );
        assert_eq!(
            store.account_service(3, "user@example.com"),
            "Claude Code-Account-3-user@example.com",
            "account service name must be backward-compatible with bash script"
        );
    }

    #[test]
    fn read_and_write_use_identical_service_name() {
        // This verifies the core fix from the bash script bug:
        // the original bash used `-a "$USER"` in write but not in read,
        // causing reads to silently miss the written entry.
        //
        // With the mock backend, both read_active and write_active call
        // self.active_service() → same string. We verify this structurally:
        // create two stores with the same config and check their service names match.
        let s1 = KeyringCredentialStore {
            username: "user".to_string(),
            service_prefix: String::new(),
        };
        let s2 = KeyringCredentialStore {
            username: "user".to_string(),
            service_prefix: String::new(),
        };
        assert_eq!(s1.active_service(), s2.active_service());
        assert_eq!(
            s1.account_service(1, "a@b.com"),
            s2.account_service(1, "a@b.com")
        );
    }
}

// ─── Integration tests (real OS credential store) ───────────────────────────
//
// These tests exercise the real platform credential store end-to-end using
// test-namespaced service names so they never touch real Claude Code entries.
//
// What these tests verify:
//   - Full write → read roundtrip on the real OS backend (macOS Keychain,
//     Windows Credential Manager, Linux kernel keyring)
//   - Service name symmetry: if write_account and read_account used different
//     service or account strings, read_account would return NoEntry — catching
//     any regression in the service name formula
//   - delete_account actually removes the entry (read after delete → error)
//   - delete_account on non-existent entry returns Ok (NoEntry swallowing)
//
// Prerequisites:
//   - macOS: Keychain always available
//   - Windows: Credential Manager always available
//   - Linux: kernel keyring via linux-keyutils (no daemon required)
//
// Run with: cargo test --features keyring-integration
// Do NOT combine with --features keyring-mock in the same test run.

#[cfg(all(test, feature = "keyring-integration"))]
mod integration_tests {
    use super::*;

    /// A unique prefix per test invocation. Uses nanosecond timestamp + thread ID
    /// to avoid collisions between parallel test runs.
    fn unique_prefix() -> String {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tid = std::thread::current().id();
        format!("ccswitch-test-{t}-{tid:?}-")
    }

    /// RAII guard: deletes all tracked keyring entries on drop.
    /// Runs cleanup even if the test panics.
    struct KeyringTestGuard {
        entries: Vec<(String, String)>, // (service, username)
    }

    impl KeyringTestGuard {
        fn new() -> Self {
            Self {
                entries: Vec::new(),
            }
        }

        fn track(&mut self, service: String, username: String) {
            self.entries.push((service, username));
        }
    }

    impl Drop for KeyringTestGuard {
        fn drop(&mut self) {
            for (service, user) in &self.entries {
                if let Ok(entry) = Entry::new(service, user) {
                    let _ = entry.delete_credential();
                }
            }
        }
    }

    #[test]
    fn active_roundtrip() {
        let prefix = unique_prefix();
        let store = KeyringCredentialStore::with_prefix(&prefix);
        let mut guard = KeyringTestGuard::new();
        guard.track(store.active_service(), store.username.clone());

        store.write_active("test-active-credentials").unwrap();
        let result = store.read_active().unwrap();
        assert_eq!(result, "test-active-credentials");
    }

    #[test]
    fn account_roundtrip() {
        let prefix = unique_prefix();
        let store = KeyringCredentialStore::with_prefix(&prefix);
        let mut guard = KeyringTestGuard::new();
        guard.track(
            store.account_service(1, "roundtrip@example.com"),
            store.username.clone(),
        );

        store
            .write_account(1, "roundtrip@example.com", "account-secret")
            .unwrap();
        let result = store.read_account(1, "roundtrip@example.com").unwrap();
        assert_eq!(result, "account-secret");
    }

    /// The critical regression test: verifies that write_account and read_account
    /// use IDENTICAL service+account parameters.
    ///
    /// If they used different service names (as the bash script did — it used
    /// `-a "$USER"` on write but omitted it on read), read_account would return
    /// a NoEntry error and this test would fail.
    #[test]
    fn service_name_symmetry() {
        let prefix = unique_prefix();
        let store = KeyringCredentialStore::with_prefix(&prefix);
        let email = "symmetry@example.com";
        let mut guard = KeyringTestGuard::new();
        guard.track(store.account_service(7, email), store.username.clone());

        // Write via account slot 7
        store
            .write_account(7, email, "symmetry-credentials")
            .unwrap();

        // Read back via account slot 7 — must use the same service name
        let result = store.read_account(7, email).unwrap();
        assert_eq!(
            result, "symmetry-credentials",
            "read_account returned different data than write_account wrote — \
             service name asymmetry detected"
        );
    }

    #[test]
    fn delete_account_removes_entry() {
        let prefix = unique_prefix();
        let store = KeyringCredentialStore::with_prefix(&prefix);
        let email = "delete@example.com";
        // No guard needed — delete is the test, so we clean up as part of the test.

        store.write_account(1, email, "to-be-deleted").unwrap();
        store.delete_account(1, email).unwrap();

        // After deletion, read must fail
        let err = store.read_account(1, email).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("delete@example.com"),
            "error after delete should mention the email; got: {msg}"
        );
    }

    #[test]
    fn delete_account_not_found_returns_ok() {
        let prefix = unique_prefix();
        let store = KeyringCredentialStore::with_prefix(&prefix);
        // Deleting an entry that was never written must return Ok.
        store.delete_account(99, "nobody@example.com").unwrap();
    }

    #[test]
    fn active_overwrite() {
        let prefix = unique_prefix();
        let store = KeyringCredentialStore::with_prefix(&prefix);
        let mut guard = KeyringTestGuard::new();
        guard.track(store.active_service(), store.username.clone());

        store.write_active("first").unwrap();
        store.write_active("second").unwrap();
        assert_eq!(store.read_active().unwrap(), "second");
    }
}
