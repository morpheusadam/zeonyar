<?php
/**
 * Admin page: dashboard-style overview, pairing QR, devices, features, menus, display, security, alerts, notifications.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Top-level ZeonYar page with tabs.
 */
class WPyar_Admin {

	const SLUG = 'wpyar';
	const TABS = array( 'connect', 'features', 'menus', 'display', 'work', 'security', 'alerts', 'notifications', 'chat', 'about' );

	/**
	 * Page hook suffix (assets load only here).
	 *
	 * @var string
	 */
	private static $hook = '';

	/**
	 * Asset cache-buster: plugin version plus file mtime, so a changed script is never served stale (hosts cache assets for a year).
	 *
	 * @param string $file File name inside assets/.
	 * @return string
	 */
	public static function asset_ver( $file ) {
		$t = @filemtime( WPYAR_DIR . 'assets/' . $file ); // phpcs:ignore WordPress.PHP.NoSilencedErrors.Discouraged
		return WPYAR_VERSION . ( $t ? '.' . $t : '' );
	}

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'admin_menu', array( __CLASS__, 'menu' ) );
		add_action( 'admin_enqueue_scripts', array( __CLASS__, 'enqueue' ) );
		add_action( 'admin_post_wpyar_new_code', array( __CLASS__, 'handle_new_code' ) );
		add_action( 'admin_post_wpyar_revoke', array( __CLASS__, 'handle_revoke' ) );
		add_action( 'admin_post_wpyar_brand', array( __CLASS__, 'handle_brand' ) );
		add_action( 'admin_post_wpyar_save_config', array( __CLASS__, 'handle_save_config' ) );
		add_action( 'admin_post_wpyar_security_rules', array( __CLASS__, 'handle_security_rules' ) );
	}

	/**
	 * Menu entry (top level, so the app tree skips it).
	 */
	public static function menu() {
		self::$hook = (string) add_menu_page( 'ZeonYar', 'ZeonYar' . WPyar_Chat::menu_badge(), 'edit_posts', self::SLUG, array( __CLASS__, 'page' ), 'data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9Ii00OCAwIDg0OCA4NDgiIHdpZHRoPSIyMCIgaGVpZ2h0PSIyMCI+PHBhdGggZmlsbD0iI2E3YWFhZCIgZmlsbC1ydWxlPSJldmVub2RkIiBkPSJNMzcwLjAwIDAuMDAgTDc1Mi4wMCAyMTMuMDAgTDc1Mi4wMCAzNDguMDAgTDI1MC4wMCA2MjcuMDAgTDM3MC4wMCA2OTQuMDAgTDYyNy4wMCA1NTMuMDAgTDc0NC4wMCA2MjAuMDAgTDc0NC4wMCA2NDIuMDAgTDM3MC4wMCA4NDguMDAgTDAuMDAgNjQyLjAwIEwwLjAwIDYxOC4wMCBMNjAyLjAwIDI4MC4wMCBMMzcwLjAwIDE1My4wMCBMMjgyLjAwIDIwMS4wMCBMMTQ3LjAwIDEyNi4wMFpNOTcuMDAgMTU1LjAwIEwyMjkuMDAgMjMxLjAwIEwxMTMuMDAgMjk0LjAwIEwwLjAwIDIzMi4wMCBMMC4wMCAyMDcuMDBaIi8+PC9zdmc+Cg==', 81 );
	}

	/**
	 * Page URL.
	 *
	 * @param array $args Extra query args.
	 * @return string
	 */
	private static function url( $args = array() ) {
		return add_query_arg( $args, admin_url( 'admin.php?page=' . self::SLUG ) );
	}

	/**
	 * Create a code and show it.
	 */
	public static function handle_new_code() {
		check_admin_referer( 'wpyar_new_code' );
		if ( ! current_user_can( 'edit_posts' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$c = WPyar_Auth::create_code( get_current_user_id() );
		set_transient( 'wpyar_show_' . get_current_user_id(), $c, 600 );
		wp_safe_redirect( self::url( array( 'shown' => 1 ) ) );
		exit;
	}

	/**
	 * Revoke a device.
	 */
	public static function handle_revoke() {
		check_admin_referer( 'wpyar_revoke' );
		$id = isset( $_POST['device_id'] ) ? (int) $_POST['device_id'] : 0;
		$d  = WPyar_Auth::get_device( $id );
		if ( ! $d || ( get_current_user_id() !== (int) $d['user_id'] && ! current_user_can( 'manage_options' ) ) || ! WPyar_Auth::revoke( $id, get_current_user_id() ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		wp_safe_redirect( self::url( array( 'revoked' => 1 ) ) );
		exit;
	}

	/**
	 * Clean a brand array (name, 6-digit accent, https logo).
	 *
	 * @param array $in Raw values.
	 * @return array
	 */
	public static function clean_brand( $in ) {
		$name   = isset( $in['name'] ) ? mb_substr( trim( sanitize_text_field( (string) $in['name'] ) ), 0, 40 ) : '';
		$accent = isset( $in['accent'] ) ? strtoupper( ltrim( trim( (string) $in['accent'] ), '#' ) ) : '';
		if ( ! preg_match( '/^[0-9A-F]{6}$/', $accent ) ) {
			$accent = '';
		}
		$logo = isset( $in['logo'] ) ? esc_url_raw( trim( (string) $in['logo'] ), array( 'https' ) ) : '';
		return array(
			'name'   => $name,
			'accent' => $accent,
			'logo'   => $logo,
		);
	}

	/**
	 * Current brand.
	 *
	 * @return array
	 */
	public static function brand() {
		$b = get_option( 'wpyar_brand', array() );
		return self::clean_brand( is_array( $b ) ? $b : array() );
	}

	/**
	 * Save the white-label brand (administrators only).
	 */
	public static function handle_brand() {
		check_admin_referer( 'wpyar_brand' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$raw = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification
		update_option(
			'wpyar_brand',
			self::clean_brand(
				array(
					'name'   => isset( $raw['brand_name'] ) ? $raw['brand_name'] : '',
					'accent' => isset( $raw['brand_accent'] ) ? $raw['brand_accent'] : '',
					'logo'   => isset( $raw['brand_logo'] ) ? $raw['brand_logo'] : '',
				)
			),
			false
		);
		$q = array(
			'tab'     => 'display',
			'branded' => 1,
		);
		wp_safe_redirect( self::url( $q ) );
		exit;
	}

	/**
	 * Turn one tab's submitted form into a config section (checkbox semantics: unchecked = absent).
	 *
	 * @param string $tab Tab.
	 * @param array  $raw Unslashed POST.
	 * @return array|null Section name and value, or null.
	 */
	public static function section_from_post( $tab, $raw ) {
		if ( 'features' === $tab ) {
			$f = array();
			foreach ( WPyar_Menus::FEATURES as $k ) {
				$f[ $k ] = ! empty( $raw['features'][ $k ] );
			}
			return array( 'features', $f );
		}
		if ( 'menus' === $tab ) {
			$ids = isset( $raw['ids'] ) && is_array( $raw['ids'] ) ? $raw['ids'] : array();
			$m   = array();
			foreach ( $ids as $id ) {
				if ( ! is_string( $id ) || ! WPyar_Menus::valid_id( $id ) ) {
					continue;
				}
				$m[ $id ] = array(
					'show'   => ! empty( $raw['show'][ $id ] ),
					'access' => isset( $raw['access'][ $id ] ) ? (string) $raw['access'][ $id ] : 'write',
				);
			}
			return array( 'menus', $m );
		}
		if ( 'display' === $tab ) {
			$order = isset( $raw['order'] ) ? array_filter( array_map( 'trim', explode( ',', (string) $raw['order'] ) ) ) : array();
			return array(
				'display',
				array(
					'order'     => array_values( $order ),
					'home_grid' => ! empty( $raw['home_grid'] ),
				),
			);
		}
		if ( 'security' === $tab ) {
			return array(
				'security',
				array(
					'roles'        => isset( $raw['roles'] ) && is_array( $raw['roles'] ) ? array_values( $raw['roles'] ) : array(),
					'session_days' => isset( $raw['session_days'] ) ? (int) $raw['session_days'] : 0,
				),
			);
		}
		return null;
	}

	/**
	 * Save one config tab (administrators only).
	 */
	public static function handle_save_config() {
		check_admin_referer( 'wpyar_save_config' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$raw = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification
		$tab = isset( $raw['tab'] ) ? (string) $raw['tab'] : '';
		$sec = self::section_from_post( $tab, $raw );
		if ( $sec ) {
			WPyar_Menus::save_section( $sec[0], $sec[1] );
		}
		$q = array(
			'tab'   => $tab,
			'saved' => 1,
		);
		wp_safe_redirect( self::url( $q ) );
		exit;
	}

	/**
	 * Save the security alert rules (administrators only).
	 */
	public static function handle_security_rules() {
		check_admin_referer( 'wpyar_security_rules' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$raw = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification
		$in  = isset( $raw['security'] ) && is_array( $raw['security'] ) ? $raw['security'] : array();
		$sec = array();
		foreach ( array_keys( WPyar_Notify::security_rules() ) as $k ) {
			$sec[ $k ] = ! empty( $in[ $k ] );
		}
		$sec['failed_n']       = isset( $in['failed_n'] ) ? (int) $in['failed_n'] : 10;
		$sec['failed_minutes'] = isset( $in['failed_minutes'] ) ? (int) $in['failed_minutes'] : 15;
		WPyar_Notify::save_partial( array( 'security' => $sec ) );
		wp_safe_redirect(
			self::url(
				array(
					'tab'   => 'security',
					'saved' => 1,
				)
			)
		);
		exit;
	}

	/**
	 * Inline SVG brand mark (assets/logo-mark.svg).
	 */
	private static function logo_svg() {
		$f = WPYAR_DIR . 'assets/logo-mark.svg';
		if ( ! is_readable( $f ) ) {
			return '';
		}
		return str_replace( '<svg ', '<svg aria-hidden="true" focusable="false" style="width:100%;height:auto" ', (string) file_get_contents( $f ) ); // phpcs:ignore WordPress.WP.AlternativeFunctions
	}

	/**
	 * Load the page CSS/JS, only on this page.
	 *
	 * @param string $hook_suffix Current admin page hook.
	 */
	public static function enqueue( $hook_suffix ) {
		if ( '' === self::$hook || self::$hook !== $hook_suffix ) {
			return;
		}
		wp_enqueue_style( 'wpyar-admin', WPYAR_URL . 'assets/admin.css', array(), self::asset_ver( 'admin.css' ) );
		wp_enqueue_script( 'wpyar-qrcode', WPYAR_URL . 'assets/qrcode.js', array(), self::asset_ver( 'qrcode.js' ), true );
		wp_enqueue_script( 'wpyar-admin', WPYAR_URL . 'assets/admin.js', array( 'wpyar-qrcode' ), self::asset_ver( 'admin.js' ), true );
		wp_localize_script(
			'wpyar-admin',
			'wpyarNotify',
			array(
				'ajax'    => admin_url( 'admin-ajax.php' ),
				'nonce'   => wp_create_nonce( 'wpyar_detect' ),
				'working' => __( 'Looking it up...', 'wpyar' ),
				'failed'  => __( 'The lookup failed. Enter the date by hand.', 'wpyar' ),
			)
		);
		if ( WPyar_Chat::admin_can() ) {
			wp_enqueue_script( 'wpyar-chat', WPYAR_URL . 'assets/chat.js', array( 'wpyar-admin' ), self::asset_ver( 'chat.js' ), true );
			wp_localize_script( 'wpyar-chat', 'wpyarChat', WPyar_Chat::js_config() );
		}
		wp_localize_script(
			'wpyar-admin',
			'wpyarUi',
			array(
				'leave'  => __( 'You have unsaved changes. Leave this page?', 'wpyar' ),
				'copied' => __( 'Copied', 'wpyar' ),
			)
		);
		WPyar_Work::enqueue();
		WPyar_Alerts::enqueue();
	}

	/**
	 * Open a save form for a config tab.
	 *
	 * @param string $tab Tab.
	 */
	private static function form_open( $tab ) {
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" data-wpyar-form data-wpyar-track>';
		wp_nonce_field( 'wpyar_save_config' );
		echo '<input type="hidden" name="action" value="wpyar_save_config"><input type="hidden" name="tab" value="' . esc_attr( $tab ) . '">';
	}

	/**
	 * Save bar with the unsaved-changes note.
	 *
	 * @param string $label Button label.
	 */
	public static function savebar( $label = '' ) {
		echo '<div class="wpyar-savebar"><span class="wpyar-dirtynote" hidden>' . esc_html__( 'Unsaved changes', 'wpyar' ) . '</span>' . WPyar_UI::button( '' !== $label ? $label : __( 'Save', 'wpyar' ), 'primary' ) . '</div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
	}

	/**
	 * Number of live (not revoked) devices and the latest sync time.
	 *
	 * @param array $devices Device rows.
	 * @return array count, last (MySQL UTC or '').
	 */
	private static function device_stats( $devices ) {
		$count = 0;
		$last  = '';
		foreach ( $devices as $d ) {
			if ( ! empty( $d['revoked'] ) ) {
				continue;
			}
			++$count;
			if ( ! empty( $d['last_seen'] ) && (string) $d['last_seen'] > $last ) {
				$last = (string) $d['last_seen'];
			}
		}
		return array( $count, $last );
	}

	/**
	 * Count events of a type since a UTC datetime.
	 *
	 * @param string $type  Event type or '' for all.
	 * @param string $since UTC datetime.
	 * @return int
	 */
	private static function count_events( $type, $since ) {
		global $wpdb;
		$table = WPyar_DB::table( 'events' );
		if ( '' === $type ) {
			return (int) $wpdb->get_var( $wpdb->prepare( "SELECT COUNT(*) FROM {$table} WHERE created_at >= %s", $since ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		}
		return (int) $wpdb->get_var( $wpdb->prepare( "SELECT COUNT(*) FROM {$table} WHERE type = %s AND created_at >= %s", $type, $since ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
	}

	/**
	 * Failed sign-ins still inside the alert window.
	 *
	 * @param int $minutes Window in minutes.
	 * @return int
	 */
	private static function failed_now( $minutes ) {
		$win = get_transient( 'wpyar_fl_win' );
		if ( ! is_array( $win ) ) {
			return 0;
		}
		$from = time() - max( 1, (int) $minutes ) * 60;
		$n    = 0;
		foreach ( $win as $t ) {
			if ( (int) $t > $from ) {
				++$n;
			}
		}
		return $n;
	}

	/**
	 * Tab: overview (status hero, KPIs, expiries, pairing, devices, activity).
	 */
	private static function tab_connect() {
		$uid                  = get_current_user_id();
		$admin                = current_user_can( 'manage_options' );
		$code                 = get_transient( 'wpyar_show_' . $uid );
		$live                 = is_array( $code ) && $code['expires'] > time();
		$devices              = WPyar_Auth::devices( $admin ? null : $uid );
		list( $count, $last ) = self::device_stats( $devices );

		// Hero.
		echo '<section class="wpyar-hero' . ( $count ? ' is-on' : '' ) . '"><div><h2><i class="wpyar-hero-dot" aria-hidden="true"></i>' . esc_html( $count ? __( 'Your site is connected', 'wpyar' ) : __( 'Ready to pair', 'wpyar' ) ) . '</h2>';
		echo '<p>' . esc_html( $count ? __( 'The app can reach this site and receive alerts.', 'wpyar' ) : __( 'Create a pairing code and scan it with the ZeonYar app.', 'wpyar' ) ) . '</p>';
		echo '<div class="wpyar-hero-stats">';
		echo '<div class="wpyar-hero-stat"><small>' . esc_html__( 'Devices', 'wpyar' ) . '</small><b>' . (int) $count . '</b></div>';
		echo '<div class="wpyar-hero-stat"><small>' . esc_html__( 'Plugin version', 'wpyar' ) . '</small><b>' . esc_html( WPYAR_VERSION ) . '</b></div>';
		echo '<div class="wpyar-hero-stat"><small>' . esc_html__( 'Last sync', 'wpyar' ) . '</small><b>' . ( '' !== $last ? WPyar_UI::ago( $last ) : esc_html__( 'Never', 'wpyar' ) ) . '</b></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '</div></div>';
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" data-wpyar-form>';
		wp_nonce_field( 'wpyar_new_code' );
		echo '<input type="hidden" name="action" value="wpyar_new_code">' . WPyar_UI::button( __( 'Create a new pairing code', 'wpyar' ), 'primary' ) . '</form></section>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.

		if ( $admin ) {
			$notify = WPyar_Notify::settings();
			$d1     = gmdate( 'Y-m-d H:i:s', time() - DAY_IN_SECONDS );
			$d7     = gmdate( 'Y-m-d H:i:s', time() - 7 * DAY_IN_SECONDS );
			$s24    = self::count_events( 'security', $d1 );
			$s7     = self::count_events( 'security', $d7 );
			$all7   = self::count_events( '', $d7 );
			$fail   = self::failed_now( $notify['security']['failed_minutes'] );
			echo '<div class="wpyar-grid4">';
			echo WPyar_UI::kpi( __( 'Security events (24 hours)', 'wpyar' ), (string) $s24, sprintf( /* translators: %d: number of events */ __( '%d in the last 7 days', 'wpyar' ), $s7 ), 'shield', $s24 ? 'warn' : 'ok' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			echo WPyar_UI::kpi( __( 'Failed sign-ins now', 'wpyar' ), (string) $fail, sprintf( /* translators: %d: minutes */ __( 'within %d minutes', 'wpyar' ), (int) $notify['security']['failed_minutes'] ), 'lock', $fail >= (int) $notify['security']['failed_n'] ? 'crit' : ( $fail ? 'warn' : 'ok' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			echo WPyar_UI::kpi( __( 'Notifications (7 days)', 'wpyar' ), (string) $all7, __( 'sent to the app', 'wpyar' ), 'bell', 'info' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			echo WPyar_UI::kpi( __( 'Connected devices', 'wpyar' ), (string) $count, __( 'paired phones', 'wpyar' ), 'phone', $count ? 'ok' : 'muted' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			echo '</div>';

			// Expiries and quick actions.
			$xm = isset( $_GET['wpyar_msg'] ) ? sanitize_key( wp_unslash( $_GET['wpyar_msg'] ) ) : ''; // phpcs:ignore WordPress.Security.NonceVerification
			if ( 'expiry_saved' === $xm ) {
				echo '<div class="notice notice-success inline"><p>' . esc_html__( 'Expiry dates saved.', 'wpyar' ) . '</p></div>';
			} elseif ( 'expiry_invalid' === $xm ) {
				echo '<div class="notice notice-error inline"><p>' . esc_html__( 'Use a valid date in the form YYYY-MM-DD.', 'wpyar' ) . '</p></div>';
			}
			echo '<div class="wpyar-grid2"><section class="wpyar-card wpyar-card-x">' . WPyar_UI::card_head( __( 'Upcoming expiries', 'wpyar' ), 'calendar', __( 'Domain, hosting, SSL and support', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			WPyar_Sched::expiry_form( $notify );
			echo '</section>';
			$acts = array(
				'notifications' => array( __( 'Notifications', 'wpyar' ), 'bell' ),
				'security'      => array( __( 'Security', 'wpyar' ), 'shield' ),
				'features'      => array( __( 'Features', 'wpyar' ), 'features' ),
				'display'       => array( __( 'App display', 'wpyar' ), 'display' ),
			);
			echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Quick actions', 'wpyar' ), 'arrow', __( 'Jump to a setting', 'wpyar' ) ) . '<div class="wpyar-actions">'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			foreach ( $acts as $k => $a ) {
				echo '<a class="wpyar-action" data-wpyar-nav href="' . esc_url( self::url( array( 'tab' => $k ) ) ) . '">' . WPyar_UI::icon( $a[1] ) . '<span>' . esc_html( $a[0] ) . '</span></a>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			}
			echo '</div></section></div>';
		}

		// Pairing.
		echo '<section class="wpyar-card" id="wpyar-pair">' . WPyar_UI::card_head( __( 'Connect the app', 'wpyar' ), 'qr', __( 'Scan the code or type it in the app', 'wpyar' ) ) . '<div class="wpyar-pair"><div class="wpyar-qrbox">'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		if ( $live ) {
			$payload = WPyar_Auth::qr_payload( $code['code'] );
			echo '<div id="wpyar-qr" data-payload="' . esc_attr( wp_json_encode( $payload ) ) . '"></div>';
		} else {
			echo '<div id="wpyar-qr" class="wpyar-qr-empty">' . self::logo_svg() . '<span>' . esc_html__( 'Create a pairing code to show the QR here.', 'wpyar' ) . '</span></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- trusted bundled SVG.
		}
		echo '<i class="wpyar-corner tl"></i><i class="wpyar-corner tr"></i><i class="wpyar-corner bl"></i><i class="wpyar-corner br"></i><i class="wpyar-scanline"></i></div><div>';
		echo '<ol class="wpyar-steps"><li><span><b>' . esc_html__( 'Open the ZeonYar app', 'wpyar' ) . '</b>' . esc_html__( 'Choose Add site.', 'wpyar' ) . '</span></li>';
		echo '<li><span><b>' . esc_html__( 'Scan this code', 'wpyar' ) . '</b>' . esc_html__( 'The code works once and expires in 10 minutes.', 'wpyar' ) . '</span></li>';
		echo '<li><span><b>' . esc_html__( 'You are connected', 'wpyar' ) . '</b>' . esc_html__( 'Your site appears in the app and in the list below.', 'wpyar' ) . '</span></li></ol>';
		if ( $live ) {
			echo '<div class="wpyar-codeline"><span>' . esc_html__( 'Or type this code in the app:', 'wpyar' ) . '</span> <code class="wpyar-code">' . esc_html( $code['code'] ) . '</code> <button type="button" class="wpyar-btn is-secondary is-sm" data-wpyar-copy="' . esc_attr( $code['code'] ) . '">' . WPyar_UI::icon( 'copy' ) . '<span>' . esc_html__( 'Copy code', 'wpyar' ) . '</span></button></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '<div class="wpyar-codeline"><span>' . esc_html__( 'Web app (iPhone):', 'wpyar' ) . '</span> <a href="' . esc_url( WPyar_Pwa::url() ) . '" target="_blank" rel="noopener">' . esc_html( WPyar_Pwa::url() ) . '</a></div>';
		echo '</div></div></section>';

		// iPhone / iPad: its own QR that only holds the web app link, so the Camera opens Safari directly.
		echo '<section class="wpyar-card" id="wpyar-pair-ios">' . WPyar_UI::card_head( __( 'iPhone / iPad', 'wpyar' ), 'phone', __( 'Scan with the Camera app, then add it to the Home Screen', 'wpyar' ) ) . '<div class="wpyar-pair"><div class="wpyar-qrbox">'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		if ( $live ) {
			echo '<div id="wpyar-qr-ios" data-url="' . esc_url( WPyar_Pwa::pair_url( $code['code'] ) ) . '"></div>';
		} else {
			echo '<div id="wpyar-qr-ios" class="wpyar-qr-empty">' . self::logo_svg() . '<span>' . esc_html__( 'Create a pairing code to show the QR here.', 'wpyar' ) . '</span></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- trusted bundled SVG.
		}
		echo '</div><div><ol class="wpyar-steps"><li><span><b>' . esc_html__( 'Scan with the iPhone Camera', 'wpyar' ) . '</b>' . esc_html__( 'It opens the web app in Safari.', 'wpyar' ) . '</span></li>';
		echo '<li><span><b>' . esc_html__( 'Add to Home Screen', 'wpyar' ) . '</b>' . esc_html__( 'Tap Share, then Add to Home Screen.', 'wpyar' ) . '</span></li>';
		echo '<li><span><b>' . esc_html__( 'Open ZeonYar from the Home Screen', 'wpyar' ) . '</b>' . esc_html__( 'Scan the other QR above or type the code. The code expires in 10 minutes.', 'wpyar' ) . '</span></li></ol></div></div></section>';

		// Devices.
		$right = '<span class="wpyar-badge is-' . ( $count ? 'ok' : 'muted' ) . '">' . esc_html( (string) $count ) . '</span>';
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Connected devices', 'wpyar' ), 'phone', '', $right ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		$shown = 0;
		foreach ( $devices as $d ) {
			if ( $d['revoked'] ) {
				continue;
			}
			++$shown;
			$u = get_userdata( (int) $d['user_id'] );
			echo '<div class="wpyar-dev"><span class="wpyar-tile is-info">' . WPyar_UI::icon( 'phone' ) . '</span>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			echo '<div class="wpyar-dev-main"><b>' . esc_html( $d['name'] . ' (' . $d['platform'] . ')' ) . '</b><span>' . esc_html( $u ? $u->display_name : '?' ) . ' &middot; ' . esc_html__( 'Last seen', 'wpyar' ) . ': ' . ( ! empty( $d['last_seen'] ) ? WPyar_UI::ago( $d['last_seen'] ) : '' ) . '</span></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" data-wpyar-form>';
			wp_nonce_field( 'wpyar_revoke' );
			echo '<input type="hidden" name="action" value="wpyar_revoke"><input type="hidden" name="device_id" value="' . (int) $d['id'] . '">';
			echo '<button type="submit" class="wpyar-btn is-danger is-sm" data-wpyar-confirm="' . esc_attr__( 'Remove this device from the app?', 'wpyar' ) . '"><span class="wpyar-spin" aria-hidden="true"></span><span class="wpyar-btn-label">' . esc_html__( 'Remove', 'wpyar' ) . '</span></button>';
			echo '</form></div>';
		}
		if ( ! $shown ) {
			echo '<p class="wpyar-empty">' . esc_html__( 'No devices yet.', 'wpyar' ) . '</p>';
		}
		echo '</section>';

		// Activity.
		if ( $admin ) {
			echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Recent activity', 'wpyar' ), 'activity' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			$rows = WPyar_Audit::recent( 10 );
			if ( ! $rows ) {
				echo '<p class="wpyar-empty">' . esc_html__( 'No activity yet.', 'wpyar' ) . '</p>';
			} else {
				echo '<ul class="wpyar-timeline">';
				foreach ( $rows as $a ) {
					$meta = implode( ' · ', array_filter( array( WPyar_I18n::audit_detail( $a['action'], $a['detail'] ), (string) $a['ip'] ), 'strlen' ) );
					echo '<li><span class="wpyar-tile is-muted">' . WPyar_UI::icon( 'activity' ) . '</span><div><span class="wpyar-tl-title">' . esc_html( WPyar_I18n::audit_label( $a['action'] ) ) . '</span>' . ( '' !== $meta ? '<span class="wpyar-tl-meta">' . esc_html( $meta ) . '</span>' : '' ) . '</div><span class="wpyar-tl-time">' . WPyar_UI::ago( $a['created_at'] ) . '</span></li>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
				}
				echo '</ul>';
			}
			echo '</section>';
		}
	}

	/**
	 * Tab: feature switches.
	 */
	private static function tab_features() {
		$cfg    = WPyar_Menus::config();
		$labels = array(
			'posts'    => __( 'Posts, categories and tags', 'wpyar' ),
			'pages'    => __( 'Pages', 'wpyar' ),
			'media'    => __( 'Media library', 'wpyar' ),
			'comments' => __( 'Comments', 'wpyar' ),
			'forms'    => __( 'Form messages', 'wpyar' ),
			'shop'     => __( 'Shop (products and orders)', 'wpyar' ),
			'push'     => __( 'Push notifications', 'wpyar' ),
		);
		self::form_open( 'features' );
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'What the app can use', 'wpyar' ), 'features', __( 'Switch whole areas on or off for the app.', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		foreach ( $labels as $k => $label ) {
			echo WPyar_UI::toggle( 'features[' . $k . ']', $label, '', ! empty( $cfg['features'][ $k ] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		self::savebar();
		echo '</section></form>';
	}

	/**
	 * One row of the menus tree.
	 *
	 * @param array $cfg   Config.
	 * @param array $row   Row (id, title).
	 * @param bool  $child Is a submenu.
	 * @param array $def   Default show/access for a row with no saved choice.
	 */
	private static function menu_row( $cfg, $row, $child, $def ) {
		$c = isset( $cfg['menus'][ $row['id'] ] ) ? $cfg['menus'][ $row['id'] ] : $def;
		echo '<div class="wpyar-treerow' . ( $child ? ' wpyar-sub' : '' ) . '"><span>' . esc_html( $row['title'] ) . '</span><span class="wpyar-treeopts">';
		echo '<input type="hidden" name="ids[]" value="' . esc_attr( $row['id'] ) . '">';
		echo '<label class="wpyar-inline-switch">' . WPyar_UI::switch_input( 'show[' . $row['id'] . ']', ! empty( $c['show'] ), '1', sprintf( /* translators: %s: menu title */ __( 'Show in app: %s', 'wpyar' ), $row['title'] ) ) . '<span>' . esc_html__( 'Show in app', 'wpyar' ) . '</span></label>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<select name="access[' . esc_attr( $row['id'] ) . ']" aria-label="' . esc_attr( sprintf( /* translators: %s: menu title */ __( 'Access: %s', 'wpyar' ), $row['title'] ) ) . '">';
		foreach ( array(
			'off'   => __( 'Off', 'wpyar' ),
			'read'  => __( 'Read', 'wpyar' ),
			'write' => __( 'Read and write', 'wpyar' ),
		) as $v => $l ) {
			echo '<option value="' . esc_attr( $v ) . '"' . selected( $c['access'], $v, false ) . '>' . esc_html( $l ) . '</option>';
		}
		echo '</select></span></div>';
	}

	/**
	 * Tab: menus and plugins tree.
	 */
	private static function tab_menus() {
		$cfg  = WPyar_Menus::config();
		$tree = WPyar_Menus::tree();
		$head = WPyar_UI::card_head( __( 'Menus and plugins', 'wpyar' ), 'menus', __( 'Every wp-admin menu and each plugin menu with its submenus. Choose what shows in the app and whether the app may only read or also change.', 'wpyar' ) );
		if ( ! $tree ) {
			echo '<section class="wpyar-card">' . $head . '<p class="wpyar-empty">' . esc_html__( 'The menu list is filled the next time an administrator opens any wp-admin page.', 'wpyar' ) . '</p></section>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			return;
		}
		self::form_open( 'menus' );
		echo '<section class="wpyar-card">' . $head; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		foreach ( $tree as $row ) {
			$def = empty( $row['core'] ) ? array(
				'show'   => false,
				'access' => 'read',
			) : array(
				'show'   => true,
				'access' => 'write',
			);
			self::menu_row( $cfg, $row, false, $def );
			$parent = isset( $cfg['menus'][ $row['id'] ] ) ? $cfg['menus'][ $row['id'] ] : $def;
			foreach ( $row['children'] as $k ) {
				self::menu_row( $cfg, $k, true, $parent );
			}
		}
		self::savebar();
		echo '</section></form>';
	}

	/**
	 * Tab: app display (menu order, home grid, branding, live preview).
	 */
	private static function tab_display() {
		$cfg    = WPyar_Menus::config();
		$b      = self::brand();
		$app    = WPyar_Menus::app_config();
		$name   = '' !== $b['name'] ? $b['name'] : 'ZeonYar';
		$accent = '' !== $b['accent'] ? '#' . $b['accent'] : '#BF5210';
		echo '<div class="wpyar-grid2"><div class="wpyar-stack">';
		self::form_open( 'display' );
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Home screen and order', 'wpyar' ), 'display' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo WPyar_UI::toggle( 'home_grid', __( 'Show the quick-access grid on Home', 'wpyar' ), '', ! empty( $cfg['display']['home_grid'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<div class="wpyar-field-block"><label class="wpyar-lbl" for="wpyar-order">' . esc_html__( 'Menu order (ids, comma separated)', 'wpyar' ) . '</label><input class="wide" type="text" id="wpyar-order" name="order" value="' . esc_attr( implode( ',', $cfg['display']['order'] ) ) . '"><p class="wpyar-help">' . esc_html__( 'Ids come from the Menus and plugins tab. Entries not listed follow in the default order.', 'wpyar' ) . '</p></div>';
		self::savebar();
		echo '</section></form>';

		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" data-wpyar-form data-wpyar-track><section class="wpyar-card">' . WPyar_UI::card_head( __( 'Branding (white label)', 'wpyar' ), 'palette' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		wp_nonce_field( 'wpyar_brand' );
		echo '<input type="hidden" name="action" value="wpyar_brand"><div class="wpyar-stack">';
		echo '<div><label class="wpyar-lbl" for="wpyar-brand-name">' . esc_html__( 'Name', 'wpyar' ) . '</label><input class="wide" type="text" id="wpyar-brand-name" name="brand_name" maxlength="40" value="' . esc_attr( $b['name'] ) . '"></div>';
		echo '<div><label class="wpyar-lbl" for="wpyar-brand-accent">' . esc_html__( 'Accent colour (6 hex digits)', 'wpyar' ) . '</label><input class="wide" type="text" id="wpyar-brand-accent" name="brand_accent" maxlength="7" placeholder="c2410c" dir="ltr" value="' . esc_attr( $b['accent'] ) . '"></div>';
		echo '<div><label class="wpyar-lbl" for="wpyar-brand-logo">' . esc_html__( 'Logo address (https)', 'wpyar' ) . '</label><input class="wide" type="url" id="wpyar-brand-logo" name="brand_logo" dir="ltr" value="' . esc_attr( $b['logo'] ) . '"></div></div>';
		self::savebar( __( 'Save branding', 'wpyar' ) );
		echo '</section></form></div>';

		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Live preview', 'wpyar' ), 'phone' ) . '<div class="wpyar-phone"><div class="top" style="background:' . esc_attr( $accent ) . '">' . esc_html( $name ) . '</div><div class="wpyar-grid">'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		$tiles = array();
		foreach ( WPyar_Menus::AREAS as $a ) {
			if ( 'off' !== $app['areas'][ $a ] ) {
				$tiles[] = ucfirst( $a );
			}
		}
		foreach ( $app['menus'] as $m ) {
			if ( '' === $m['area'] ) {
				$tiles[] = $m['title'];
			}
		}
		foreach ( array_slice( array_unique( $tiles ), 0, 9 ) as $t ) {
			echo '<span>' . esc_html( $t ) . '</span>';
		}
		echo '</div></div></section></div>';
	}

	/**
	 * Tab: security (event feed, alert rules, roles, session length).
	 */
	private static function tab_security() {
		global $wpdb;
		$cfg    = WPyar_Menus::config();
		$notify = WPyar_Notify::settings();
		$table  = WPyar_DB::table( 'events' );
		$rows   = $wpdb->get_results( $wpdb->prepare( "SELECT id, title, body, severity, created_at FROM {$table} WHERE type = %s ORDER BY id DESC LIMIT %d", 'security', 50 ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		$rows   = is_array( $rows ) ? $rows : array();
		$cnt    = array(
			'all'      => count( $rows ),
			'critical' => 0,
			'warning'  => 0,
			'info'     => 0,
		);
		foreach ( $rows as $i => $r ) {
			$sev = in_array( $r['severity'], array( 'critical', 'warning' ), true ) ? $r['severity'] : 'info';
			++$cnt[ $sev ];
			$rows[ $i ]['severity'] = $sev;
		}
		$chips = array(
			'all'      => __( 'All', 'wpyar' ),
			'critical' => __( 'Critical', 'wpyar' ),
			'warning'  => __( 'Warning', 'wpyar' ),
			'info'     => __( 'Info', 'wpyar' ),
		);

		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Security events', 'wpyar' ), 'shield', __( 'The latest 50 security events from the last 14 days.', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		if ( ! $rows ) {
			echo '<p class="wpyar-empty">' . esc_html__( 'No security events. All quiet.', 'wpyar' ) . '</p>';
		} else {
			echo '<div class="wpyar-filters" role="group" aria-label="' . esc_attr__( 'Filter by severity', 'wpyar' ) . '">';
			foreach ( $chips as $k => $label ) {
				echo '<button type="button" class="wpyar-fchip" aria-pressed="' . ( 'all' === $k ? 'true' : 'false' ) . '" data-wpyar-filter="' . esc_attr( $k ) . '">' . esc_html( $label ) . ' <em>' . (int) $cnt[ $k ] . '</em></button>';
			}
			echo '</div><ul class="wpyar-events">';
			foreach ( $rows as $r ) {
				echo '<li class="wpyar-event is-' . esc_attr( WPyar_UI::level( $r['severity'] ) ) . '" data-sev="' . esc_attr( $r['severity'] ) . '">' . WPyar_UI::severity_badge( $r['severity'] ) . '<div><b>' . esc_html( $r['title'] ) . '</b>' . ( '' !== trim( (string) $r['body'] ) ? '<p>' . esc_html( wp_trim_words( (string) $r['body'], 30 ) ) . '</p>' : '' ) . '</div>' . WPyar_UI::ago( $r['created_at'] ) . '</li>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			}
			echo '</ul><p class="wpyar-empty" data-wpyar-nomatch hidden>' . esc_html__( 'No events match this filter.', 'wpyar' ) . '</p>';
		}
		echo '</section>';

		echo '<div class="wpyar-grid2">';
		// Rules form.
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" class="wpyar-card" data-wpyar-form data-wpyar-track>' . WPyar_UI::card_head( __( 'Alert rules', 'wpyar' ), 'alert', __( 'Choose which events raise a security alert.', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		wp_nonce_field( 'wpyar_security_rules' );
		echo '<input type="hidden" name="action" value="wpyar_security_rules">';
		if ( ! WPyar_Alerts::settings()['security'] ) {
			echo '<div class="wpyar-notice">' . WPyar_UI::icon( 'alert' ) . '<span>' . esc_html__( 'Security alerts are switched off on the Alerts tab, so none of these rules will notify.', 'wpyar' ) . '</span></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		foreach ( WPyar_Notify::security_rules() as $k => $r ) {
			echo WPyar_UI::toggle( 'security[' . $k . ']', $r[0], $r[1], ! empty( $notify['security'][ $k ] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '<div class="wpyar-field wpyar-sub"><span class="wpyar-field-text"><b>' . esc_html__( 'Alert after this many failed sign-ins', 'wpyar' ) . '</b></span><input type="number" min="3" max="100" name="security[failed_n]" aria-label="' . esc_attr__( 'Alert after this many failed sign-ins', 'wpyar' ) . '" value="' . (int) $notify['security']['failed_n'] . '"></div>';
		echo '<div class="wpyar-field wpyar-sub"><span class="wpyar-field-text"><b>' . esc_html__( 'within this many minutes', 'wpyar' ) . '</b></span><input type="number" min="1" max="1440" name="security[failed_minutes]" aria-label="' . esc_attr__( 'within this many minutes', 'wpyar' ) . '" value="' . (int) $notify['security']['failed_minutes'] . '"></div>';
		self::savebar();
		echo '</form>';

		// Roles and session.
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" class="wpyar-card" data-wpyar-form data-wpyar-track>' . WPyar_UI::card_head( __( 'Who can use the app', 'wpyar' ), 'user', __( 'Tick the roles that may sign in to the app. Leave all unticked to allow every role that can edit. Administrators are always allowed.', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		wp_nonce_field( 'wpyar_save_config' );
		echo '<input type="hidden" name="action" value="wpyar_save_config"><input type="hidden" name="tab" value="security"><div class="wpyar-pills">';
		foreach ( wp_roles()->role_names as $slug => $label ) {
			echo WPyar_UI::pill( 'roles[]', translate_user_role( $label ), in_array( $slug, $cfg['security']['roles'], true ), $slug ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '</div><div class="wpyar-field-block"><label class="wpyar-lbl" for="wpyar-session">' . esc_html__( 'Session', 'wpyar' ) . '</label>';
		echo '<div class="wpyar-field"><span class="wpyar-field-text"><b>' . esc_html__( 'Sign a device out after this many idle days (0 = default, 180 at most)', 'wpyar' ) . '</b></span><input type="number" min="0" max="180" id="wpyar-session" name="session_days" value="' . (int) $cfg['security']['session_days'] . '"></div></div>';
		self::savebar();
		echo '</form></div>';
	}

	/**
	 * Tab: alerts (summary, security, chat copy).
	 */
	private static function tab_alerts() {
		WPyar_Alerts::tab();
	}

	/**
	 * Tab: project (checklists, invoices).
	 */
	private static function tab_work() {
		WPyar_Work::render_tab();
	}

	/**
	 * Tab: notifications (expiry, orders, forms, security rules, recipients).
	 */
	private static function tab_notifications() {
		WPyar_Notify::tab();
		WPyar_Sched::section();
	}

	/**
	 * Tab: chat with paired devices.
	 */
	private static function tab_chat() {
		WPyar_Chat::tab();
	}

	/**
	 * Tab: about (English only on purpose).
	 */
	private static function tab_about() {
		WPyar_About::tab();
	}

	/**
	 * Render page.
	 */
	public static function page() {
		if ( ! current_user_can( 'edit_posts' ) ) {
			return;
		}
		$admin = current_user_can( 'manage_options' );
		$tab   = isset( $_GET['tab'] ) ? sanitize_key( wp_unslash( $_GET['tab'] ) ) : 'connect'; // phpcs:ignore WordPress.Security.NonceVerification
		if ( ! in_array( $tab, self::TABS, true ) || ( 'connect' !== $tab && ! $admin ) ) {
			$tab = 'connect';
		}
		$meta          = array(
			'connect'       => array( __( 'Overview', 'wpyar' ), __( 'Connection status, activity and upcoming expiries.', 'wpyar' ), 'overview' ),
			'features'      => array( __( 'Features', 'wpyar' ), __( 'Choose what the app can use.', 'wpyar' ), 'features' ),
			'menus'         => array( __( 'Menus and plugins', 'wpyar' ), __( 'Choose which menus show in the app.', 'wpyar' ), 'menus' ),
			'display'       => array( __( 'App display', 'wpyar' ), __( 'Home screen, order and branding.', 'wpyar' ), 'display' ),
			'work'          => array( __( 'Project', 'wpyar' ), __( 'Checklists, done work and invoices for your client.', 'wpyar' ), 'check' ),
			'security'      => array( __( 'Security', 'wpyar' ), __( 'Events, alert rules and who can sign in.', 'wpyar' ), 'shield' ),
			'alerts'        => array( __( 'Alerts', 'wpyar' ), __( 'Daily summary, security alerts and chat copy.', 'wpyar' ), 'send' ),
			'notifications' => array( __( 'Notifications', 'wpyar' ), __( 'Expiry, orders, forms, comments and reminders.', 'wpyar' ), 'bell' ),
			'chat'          => array( __( 'Chat', 'wpyar' ), __( 'Talk to the people who use the app: messages, files and update cards.', 'wpyar' ), 'chat' ),
			'about'         => array( 'About', 'What ZeonYar is, how it works and what it is built with.', 'info' ),
		);
		$b             = self::brand();
		list( $count ) = self::device_stats( WPyar_Auth::devices( $admin ? null : get_current_user_id() ) );
		$pill          = $count
			? sprintf( /* translators: %d: number of devices */ _n( '%d device connected', '%d devices connected', $count, 'wpyar' ), $count )
			: __( 'Ready to pair', 'wpyar' );

		echo '<div class="wrap"><h1 class="screen-reader-text">ZeonYar</h1><hr class="wp-header-end"><div class="wpyar-app" dir="' . ( WPyar_I18n::is_rtl() ? 'rtl' : 'ltr' ) . '">';
		echo '<header class="wpyar-top"><span class="wpyar-logo">' . self::logo_svg() . '</span><span class="wpyar-titles"><b>' . esc_html( '' !== $b['name'] ? $b['name'] : 'ZeonYar' ) . '</b><span class="wpyar-tag">' . esc_html__( 'Manage your site from your phone', 'wpyar' ) . ' &middot; ZeonYar</span></span>'; // phpcs:ignore WordPress.Security.EscapeOutput -- trusted bundled SVG.
		echo '<div class="wpyar-ver"><span class="wpyar-chip' . ( $count ? ' on' : '' ) . '"><i></i>' . esc_html( $pill ) . '</span></div></header>';
		echo '<div class="wpyar-shell"><nav class="wpyar-nav" aria-label="ZeonYar">';
		foreach ( $meta as $k => $m ) {
			if ( 'connect' !== $k && ! $admin ) {
				continue;
			}
			if ( 'security' === $k || 'about' === $k ) {
				echo '<span class="wpyar-nav-sep" role="separator"></span>';
			}
			echo '<a data-wpyar-nav href="' . esc_url( self::url( array( 'tab' => $k ) ) ) . '"' . ( $k === $tab ? ' aria-current="page"' : '' ) . '>' . WPyar_UI::icon( $m[2] ) . '<span>' . esc_html( $m[0] ) . '</span>' . ( 'chat' === $k ? WPyar_Chat::nav_badge() : '' ) . '</a>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '</nav><main class="wpyar-main" id="wpyar-main">';
		if ( isset( $_GET['revoked'] ) ) { // phpcs:ignore WordPress.Security.NonceVerification
			echo '<div class="wpyar-flash" role="status" data-kind="success">' . esc_html__( 'Device removed.', 'wpyar' ) . '</div>';
		}
		if ( isset( $_GET['branded'] ) ) { // phpcs:ignore WordPress.Security.NonceVerification
			echo '<div class="wpyar-flash" role="status" data-kind="success">' . esc_html__( 'Branding saved.', 'wpyar' ) . '</div>';
		}
		if ( isset( $_GET['saved'] ) && ! in_array( $tab, array( 'alerts', 'notifications' ), true ) ) { // phpcs:ignore WordPress.Security.NonceVerification
			echo '<div class="wpyar-flash" role="status" data-kind="success">' . esc_html__( 'Saved.', 'wpyar' ) . '</div>';
		}
		echo '<div class="wpyar-pagehead"><div><h2>' . esc_html( $meta[ $tab ][0] ) . '</h2><p>' . esc_html( $meta[ $tab ][1] ) . '</p></div></div>';
		call_user_func( array( __CLASS__, 'tab_' . $tab ) );
		echo '</main></div></div></div>';
	}
}
