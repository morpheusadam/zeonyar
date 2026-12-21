#!/usr/bin/env bash
# phpcs (WordPress Coding Standards) for plugin/, run in the local php container. Tools live in ~/server/tools/phpcs.
set -euo pipefail
T="$HOME/server/tools/phpcs"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
[ -d "$ROOT/plugin" ] || { echo "no plugin dir"; exit 0; }
podman run --rm -v "$T":/t:ro,z -v "$ROOT/plugin":/src:ro,z docker.io/library/wordpress:cli-php8.3 sh -c \
 "php /t/phpcs.phar --config-set installed_paths /t/WordPress-Coding-Standards,/t/PHPCSUtils,/t/PHPCSExtra >/dev/null 2>&1 || true; php /t/phpcs.phar --runtime-set installed_paths /t/WordPress-Coding-Standards,/t/PHPCSUtils,/t/PHPCSExtra --standard=WordPress --extensions=php --ignore=vendor,tests /src"
