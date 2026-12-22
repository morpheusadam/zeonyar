<p align="center">
  <img src="docs/brand/zeonyar/readme-hero.png" alt="ZeonYar: manage your WordPress and WooCommerce site from your phone" width="100%">
</p>

<p align="center">
  <a href="https://github.com/morpheusadam/zeonyar/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/morpheusadam/zeonyar?color=F87B16&label=release"></a>
  <a href="LICENSE"><img alt="License: GPL-2.0-or-later" src="https://img.shields.io/badge/license-GPL--2.0--or--later-363636"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-Android%20%C2%B7%20iPhone%20(web%20app)%20%C2%B7%20Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-F87B16">
</p>

<p align="center"><b>English</b> | <a href="README.fa.md">فارسی</a></p>

# ZeonYar

ZeonYar is a free, open-source app that lets you run a WooCommerce shop and a WordPress site from your phone. Install the **ZeonYar Connect** plugin, scan a QR code, and your orders, products, stock and posts are in your pocket. Your phone talks directly to your own site.

## Features

### WooCommerce

- **Orders:** search, filter, change status, add notes, call, message or email the customer.
- **Products:** edit price and stock in a few taps, enable or disable a product, create one from a photo.
- **Instant new-order alerts** on Android, plus low-stock alerts.
- **Dashboard** with sales figures and charts for the day, week and month.

### WordPress

- **Posts and pages:** a full editor with categories, featured image, scheduling, preview and an offline draft queue.
- **Comments:** read, approve, reply or trash from the phone.
- **Form messages:** entries from your contact forms arrive as notifications.
- **Media upload** from the camera or gallery.

### Working with your team and clients

- **Two-way chat** between the WordPress dashboard and the app, with messages and file sharing.
- **Projects:** invoices, checklists and a done list for each job.
- **Several sites** in one app, switched in one tap.
- **Security alerts:** new admin user, bursts of failed logins, signs of a hack, domain and hosting expiry.
- **Interface:** English and Persian (right-to-left), light and dark themes.

## Screenshots

| Dashboard | Orders | Products | Order detail |
|---|---|---|---|
| ![Dashboard](docs/screenshots/app/01-dashboard.png) | ![Orders](docs/screenshots/app/02-orders.png) | ![Products](docs/screenshots/app/03-products.png) | ![Order detail](docs/screenshots/app/04-order-detail.png) |

| Notifications | Posts | Editor | More |
|---|---|---|---|
| ![Notifications](docs/screenshots/app/05-notifications.png) | ![Posts](docs/screenshots/app/06-posts.png) | ![Editor](docs/screenshots/app/07-editor.png) | ![More](docs/screenshots/app/08-more.png) |

The plugin side, in the WordPress admin:

| Connect | Notifications | Security |
|---|---|---|
| ![Connect](docs/screenshots/plugin/en-connect.png) | ![Notifications](docs/screenshots/plugin/en-notifications.png) | ![Security](docs/screenshots/plugin/en-security.png) |

## Install

You need two parts: the plugin on your site and the app on your phone.

