# Security Model

## Threat Model

### Credential Theft

| Threat | Vector | Mitigation |
|--------|--------|------------|
| Process table snooping | Credentials visible in `ps` output | `keyring` crate calls OS APIs directly; credentials never passed as CLI args or env vars |
| Plaintext file access | Same-user processes read credential files | Credentials stored exclusively in OS-native encrypted stores (Keychain / Credential Manager / kernel keyring) |
| Memory persistence | Credential strings linger in heap after use | Rust ownership model; credential `String`s dropped at end of scope; no global credential cache |
| Core dump exposure | Crash dumps contain credential data | Credentials held in local variables only; scope is minimized to the switch operation |

### State Corruption

| Threat | Vector | Mitigation |
|--------|--------|------------|
| Interrupted switch | Process killed mid-switch leaves files inconsistent | `SwitchLock` released by `Drop` (runs even on panic); state files written atomically; `verify_state_consistency()` detects and surfaces desync on next run |
| Concurrent switches | Two `ccswitch` invocations race on the same files | Exclusive `fd-lock` on `.switch.lock`; second invocation blocks until first completes |
| Desync between state files | `sequence.json` and `.claude.json` diverge after a partial write | `verify_state_consistency()` aborts the switch and prints which file disagrees before any writes |

### Path-Based Attacks

| Threat | Vector | Mitigation |
|--------|--------|------------|
| Path traversal via email | Email like `../../etc/passwd` used in a file path | `FileCredentialStore` (test backend only) sanitizes email characters; production backend uses `keyring` service names (not filesystem paths) |
| Symlink to config/sequence | Replace state file with symlink to redirect writes | Atomic `NamedTempFile::persist()` writes to the same directory; the rename is atomic at the OS level |

## Platform-Specific Security

### macOS

- **Credential storage**: macOS Keychain via the `keyring` crate (Security framework)
- **Service names**: `"Claude Code-credentials"` (active), `"Claude Code-Account-{n}-{email}"` (per-account slots)
- **Account parameter**: System username — identical for read and write (fixes the original bash asymmetry bug)
- **Access control**: Keychain entries are encrypted at rest; access requires user authorization

### Windows

- **Credential storage**: Windows Credential Manager via the `keyring` crate
- **Service names**: Same naming scheme as macOS
- **Protection level**: Credentials encrypted by DPAPI tied to the user account

### Linux

- **Credential storage**: Kernel keyring via `linux-keyutils` — no daemon required
- **Protection level**: Kernel keyring entries are accessible only to the owning user session; cleared on logout
- **No plaintext files**: Unlike the previous bash implementation, no gpg-encrypted files are used

## Security Design Decisions

1. **OS credential stores only**: No plaintext or encrypted credential files on disk.
   The `keyring` crate delegates to the platform's native secure store.

2. **No CLI argument exposure**: Credentials are read and written through the `keyring`
   API, never passed as command-line arguments or environment variables.

3. **Atomic state writes**: `config::atomic_write()` uses `NamedTempFile::persist()`,
   which performs an atomic rename. A crash mid-write leaves the previous file intact.

4. **RAII lock**: `SwitchLock` holds an `fd-lock` write guard. The guard is released
   by Rust's drop semantics whether the switch succeeds, fails, or panics — no EXIT
   trap required.

5. **Consistency check before writes**: `verify_state_consistency()` compares the
   active account in `sequence.json` and `.claude.json` before any credential
   operations. If they disagree it aborts with a clear error rather than writing
   credentials to the wrong account slot.

6. **Test isolation**: The `CCSWITCH_HOME`, `CCSWITCH_CLAUDE_DIR`, and
   `CCSWITCH_CREDENTIAL_BACKEND` environment variables redirect all paths and the
   credential backend away from real user data. Integration tests use
   `CCSWITCH_KEYRING_PREFIX` to namespace entries and a `Drop`-based guard to
   delete them on completion.

## Reporting Vulnerabilities

If you discover a security vulnerability in ccswitch, please report it responsibly:

1. **Do not** open a public GitHub issue for security vulnerabilities
2. Contact the maintainer privately via GitHub Security Advisories
3. Include a description of the vulnerability, reproduction steps, and potential impact
4. Allow reasonable time for a fix before public disclosure
