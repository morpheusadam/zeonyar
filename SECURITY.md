# Security policy

## Supported versions

Only the latest release receives security fixes.

| Version | Supported |
|---|---|
| 1.0.x | yes |
| older | no |

## Reporting a vulnerability

Please do not open a public issue for security problems.

Use GitHub's private reporting: go to the **Security** tab of this repository and choose **Report a vulnerability**. Include what you found, the affected component (app, plugin or relay), steps to reproduce, and the version.

You can expect an answer within a few days. Once a fix is released, the report can be made public and you will be credited if you want to be.

## Scope

In scope: the Android/iOS app, the ZeonYar Connect plugin (REST API, pairing, tokens, permissions) and the push relay.

Out of scope: problems in WordPress, WooCommerce or third-party plugins themselves, and attacks that need an already compromised admin account or an unlocked phone.

## Design notes

- One token per phone, stored encrypted on the device with a key in the Android Keystore.
- Tokens can be revoked per phone from the plugin, and permissions can be limited or set to read-only.
- Rate limiting and an audit log are built into the plugin.
