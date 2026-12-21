<?php
/**
 * Plugin admin pages inside the app: one-time, scoped wp-admin sessions.
 *
 * Design (docs/DECISIONS.md, item 17a): the app asks `POST wpyar/v1/plugin-pages/open {id}`. The id must be a
 * menu entry from the saved snapshot that the site admin switched on. The reply is a 60 s one-time URL on the
 * site itself. Opening it starts a short wp-admin session (20 min) whose session record carries a scope: the one
 * admin page, and read or write. Every request of a scoped session is checked here, before any other plugin runs,
 * so read-only really blocks POST on the server. No url ever comes from the app, so there is no open redirect.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Opens whitelisted plugin admin pages for a paired device.
 */
class WPyar_Pages {

	const TTL_LINK    = 60;
	const TTL_SESSION = 1200;
	const URL_RE      = '/^[a-z0-9_-]+\.php(\?[A-Za-z0-9_%=&.\-]*)?$/';
	/** Admin scripts that must never be opened from the app (users, plugins, code editors, export...). */
	const DENY = array( 'users.php', 'user-new.php', 'user-edit.php', 'profile.php', 'plugins.php', 'plugin-install.php', 'plugin-editor.php', 'theme-editor.php', 'theme-install.php', 'themes.php', 'update-core.php', 'update.php', 'options.php', 'import.php', 'export.php', 'export-personal-data.php', 'erase-personal-data.php', 'upgrade.php', 'setup-config.php', 'network.php' );

	/**
	 * Session data attached while a scoped session is created.
	 *
	 * @var array|null
	 */
	private static $attach = null;

	/**
	 * Per-request cache of the scope.
	 *
	 * @var array|false|null
	 */
	private static $scope = null;

	/**
	 * Hooks. Runs on plugins_loaded, so a scoped session is limited before other plugins handle the request.
	 */
	public static function init() {
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
		add_action( 'init', array( __CLASS__, 'maybe_consume' ), 1 );
		add_filter( 'attach_session_information', array( __CLASS__, 'attach_session' ) );
		self::enforce();
	}

	/**
	 * Register the open route. The name must not start with a built-in area segment (pages, posts...).
	 */
	public static function routes() {
		register_rest_route(
			WPYAR_NS,
			'/plugin-pages/open',
			array(
				'methods'             => 'POST',
				'callback'            => array( __CLASS__, 'open' ),
				'permission_callback' => WPyar_Auth::guard(),
				'args'                => array(
					'id' => array(
						'required'          => true,
						'type'              => 'string',
						'validate_callback' => array( 'WPyar_Menus', 'valid_id' ),
					),
				),
			)
		);
	}

	/**
	 * Is this relative admin url safe to open (shape + not on the deny list)?
	 *
	 * @param string $url Relative url like admin.php?page=x.
	 * @return bool
	 */
	public static function url_ok( $url ) {
		$url = (string) $url;
		if ( ! preg_match( self::URL_RE, $url ) ) {
			return false;
		}
		return ! in_array( basename( explode( '?', $url, 2 )[0] ), self::DENY, true );
	}

