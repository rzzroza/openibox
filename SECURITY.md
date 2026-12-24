# Security Policy

## Supported Versions

| Version | Supported |
|---------|-----------|
| 0.2.x   | Yes       |
| < 0.2   | No        |

## Reporting a Vulnerability

Please **do not** open a public issue for security problems. Report privately via
GitHub Security Advisories on the repository (`Security` → `Report a vulnerability`)
or contact the maintainer listed in `Cargo.toml`.

Include:
- affected version and command used,
- reproduction steps / proof of concept,
- impact assessment (what an attacker could read/modify),
- any suggested fix.

We aim to acknowledge reports within 72 hours.

## Security Model & Known Risks

- **API keys are stored in plain text** in `~/.config/openibox/ibox.env` (mode `0600`).
  The file is git-ignored and never logged, but anyone with read access to your
  home directory can read it. Rotate keys in Instabox if a machine is compromised.
- Backups (`~/.config/openibox/9router-backup.tgz`) may contain 9router provider
  secrets; they are written with mode `0600`.
- OpenCode config edits create a `*.bak` backup (mode `0600`) before modifying the file.
- `openibox key` passes API keys to the `instabox` CLI via the
  `INSTABOX_API_KEY` environment variable, not command-line arguments.
- The bootstrap step on a new sandbox installs `9router` via npm and downloads
  `cloudflared` from GitHub Releases. Pin versions with
  `OPENIBOX_9ROUTER_VERSION` / `OPENIBOX_CLOUDFLARED_VERSION` and verify the
  download with `OPENIBOX_CLOUDFLARED_SHA256` for stricter supply-chain control.
- Only use trusted `instabox` binaries on `PATH`; openibox executes it with your
  sandbox credentials.
