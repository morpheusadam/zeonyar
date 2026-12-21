# Deploying the push relay (shared hosting, no secrets in git)

Live test deployment: `https://example.com/zeoyar-relay` (plugin option `wpyar_relay_url`, no trailing slash).

## Layout
- `public_html/zeoyar-relay/` : `index.php`, `lib.php`, `.htaccess` (from this folder). The `.htaccess` denies `lib.php` and listings; only `/health` and `/v1/push` reach `index.php`.
- `~/zeonyar-relay-private/config.php` (outside the web root, chmod 600):
  `<?php return array( 'secrets' => '<hex HMAC secret>', 'service_account' => '/home/<user>/zeonyar-relay-private/fcm-sa.json' );`
  Env vars `WPYAR_RELAY_SECRETS` / `FCM_SERVICE_ACCOUNT` win over the file. `WPYAR_RELAY_CONFIG` overrides the file path.
- Service-account JSON: same private folder, chmod 600. Never in git, never under public_html.

## Steps
1. Copy `index.php`, `lib.php`, `.htaccess` into `public_html/zeoyar-relay/`.
2. Create the private config with a random secret (`openssl rand -hex 32`).
3. On the WordPress site: `wp option update wpyar_relay_url https://<domain>/zeoyar-relay` and `wp option update wpyar_relay_secret <same secret>`.
4. Without `service_account` the relay runs in dry-run mode (`/health` shows `"fcm":"dry-run"`, pushes return `{"sent":N}` but nothing reaches Google). Add the SA key to go live (`"fcm":"live"`).
5. Verify: `GET /health` is 200; a correctly HMAC-signed `POST /v1/push` is 200; a wrong signature is 401.

## Firebase (free Spark plan)
Project `zeoyar-78b85`, Android app `app.wpyar`. The client config (project id, app id, API key) is compiled into `app/plugins/notify/android/.../Push.kt` (public values). The relay needs a service-account key with the "Firebase Cloud Messaging API Admin" / FCM sender role. If key creation is blocked by the organisation policy `iam.disableServiceAccountKeyCreation`, an org admin must override it for the project first.

## Message format
Android gets a data-only high-priority message (title, body, type, object_id, event_id, link). The app treats it as a wake-up and runs one expedited poll, so the poller stays the only notification source (no duplicates).
