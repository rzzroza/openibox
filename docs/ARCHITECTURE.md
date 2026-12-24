# Architecture

`openibox` is a single synchronous Rust binary (edition 2021, Rust 1.88+). It
orchestrates the external `instabox` CLI and HTTP health checks for 9router
tunnels; it does not embed an async runtime beyond `reqwest`'s blocking client.

## Modules

| Module | Responsibility |
|---|---|
| `main.rs` | Entry point, dependency check, clear screen, file lock for mutating commands |
| `cli.rs` | Argument parsing (`--quiet/-q`, aliases), help/version text |
| `dispatch.rs` | Maps command names to `commands::*` handlers |
| `app.rs` | Runtime context (`Paths`, `Config`, HTTP client, executable path, tty/quiet) |
| `config.rs` | `ibox.env` parsing/saving, slots, atomic 0600 writes, config version + unknown-key preservation |
| `fsutil.rs` | Atomic write helper (same-dir temp file, mode 0600, fsync, rename) |
| `lock.rs` | `flock`-based inter-process lock with timeout |
| `instabox.rs` | `Instabox` trait + subprocess implementation with timeout/process-group kill; state/box/URL parsing |
| `health.rs` | Reusable blocking HTTP client; tunnel `/api/health` and upstream `/v1/models` checks |
| `opencode.rs` | Read/update `opencode.json` and `opencode.jsonc` (comment-preserving patch, backup `.bak`) |
| `accounts.rs` | Account checks for `status`/`doctor`, parallel checks (up to 8 workers), doctor classification |
| `guard.rs` | Auto-heal/failover loop logic, state change detection, log rotation/timestamps |
| `runtime.rs` | Shared helpers: URL validation, connect, guard loop script, bootstrap script, shell quoting |
| `ui.rs` | ANSI-safe width/truncation, terminal width, colors, adaptive table row, help |
| `commands/*` | One module per user-facing command |

## Data & State

- Config: `~/.config/openibox/ibox.env` (`OPENIBOX_HOME`), mode 0600, atomic
  replace, previous content copied to `ibox.env.bak` (0600). Includes
  `CONFIG_VERSION`, preserved unknown keys, and `PAUSED=0/1` for manual `off`.
- Status labels: `on`, `off`, `pause`, `limit`, `no box`, `unknown`, `no key`.
- Guard skips auto-resume/failover while `PAUSED=1`; upstream HTTP 402/429 or
  quota/rate-limit responses map to `limit` and switch immediately.
- Backup: `~/.config/openibox/9router-backup.tgz` (0600).
- State: `~/.local/state/openibox/` (`OPENIBOX_STATE_DIR`) containing
  `openibox.lock`, `guard-state.json` (atomic 0600), and `guard.log`
  (timestamped, rotated to `guard.log.1` above ~1 MB).
- Opencode config: `~/.config/opencode/opencode.json` / `.jsonc`; updates are
  atomic, preserve file mode, and write `<name>.bak` (0600) first.

## Concurrency & Safety

- Mutating commands acquire an exclusive `flock` on `openibox.lock` with a
  300-second timeout; `status`/`doctor`/help/version/uninstall do not lock.
- `status`/`doctor` fan out account checks in batches of at most 8 threads,
  each invoking the `instabox` CLI via the same timeout wrapper.
- Subprocesses are spawned in their own process group; timeouts kill the group
  and return exit code `124`.
- `openibox key` passes keys through `INSTABOX_API_KEY` env, never argv.
- No secrets are written to logs; config/backup/opencode-backup files use 0600.

## Design Decisions

- **Synchronous blocking I/O**: CLI commands are short-lived; blocking
  `reqwest` keeps the dependency tree smaller than a full async stack.
- **Hand-rolled JSONC patcher**: preserves comments/formatting when only
  `baseURL` changes; plain JSON uses `serde_json` pretty output.
- **Guard loop as shell script**: spawns the binary every 120s so it survives
  crashes and uses no daemon supervisor; persistence via systemd/cron/profile
  is opt-in via `openibox enable`.
- **Exit codes**: `0` success, `1` runtime/validation failure, `2` usage error.
- **Linux only**: relies on `libc` (`flock`, `ioctl`, `localtime_r`,
  `process_group`), `pgrep`/`pkill`, systemd/cron optional.

## Trust Boundaries

- `instabox` CLI on `PATH` is trusted and receives sandbox API keys.
- Remote sandbox bootstrap installs npm `9router` and downloads `cloudflared`;
  versions/checksums can be pinned via environment variables (see README).
- `opencode.json`/`opencode.jsonc` paths are user-owned; malformed JSON is
  reported as an error instead of silently ignored.
