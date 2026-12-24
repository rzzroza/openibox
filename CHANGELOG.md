# Changelog

## [0.2.0] - 2026-12-24

### Added
- Pure-Rust implementation of the `openibox` CLI (single native binary, no interpreter runtime).
- `ibox.env.example` with safe default settings (no keys).
- Rust unit/integration test suite (55 tests) and GitHub Actions CI (fmt, clippy, tests, docs, release build, MSRV 1.88, shellcheck, cargo audit).
- Release workflow publishing x86_64/aarch64 Linux binaries with SHA-256 checksums.
- Governance docs: `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, issue/PR templates, Dependabot, `docs/ARCHITECTURE.md`.
- Atomic config/backup writes with mode `0600` and permission-preserving opencode updates; opencode config backup `.bak`.
- JSONC support for `opencode.jsonc` while preserving comments.
- `openibox uninstall` cleans binaries, guard loop, systemd unit, cron entry, shell hook, and state.
- Config `CONFIG_VERSION` and preservation of unknown keys across load/save.
- Guard log timestamps and rotation (`guard.log.1` at ~1 MB).
- Environment variable documentation, validated `OPENIBOX_ROUTER_PORT`, and optional version/checksum pinning for `9router`/`cloudflared`.

### Changed
- Config is always `~/.config/openibox/ibox.env` (override with `OPENIBOX_HOME`); legacy repo-local config fallback removed.
- `install.sh` builds with Cargo and installs only the binary (no automatic shell/cron/systemd edits).
- `restore` accepts account email, box name, or slot.
- Exit codes are consistent: `0` success, `1` runtime/validation failure, `2` usage error.
- `openibox key` never overwrites an existing keyed slot; adds a new `accN` slot when full.

### Fixed
- ANSI-safe truncation on narrow terminals (no broken color escapes).
- `doctor` no longer marks standby accounts as errors on TTY output; returns exit 1 on real failures.
- `on` returns exit 1 and does not print "connected" when tunnel/opencode update fails.
- Guard keep-alive/resume state handling and atomic guard state writes.
- Uninstall removes all persistence artifacts and purges the active config directory.
