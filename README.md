# openibox

Auto CLI to run **9router** on Instabox sandboxes across multiple accounts: one active box, the rest on standby, automatic failover on limits. Written in pure Rust.

## Requirements

- Rust toolchain (stable, edition 2021) to build
- [instabox](https://instabox.dev) CLI on `PATH`
- A Linux terminal

## Install

```bash
git clone https://github.com/rzzroza/openibox && cd openibox
./install.sh
```

`install.sh` builds the release binary with Cargo and installs it to `/usr/local/bin` when writable, otherwise `~/.local/bin`. It does not modify shell profiles, cron, or systemd automatically.

## Setup (once)

```bash
openibox key <ibk_...>
```

One command does everything: saves the key, creates/reuses a box, installs 9router + cloudflared, starts the tunnel, connects Opencode, enables the guard.

## Commands

| Command | What it does |
|---|---|
| `openibox` / `openibox status` | Show all accounts/boxes |
| `openibox key <ibk_...>` | Set up an account (automatic) |
| `openibox on` | Start active box (auto-fallback on limit/down) |
| `openibox off` | Pause the active box |
| `openibox switch [account]` | Move to next healthy account, or to a specific one |
| `openibox connect` | Reconnect active tunnel to Opencode |
| `openibox connect <url>` | Use a custom 9router endpoint (manual mode) |
| `openibox connect auto` | Return to auto (instabox) mode |
| `openibox backup` | Backup 9router config from active box |
| `openibox restore [account\|slot]` | Restore 9router config to a box |
| `openibox remove <account>` | Remove account from openibox config |
| `openibox doctor` | Diagnose setup and connections (exit 1 on failures) |
| `openibox repair` | Auto-fix tunnel/config/guard issues |
| `openibox enable` | Set up guard persistence across reboot/login |
| `openibox uninstall --yes` | Remove openibox CLI, guard loop, persistence, and state |
| `openibox guard` | Check active box and auto-switch if unhealthy |
| `openibox shell` | Interactive shell |

Global flags: `--quiet` / `-q` (no screen clear, no spinner), `-h`/`--help`, `-v`/`--version`.

Exit codes: `0` success, `1` runtime/validation failure, `2` usage error/unknown command.

## Default Settings

Safe defaults ship with the binary (no keys, no accounts). Copy `ibox.env.example` to `~/.config/openibox/ibox.env` if you prefer to edit the file manually, or just run `openibox key <ibk_...>` and openibox creates it.

| Setting | Default |
|---|---|
| `ACTIVE` | empty (set when a key is added / box starts) |
| `MODE` | `auto` (Instabox tunnel mode) |
| `CUSTOM_URL` | empty |
| Slots | `acc1` → `openibox-1`, `acc2` → `openibox-2`, `acc3` → `openibox-3` |
| Guard cycle | every 120 seconds |
| 9router port | `20128` (override with `OPENIBOX_ROUTER_PORT`) |
| Config path | `~/.config/openibox/ibox.env` (override with `OPENIBOX_HOME`) |
| State/log/lock | `~/.local/state/openibox` (override with `OPENIBOX_STATE_DIR`) |

## Notes

- Single-active: only one box runs; the others are suspended.
- Auto-failover: on limit, dead tunnel, or unhealthy endpoint, the guard switches to the next account.
- Health check: guard verifies both cloudflared tunnel (`/api/health`) AND 9router upstream (`/v1/models`) before declaring a box healthy.
- Parallel account checks: `status` and `doctor` check all accounts concurrently (up to 8 workers).
- Adaptive terminal output: all output adapts to terminal width (Termux narrow, Ubuntu wide), with ANSI-safe truncation.
- Guard log visible: `openibox doctor` shows the last 5 guard log lines.
- Guard state tracking: guard only logs when account state changes (no duplicate spam every 120s).
- Key validation: `openibox key` validates prefix (`ibk_`), minimum length, and no spaces before calling Instabox API.
- No key overwrite: adding a key never overwrites an existing slot; if all slots are used, a new `accN` slot is created.
- Keep-alive: guard pings the tunnel (`/api/health`) every cycle (2 minutes) so Instabox does not auto-suspend an idle box; suspended boxes are resumed before failover.
- Opencode config: supports `opencode.json` and `opencode.jsonc`; JSONC comments are preserved when updating `baseURL`.
- Config lives in `~/.config/openibox/ibox.env` (mode 600, atomic writes, never committed). Override with `OPENIBOX_HOME`. State/log/lock live in `~/.local/state/openibox` (override with `OPENIBOX_STATE_DIR`).
- Persistence: run `openibox enable` to set up the guard across reboot/login via systemd user service, cron @reboot, or shell profile hook. Without it, run `openibox on` again after a reboot.
- Uninstall: `openibox uninstall --yes` removes binaries, guard loop, systemd unit, cron entry, shell hook, and state; add `--purge` to remove config too.

## Known Limitations

- **trycloudflare URLs are ephemeral**: tunnel URLs change after box restart; DNS propagation can take time. `openibox` refreshes automatically but there is a brief downtime window.
- **Guard is not reboot-persistent on all hosts**: on systems without systemd as PID 1 or cron, run `openibox enable` to set up the shell profile hook, or run `openibox on` manually after reboot.
- **API keys stored in plain text**: `ibox.env` is mode 600 but not encrypted. Do not commit or share it.
- **Linux only**: uses `libc`/`termios`/`flock`; Windows is not supported.
- **Multi-account failover needs ≥2 keys**: only accounts with valid `ibk_` keys can be activated. Failover requires at least 2 configured accounts.
- **Opencode session restart needed**: after tunnel URL changes, restart/reload the active Opencode session to use the new endpoint.

## Testing

```bash
cargo test
```

The suite includes unit tests (config/atomic writes, ANSI-safe UI, health checks, JSONC patching, lock, CLI parsing, key slot selection, uninstall helpers) and integration tests using a fake `instabox` binary. See [TESTING.md](TESTING.md) for manual test procedures.

## License

MIT