	/**
	 * Resolve a menu id to what the app may open for a user.
	 *
	 * @param string       $id   Menu row or submenu id.
	 * @param WP_User|null $user User (default: current).
	 * @return array|WP_Error {id,title,url,access}
	 */
	public static function resolve( $id, $user = null ) {
		$user = $user ? $user : wp_get_current_user();
		$cfg  = WPyar_Menus::config();
		if ( $cfg['security']['roles'] && ! user_can( $user, 'manage_options' ) && ! array_intersect( (array) $user->roles, $cfg['security']['roles'] ) ) {
			return new WP_Error( 'wpyar_role', __( 'The app is not enabled for your role.', 'wpyar' ), array( 'status' => 403 ) );
		}
		$found = null;
		foreach ( WPyar_Menus::tree() as $row ) {
			if ( $row['id'] === $id ) {
				$found = array( $row, $row, false );
				break;
			}
			foreach ( $row['children'] as $k ) {
				if ( $k['id'] === $id ) {
					$found = array( $k, $row, true );
					break 2;
				}
			}
		}
		if ( ! $found ) {
			return new WP_Error( 'wpyar_unknown_page', __( 'This menu entry does not exist.', 'wpyar' ), array( 'status' => 404 ) );
		}
		list( $item, $row, $child ) = $found;
		$rc                         = WPyar_Menus::row_cfg( $cfg, $row );
		$ic                         = $child && isset( $cfg['menus'][ $item['id'] ] ) ? $cfg['menus'][ $item['id'] ] : $rc;
		if ( ! $rc['show'] || 'off' === $rc['access'] || ! $ic['show'] || 'off' === $ic['access'] || ( $row['area'] && 'off' === WPyar_Menus::access( $row['area'] ) ) ) {
			return new WP_Error( 'wpyar_page_off', __( 'This page is switched off for the app.', 'wpyar' ), array( 'status' => 403 ) );
		}
		if ( $row['area'] || ( ! empty( $row['core'] ) && ! isset( $cfg['menus'][ $row['id'] ] ) ) ) {
			return new WP_Error( 'wpyar_page_native', __( 'The app has its own screen for this part.', 'wpyar' ), array( 'status' => 403 ) );
		}
		if ( ( $row['cap'] && ! user_can( $user, $row['cap'] ) ) || ( $item['cap'] && ! user_can( $user, $item['cap'] ) ) ) {
			return new WP_Error( 'wpyar_forbidden', __( 'Your account may not open this page.', 'wpyar' ), array( 'status' => 403 ) );
		}
		if ( ! self::url_ok( $item['url'] ) ) {
			return new WP_Error( 'wpyar_page_denied', __( 'This page cannot be opened in the app.', 'wpyar' ), array( 'status' => 403 ) );
		}
		return array(
			'id'     => $item['id'],
			'title'  => $item['title'],
			'url'    => $item['url'],
			'access' => $ic['access'],
		);
	}

	/**
	 * REST: create the one-time link for an allowed entry.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return array|WP_Error
	 */
	public static function open( $request ) {
		$dev = WPyar_Auth::current_device();
		$uid = get_current_user_id();
		$did = $dev ? (int) $dev['id'] : 0;
		if ( ! WPyar_Auth::rate_ok( 'open_' . $did, 20, 60 ) ) {
			return new WP_Error( 'wpyar_rate', __( 'Too many requests.', 'wpyar' ), array( 'status' => 429 ) );
		}
		$r = self::resolve( (string) $request['id'] );
		if ( is_wp_error( $r ) ) {
			WPyar_Audit::log( 'page_open_denied', (string) $request['id'] . ': ' . $r->get_error_code(), $uid, $did );
			return $r;
		}
		$token = bin2hex( random_bytes( 20 ) );
		set_transient(
			'wpyar_op_' . hash( 'sha256', $token ),
			array(
				'uid' => $uid,
				'did' => $did,
				'id'  => $r['id'],
			),
			self::TTL_LINK
		);
		WPyar_Audit::log( 'page_open', $r['id'] . ' ' . $r['title'] . ' (' . $r['access'] . ')', $uid, $did );
		return array(
			'url'        => add_query_arg( 'wpyar_open', $token, home_url( '/' ) ),
			'expires_in' => self::TTL_LINK,
			'access'     => $r['access'],
			'title'      => $r['title'],
		);
	}

	/**
	 * Redeem a one-time token (single use, atomic). No cookies here.
	 *
	 * @param string $token Token from the url.
	 * @return array|WP_Error {uid,scope}
	 */
	public static function consume( $token ) {
		$bad = new WP_Error( 'wpyar_bad_link', __( 'This link is wrong, used or expired.', 'wpyar' ), array( 'status' => 403 ) );
		if ( ! preg_match( '/^[a-f0-9]{40}$/', (string) $token ) ) {
			return $bad;
		}
		$key  = 'wpyar_op_' . hash( 'sha256', $token );
		$data = get_transient( $key );
		if ( ! is_array( $data ) ) {
			return $bad;
		}
		$claim = 'wpyar_claim_' . md5( $key );
		if ( ! add_option( $claim, time(), '', 'no' ) ) {
			return $bad;
		}
		delete_transient( $key );
		delete_option( $claim );
		$dev  = WPyar_Auth::get_device( (int) $data['did'] );
		$user = get_userdata( (int) $data['uid'] );
		if ( ! $dev || ! empty( $dev['revoked_at'] ) || ! $user || (int) $dev['user_id'] !== (int) $user->ID ) {
			return $bad;
		}
		$r = self::resolve( (string) $data['id'], $user );
		if ( is_wp_error( $r ) ) {
			return $r;
		}
		return array(
			'uid'   => (int) $user->ID,
			'did'   => (int) $dev['id'],
			'scope' => array(
				'id'     => $r['id'],
				'url'    => $r['url'],
				'access' => $r['access'],
			),
		);
	}

