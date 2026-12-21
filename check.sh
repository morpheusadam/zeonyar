#!/usr/bin/env bash
# ZeonYar gate. Prints pass/fail lines only.
set -u
cd "$(dirname "$0")"
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
fail=0
step(){ local n="$1"; shift; if "$@" >/tmp/wpyar-check.$$ 2>&1; then echo "PASS $n"; else echo "FAIL $n"; tail -15 /tmp/wpyar-check.$$; fail=1; fi; }
if [ -f app/Cargo.toml ]; then
  # src-tauri needs webkit2gtk (not on this host): it is built by the Android build, not here.
  PK="-p wpyar-core -p wpyar-ui -p wpyar-native"
  step cargo-fmt bash -c 'cd app && cargo fmt --all --check'
  step cargo-clippy bash -c "cd app && flock /tmp/wpyar-build.lock cargo clippy $PK --all-targets -- -D warnings"
  step cargo-clippy-wasm bash -c "cd app && flock /tmp/wpyar-build.lock cargo clippy -p wpyar-ui --target wasm32-unknown-unknown -- -D warnings"
  step cargo-test bash -c "cd app && flock /tmp/wpyar-build.lock cargo test $PK"
else echo "SKIP app (no app yet)"; fi
# the release CSP has no unsafe-eval: eval / new Function in the UI = blank screen on the phone (Wave 2 white-screen bug)
step no-eval bash -c '! grep -rnE "Function::new|js_sys::eval" app/ui/src --include=*.rs | grep -v "^app/ui/src/glue.rs:[0-9]*://!"'
# the bundled plugin zip must match plugin/ (deterministic build)
step plugin-zip bash -c 'bash dev/tools/build-plugin-zip.sh && git diff --quiet -- app/src-tauri/assets'
PHPIMG=docker.io/library/wordpress:cli-php8.3
step php-lint bash -c "podman run --rm -v $PWD/plugin:/p:ro,z $PHPIMG sh -c 'find /p -name \"*.php\" -print0 | xargs -0 -n1 php -l >/dev/null'"
if command -v shellcheck >/dev/null; then step shellcheck shellcheck check.sh dev/seed.sh e2e/run.sh; else echo "SKIP shellcheck (not installed)"; fi
[ -f dev/tools/phpcs.sh ] && step phpcs bash dev/tools/phpcs.sh
[ -f plugin/phpunit.xml ] && podman ps --format '{{.Names}}' | grep -q wpyar-dev_wp_1 && step phpunit bash dev/tools/phpunit.sh || echo "SKIP phpunit (dev stack down)"
if command -v npm >/dev/null && command -v trunk >/dev/null; then step e2e bash -c "cd e2e && ./run.sh --reporter=line"; else echo "SKIP e2e (npm/trunk missing)"; fi
exit $fail
