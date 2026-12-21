<?php
/**
 * Pairing codes, per-device tokens, rate limits.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Token authentication for the wpyar/v1 namespace.
 */
class WPyar_Auth {

	const CODE_TTL   = 600;
	const TOKEN_TTL  = 15552000; // 180 days idle (sliding).
	const CODE_CHARS = 'ABCDEFGHJKMNPQRSTUVWXYZ23456789';

	/**
	 * Device row of the current request (array) or null.
	 *
	 * @var array|null
	 */
	private static $device = null;

	/**
	 * Hooks.
	 */
	public static function init() {
		add_filter( 'rest_authentication_errors', array( __CLASS__, 'rest_auth_filter' ), 99 );
	}

	/**
	 * Keep cookie-less wpyar requests from being rejected by earlier filters; token auth runs in permission callbacks.
	 *
	 * @param mixed $result Previous result.
	 * @return mixed
	 */
	public static function rest_auth_filter( $result ) {
		return $result;
	}

	/**
	 * Client IP (REMOTE_ADDR only: proxies headers are spoofable).
	 *
	 * @return string
	 */
	public static function client_ip() {
		$ip = isset( $_SERVER['REMOTE_ADDR'] ) ? sanitize_text_field( wp_unslash( $_SERVER['REMOTE_ADDR'] ) ) : '';
		return substr( $ip, 0, 64 );
	}

	/**
	 * Hash a token for storage.
	 *
	 * @param string $token Plain token.
	 * @return string
	 */
	public static function hash_token( $token ) {
		return hash_hmac( 'sha256', $token, wp_salt( 'auth' ) );
	}

	/**
	 * Create a one-time pairing code for a user.
	 *
	 * @param int $user_id WP user id.
	 * @return array{code:string,expires:int}
	 */
	public static function create_code( $user_id ) {
		$code = '';
		$max  = strlen( self::CODE_CHARS ) - 1;
		for ( $i = 0; $i < 8; $i++ ) {
			$code .= self::CODE_CHARS[ random_int( 0, $max ) ];
		}
		set_transient( 'wpyar_pc_' . hash( 'sha256', $code ), (int) $user_id, self::CODE_TTL );
		WPyar_Audit::log( 'code_created', 'Pairing code created', $user_id );
		return array(
			'code'    => $code,
			'expires' => time() + self::CODE_TTL,
		);
	}

	/**
	 * Payload that is rendered into the QR image.
	 *
	 * @param string $code Pairing code.
	 * @return string
	 */
	public static function qr_payload( $code ) {
		return wp_json_encode(
			array(
				'v'    => 1,
				'site' => home_url( '/' ),
				'api'  => rest_url( WPYAR_NS ),
				'code' => $code,
			),
			JSON_UNESCAPED_SLASHES
		);
	}

	/**
	 * Exchange a code for a device token.
	 *
	 * @param string $code     Pairing code.
	 * @param string $name     Device name.
	 * @param string $platform android|ios|other.
	 * @return array|WP_Error
	 */
	public static function exchange( $code, $name, $platform ) {
		$code = strtoupper( preg_replace( '/[^A-Za-z0-9]/', '', (string) $code ) );
		$key  = 'wpyar_pc_' . hash( 'sha256', $code );
		$uid  = get_transient( $key );
		if ( ! $uid ) {
			WPyar_Audit::log( 'pair_failed', 'Bad or expired code' );
			return new WP_Error( 'wpyar_bad_code', __( 'The pairing code is wrong or expired.', 'wpyar' ), array( 'status' => 403 ) );
		}
		// Claim the code atomically (unique option name): a parallel request cannot redeem it twice.
		$claim = 'wpyar_claim_' . md5( $key );
		if ( ! add_option( $claim, time(), '', 'no' ) ) {
			WPyar_Audit::log( 'pair_failed', 'Code already used' );
			return new WP_Error( 'wpyar_bad_code', __( 'The pairing code is wrong or expired.', 'wpyar' ), array( 'status' => 403 ) );
		}
		delete_transient( $key );
		delete_option( $claim );
		$user = get_userdata( (int) $uid );
		if ( ! $user || ! user_can( $user, 'edit_posts' ) ) {
			return new WP_Error( 'wpyar_no_user', __( 'This user cannot be paired.', 'wpyar' ), array( 'status' => 403 ) );
		}
		$platform = in_array( $platform, array( 'android', 'ios' ), true ) ? $platform : 'other';
		$token    = 'wpy_' . bin2hex( random_bytes( 24 ) );
		global $wpdb;
		$wpdb->insert( // phpcs:ignore WordPress.DB.DirectDatabaseQuery.DirectQuery
			WPyar_DB::table( 'devices' ),
			array(
				'user_id'    => $user->ID,
				'name'       => substr( sanitize_text_field( $name ), 0, 120 ),
				'platform'   => $platform,
				'token_hash' => self::hash_token( $token ),
				'token_hint' => substr( $token, -4 ),
				'prefs'      => wp_json_encode( WPyar_Events::default_prefs() ),
				'created_at' => gmdate( 'Y-m-d H:i:s' ),
				'last_seen'  => gmdate( 'Y-m-d H:i:s' ),
				'last_ip'    => self::client_ip(),
				'expires_at' => gmdate( 'Y-m-d H:i:s', time() + self::token_ttl() ),
			)
		);
		$device_id = (int) $wpdb->insert_id;
		WPyar_Audit::log( 'paired', 'Device paired: ' . $name, $user->ID, $device_id );
		return array(
			'token'     => $token,
			'device_id' => $device_id,
			'user'      => array(
				'id'           => $user->ID,
				'display_name' => $user->display_name,
				'roles'        => array_values( $user->roles ),
			),
		);
	}

