# Contributing to Keytier

Thanks for helping. Keytier handles security-sensitive data, so a few rules come first:

- **Never** commit or attach real bittings, pinning charts, `.keytier` files or passphrases — not in
  code, tests, issues or screenshots. Use the fictional sample school (`keytier sample`).
- Report vulnerabilities privately (see [SECURITY.md](SECURITY.md)).

## Development setup

You need Rust (stable), Node.js 22 and, on Linux, the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
cargo test --workspace                 # all Rust tests
cd app && npm ci && npm run tauri dev  # desktop app with hot reload
```

For the web build and end-to-end tests:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cd app && npm run build:web && npx playwright install chromium && npx playwright test
```

## Before you open a pull request

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check licenses bans sources
cd app && npm run check && npx playwright test
```

- Keep the engine (`crates/keytier-core`) free of platform dependencies so it still compiles to WebAssembly.
- New engine behaviour needs tests; anything that changes keys or cylinders should keep the
  "no unintended access" invariant tested across many seeds.
- Add a line under **Unreleased** in `CHANGELOG.md` for user-visible changes.
- UI screenshots in `docs/images` are regenerated with `npm run screenshots` (web build served on port 4173).

## Project layout

| Path | What |
| --- | --- |
| `crates/keytier-core` | Engine (Apache-2.0) |
| `crates/keytier-cli` | `keytier` CLI |
| `crates/keytier-wasm` | WebAssembly bindings |
| `app/src` | Svelte UI |
| `app/src-tauri` | Desktop shell |
| `scripts/` | Version and build helpers |

## Releasing (maintainers)

1. `scripts/version.sh bump X.Y.Z`
2. Move the **Unreleased** notes into a `## [X.Y.Z] - YYYY-MM-DD` section of `CHANGELOG.md` and update the links.
3. `scripts/version.sh check vX.Y.Z`
4. Commit, then `git tag -a vX.Y.Z -m "Keytier vX.Y.Z"` and `git push --follow-tags`.

The release workflow builds and publishes everything from the tag. Without a local push you can also run
**Actions → Release → Run workflow** with `vX.Y.Z`: it checks the versions and changelog, creates the
annotated tag on the selected branch, and releases from it.

## License

By contributing you agree that your contributions to `crates/keytier-core` are licensed under Apache-2.0
and everything else under GPL-3.0-or-later.
