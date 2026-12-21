# Changelog

All notable changes to this project are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [1.0.0] - 2026-12-21

First public release. The app was called WPyar during development and is now ZeonYar; the plugin is ZeonYar Connect.

### Added
- Android app (Tauri 2 + Leptos, Android 7.0+) and the WordPress plugin ZeonYar Connect, released together.
- Pairing by QR code, pairing code or site address. One token per phone, revocable from the plugin.
- WooCommerce: orders (search, filter, status change, notes, call, message or email the customer), products (quick price and stock edit, enable or disable, create from a photo), new-order and low-stock alerts, dashboard with sales figures and charts.
- WordPress: posts with editor, categories, featured image, scheduling, preview and offline draft queue; pages, comments, form messages and media upload.
- Two-way chat between the WordPress dashboard and the app, with file sharing.
- Projects with invoices, checklists and a done list.
- Security alerts: new admin user, bursts of failed logins, signs of a hack, domain and hosting expiry.
- Several sites in one app, English and Persian (RTL) interface, light and dark themes.
- App lock with biometrics or PIN, request rate limiting and an audit log in the plugin.
- iPhone support as an installable web app served by the plugin at `/wpyar-app/`, plus an unsigned `.ipa` for sideloading.
- Windows, macOS and Linux desktop builds produced by CI.
- Optional push relay (PHP, Firebase Cloud Messaging) in `relay/`.

### Known limitations
- No native iOS release; that needs a paid Apple developer account. Use the web app on iPhone.
- Desktop builds and the `.ipa` come from CI and are less tested than the Android app.
- Push notifications need a deployed relay and a Firebase project.
- Not on Google Play yet; install the APK from the Releases page.

[1.0.0]: https://github.com/morpheusadam/zeonyar/releases/tag/v1.0.0