	/**
	 * Idle lifetime of a device token in seconds (sliding; filterable).
	 *
	 * @return int
	 */
	public static function token_ttl() {
		return max( DAY_IN_SECONDS, (int) apply_filters( 'wpyar_token_ttl', self::TOKEN_TTL ) );
	}

	/**
	 * Simple fixed-window rate limiter.
	 *
	 * @param string $bucket Bucket key.
	 * @param int    $max    Max hits.
	 * @param int    $window Seconds.
	 * @return bool True when allowed.
	 */
	public static function rate_ok( $bucket, $max, $window ) {
		$key = 'wpyar_rl_' . md5( $bucket );
		$n   = (int) get_transient( $key );
		if ( $n >= $max ) {
			return false;
		}
		set_transient( $key, $n + 1, $window );
		return true;
	}

	/**
	 * Read the bearer token from the request.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return string
	 */
	private static function read_token( $request ) {
		$h = (string) $request->get_header( 'authorization' );
		if ( '' === $h && isset( $_SERVER['REDIRECT_HTTP_AUTHORIZATION'] ) ) {
			$h = sanitize_text_field( wp_unslash( $_SERVER['REDIRECT_HTTP_AUTHORIZATION'] ) );
		}
		if ( preg_match( '/^Bearer\s+(wpy_[a-f0-9]{48})$/i', trim( $h ), $m ) ) {
			return $m[1];
		}
		$x = (string) $request->get_header( 'x-wpyar-token' );
		if ( preg_match( '/^wpy_[a-f0-9]{48}$/', trim( $x ) ) ) {
			return trim( $x );
		}
		return '';
	}

	/**
	 * Authenticate a request by token and set the current user.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return array|WP_Error Device row.
	 */
	public static function authenticate( $request ) {
		if ( null !== self::$device ) {
			return self::$device;
		}
		$ip    = self::client_ip();
		$token = self::read_token( $request );
		if ( '' === $token ) {
			return new WP_Error( 'wpyar_no_token', __( 'Missing device token.', 'wpyar' ), array( 'status' => 401 ) );
		}
		global $wpdb;
		$table  = WPyar_DB::table( 'devices' );
		$device = $wpdb->get_row( // phpcs:ignore WordPress.DB.DirectDatabaseQuery
			$wpdb->prepare( "SELECT * FROM {$table} WHERE token_hash = %s", self::hash_token( $token ) ), // phpcs:ignore WordPress.DB.PreparedSQL.InterpolatedNotPrepared
			ARRAY_A
		);
		if ( ! $device || ! empty( $device['revoked_at'] ) ) {
			if ( (int) get_transient( 'wpyar_rl_' . md5( 'bad_' . $ip ) ) >= 30 ) {
				return new WP_Error( 'wpyar_rate', __( 'Too many requests.', 'wpyar' ), array( 'status' => 429 ) );
			}
			set_transient( 'wpyar_rl_' . md5( 'bad_' . $ip ), (int) get_transient( 'wpyar_rl_' . md5( 'bad_' . $ip ) ) + 1, 60 );
			return new WP_Error( 'wpyar_bad_token', __( 'Device token is invalid or revoked.', 'wpyar' ), array( 'status' => 401 ) );
		}
		$user = get_userdata( (int) $device['user_id'] );
		if ( ! $user || ! user_can( $user, 'edit_posts' ) ) {
			return new WP_Error( 'wpyar_bad_user', __( 'The paired user is no longer allowed.', 'wpyar' ), array( 'status' => 403 ) );
		}
		if ( ! self::rate_ok( 'dev_' . $device['id'], 240, 60 ) ) {
			return new WP_Error( 'wpyar_rate', __( 'Too many requests.', 'wpyar' ), array( 'status' => 429 ) );
		}
		if ( ! empty( $device['expires_at'] ) && strtotime( $device['expires_at'] . ' UTC' ) < time() ) {
			return new WP_Error( 'wpyar_token_expired', __( 'This device login expired. Pair the device again.', 'wpyar' ), array( 'status' => 401 ) );
		}
		wp_set_current_user( $user->ID );
		if ( empty( $device['last_seen'] ) || strtotime( $device['last_seen'] . ' UTC' ) < time() - 60 ) {
			$wpdb->update( // phpcs:ignore WordPress.DB.DirectDatabaseQuery
				$table,
				array(
					'last_seen'  => gmdate( 'Y-m-d H:i:s' ),
					'last_ip'    => $ip,
					'expires_at' => gmdate( 'Y-m-d H:i:s', time() + self::token_ttl() ),
				),
				array( 'id' => $device['id'] )
			); // phpcs:ignore WordPress.DB.DirectDatabaseQuery
		}
		self::$device = $device;
		return $device;
	}

