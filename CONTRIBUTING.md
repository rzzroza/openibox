# Contributing to openibox

Thanks for your interest. Please follow these guidelines to keep the project
clean and reviewable.

## Development Setup

Requirements: Rust **1.88+** (see `rust-toolchain.toml`), Linux, `bash`.

```bash
git clone https://github.com/rzzroza/openibox.git
cd openibox
cargo test --locked
cargo build --release --locked
```

The integration tests use a fake `instabox` binary and temporary
`HOME`/`OPENIBOX_HOME`/`OPENIBOX_STATE_DIR`; they do not call the network or
touch your real config.

## Checks Before a PR

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
bash -n install.sh
shellcheck install.sh
```

## Guidelines

- Keep the CLI **pure Rust**; do not add Python or other runtime dependencies.
- Keep commands compatible with the documented config format and exit codes
  (`0` success, `1` runtime/validation failure, `2` usage error).
- Add tests for new behavior (unit tests for pure logic, integration tests in
  `tests/` for CLI flows).
- Never commit real API keys or secrets. Use obviously fake fixtures.
- Update `README.md`, `TESTING.md`, and `CHANGELOG.md` when user-facing behavior
  changes.
- Keep user-facing messages in English.
- Use conventional commit messages (`feat:`, `fix:`, `docs:`, `test:`,
  `chore:`).

## Pull Requests

- Keep changes focused; explain the why, not just the what.
- Link related issues and note any breaking changes or migration steps.
- By contributing, you agree that your contributions are licensed under the MIT
  License.
