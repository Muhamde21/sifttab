# Contributing

Thank you for contributing to this open-source project!

## License

Unless explicitly stated otherwise, contributions are dual-licensed under **MIT OR Apache-2.0** (`LICENSE-MIT` and `LICENSE-APACHE`).

## Development Checks

Before opening a pull request, run:

```powershell
cargo clippy -- -D warnings
cargo test
cargo build --release
```

## Releases & Update Notifications

1. Update `version` in `Cargo.toml`.
2. Update `GITHUB_REPO` in `src/updater.rs` to your `owner/repo`.
3. Push a tag matching `v*.*.*` (for example `git tag v0.2.0 && git push origin v0.2.0`).
4. GitHub Actions (`.github/workflows/release.yml`) automatically builds `lite-browser.exe`, generates its SHA-256 checksum, and publishes the Release. Existing users receive a single calm, dismissible update notification on startup.
