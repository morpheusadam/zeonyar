<?php
/**
 * Security watch: new admins, role changes, sign-ins from new networks, failed sign-ins,
 * plugin/theme changes, site address changes and daily file integrity checks.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Security rules behind the notification settings.
 */
class WPyar_Watch {

	const BASE     = 'wpyar_notify_base';
	const CORE_SIG = 'wpyar_notify_core_sig';
	const IPS      = 'wpyar_known_ips';

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'user_register', array( __CLASS__, 'on_user_register' ), 10, 1 );
		add_action( 'set_user_role', array( __CLASS__, 'on_set_role' ), 10, 3 );
		add_action( 'wp_login_failed', array( __CLASS__, 'on_login_failed' ), 10, 1 );
		add_action( 'wp_login', array( __CLASS__, 'on_login' ), 10, 2 );
		add_action( 'activated_plugin', array( __CLASS__, 'on_plugin_activated' ), 10, 1 );
		add_action( 'deleted_plugin', array( __CLASS__, 'on_plugin_deleted' ), 10, 2 );
		add_action( 'upgrader_process_complete', array( __CLASS__, 'on_upgrader' ), 10, 2 );
		add_action( 'switch_theme', array( __CLASS__, 'on_switch_theme' ), 10, 1 );
		add_action( 'deleted_theme', array( __CLASS__, 'on_theme_deleted' ), 10, 1 );
		add_action( 'update_option_siteurl', array( __CLASS__, 'on_url_change' ), 10, 2 );
		add_action( 'update_option_home', array( __CLASS__, 'on_url_change' ), 10, 2 );
		add_action( WPyar_Notify::HOOK, array( __CLASS__, 'integrity' ) );
	}

	/**
	 * Is this security rule on? (Alerts master switch and the rule itself.)
	 *
	 * @param string $flag Rule key.
	 * @return bool
	 */
	public static function enabled( $flag ) {
		if ( ! WPyar_Alerts::settings()['security'] ) {
			return false;
		}
		$s = WPyar_Notify::settings()['security'];
		return ! empty( $s[ $flag ] );
	}

	/**
	 * True the first time a key is seen within $ttl seconds.
	 *
	 * @param string $key Key.
	 * @param int    $ttl Seconds.
	 * @return bool
	 */
	private static function once( $key, $ttl ) {
		$key = 'wpyar_w_' . substr( md5( $key ), 0, 24 );
		if ( get_transient( $key ) ) {
			return false;
		}
		set_transient( $key, 1, $ttl );
		return true;
	}

	/**
	 * Mask an IP address (IPv4 to /24, IPv6 to /48). Empty when invalid.
	 *
	 * @param string $ip IP.
	 * @return string
	 */
	public static function mask_ip( $ip ) {
		$ip = (string) $ip;
		if ( filter_var( $ip, FILTER_VALIDATE_IP, FILTER_FLAG_IPV4 ) ) {
			$p = explode( '.', $ip );
			return $p[0] . '.' . $p[1] . '.' . $p[2] . '.0/24';
		}
		if ( filter_var( $ip, FILTER_VALIDATE_IP, FILTER_FLAG_IPV6 ) ) {
			$bin = inet_pton( $ip );
			if ( false === $bin ) {
				return '';
			}
			$h = bin2hex( substr( $bin, 0, 6 ) );
			return implode( ':', str_split( $h, 4 ) ) . '::/48';
		}
		return '';
	}

	/**
	 * Raise a security event.
	 *
	 * @param mixed  $title    Message.
	 * @param mixed  $body     Message.
	 * @param string $severity Severity.
	 */
	private static function raise( $title, $body = '', $severity = 'warning' ) {
		WPyar_Notify::emit(
			'security',
			0,
			$title,
			$body,
			array(
				'severity' => $severity,
				'target'   => 'security',
			)
		);
	}

	/* ------------------------------------------------------------------ users */

	/**
	 * A new user: warn when it is an administrator.
	 *
	 * @param int $user_id User id.
	 */
	public static function on_user_register( $user_id ) {
		if ( ! self::enabled( 'new_admin' ) ) {
			return;
		}
		$u = get_userdata( (int) $user_id );
		if ( $u && in_array( 'administrator', (array) $u->roles, true ) && self::once( 'adm_' . (int) $user_id, 300 ) ) {
			self::raise( WPyar_Notify::msg( 'New administrator account' ), $u->user_login, 'critical' );
		}
	}

	/**
	 * A role changed: warn when a user became administrator.
	 *
	 * @param int      $user_id   User id.
	 * @param string   $role      New role.
	 * @param string[] $old_roles Old roles.
	 */
	public static function on_set_role( $user_id, $role, $old_roles ) {
		if ( ! self::enabled( 'role_change' ) ) {
			return;
		}
		if ( 'administrator' === $role && ! in_array( 'administrator', (array) $old_roles, true ) && self::once( 'adm_' . (int) $user_id, 300 ) ) {
			$u = get_userdata( (int) $user_id );
			self::raise( WPyar_Notify::msg( 'A user became administrator' ), $u ? $u->user_login : '', 'critical' );
		}
	}

	/**
	 * A sign-in failed: sliding window, alert when the limit is reached (no names stored, IP masked).
	 *
	 * @param string $username Unused.
	 */
	public static function on_login_failed( $username ) {
		unset( $username );
		if ( ! self::enabled( 'failed' ) ) {
			return;
		}
		$s    = WPyar_Notify::settings()['security'];
		$now  = time();
		$win  = max( 1, (int) $s['failed_minutes'] ) * 60;
		$ts   = get_transient( 'wpyar_fl_win' );
		$ts   = is_array( $ts ) ? $ts : array();
		$ts   = array_values(
			array_filter(
				$ts,
				static function ( $t ) use ( $now, $win ) {
					return $t > $now - $win;
				}
			)
		);
		$ts[] = $now;
		$ts   = array_slice( $ts, -200 );
		set_transient( 'wpyar_fl_win', $ts, $win + 60 );
		$net = self::mask_ip( WPyar_Auth::client_ip() );
		if ( '' !== $net ) {
			set_transient( 'wpyar_fl_last', $net, $win + 60 );
		}
		if ( count( $ts ) >= (int) $s['failed_n'] && ! get_transient( 'wpyar_fl_alert' ) ) {
			set_transient( 'wpyar_fl_alert', 1, $win );
			$last = (string) get_transient( 'wpyar_fl_last' );
			$body = WPyar_Notify::msg( '%1$d failed sign-in attempts in %2$d minutes', count( $ts ), (int) $s['failed_minutes'] );
			if ( '' !== $last ) {
				$net_msg = WPyar_Notify::msg( 'Last network: %s', $last );
				$body    = array(
					'fa' => $body['fa'] . ' - ' . $net_msg['fa'],
					'en' => $body['en'] . ' - ' . $net_msg['en'],
				);
			}
			self::raise( WPyar_Notify::msg( 'Many failed sign-ins' ), $body, 'warning' );
		}
	}

	/**
	 * Fingerprint of a network (keyed hash of the masked IP; the IP itself is never stored).
	 *
	 * @param string $net Masked network.
	 * @return string
	 */
	private static function fingerprint( $net ) {
		return substr( hash_hmac( 'sha256', $net, wp_salt() ), 0, 16 );
	}

	/**
	 * An administrator signed in: warn when the network (or country) is new.
	 *
	 * @param string  $login User login.
	 * @param WP_User $user  User.
	 */
	public static function on_login( $login, $user ) {
		if ( ! $user instanceof WP_User || ! user_can( $user, 'manage_options' ) || ! self::enabled( 'new_login' ) ) {
			return;
		}
		$net = self::mask_ip( WPyar_Auth::client_ip() );
		if ( '' === $net ) {
			return;
		}
		$tokens = array( self::fingerprint( $net ) );
		$cc     = isset( $_SERVER['HTTP_CF_IPCOUNTRY'] ) ? strtoupper( substr( preg_replace( '/[^A-Za-z]/', '', sanitize_text_field( wp_unslash( $_SERVER['HTTP_CF_IPCOUNTRY'] ) ) ), 0, 2 ) ) : '';
		if ( 2 === strlen( $cc ) ) {
			$tokens[] = 'c:' . $cc;
		}
		$known = get_user_meta( $user->ID, self::IPS, true );
		if ( ! is_array( $known ) ) {
			update_user_meta( $user->ID, self::IPS, $tokens );
			return; // First sign-in only sets the baseline.
		}
		$new = array_diff( $tokens, $known );
		if ( ! $new ) {
			return;
		}
		$known = array_slice( array_values( array_unique( array_merge( $known, $tokens ) ) ), -30 );
		update_user_meta( $user->ID, self::IPS, $known );
		$country_new = in_array( 'c:' . $cc, $new, true );
		$body        = WPyar_Notify::msg( '%1$s signed in from a new network (%2$s)', $login, $net );
		if ( $country_new ) {
			$c    = WPyar_Notify::msg( 'New country: %s', $cc );
			$body = array(
				'fa' => $body['fa'] . ' - ' . $c['fa'],
				'en' => $body['en'] . ' - ' . $c['en'],
			);
		}
		self::raise( WPyar_Notify::msg( 'Administrator sign-in from a new network' ), $body, 'warning' );
	}

	/* ------------------------------------------------------------------ plugins, themes, address */

	/**
	 * Plugin activated.
	 *
	 * @param string $plugin Plugin file.
	 */
	public static function on_plugin_activated( $plugin ) {
		if ( self::enabled( 'plugins' ) && self::once( 'pa_' . $plugin, 120 ) ) {
			self::raise( WPyar_Notify::msg( 'Plugin activated' ), dirname( $plugin ) === '.' ? basename( $plugin, '.php' ) : dirname( $plugin ) );
		}
	}

	/**
	 * Plugin deleted.
	 *
	 * @param string $plugin  Plugin file.
	 * @param bool   $deleted Whether it was deleted.
	 */
	public static function on_plugin_deleted( $plugin, $deleted ) {
		if ( $deleted && self::enabled( 'plugins' ) && self::once( 'pd_' . $plugin, 120 ) ) {
			self::raise( WPyar_Notify::msg( 'Plugin deleted' ), dirname( $plugin ) === '.' ? basename( $plugin, '.php' ) : dirname( $plugin ) );
		}
	}

	/**
	 * Plugin or theme installed through the upgrader.
	 *
	 * @param object $upgrader Upgrader.
	 * @param array  $data     Context.
	 */
	public static function on_upgrader( $upgrader, $data ) {
		unset( $upgrader );
		if ( ! is_array( $data ) || 'install' !== ( $data['action'] ?? '' ) || ! self::enabled( 'plugins' ) ) {
			return;
		}
		$type = $data['type'] ?? '';
		if ( 'plugin' === $type && self::once( 'pi_' . wp_json_encode( $data ), 120 ) ) {
			self::raise( WPyar_Notify::msg( 'Plugin installed' ), '' );
		} elseif ( 'theme' === $type && self::once( 'ti_' . wp_json_encode( $data ), 120 ) ) {
			self::raise( WPyar_Notify::msg( 'Theme installed' ), '' );
		}
	}

	/**
	 * Theme switched.
	 *
	 * @param string $name New theme name.
	 */
	public static function on_switch_theme( $name ) {
		if ( self::enabled( 'plugins' ) && self::once( 'ts_' . $name, 120 ) ) {
			self::raise( WPyar_Notify::msg( 'Theme activated' ), (string) $name );
		}
	}

	/**
	 * Theme deleted.
	 *
	 * @param string $stylesheet Theme folder.
	 */
	public static function on_theme_deleted( $stylesheet ) {
		if ( self::enabled( 'plugins' ) && self::once( 'td_' . $stylesheet, 120 ) ) {
			self::raise( WPyar_Notify::msg( 'Theme deleted' ), (string) $stylesheet );
		}
	}

	/**
	 * Site address (siteurl/home) changed.
	 *
	 * @param mixed $old       Old value.
	 * @param mixed $new_value New value.
	 */
	public static function on_url_change( $old, $new_value ) {
		if ( (string) $old === (string) $new_value || ! self::enabled( 'url_change' ) || ! self::once( 'url_' . $new_value, 300 ) ) {
			return;
		}
		self::raise( WPyar_Notify::msg( 'The site address was changed' ), WPyar_Notify::msg( 'Now: %s', (string) esc_url_raw( (string) $new_value ) ), 'critical' );
	}

	/* ------------------------------------------------------------------ integrity */

	/**
	 * Hash of all PHP files in a folder (capped), or '' when it cannot be read.
	 *
	 * @param string $dir      Folder or file.
	 * @param float  $deadline Microtime deadline.
	 * @return string
	 */
	public static function hash_tree( $dir, $deadline ) {
		$files = array();
		if ( is_file( $dir ) ) {
			$files[] = $dir;
		} elseif ( is_dir( $dir ) ) {
			try {
				$it = new RecursiveIteratorIterator( new RecursiveDirectoryIterator( $dir, FilesystemIterator::SKIP_DOTS ) );
				foreach ( $it as $f ) {
					if ( $f->isFile() && 'php' === strtolower( $f->getExtension() ) ) {
						$files[] = $f->getPathname();
						if ( count( $files ) >= 2000 || microtime( true ) > $deadline ) {
							break;
						}
					}
				}
			} catch ( Exception $e ) {
				return '';
			}
		}
		sort( $files );
		$agg = '';
		foreach ( $files as $f ) {
			$h    = @md5_file( $f ); // phpcs:ignore WordPress.PHP.NoSilencedErrors
			$agg .= substr( $f, strlen( $dir ) ) . ':' . ( $h ? $h : '-' ) . "\n";
		}
		return md5( $agg );
	}

	/**
	 * Compare WordPress core files to the official checksums. Returns modified paths or null.
	 *
	 * @return string[]|null
	 */
	public static function core_modified() {
		global $wp_version;
		if ( ! function_exists( 'get_core_checksums' ) ) {
			require_once ABSPATH . 'wp-admin/includes/update.php';
		}
		$sums = function_exists( 'get_core_checksums' ) ? get_core_checksums( $wp_version, get_locale() ) : false;
		if ( ! is_array( $sums ) ) {
			$sums = function_exists( 'get_core_checksums' ) ? get_core_checksums( $wp_version, 'en_US' ) : false;
		}
		if ( ! is_array( $sums ) ) {
			return null;
		}
		$bad      = array();
		$deadline = microtime( true ) + 20;
		foreach ( $sums as $file => $md5 ) {
			if ( 0 === strpos( $file, 'wp-content/' ) ) {
				continue;
			}
			$path = ABSPATH . $file;
			if ( is_file( $path ) && md5_file( $path ) !== $md5 ) {
				$bad[] = $file;
			}
			if ( microtime( true ) > $deadline ) {
				break;
			}
		}
		sort( $bad );
		return $bad;
	}

	/**
	 * Daily check of core, plugin and theme files.
	 */
	public static function integrity() {
		if ( ! self::enabled( 'files' ) ) {
			return;
		}
		$changed = array();

		$bad = self::core_modified();
		if ( is_array( $bad ) ) {
			$sig = $bad ? md5( implode( '|', $bad ) ) : '';
			if ( (string) get_option( self::CORE_SIG, '' ) !== $sig ) {
				update_option( self::CORE_SIG, $sig, false );
				if ( $bad ) {
					$changed[] = 'core';
				}
			}
		}

		$base     = get_option( self::BASE, array() );
		$base     = is_array( $base ) ? $base : array();
		$new      = array();
		$deadline = microtime( true ) + 25;

		if ( ! function_exists( 'get_plugins' ) ) {
			require_once ABSPATH . 'wp-admin/includes/plugin.php';
		}
		$units = array();
		foreach ( get_plugins() as $file => $data ) {
			$slug = dirname( $file );
			$path = '.' === $slug ? WP_PLUGIN_DIR . '/' . $file : WP_PLUGIN_DIR . '/' . $slug;
			$units[ 'plugin:' . ( '.' === $slug ? basename( $file, '.php' ) : $slug ) ] = array( $path, (string) ( $data['Version'] ?? '' ) );
		}
		foreach ( wp_get_themes() as $slug => $theme ) {
			$units[ 'theme:' . $slug ] = array( $theme->get_stylesheet_directory(), (string) $theme->get( 'Version' ) );
		}
		foreach ( $units as $key => $u ) {
			if ( microtime( true ) > $deadline ) {
				$new[ $key ] = $base[ $key ] ?? array(
					'v' => $u[1],
					'h' => '',
				);
				continue;
			}
			$h   = self::hash_tree( $u[0], $deadline );
			$old = $base[ $key ] ?? null;
			if ( $old && '' !== $h && '' !== ( $old['h'] ?? '' ) && ( $old['v'] ?? '' ) === $u[1] && $old['h'] !== $h ) {
				$changed[] = $key;
			}
			$new[ $key ] = array(
				'v' => $u[1],
				'h' => '' !== $h ? $h : ( $old['h'] ?? '' ),
			);
		}
		update_option( self::BASE, $new, false );

		if ( $changed ) {
			self::raise(
				WPyar_Notify::msg( 'Files changed' ),
				WPyar_Notify::msg( 'Changed: %s', implode( ', ', array_slice( $changed, 0, 8 ) ) ),
				'critical'
			);
		}
	}
}