	/**
	 * Create a wp session carrying the scope. Returns the session token.
	 *
	 * @param int   $uid   User.
	 * @param array $scope Scope {id,url,access}.
	 * @return string
	 */
	public static function create_session( $uid, $scope ) {
		self::$attach = array( 'wpyar_scope' => $scope );
		$token        = WP_Session_Tokens::get_instance( (int) $uid )->create( time() + self::TTL_SESSION );
		self::$attach = null;
		return $token;
	}

	/**
	 * Filter: add the scope to a session while it is being created.
	 *
	 * @param array $session Session data.
	 * @return array
	 */
	public static function attach_session( $session ) {
		return self::$attach ? array_merge( (array) $session, self::$attach ) : $session;
	}

	/**
	 * Scope stored in a session ('' when none).
	 *
	 * @param int    $uid   User.
	 * @param string $token Session token.
	 * @return array|null
	 */
	public static function session_scope( $uid, $token ) {
		$s = WP_Session_Tokens::get_instance( (int) $uid )->get( $token );
		return ( is_array( $s ) && isset( $s['wpyar_scope'] ) && is_array( $s['wpyar_scope'] ) ) ? $s['wpyar_scope'] : null;
	}

	/**
	 * Front handler for /?wpyar_open=token: redeem, start the scoped session, go to the admin page.
	 */
	public static function maybe_consume() {
		if ( ! isset( $_GET['wpyar_open'] ) || is_admin() ) { // phpcs:ignore WordPress.Security.NonceVerification
			return;
		}
		$token = sanitize_text_field( wp_unslash( $_GET['wpyar_open'] ) ); // phpcs:ignore WordPress.Security.NonceVerification
		$ip    = WPyar_Auth::client_ip();
		if ( ! WPyar_Auth::rate_ok( 'openlink_' . $ip, 30, 60 ) ) {
			self::stop( 429, 'Too many requests.' );
		}
		$r = self::consume( $token );
		if ( is_wp_error( $r ) ) {
			WPyar_Audit::log( 'page_link_failed', $r->get_error_code() );
			self::stop( 403, $r->get_error_message() );
		}
		$sess = self::create_session( $r['uid'], $r['scope'] );
		$ttl  = static function () {
			return self::TTL_SESSION;
		};
		add_filter( 'auth_cookie_expiration', $ttl );
		wp_set_auth_cookie( $r['uid'], false, '', $sess );
		remove_filter( 'auth_cookie_expiration', $ttl );
		WPyar_Audit::log( 'page_session', $r['scope']['id'] . ' (' . $r['scope']['access'] . ')', $r['uid'], $r['did'] );
		wp_safe_redirect( admin_url( $r['scope']['url'] ) );
		exit;
	}

	/**
	 * Does this request belong to a scoped session? Returns the scope or null.
	 *
	 * @return array|null
	 */
	public static function request_scope() {
		if ( null !== self::$scope ) {
			return self::$scope ? self::$scope : null;
		}
		self::$scope = false;
		if ( ! defined( 'LOGGED_IN_COOKIE' ) || empty( $_COOKIE[ LOGGED_IN_COOKIE ] ) ) {
			return null;
		}
		$uid = wp_validate_auth_cookie( '', 'logged_in' );
		if ( ! $uid ) {
			return null;
		}
		$c = wp_parse_auth_cookie( '', 'logged_in' );
		if ( ! $c || empty( $c['token'] ) ) {
			return null;
		}
		$scope = self::session_scope( $uid, $c['token'] );
		if ( $scope ) {
			self::$scope = $scope;
			return $scope;
		}
		return null;
	}

