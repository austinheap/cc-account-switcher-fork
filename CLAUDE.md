# fork/ — Rust Implementation

This crate contains `ccswitch`, the Rust implementation of the multi-account
switcher for Claude Code. It compiles to a single static binary with no
runtime dependencies.

## Code Style

- Rust 2021 edition
- `anyhow` for application-level error chaining; `thiserror` for typed variants
- No `unwrap()` or `expect()` in production paths — all errors surface via `?`
- `snake_case` for functions and variables, `PascalCase` for types
- All file writes go through `config::atomic_write()` (NamedTempFile + persist)

## Module Layout

```
src/
  main.rs             # clap CLI dispatch
  cli.rs              # Command enum (add-account, list, switch, switch-to,
                      #               remove-account, repair)
  env_paths.rs        # Path resolution; CCSWITCH_* env vars override defaults
  error.rs            # CcswitchError (thiserror)
  config.rs           # ~/.claude/.claude.json read/write
  sequence.rs         # ~/.claude-switch-backup/sequence.json read/write
  lock.rs             # SwitchLock — exclusive fd-lock, RAII release
  process.rs          # is_claude_running() via sysinfo
  credentials/
    mod.rs            # CredentialStore trait + build_store()
    keyring_store.rs  # KeyringCredentialStore (real OS backend)
    file_store.rs     # FileCredentialStore (integration test backend)
  commands/
    mod.rs
    add_account.rs
    list.rs
    switch.rs         # rotate to next account
    switch_to.rs      # perform_switch() with consistency check + lock
    remove_account.rs
    repair.rs
```

## Testing

- Framework: cargo test
- Unit tests inline in each module
- Integration tests in `tests/integration_test.rs` (CLI-level via assert_cmd)
- Test isolation: `CCSWITCH_HOME`, `CCSWITCH_CLAUDE_DIR`, and
  `CCSWITCH_CREDENTIAL_BACKEND=file` redirect all paths away from the real
  user home; no real credentials or keychain access in standard tests

### Feature-gated credential tests

```bash
# Mock backend — error handling and service-name construction, no OS I/O
cargo test --features keyring-mock

# Real OS backend — full roundtrip tests with prefixed service names
# and RAII cleanup (never touches real Claude Code keychain entries)
cargo test --features keyring-integration
```

Do not combine both features in the same test run.

## Security Requirements

- Credentials stored via `keyring` crate (macOS Keychain, Windows Credential
  Manager, Linux kernel keyring) — never in plaintext files in production
- `service_prefix` field on `KeyringCredentialStore` is empty in production;
  tests set it to a unique string to namespace test entries
- Atomic writes via `NamedTempFile::persist()` for all config/sequence files
- Exclusive file lock (`fd-lock`) prevents concurrent switch state corruption
- Email-derived paths sanitized in `FileCredentialStore` (test backend only)
- `verify_state_consistency()` aborts on sequence.json / .claude.json desync
  before any credential writes