	/**
	 * Current device (after authenticate).
	 *
	 * @return array|null
	 */
	public static function current_device() {
		return self::$device;
	}

	/**
	 * Reset the per-request cache (used by tests).
	 */
	public static function reset() {
		self::$device = null;
	}

	/**
	 * Build a permission callback: token auth + capability.
	 *
	 * @param string|null $cap WP capability (null = any paired device).
	 * @return callable
	 */
	public static function guard( $cap = null ) {
		return static function ( $request ) use ( $cap ) {
			$device = self::authenticate( $request );
			if ( is_wp_error( $device ) ) {
				return $device;
			}
			if ( $cap && ! current_user_can( $cap ) ) {
				return new WP_Error( 'wpyar_forbidden', __( 'Your account may not do this.', 'wpyar' ), array( 'status' => 403 ) );
			}
			return WPyar_Menus::gate( $request );
		};
	}

	/**
	 * Revoke a device.
	 *
	 * @param int $device_id Device id.
	 * @param int $by_user   Acting user.
	 * @return bool
	 */
	public static function revoke( $device_id, $by_user ) {
		global $wpdb;
		$done = $wpdb->update( // phpcs:ignore WordPress.DB.DirectDatabaseQuery
			WPyar_DB::table( 'devices' ),
			array( 'revoked_at' => gmdate( 'Y-m-d H:i:s' ) ),
			array( 'id' => (int) $device_id )
		);
		if ( $done ) {
			WPyar_Audit::log( 'revoked', 'Device revoked', $by_user, $device_id );
			if ( class_exists( 'WPyar_Chat' ) ) {
				WPyar_Chat::purge_device( $device_id );
			}
		}
		return (bool) $done;
	}

	/**
	 * List devices.
	 *
	 * @param int|null $user_id Limit to a user, or null for all.
	 * @return array
	 */
	public static function devices( $user_id = null ) {
		global $wpdb;
		$table = WPyar_DB::table( 'devices' );
		if ( null === $user_id ) {
			$rows = $wpdb->get_results( "SELECT * FROM {$table} ORDER BY id DESC", ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		} else {
			$rows = $wpdb->get_results( $wpdb->prepare( "SELECT * FROM {$table} WHERE user_id = %d ORDER BY id DESC", (int) $user_id ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		}
		return array_map( array( __CLASS__, 'public_device' ), (array) $rows );
	}

	/**
	 * Fetch one device row.
	 *
	 * @param int $id Device id.
	 * @return array|null
	 */
	public static function get_device( $id ) {
		global $wpdb;
		$table = WPyar_DB::table( 'devices' );
		return $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$table} WHERE id = %d", (int) $id ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
	}

	/**
	 * Strip secrets from a device row.
	 *
	 * @param array $d Row.
	 * @return array
	 */
	public static function public_device( $d ) {
		return array(
			'id'         => (int) $d['id'],
			'user_id'    => (int) $d['user_id'],
			'name'       => $d['name'],
			'platform'   => $d['platform'],
			'token_hint' => $d['token_hint'],
			'created_at' => $d['created_at'],
			'last_seen'  => $d['last_seen'],
			'expires_at' => $d['expires_at'] ?? null,
			'revoked'    => ! empty( $d['revoked_at'] ),
		);
	}
}
