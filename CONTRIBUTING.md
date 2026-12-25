# Contributing to ZeonYar

Thanks for helping. Bug reports, ideas and pull requests are all welcome.

## Before you start

- Search existing issues first.
- For anything bigger than a small fix, open an issue to talk it through before writing code.
- Security problems: see [SECURITY.md](SECURITY.md). Do not file them as public issues.

## Repository layout

| Folder | Content |
|---|---|
| `app/` | Mobile app: Rust workspace (core, native, ui with Leptos, src-tauri, plugins) |
| `plugin/wpyar/` | WordPress plugin ZeonYar Connect (PHP 8.1+) |
| `relay/` | Optional PHP push relay |
| `docs/` | API contract (`api.yaml`) and notification docs |
| `design/` | Design tokens, fonts, logo |
| `e2e/` | Playwright end-to-end tests |
| `dev/` | Dev environment and build scripts |

## Development

```bash
./check.sh                        # lint and tests for app and plugin
./dev/tools/build-plugin-zip.sh   # build the plugin zip
./dev/tools/build-release.sh      # signed Android build (needs your own keystore)
```

You need a recent stable Rust toolchain, Node.js (for e2e), PHP 8.1+ with Composer (for plugin tests), and for Android builds the Android SDK, NDK and a JDK. `dev/compose.yaml` starts a local WordPress for testing.

## Pull requests

- Keep changes focused: one topic per pull request.
- Run `./check.sh` and make sure it passes.
- Follow the WordPress coding standards in the plugin (`dev/tools/phpcs.sh`) and `cargo fmt` / `cargo clippy` in the app.
- Add or update tests when behaviour changes, and update `docs/api.yaml` when the REST API changes.
- Describe what changed and why. Screenshots help for UI changes.

## License

By contributing you agree that your contribution is licensed under GPL-2.0-or-later, the same as the project.
