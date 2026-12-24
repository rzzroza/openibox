# Release Process

Every user-facing change bumps the version by a small amount (patch for fixes/
small features, minor for larger features, major for breaking changes).

## Steps

1. Update version in `Cargo.toml` (e.g. `0.2.1` -> `0.2.2`).
2. Add a matching `## [x.y.z] - YYYY-MM-DD` section at the top of `CHANGELOG.md`.
3. Update any explicit version strings in docs/tests (`README.md`, `TESTING.md`).
4. Run checks:
   ```bash
   cargo fmt --check
   cargo clippy --all-targets --locked -- -D warnings
   cargo test --locked
   cargo build --release --locked
   bash -n install.sh
   ```
5. Commit, tag, and push:
   ```bash
   git add -A
   git commit -m "chore: release vX.Y.Z"
   git tag -a vX.Y.Z -m "Release X.Y.Z"
   git push origin master
   git push origin vX.Y.Z
   ```
6. Pushing the tag triggers `.github/workflows/release.yml`, which builds
   `x86_64`/`aarch64` Linux binaries with `.sha256` checksums and creates the
   GitHub Release.
7. Verify the release assets and checksum:
   ```bash
   sha256sum -c openibox-x86_64-unknown-linux-gnu.sha256
   ./openibox-x86_64-unknown-linux-gnu --version
   ```
