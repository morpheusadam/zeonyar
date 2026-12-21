#!/bin/sh
# Seeds the LOCAL dev WordPress only. Run: podman compose -f dev/compose.yaml --profile tools run --rm cli sh /seed.sh
set -e
WPBIN=$(which wp)
wp() { php -d memory_limit=1024M "$WPBIN" "$@"; }
wp core is-installed 2>/dev/null || wp core install --url=http://localhost:8089 --title="ZeonYar Dev" --admin_user=admin --admin_password=admin-dev-only --admin_email=dev@example.test --skip-email
wp plugin install woocommerce contact-form-7 flamingo --activate
wp user create editor editor@example.test --role=editor --user_pass=editor-dev-only 2>/dev/null || true
wp user create manager manager@example.test --role=shop_manager --user_pass=manager-dev-only 2>/dev/null || true
i=1; while [ $i -le 30 ]; do wp post create --post_title="Sample post $i" --post_content="<p>Sample body $i</p>" --post_status=publish >/dev/null; i=$((i+1)); done
i=1; while [ $i -le 40 ]; do wp wc product create --name="Product $i" --regular_price=$((i+5)).00 --manage_stock=true --stock_quantity=$((i%9)) --user=admin >/dev/null; i=$((i+1)); done
st="pending processing on-hold completed cancelled refunded"
i=1; while [ $i -le 60 ]; do s=$(echo $st | cut -d' ' -f$((i%6+1))); wp wc shop_order create --status=$s --billing='{"first_name":"Test","last_name":"User'$i'","email":"c'$i'@example.test"}' --line_items='[{"product_id":1,"quantity":1}]' --user=admin >/dev/null 2>&1 || true; i=$((i+1)); done
wp comment generate --count=12 --format=ids >/dev/null 2>&1 || true
echo SEED_DONE
