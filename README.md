# ccswitch

Multi-account switcher for Claude Code. Manages and switches between multiple
Claude Code authentication credentials.

Compiles to a single native binary — no bash, no `jq`, no `gpg` required.

## Features

- **Multi-account management**: Add, remove, and list Claude Code accounts
- **Quick switching**: Switch to the next account in rotation or a specific one by email
- **Cross-platform**: macOS, Linux, and Windows (native binary, no WSL required)
- **Native credential storage**: macOS Keychain, Windows Credential Manager,
  Linux kernel keyring — no plaintext credential files
- **Settings preservation**: Only authentication credentials are switched;
  themes, settings, and preferences remain unchanged
- **Atomic operations**: All config writes use temp-file + rename
- **Safe concurrency**: Exclusive file lock prevents two simultaneous switches
- **State consistency**: Aborts if `sequence.json` and `.claude.json` disagree
  before writing anything

## Installation

### From source

```bash
cargo build --release --manifest-path fork/Cargo.toml
# binary at fork/target/release/ccswitch
```

Pre-built binaries are provided in GitHub Releases for:
- `aarch64-apple-darwin` (Apple Silicon)
- `x86_64-apple-darwin` (Intel Mac)
- `x86_64-unknown-linux-gnu`
- `x86_64-pc-windows-msvc`

## Usage

```bash
# Add the currently active Claude Code account
ccswitch add-account

# Add a specific account by email
ccswitch add-account --email user@example.com

# List all configured accounts
ccswitch list

# Switch to the next account in rotation
ccswitch switch

# Switch to a specific account
ccswitch switch-to user@example.com

# Remove an account
ccswitch remove-account user@example.com

# Check / repair state desync
ccswitch repair
```

### First-time setup

1. Log into Claude Code with your first account
2. Run `ccswitch add-account`
3. Log out and log in with your second account
4. Run `ccswitch add-account`
5. Use `ccswitch switch` to rotate between them

> After each switch, restart Claude Code for the new credentials to take effect.

## Requirements

No runtime dependencies. The binary links statically against the platform
credential APIs:

- **macOS**: Security framework (Keychain) — built into the OS
- **Windows**: Credential Manager — built into the OS
- **Linux**: kernel keyring via `linux-keyutils` — available on any Linux kernel ≥ 2.6.10

## How It Works

`ccswitch` maintains two state files:

- `~/.claude-switch-backup/sequence.json` — ordered list of registered accounts
  and which one is currently active
- `~/.claude/.claude.json` — Claude Code's own config file (active account email)

On each switch:

1. Verifies `sequence.json` and `.claude.json` agree on the current account
2. Acquires an exclusive file lock (prevents concurrent switches)
3. Reads the current active credentials from the OS credential store
4. Writes them to the current account's named credential slot
5. Reads the target account's credentials from its named slot
6. Writes them as the new active credentials
7. Updates both state files atomically

## Security

See [SECURITY.md](SECURITY.md) for the full threat model.

Key properties:
- Credentials stored in OS-native encrypted stores, never in plaintext files
- No credentials passed as CLI arguments (not visible in `ps` output)
- All config/sequence file writes are atomic (temp file + rename)
- Exclusive lock prevents partial-switch state from concurrent invocations
- State consistency check prevents writing to wrong account slot after desync

## License

MIT License — see [LICENSE](LICENSE) for details.
