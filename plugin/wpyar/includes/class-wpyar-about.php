<?php
/**
 * About tab. English only by design (same text in every dashboard language).
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Static information page: what ZeonYar is, versions, stack, security, philosophy.
 */
class WPyar_About {

	const REPO = 'https://github.com/morpheusadam/zeonyar';

	/**
	 * Live version numbers.
	 *
	 * @return array label => value
	 */
	public static function versions() {
		global $wpdb;
		$out = array(
			'ZeonYar plugin' => WPYAR_VERSION,
			'ZeonYar app'    => defined( 'WPYAR_APP_VERSION' ) ? WPYAR_APP_VERSION : '-',
			'PHP'            => PHP_VERSION,
			'WordPress'      => get_bloginfo( 'version' ),
		);
		if ( defined( 'WC_VERSION' ) ) {
			$out['WooCommerce'] = WC_VERSION;
		}
		$db              = is_object( $wpdb ) ? (string) $wpdb->db_version() : '';
		$out['Database'] = ( is_object( $wpdb ) && ! empty( $wpdb->is_mysql ) && false !== stripos( (string) $wpdb->get_var( 'SELECT VERSION()' ), 'mariadb' ) ? 'MariaDB ' : 'MySQL ' ) . $db;  // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL
		return $out;
	}

	/**
	 * Features.
	 *
	 * @return string[]
	 */
	public static function features() {
		return array(
			'QR pairing: scan one code and the app is connected',
			'Dashboard with sales, orders and activity at a glance',
			'WooCommerce orders, products and store settings',
			'Posts and pages editor with media',
			'Comments: approve, reply, spam and trash',
			'Media library upload from the phone',
			'Push notifications for orders, forms, comments and security events',
			'Security log and alert rules, activity log of what the app did',
			'Dashboard-to-app chat with files, images and highlighted update cards',
			'Several websites in one app',
			'Persian and English dashboard, with right-to-left layout',
		);
	}

	/**
	 * Technology stack with versions.
	 *
	 * @return array group => list of [name, version]
	 */
	public static function stack() {
		return array(
			'App'    => array(
				array( 'Rust', 'stable, edition 2021' ),
				array( 'Tauri', '2.13' ),
				array( 'Leptos (WebAssembly UI)', '0.8' ),
				array( 'wasm-bindgen', '0.2' ),
				array( 'Kotlin + WorkManager (Android background notifications)', 'WorkManager 2.9' ),
				array( 'Swift (iOS target)', 'iOS project in the repo' ),
				array( 'Android', 'minSdk 24, compileSdk 36' ),
			),
			'Plugin' => array(
				array( 'PHP', '8.1 or newer' ),
				array( 'WordPress REST API', 'WordPress 6.4 or newer' ),
				array( 'Vanilla JavaScript and CSS', 'no front-end framework' ),
				array( 'MySQL / MariaDB tables', 'devices, events, audit log, chat' ),
				array( 'PHPUnit', 'tests run in a container' ),
				array( 'Podman + Playwright', 'local test site and screenshots' ),
			),
		);
	}

	/**
	 * Compact "Built with" chips (same list as the app About tab).
	 *
	 * @return string[]
	 */
	public static function built_with() {
		return array(
			'Rust',
			'Tauri 2',
			'Leptos',
			'WebAssembly',
			'Kotlin + WorkManager',
			'PWA for iOS',
			'jsQR scanner',
			'WordPress REST API',
			'WooCommerce',
			'PHP 8.1+',
			'Firebase Cloud Messaging',
			'HMAC-signed push relay',
		);
	}

	/**
	 * What the code really does for security and sync.
	 *
	 * @return string[]
	 */
	public static function algorithms() {
		return array(
			'Pairing uses a one-time code shown as a QR. It expires quickly and works once.',
			'Each phone gets its own device token. The site stores only a keyed hash (HMAC-SHA256 with the WordPress auth salt), never the token itself.',
			'Every request is rate limited per device, and failed pairing attempts are limited per address.',
			'Notifications use a polling feed with a cursor: the app asks for events newer than the last id it saw.',
			'Chat syncs incrementally with after_id. Deleting a message leaves a tombstone, so every device ends up consistent.',
			'Chat files live in a protected folder and can only be fetched through authenticated endpoints. File types and size are checked.',
			'Revoking a device cuts its access at once.',
		);
	}

