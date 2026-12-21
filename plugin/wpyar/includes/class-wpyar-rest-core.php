<?php
/**
 * REST: health, pairing, site info, devices, audit, events, preferences.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Core routes.
 */
class WPyar_Rest_Core {

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
	}

	/**
	 * Register routes.
	 */
	public static function routes() {
		register_rest_route(
			WPYAR_NS,
			'/health',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'health' ),
				'permission_callback' => '__return_true',
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/pair',
			array(
				'methods'             => 'POST',
				'callback'            => array( __CLASS__, 'pair' ),
				'permission_callback' => '__return_true',
				'args'                => array(
					'code'        => array(
						'type'     => 'string',
						'required' => true,
					),
					'device_name' => array(
						'type'    => 'string',
						'default' => 'Phone',
					),
					'platform'    => array(
						'type'    => 'string',
						'default' => 'other',
					),
				),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/site/logo',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'site_logo' ),
				'permission_callback' => WPyar_Auth::guard(),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/site',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'site' ),
				'permission_callback' => WPyar_Auth::guard(),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/devices',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'devices' ),
				'permission_callback' => WPyar_Auth::guard(),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/devices/(?P<id>\d+)',
			array(
				'methods'             => 'DELETE',
				'callback'            => array( __CLASS__, 'revoke' ),
				'permission_callback' => WPyar_Auth::guard(),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/devices/current/prefs',
			array(
				array(
					'methods'             => 'GET',
					'callback'            => array( __CLASS__, 'get_prefs' ),
					'permission_callback' => WPyar_Auth::guard(),
				),
				array(
					'methods'             => 'PUT',
					'callback'            => array( __CLASS__, 'put_prefs' ),
					'permission_callback' => WPyar_Auth::guard(),
				),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/brand',
			array(
				'methods'             => 'GET',
				'callback'            => array( 'WPyar_Admin', 'brand' ),
				'permission_callback' => WPyar_Auth::guard(),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/devices/current/push-token',
			array(
				'methods'             => 'PUT',
				'callback'            => array( __CLASS__, 'put_push_token' ),
				'permission_callback' => WPyar_Auth::guard(),
				'args'                => array(
					'push_token' => array(
						'type'     => 'string',
						'required' => true,
					),
				),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/events',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'events' ),
				'permission_callback' => WPyar_Auth::guard(),
				'args'                => array(
					'since' => array(
						'type'    => 'integer',
						'default' => 0,
					),
				),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/audit',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'audit' ),
				'permission_callback' => WPyar_Auth::guard( 'manage_options' ),
			)
		);
	}

	/**
	 * Public health check (no private data).
	 *
	 * @return array
	 */
	public static function health() {
		return array(
			'ok'      => true,
			'plugin'  => 'wpyar',
			'version' => WPYAR_VERSION,
			'api'     => 1,
		);
	}

	/**
	 * Exchange a pairing code.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return array|WP_Error
	 */
	public static function pair( $request ) {
		if ( ! WPyar_Auth::rate_ok( 'pair_' . WPyar_Auth::client_ip(), 10, 600 ) ) {
			return new WP_Error( 'wpyar_rate', __( 'Too many pairing attempts. Wait a few minutes.', 'wpyar' ), array( 'status' => 429 ) );
		}
		$res = WPyar_Auth::exchange( (string) $request['code'], (string) $request['device_name'], (string) $request['platform'] );
		if ( is_wp_error( $res ) ) {
			return $res;
		}
		wp_set_current_user( $res['user']['id'] );
		$res['site'] = self::site_info();
		return $res;
	}

	/**
	 * Site info for the authenticated device.
	 *
	 * @return array
	 */
	public static function site() {
		return self::site_info();
	}

	/**
	 * Best site logo URL: custom logo, then site icon (512), else ''.
	 *
	 * @return string
	 */
	public static function logo_url() {
		$id   = (int) get_theme_mod( 'custom_logo' );
		$logo = $id ? wp_get_attachment_image_url( $id, 'medium' ) : '';
		if ( ! $logo ) {
			$logo = get_site_icon_url( 512 );
		}
		return $logo ? (string) $logo : '';
	}

	/**
	 * Small square image for app avatars: site icon (192), else custom logo, else ''.
	 *
	 * @return string
	 */
	public static function icon_url() {
		$icon = get_site_icon_url( 192 );
		if ( ! $icon ) {
			$id   = (int) get_theme_mod( 'custom_logo' );
			$icon = $id ? wp_get_attachment_image_url( $id, 'medium' ) : '';
		}
		return $icon ? (string) $icon : '';
	}

	/**
	 * Attachment id behind the current logo (custom logo or site icon).
	 *
	 * @return int
	 */
	private static function logo_attachment_id() {
		$id = (int) get_theme_mod( 'custom_logo' );
		return $id ? $id : (int) get_option( 'site_icon' );
	}

	/**
	 * Modified-time stamp so a replaced file with the same URL changes the hash.
	 *
	 * @return string
	 */
	private static function logo_file_stamp() {
		$path = get_attached_file( self::logo_attachment_id() );
		return ( $path && is_readable( $path ) ) ? (string) filemtime( $path ) : '0';
	}

	/**
	 * Small logo as a data URI so the app can cache it offline.
	 *
	 * @return array
	 */
	public static function site_logo() {
		$info = self::site_info();
		$data = '';
		$path = get_attached_file( self::logo_attachment_id() );
		if ( $path && is_readable( $path ) && filesize( $path ) <= 153600 ) {
			$mime = wp_check_filetype( $path );
			if ( 0 === strpos( (string) $mime['type'], 'image/' ) ) {
				$data = 'data:' . $mime['type'] . ';base64,' . base64_encode( (string) file_get_contents( $path ) ); // phpcs:ignore WordPress.PHP.DiscouragedPHPFunctions.obfuscation_base64_encode, WordPress.WP.AlternativeFunctions.file_get_contents_file_get_contents
			}
		}
		return array(
			'hash'     => $info['logo_hash'],
			'logo_url' => $info['logo_url'],
			'data_uri' => $data,
		);
	}
	/**
	 * Build the site info array.
	 *
	 * @return array
	 */
	public static function site_info() {
		$logo = self::logo_url();
		$woo  = class_exists( 'WooCommerce' );
		$u    = wp_get_current_user();
		return array(
			'name'            => get_bloginfo( 'name' ),
			'description'     => get_bloginfo( 'description' ),
			'url'             => home_url( '/' ),
			'logo'            => $logo,
			'logo_url'        => $logo,
			'icon'            => self::icon_url(),
			'logo_hash'       => $logo ? md5( $logo . '|' . self::logo_file_stamp() ) : '',
			'wp_version'      => get_bloginfo( 'version' ),
			'plugin_version'  => WPYAR_VERSION,
			'woocommerce'     => $woo,
			'forms'           => WPyar_Forms::active_plugins(),
			'currency'        => $woo ? get_woocommerce_currency() : '',
			'currency_symbol' => $woo ? html_entity_decode( get_woocommerce_currency_symbol() ) : '',
			'timezone'        => wp_timezone_string(),
			'locale'          => get_locale(),
			'rtl'             => is_rtl(),
			'user'            => array(
				'id'           => $u->ID,
				'display_name' => $u->display_name,
				'roles'        => array_values( $u->roles ),
				'can'          => array(
					'publish_posts'      => current_user_can( 'publish_posts' ),
					'upload_files'       => current_user_can( 'upload_files' ),
					'moderate_comments'  => current_user_can( 'moderate_comments' ),
					'manage_woocommerce' => $woo && current_user_can( 'manage_woocommerce' ), // phpcs:ignore WordPress.WP.Capabilities.Unknown
					'manage_options'     => current_user_can( 'manage_options' ),
				),
			),
		);
	}

	/**
	 * Devices of the user (admins: all).
	 *
	 * @return array
	 */
	public static function devices() {
		$all = current_user_can( 'manage_options' ) ? null : get_current_user_id();
		return array(
			'current_id' => (int) WPyar_Auth::current_device()['id'],
			'devices'    => WPyar_Auth::devices( $all ),
		);
	}

	/**
	 * Revoke a device.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return array|WP_Error
	 */
	public static function revoke( $request ) {
		$d = WPyar_Auth::get_device( (int) $request['id'] );
		if ( ! $d || ( get_current_user_id() !== (int) $d['user_id'] && ! current_user_can( 'manage_options' ) ) ) {
			return new WP_Error( 'wpyar_not_found', __( 'Device not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		WPyar_Auth::revoke( (int) $d['id'], get_current_user_id() );
		return array( 'revoked' => (int) $d['id'] );
	}

	/**
	 * Preferences of this device.
	 *
	 * @return array
	 */
	public static function get_prefs() {
		return WPyar_Events::device_prefs( WPyar_Auth::current_device() );
	}

	/**
	 * Save preferences of this device.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return array
	 */
	public static function put_prefs( $request ) {
		global $wpdb;
		$prefs = WPyar_Events::sanitize_prefs( array_replace_recursive( self::get_prefs(), (array) $request->get_json_params() ) );
		$wpdb->update( WPyar_DB::table( 'devices' ), array( 'prefs' => wp_json_encode( $prefs ) ), array( 'id' => WPyar_Auth::current_device()['id'] ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery
		return $prefs;
	}

	/**
	 * Store the FCM/APNs token for the relay.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return array
	 */
	public static function put_push_token( $request ) {
		global $wpdb;
		$wpdb->update( WPyar_DB::table( 'devices' ), array( 'push_token' => substr( sanitize_text_field( (string) $request['push_token'] ), 0, 500 ) ), array( 'id' => WPyar_Auth::current_device()['id'] ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery
		return array( 'ok' => true );
	}

	/**
	 * Polling endpoint.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return array
	 */
	public static function events( $request ) {
		return WPyar_Events::since( max( 0, (int) $request['since'] ), WPyar_Auth::current_device() );
	}

	/**
	 * Audit log.
	 *
	 * @return array
	 */
	public static function audit() {
		return array( 'items' => WPyar_Audit::recent( 100 ) );
	}
}