	/**
	 * Block every request of a scoped session that leaves its page, and every write of a read-only one.
	 */
	public static function enforce() {
		$scope = self::request_scope();
		if ( ! $scope ) {
			return;
		}
		$script  = isset( $_SERVER['SCRIPT_NAME'] ) ? sanitize_text_field( wp_unslash( $_SERVER['SCRIPT_NAME'] ) ) : '';
		$method  = isset( $_SERVER['REQUEST_METHOD'] ) ? sanitize_text_field( wp_unslash( $_SERVER['REQUEST_METHOD'] ) ) : 'GET';
		$referer = isset( $_SERVER['HTTP_REFERER'] ) ? esc_url_raw( wp_unslash( $_SERVER['HTTP_REFERER'] ) ) : '';
		$get     = array();
		foreach ( (array) $_GET as $k => $v ) { // phpcs:ignore WordPress.Security.NonceVerification
			$get[ (string) $k ] = is_scalar( $v ) ? sanitize_text_field( wp_unslash( (string) $v ) ) : '';
		}
		$err = self::check( $scope, $method, $script, $get, $referer );
		if ( null !== $err ) {
			WPyar_Audit::log( 'page_blocked', substr( $method . ' ' . basename( $script ) . ': ' . $err, 0, 200 ), get_current_user_id() );
			self::stop( 403, $err );
		}
	}

	/**
	 * Decide one request of a scoped session. Pure: returns null when allowed, else the reason.
	 *
	 * @param array  $scope   Scope {id,url,access}.
	 * @param string $method  HTTP method.
	 * @param string $script  SCRIPT_NAME of the request.
	 * @param array  $get     Query args.
	 * @param string $referer Referer url.
	 * @return string|null
	 */
	public static function check( $scope, $method, $script, $get, $referer ) {
		$method = strtoupper( (string) $method );
		$write  = isset( $scope['access'] ) && 'write' === $scope['access'];
		$read   = in_array( $method, array( 'GET', 'HEAD' ), true );
		if ( ! $read && ! $write ) {
			return 'This page is read-only in the app.';
		}
		if ( 'wp-admin' !== basename( dirname( (string) $script ) ) ) {
			return 'This session only opens the page chosen in the ZeonYar app.';
		}
		$base = basename( (string) $script );
		if ( in_array( $base, array( 'load-styles.php', 'load-scripts.php' ), true ) ) {
			return $read ? null : 'Not allowed.';
		}
		if ( self::matches( (string) $scope['url'], $base, (array) $get ) ) {
			return null;
		}
		if ( $write && in_array( $base, array( 'admin-ajax.php', 'admin-post.php' ), true ) && self::referer_matches( (string) $scope['url'], (string) $referer ) ) {
			return null;
		}
		return 'This session only opens the page chosen in the ZeonYar app.';
	}

	/**
	 * Does a request script + query match the entry url (same script, same page args)?
	 *
	 * @param string $url  Entry url (relative).
	 * @param string $base Script basename.
	 * @param array  $get  Query args.
	 * @return bool
	 */
	public static function matches( $url, $base, $get ) {
		$p = explode( '?', $url, 2 );
		if ( basename( $p[0] ) !== $base ) {
			return false;
		}
		$q = array();
		if ( isset( $p[1] ) ) {
			parse_str( $p[1], $q );
		}
		if ( isset( $get['page'] ) && ! isset( $q['page'] ) ) {
			return false;
		}
		foreach ( $q as $k => $v ) {
			if ( ! isset( $get[ $k ] ) || (string) $get[ $k ] !== (string) $v ) {
				return false;
			}
		}
		return true;
	}

	/**
	 * Is the referer a page of this site that matches the entry?
	 *
	 * @param string $url     Entry url.
	 * @param string $referer Referer.
	 * @return bool
	 */
	public static function referer_matches( $url, $referer ) {
		$r = wp_parse_url( $referer );
		$h = wp_parse_url( home_url() );
		if ( ! $r || empty( $r['host'] ) || ! $h || empty( $h['host'] ) || strtolower( $r['host'] ) !== strtolower( $h['host'] ) ) {
			return false;
		}
		$q = array();
		if ( ! empty( $r['query'] ) ) {
			parse_str( $r['query'], $q );
		}
		return self::matches( $url, basename( isset( $r['path'] ) ? $r['path'] : '' ), $q );
	}

	/**
	 * Plain 4xx page and stop.
	 *
	 * @param int    $status  HTTP status.
	 * @param string $message Text.
	 */
	private static function stop( $status, $message ) {
		status_header( $status );
		nocache_headers();
		header( 'Content-Type: text/plain; charset=utf-8' );
		echo esc_html( $message );
		exit;
	}

	/**
	 * Reset the per-request cache (used by tests).
	 */
	public static function reset() {
		self::$scope = null;
	}
}
