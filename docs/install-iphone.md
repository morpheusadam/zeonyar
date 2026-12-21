# ZeonYar on iPhone

A native iOS app needs a paid Apple developer account, so on iPhone ZeonYar runs as an installable web app. It is served by the ZeonYar Connect plugin on your own site.

1. Install and activate the ZeonYar Connect plugin on your WordPress site.
2. On the iPhone, open `https://YOURSITE/wpyar-app/` in **Safari**. Other iOS browsers cannot add web apps to the Home Screen.
3. Tap the **Share** button, then **Add to Home Screen**, then **Add**.
4. Open ZeonYar from the new icon. Choose **Add site**, then enter the pairing code from **ZeonYar > Connect** in WordPress, or the site address.

Notes:

- Scanning the QR code needs the camera permission. If you decline it, use the pairing code.
- Push notifications on iPhone web apps need iOS 16.4 or newer and the app added to the Home Screen. Without push, the app shows news when you open it.
- For sideloading, an unsigned `.ipa` is attached to each release. You sign it yourself with your own Apple ID.

Problems? Open an issue at https://github.com/morpheusadam/zeonyar/issues.
