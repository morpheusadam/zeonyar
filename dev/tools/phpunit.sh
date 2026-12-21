#!/usr/bin/env bash
# PHPUnit for plugin/: runs inside a one-off container against the real dev WordPress (dev/compose.yaml must be up).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
PU="$HOME/server/tools/phpunit/phpunit.phar"
[ -f "$PU" ] || { echo "phpunit.phar missing: $PU"; exit 1; }
podman ps --format '{{.Names}}' | grep wpyar-dev_wp_1 >/dev/null || { echo "dev stack not running (cd dev && podman compose up -d)"; exit 1; }
podman run --rm --network wpyar-dev_default --user 33:33 \
  -e WORDPRESS_DB_HOST=db -e WORDPRESS_DB_NAME=wp -e WORDPRESS_DB_USER=wp -e WORDPRESS_DB_PASSWORD=wp-dev-only \
  -v wpyar-dev_wpdata:/var/www/html \
  -v "$ROOT/plugin/wpyar":/var/www/html/wp-content/plugins/wpyar:ro,z \
  -v "$ROOT/docs":/docs:ro,z -v "$ROOT/plugin/tests":/tests:ro,z -v "$ROOT/plugin/phpunit.xml":/phpunit.xml:ro,z \
  -v "$PU":/phpunit.phar:ro,z -w / \
  docker.io/library/wordpress:6-php8.3-apache php -d memory_limit=512M /phpunit.phar -c /phpunit.xml "$@"
