<?php
/**
 * Plugin Name: ZeonYar Connect
 * Description: Companion plugin for the ZeonYar mobile app: QR pairing, per-device tokens, REST API, notifications queue.
 * Version: 1.1.0
 * Requires PHP: 8.1
 * Requires at least: 6.4
 * License: GPL-2.0-or-later
 * Text Domain: wpyar
 * Domain Path: /languages
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

define( 'WPYAR_VERSION', '1.1.0' );
define( 'WPYAR_APP_VERSION', '1.1.0' );
define( 'WPYAR_DIR', plugin_dir_path( __FILE__ ) );
define( 'WPYAR_URL', plugin_dir_url( __FILE__ ) );
define( 'WPYAR_NS', 'wpyar/v1' );

require_once WPYAR_DIR . 'includes/class-wpyar-db.php';
require_once WPYAR_DIR . 'includes/class-wpyar-auth.php';
require_once WPYAR_DIR . 'includes/class-wpyar-audit.php';
require_once WPYAR_DIR . 'includes/class-wpyar-events.php';
require_once WPYAR_DIR . 'includes/class-wpyar-push-relay-http.php';
require_once WPYAR_DIR . 'includes/class-wpyar-alerts.php';
require_once WPYAR_DIR . 'includes/class-wpyar-notify.php';
require_once WPYAR_DIR . 'includes/class-wpyar-watch.php';
require_once WPYAR_DIR . 'includes/class-wpyar-sched.php';
require_once WPYAR_DIR . 'includes/class-wpyar-sched.php';
require_once WPYAR_DIR . 'includes/class-wpyar-forms.php';
require_once WPYAR_DIR . 'includes/class-wpyar-blocks.php';
require_once WPYAR_DIR . 'includes/class-wpyar-rest-core.php';
require_once WPYAR_DIR . 'includes/class-wpyar-rest-content.php';
require_once WPYAR_DIR . 'includes/class-wpyar-rest-woo.php';
require_once WPYAR_DIR . 'includes/class-wpyar-rest-shop.php';
require_once WPYAR_DIR . 'includes/class-wpyar-chat.php';
require_once WPYAR_DIR . 'includes/class-wpyar-i18n.php';
require_once WPYAR_DIR . 'includes/class-wpyar-about.php';
require_once WPYAR_DIR . 'includes/class-wpyar-menus.php';
require_once WPYAR_DIR . 'includes/class-wpyar-pages.php';
require_once WPYAR_DIR . 'includes/class-wpyar-ui.php';
require_once WPYAR_DIR . 'includes/class-wpyar-pwa.php';
require_once WPYAR_DIR . 'includes/class-wpyar-work.php';
require_once WPYAR_DIR . 'includes/class-wpyar-admin.php';

register_activation_hook( __FILE__, array( 'WPyar_DB', 'install' ) );
register_deactivation_hook(
	__FILE__,
	static function () {
		wp_clear_scheduled_hook( 'wpyar_daily_summary' );
		wp_clear_scheduled_hook( 'wpyar_security_scan' );
		wp_clear_scheduled_hook( 'wpyar_mirror_send' );
		wp_clear_scheduled_hook( 'wpyar_notify_daily' );
		wp_clear_scheduled_hook( 'wpyar_sched_tick' );
	}
);

add_action(
	'plugins_loaded',
	static function () {
		load_plugin_textdomain( 'wpyar', false, dirname( plugin_basename( __FILE__ ) ) . '/languages' );
		WPyar_DB::maybe_upgrade();
		WPyar_Auth::init();
		WPyar_Events::init();
		WPyar_Alerts::init();
		WPyar_Notify::init();
		WPyar_Sched::init();
		WPyar_Watch::init();
		WPyar_Push_Relay_Http::init();
		WPyar_Rest_Core::init();
		WPyar_Rest_Content::init();
		WPyar_Rest_Woo::init();
		WPyar_Rest_Shop::init();
		WPyar_I18n::init();
		WPyar_Chat::init();
		WPyar_Menus::init();
		WPyar_Pages::init();
		WPyar_Pwa::init();
		WPyar_Work::init();
		WPyar_Admin::init();
	}
);
