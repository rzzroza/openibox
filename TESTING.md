# openibox Testing Guide

This document describes how to test openibox features. Tests are divided into:
- **Automated tests** — `cargo test`, no API key or network needed
- **No-key manual tests** — can be run without any Instabox API key
- **Key-required tests** — need at least one valid `ibk_...` key
- **Multi-key tests** — need ≥2 valid keys for failover testing

## Prerequisites

- Rust toolchain (stable) for building/testing
- [instabox](https://instabox.dev) CLI installed and on `PATH`
- `INSTABOX_API_KEY` environment variable set (for key-required tests)

## Automated Tests

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
bash -n install.sh
```

Expected: all tests pass (60 tests), release binary at `target/release/openibox`, no lint/shell syntax errors. CI also runs MSRV 1.88 check, `shellcheck install.sh`, and `cargo audit` via GitHub Actions (`.github/workflows/ci.yml`).

The integration suite uses a fake `instabox` script and temporary `HOME`/`OPENIBOX_HOME`/`OPENIBOX_STATE_DIR`, so it never touches your real config or calls the network. It covers:
- config parsing, slot ordering, atomic 0600 writes, backup permissions
- ANSI-safe width/truncation and narrow table rows
- health checks against a local TCP server
- opencode `.json`/`.jsonc` read/patch (comments preserved)
- lock timeout behavior
- CLI exit codes, key validation, `on` failure paths, doctor standby/limit, connect URL validation, backup/restore, key slot selection, guard change detection, uninstall/purge

## No-Key Tests (safe to run without API keys)

### 1. Version

```bash
target/release/openibox -v
target/release/openibox --version
```
Expected: `openibox v0.2.1` / `EXIT: 0`

### 2. Unknown Command (exit code 2)

```bash
target/release/openibox unknowncmd 2>&1; echo "EXIT: $?"
```
Expected: error message / `EXIT: 2`

### 3. Missing Argument (exit code 2)

```bash
target/release/openibox key 2>&1; echo "EXIT: $?"
target/release/openibox remove 2>&1; echo "EXIT: $?"
```
Expected: usage message / `EXIT: 2`

### 4. Key Validation (invalid formats, exit code 1)

```bash
target/release/openibox key abc123        # must start with ibk_
target/release/openibox key ibk_ab        # too short
target/release/openibox key "ibk_abc def" # no spaces
```
Expected: error messages / `EXIT: 1`

### 5. Help Output

```bash
target/release/openibox -h
target/release/openibox --help
target/release/openibox help
```
Expected: all commands listed including `enable`, `repair`, `doctor`, `uninstall`

### 6. Status Output (no keys configured)

```bash
COLUMNS=25 target/release/openibox status
COLUMNS=40 target/release/openibox status
COLUMNS=100 target/release/openibox status
```
Expected: table adapts to width, no broken ANSI escapes, no crashes; each account shows a clear label (`on`, `off`, `pause`, `limit`, `no box`, `unknown`, `no key`)

### 7. Quiet Mode

```bash
target/release/openibox --quiet status
target/release/openibox -q status
```
Expected: same output but no screen clear, no spinner animation

## Key-Required Tests (need at least 1 valid `ibk_...` key)

### 8. Add Key (end-to-end)

```bash
openibox key <your-ibk-token>
```
Expected: box created/started, tunnel connected, Opencode baseURL updated

### 9. On/Off

```bash
openibox on
openibox off
openibox status
```
Expected: box starts/stops, state changes reflect correctly

### 10. Doctor

```bash
openibox doctor; echo "EXIT: $?"
```
Expected: exit 0 when all checks pass (instabox, guard, baseURL, accounts); exit 1 on failures. Standby accounts are informational, not errors.

### 11. Repair

```bash
openibox repair
```
Expected: auto-fixes tunnel/config issues if any; exit 1 if unrepaired

### 12. Connect Auto/Custom

```bash
openibox connect auto
openibox connect https://custom-url.example.com
openibox connect "invalid url"   # should be rejected, exit 1
```
Expected: mode switches correctly, invalid URL rejected

## Multi-Key Tests (need ≥2 valid keys for failover)

### 13. Add Second Key

```bash
openibox key <second-ibk-token>
```
Expected: second account configured in a free slot; existing keys never overwritten

### 14. Failover Test

```bash
openibox off
openibox guard
openibox status
```
Expected: guard detects active account down, switches to next healthy account

### 15. Remove Active Account

```bash
openibox remove <active-account>
```
Expected: active account removed, next account promoted, guard continues; unknown account exits 1

### 16. Backup/Restore

```bash
openibox backup
openibox restore <account-or-slot>
```
Expected: config backed up (0600), restored to target (account email, box name, or slot), tunnel reconnected

## Security Tests

### 17. Config Permissions

```bash
ls -la ~/.config/openibox/ibox.env
```
Expected: mode 600 (owner read/write only)

### 18. No Secrets in Code

```bash
git ls-files | xargs grep -nE "ibk_[A-Za-z0-9]{20,}" 2>/dev/null
```
Expected: no real API keys in tracked files (short `ibk_` fixtures in tests are fake)

## Uninstall Test

### 19. Dry Run

```bash
openibox uninstall
```
Expected: preview of what will be removed (binaries, guard loop, systemd unit, shell hook, state, config), nothing deleted

### 20. Full Uninstall (destructive)

```bash
openibox uninstall --yes
```
Expected: CLI, guard loop, systemd unit, cron entry, shell profile hook, and state removed; config kept

```bash
openibox uninstall --yes --purge
```
Expected: everything above plus config directory removed