	/**
	 * Philosophy.
	 *
	 * @return string[]
	 */
	public static function philosophy() {
		return array(
			'Simple for site owners who are not technical.',
			'Privacy first: no third-party servers, no tracking, your data stays on your site.',
			'Open source under the GPL.',
			'Lightweight: no background services, no heavy libraries.',
			'Free to use.',
		);
	}

	/**
	 * Changelog summary.
	 *
	 * @return array version => text
	 */
	public static function changelog() {
		return array(
			'1.0.0' => 'First public release as ZeonYar.',
			'0.3.0' => 'Dashboard-to-app chat, About tab, plugin language follows the dashboard language.',
			'0.2.2' => 'Calmer status indicators.',
			'0.2.1' => 'Crash fix and a redesigned plugin dashboard.',
		);
	}

	/**
	 * Print a list card.
	 *
	 * @param string   $title Title.
	 * @param string   $icon  Icon.
	 * @param string[] $items Items (plain text).
	 */
	private static function list_card( $title, $icon, $items ) {
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( $title, $icon ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<ul class="wpyar-about-list">';
		foreach ( $items as $i ) {
			echo '<li>' . esc_html( $i ) . '</li>';
		}
		echo '</ul></section>';
	}

	/**
	 * Render the tab.
	 */
	public static function tab() {
		echo '<div class="wpyar-about" dir="ltr" lang="en">';

		echo '<section class="wpyar-card">' . WPyar_UI::card_head( 'What ZeonYar is', 'info' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<p class="wpyar-about-lead">ZeonYar lets you manage a WordPress or WooCommerce site from a phone app. This plugin is the bridge: it pairs the app with your site, answers its requests and tells it when something happens. ZeonYar is an independent open source project (morpheusadam on GitHub).</p>';
		echo '<p><a class="wpyar-btn is-secondary" href="' . esc_url( self::REPO ) . '" target="_blank" rel="noopener noreferrer">' . WPyar_UI::icon( 'external' ) . '<span>ZeonYar on GitHub</span></a></p>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '</section>';

		echo '<section class="wpyar-card">' . WPyar_UI::card_head( 'Versions', 'activity' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<dl class="wpyar-about-kv">';
		foreach ( self::versions() as $k => $v ) {
			echo '<div><dt>' . esc_html( $k ) . '</dt><dd>' . esc_html( $v ) . '</dd></div>';
		}
		echo '</dl></section>';

		self::list_card( 'Features', 'features', self::features() );

		echo '<section class="wpyar-card">' . WPyar_UI::card_head( 'Technology', 'display' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<div class="wpyar-grid2">';
		foreach ( self::stack() as $group => $rows ) {
			echo '<div><h4 class="wpyar-about-h">' . esc_html( $group ) . '</h4><dl class="wpyar-about-kv">';
			foreach ( $rows as $r ) {
				echo '<div><dt>' . esc_html( $r[0] ) . '</dt><dd>' . esc_html( $r[1] ) . '</dd></div>';
			}
			echo '</dl></div>';
		}
		echo '</div></section>';

		echo '<section class="wpyar-card">' . WPyar_UI::card_head( 'Built with', 'display' ); // phpcs:ignore WordPress.Security.EscapeOutput.OutputNotEscaped
		echo '<ul class="wpyar-chips">';
		foreach ( self::built_with() as $t ) {
			echo '<li>' . esc_html( $t ) . '</li>';
		}
		echo '</ul></section>';
		self::list_card( 'Algorithms and security', 'shield', self::algorithms() );
		self::list_card( 'Philosophy', 'key', self::philosophy() );

		echo '<section class="wpyar-card">' . WPyar_UI::card_head( 'Development', 'send' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<p>ZeonYar is open source. Bug reports, ideas and pull requests are welcome through GitHub issues and pull requests.</p>';
		echo '<dl class="wpyar-about-kv">';
		foreach ( self::changelog() as $v => $t ) {
			echo '<div><dt>' . esc_html( $v ) . '</dt><dd>' . esc_html( $t ) . '</dd></div>';
		}
		echo '</dl></section>';

		echo '</div>';
	}
}
