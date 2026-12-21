#!/usr/bin/env bash
# Relay self-test: starts the relay in a php container (dry-run), checks health, bad signature, good signature.
set -euo pipefail
cd "$(dirname "$0")"
IMG=docker.io/library/wordpress:cli-php8.3
NAME=wpyar-relay-test
podman rm -f $NAME >/dev/null 2>&1 || true
podman run -d --name $NAME -p 18080:8080 -e WPYAR_RELAY_SECRETS=testsecret -v "$PWD":/app:ro,z -w /app --entrypoint php $IMG -S 0.0.0.0:8080 index.php >/dev/null
trap 'podman rm -f $NAME >/dev/null 2>&1' EXIT
for _ in $(seq 1 120); do curl -fs --max-time 2 127.0.0.1:18080/health >/dev/null 2>&1 && break; sleep 0.5; done
fail=0
chk() { [ "$2" = "$3" ] && echo "PASS $1" || { echo "FAIL $1: got $2 want $3"; fail=1; }; }
chk health "$(curl -s 127.0.0.1:18080/health)" '{"ok":true,"fcm":"dry-run"}'
body="{\"site\":\"http://x\",\"event\":{\"id\":1,\"type\":\"order\",\"object_id\":9,\"title\":\"t\",\"body\":\"b\"},\"devices\":[{\"platform\":\"android\",\"token\":\"tok\"}],\"ts\":$(date +%s)}"
chk bad-sig "$(curl -s -o /dev/null -w '%{http_code}' -X POST -H 'X-Wpyar-Signature: nope' -d "$body" 127.0.0.1:18080/v1/push)" 401
sig=$(printf '%s' "$body" | openssl dgst -sha256 -hmac testsecret | awk '{print $NF}')
chk good-sig "$(curl -s -X POST -H "X-Wpyar-Signature: $sig" -d "$body" 127.0.0.1:18080/v1/push)" '{"sent":1}'
old="${body/\"ts\":[0-9]*/\"ts\":1}"
sig2=$(printf '%s' "$old" | openssl dgst -sha256 -hmac testsecret | awk '{print $NF}')
chk stale-ts "$(curl -s -o /dev/null -w '%{http_code}' -X POST -H "X-Wpyar-Signature: $sig2" -d "$old" 127.0.0.1:18080/v1/push)" 400
nb="${body/\"ts\"/\"nonce\":\"n$RANDOM$RANDOM\",\"ts\"}"
sn=$(printf "%s" "$nb" | openssl dgst -sha256 -hmac testsecret | awk "{print \$NF}")
chk nonce-first "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "X-Wpyar-Signature: $sn" -d "$nb" 127.0.0.1:18080/v1/push)" 200
chk nonce-replay "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "X-Wpyar-Signature: $sn" -d "$nb" 127.0.0.1:18080/v1/push)" 409
big=$(head -c 70000 /dev/zero | tr "\0" a)
chk too-large "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "X-Wpyar-Signature: x" -d "$big" 127.0.0.1:18080/v1/push)" 413
exit $fail
