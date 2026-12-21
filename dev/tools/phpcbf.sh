#!/usr/bin/env bash
# phpcbf (auto-fix WPCS violations) for plugin/, run in the local php container.
set -euo pipefail
T="$HOME/server/tools/phpcs"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
podman run --rm --user 0 -v "$T":/t:ro,z -v "$ROOT/plugin":/src:z docker.io/library/wordpress:cli-php8.3 \
 php /t/phpcbf.phar --runtime-set installed_paths /t/WordPress-Coding-Standards,/t/PHPCSUtils,/t/PHPCSExtra --standard=WordPress --extensions=php /src || true
