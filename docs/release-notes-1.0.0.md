## ZeonYar 1.0.0

First public release of ZeonYar: a free, open-source WordPress and WooCommerce admin app for your phone, plus the ZeonYar Connect plugin it pairs with.

### Highlights
- Pair with one QR scan. Each phone gets its own revocable token.
- WooCommerce: orders, products, quick price and stock edits, sales dashboard.
- WordPress: posts with scheduling and an offline draft queue, pages, comments, form entries, media upload.
- Instant Android notifications for new orders, form entries, low stock, domain and hosting expiry, and security events.
- iPhone web app: open the ZeonYar link in Safari and add it to the Home Screen (no App Store needed). See `docs/install-iphone.md`.
- Persian (RTL) and English, light and dark, app lock with biometrics or PIN, multiple sites.

### Files
| File | Use |
|---|---|
| `zeonyar-1.0.0.apk` | Android app (Android 7.0+) |
| `zeonyar-connect.zip` | WordPress plugin (ZeonYar Connect), install via Plugins > Add New > Upload; the iPhone web app is bundled in it |
| `ZeonYar_1.0.0_x64-setup.exe`, `ZeonYar_1.0.0_x64_en-US.msi` | Windows desktop app (unsigned) |
| `ZeonYar_1.0.0_aarch64.dmg`, `ZeonYar_1.0.0_x64.dmg` | macOS desktop app, Apple silicon and Intel (unsigned) |
| `SHA256SUMS` | Checksums: `sha256sum -c SHA256SUMS` |

### Install
1. Upload and activate the plugin, then open **ZeonYar > Connect**.
2. Android: install the APK, open the app and scan the QR code. iPhone: scan the iPhone QR with the Camera and add the page to your Home Screen.

3. Windows and macOS builds are unsigned. Windows: SmartScreen shows a warning, click **More info**, then **Run anyway**. macOS: right-click the app, choose **Open**, then confirm.
### Requirements
WordPress 6.4+, PHP 8.1+, Android 7.0+ or iOS 16.4+ (Safari). WooCommerce is optional.

### Known limitations
Instant Android notifications need a deployed relay and a Firebase project. Not on Google Play yet.

Full changelog: [CHANGELOG.md](https://github.com/morpheusadam/zeonyar/blob/main/CHANGELOG.md)
