# Changelog

## [0.2.1] - 2026-12-24

### Added
- Clear per-account status labels: `on`, `off`, `pause`, `limit`, `no box`, `unknown`, `no key`.
- Manual `off` flag (`PAUSED=1` in config): `openibox off` now pauses the box and guard will not auto-resume or failover until `openibox on` (or switch/key) clears it.
- Upstream limit detection: HTTP 402/429 or quota/rate-limit responses from 9router `/v1/models` are reported as `limit` and trigger failover without tunnel refresh.
- Integration tests for status labels, manual off guard behavior, limit failover, and upstream 429 status.
- `RELEASING.md` release/version-bump procedure.

### Changed
- Status footer summarizes counts: `N accounts · X on · Y pause · Z limit · W off · guard`.
- Doctor messages use the same `on`/`off`/`pause`/`limit` labels.
- Version bumped to `0.2.1`.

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
