# ZeonYar relay

Tiny PHP service that holds the only FCM credential. The plugin (option wpyar_relay_url + wpyar_relay_secret) POSTs a signed event to /v1/push (HMAC-SHA256 in X-Wpyar-Signature, 5 min replay window); the relay sends FCM HTTP v1 messages with a deep link wpyar://<type>/<object_id>.

Run: WPYAR_RELAY_SECRETS=secret1,secret2 [FCM_SERVICE_ACCOUNT=/path/sa.json] php -S 0.0.0.0:8080 index.php
Without a service account it runs dry-run (logs only). Test: bash relay/test.sh (podman). iOS push needs an Apple account; the app polls /events as fallback.