**1. Plugin.** Download `zeonyar-connect.zip` from the [Releases page](https://github.com/morpheusadam/zeonyar/releases/latest). In WordPress go to **Plugins > Add New > Upload Plugin**, choose the zip, install and activate.

**2. App.**

- **Android:** download `zeonyar-1.0.0.apk` from the Releases page and open it. Your phone may ask once to allow installs from your browser or file manager.
- **iPhone:** a native iOS install needs a paid Apple developer account, so ZeonYar runs as an installable web app. Open `https://YOURSITE/wpyar-app/` in Safari, tap Share, then **Add to Home Screen**. Step by step: [docs/install-iphone.md](docs/install-iphone.md). An unsigned `.ipa` is also attached to each release for people who sideload.
- **Windows:** download `ZeonYar_1.0.0_x64-setup.exe` or `ZeonYar_1.0.0_x64_en-US.msi`. The installer is unsigned, so SmartScreen may warn you: click **More info**, then **Run anyway**.
- **macOS:** download `ZeonYar_1.0.0_aarch64.dmg` (Apple silicon) or `ZeonYar_1.0.0_x64.dmg` (Intel). The app is unsigned: right-click it, choose **Open**, then confirm.
- **Linux:** built by CI and attached to the release when available.

Check downloads against `SHA256SUMS` on the same page.

## Pairing

1. In WordPress open **ZeonYar > Connect**. A QR code appears.
2. In the app tap **Add site** and scan the QR code. A saved QR image from the gallery works too.
3. No camera? Type the pairing code shown next to the QR, or enter the site address and sign in.

Every phone gets its own token. You can see all paired phones in the plugin and revoke any one of them.

On an iPhone the steps are the same: install the plugin, open the web app in Safari, add it to the Home Screen, then scan the QR code from inside it.

## Good to know

- **Push notifications and VPN.** Push goes through Google's Firebase Cloud Messaging (FCM). In Iran, FCM is usually blocked, so a phone there needs a VPN running to receive instant alerts. Without one, ZeonYar still works and fetches news each time you open it.
- **Checklists are global.** A checklist belongs to the site, not to one client or project. Everyone with access sees the same lists.
- **Give your site a real cron.** Reminders, expiry alerts and the daily summary run on WordPress cron. WP-Cron only fires when someone visits the site, so a quiet site runs them late. Add a real server cron that calls `wp-cron.php` every few minutes, or make sure the site gets regular traffic.

## Privacy and security

- The app talks straight to your site over HTTPS. ZeonYar has no cloud account and no analytics.
- Each phone holds its own token. Revoking one phone leaves the others working.
- Secrets on the phone are encrypted, with the key kept in the Android Keystore.
- App lock with biometrics or PIN, request rate limiting and an audit log are built in. You can make a phone read-only or limit what it may do.
- Push notifications are optional. They go through a small relay that you host yourself (`relay/`) and Firebase Cloud Messaging. Without it, the app still works and checks for news when you open it.

To report a vulnerability, read [SECURITY.md](SECURITY.md) and use a private report.

## Requirements

| Item | Value |
|---|---|
| WordPress | 6.4 or newer |
| PHP | 8.1 or newer |
| WooCommerce | Optional, needed for the shop screens |
| Android | 7.0 (API 24) or newer |
| Site | Reachable from the internet over HTTPS |

## Built with

- [Tauri 2](https://tauri.app) for the app shell on Android and desktop
- [Leptos](https://leptos.dev) and Rust (WebAssembly) for the interface
- PHP 8.1+ and the WordPress REST API for the ZeonYar Connect plugin
- Firebase Cloud Messaging and a small PHP relay for push
- Playwright for end-to-end tests

## Build from source

```bash
./dev/tools/build-plugin-zip.sh   # plugin zip
./dev/tools/build-release.sh      # signed Android APK/AAB + plugin zip
./check.sh                        # lint and tests
```

You need Rust, the Android SDK and NDK, a JDK, and your own signing keystore for release builds.

| Folder | Content |
|---|---|
| `app/` | The app: Tauri 2 with a Leptos interface, written in Rust |
| `plugin/` | ZeonYar Connect, the WordPress plugin (PHP 8.1+) |
| `relay/` | Optional push relay (PHP) |
| `docs/` | API contract, notification docs, brand files |
| `design/` | Design tokens and fonts |
| `e2e/` | Playwright end-to-end tests |

## Roadmap

- Google Play listing.
- Native iPhone app once an Apple developer account is available.
- More WooCommerce screens: coupons, refunds, customers.
- Home-screen widgets for sales and pending orders.

## Contributing

Bug reports and pull requests are welcome through [GitHub issues](https://github.com/morpheusadam/zeonyar/issues). Read [CONTRIBUTING.md](CONTRIBUTING.md) first.

## License

Released under the [GPL-2.0-or-later](LICENSE) license.

<!-- jala:footer:start -->
---

### Connect & support

- Website: [bineret.com](https://bineret.com)
- Telegram: [@Bineretweb](https://t.me/Bineretweb)
- GitHub: [@morpheusadam](https://github.com/morpheusadam)
- Donate (crypto: USDT, BTC, ETH): https://github.com/morpheusadam/.github/blob/main/DONATE.md

If this project is useful to you, a star helps other people find it.
<!-- jala:footer:end -->
