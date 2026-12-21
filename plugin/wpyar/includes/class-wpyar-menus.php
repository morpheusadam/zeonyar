<?php
/**
 * App configuration chosen by the site admin: features, menus + plugins tree, display, security.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Stores and enforces what the app may show and do on this site.
 */
class WPyar_Menus {

	const OPT      = 'wpyar_app_config';
	const SNAP     = 'wpyar_menu_snapshot';
	const AREAS    = array( 'posts', 'pages', 'media', 'comments', 'forms', 'shop' );
	const FEATURES = array( 'posts', 'pages', 'media', 'comments', 'forms', 'shop', 'push' );
	const ACCESS   = array( 'off', 'read', 'write' );

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'admin_menu', array( __CLASS__, 'snapshot' ), 99999 );
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
		add_filter( 'wpyar_token_ttl', array( __CLASS__, 'token_ttl' ) );
	}

	/**
	 * Register the app-config route.
	 */
	public static function routes() {
		register_rest_route(
			WPYAR_NS,
			'/app-config',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'app_config' ),
				'permission_callback' => WPyar_Auth::guard(),
			)
		);
	}

	/**
	 * Short stable id for a menu slug.
	 *
	 * @param string $slug Menu slug.
	 * @param int    $len  Hash length.
	 * @return string
	 */
	public static function id( $slug, $len = 10 ) {
		return substr( md5( (string) $slug ), 0, $len );
	}

	/**
	 * Is this a valid row id (top level or submenu)?
	 *
	 * @param string $id Id.
	 * @return bool
	 */
	public static function valid_id( $id ) {
		return (bool) preg_match( '/^m_[a-f0-9]{10}(_[a-f0-9]{6})?$/', (string) $id );
	}

	/**
	 * Built-in app area for a wp-admin menu slug ('' when none).
	 *
	 * @param string $slug Menu slug.
	 * @return string
	 */
	public static function area_of( $slug ) {
		$map = array(
			'edit.php'                   => 'posts',
			'edit.php?post_type=page'    => 'pages',
			'upload.php'                 => 'media',
			'edit-comments.php'          => 'comments',
			'woocommerce'                => 'shop',
			'edit.php?post_type=product' => 'shop',
			'wc-orders'                  => 'shop',
			'wpcf7'                      => 'forms',
			'flamingo'                   => 'forms',
			'wpforms-overview'           => 'forms',
			'fluent_forms'               => 'forms',
		);
		return isset( $map[ $slug ] ) ? $map[ $slug ] : '';
	}

	/**
	 * Core wp-admin menu slugs (not from a plugin).
	 *
	 * @return string[]
	 */
	private static function core_slugs() {
		return array( 'index.php', 'edit.php', 'upload.php', 'edit.php?post_type=page', 'edit-comments.php', 'themes.php', 'plugins.php', 'users.php', 'tools.php', 'options-general.php' );
	}

	/**
	 * Plain title of a menu entry (no count bubbles, no tags).
	 *
	 * @param string $raw Raw title.
	 * @return string
	 */
	private static function title( $raw ) {
		$raw = preg_replace( '/<span[^>]*>.*?<\/span>/is', '', (string) $raw );
		return mb_substr( trim( wp_strip_all_tags( (string) $raw ) ), 0, 80 );
	}

	/**
	 * Relative wp-admin url for a menu slug.
	 *
	 * @param string $slug Slug.
	 * @return string
	 */
	private static function url_of( $slug ) {
		$slug = (string) $slug;
		return ( preg_match( '/\.php(\?|$)/', $slug ) ) ? $slug : 'admin.php?page=' . rawurlencode( $slug );
	}

	/**
	 * Build the menu tree from the loaded wp-admin menu globals.
	 *
	 * @return array
	 */
	public static function build_snapshot() {
		global $menu, $submenu;
		$out  = array();
		$core = self::core_slugs();
		foreach ( (array) $menu as $m ) {
			if ( ! is_array( $m ) || empty( $m[2] ) || 0 === strpos( (string) $m[2], 'separator' ) || WPyar_Admin::SLUG === $m[2] ) {
				continue;
			}
			$slug     = (string) $m[2];
			$id       = 'm_' . self::id( $slug );
			$children = array();
			foreach ( (array) ( isset( $submenu[ $slug ] ) ? $submenu[ $slug ] : array() ) as $s ) {
				if ( ! is_array( $s ) || empty( $s[2] ) || (string) $s[2] === $slug ) {
					continue;
				}
				$children[] = array(
					'id'    => $id . '_' . self::id( $s[2], 6 ),
					'title' => self::title( $s[0] ),
					'cap'   => isset( $s[1] ) ? (string) $s[1] : '',
					'url'   => self::url_of( $s[2] ),
				);
			}
			$out[] = array(
				'id'       => $id,
				'title'    => self::title( $m[0] ),
				'cap'      => isset( $m[1] ) ? (string) $m[1] : '',
				'url'      => self::url_of( $slug ),
				'area'     => self::area_of( $slug ),
				'core'     => in_array( $slug, $core, true ) || '' !== self::area_of( $slug ),
				'children' => $children,
			);
		}
		return $out;
	}

	/**
	 * Remember the full menu tree (only while an administrator loads wp-admin).
	 */
	public static function snapshot() {
		if ( ! is_admin() || ! current_user_can( 'manage_options' ) ) {
			return;
		}
		$new = self::build_snapshot();
		if ( get_option( self::SNAP ) !== $new ) {
			update_option( self::SNAP, $new, false );
		}
	}

	/**
	 * Stored menu tree.
	 *
	 * @return array
	 */
	public static function tree() {
		$t = get_option( self::SNAP, array() );
		return is_array( $t ) ? $t : array();
	}

	/**
	 * Clean a config array. A missing section keeps its default.
	 *
	 * @param array $in Raw config.
	 * @return array
	 */
	public static function clean( $in ) {
		$in  = is_array( $in ) ? $in : array();
		$out = array(
			'features' => array(),
			'menus'    => array(),
			'display'  => array(
				'order'     => array(),
				'home_grid' => true,
			),
			'security' => array(
				'roles'        => array(),
				'session_days' => 0,
			),
		);
		foreach ( self::FEATURES as $k ) {
			$out['features'][ $k ] = isset( $in['features'] ) && is_array( $in['features'] ) ? ! empty( $in['features'][ $k ] ) : true;
		}
		if ( isset( $in['menus'] ) && is_array( $in['menus'] ) ) {
			$n = 0;
			foreach ( $in['menus'] as $id => $row ) {
				if ( ++$n > 600 ) {
					break;
				}
				if ( ! self::valid_id( $id ) || ! is_array( $row ) ) {
					continue;
				}
				$a                   = isset( $row['access'] ) ? (string) $row['access'] : 'write';
				$out['menus'][ $id ] = array(
					'show'   => ! empty( $row['show'] ),
					'access' => in_array( $a, self::ACCESS, true ) ? $a : 'write',
				);
			}
		}
		if ( isset( $in['display'] ) && is_array( $in['display'] ) ) {
			$d = $in['display'];
			if ( isset( $d['order'] ) && is_array( $d['order'] ) ) {
				foreach ( array_slice( $d['order'], 0, 200 ) as $id ) {
					if ( is_string( $id ) && self::valid_id( $id ) && ! in_array( $id, $out['display']['order'], true ) ) {
						$out['display']['order'][] = $id;
					}
				}
			}
			$out['display']['home_grid'] = ! isset( $d['home_grid'] ) || ! empty( $d['home_grid'] );
		}
		if ( isset( $in['security'] ) && is_array( $in['security'] ) ) {
			$s     = $in['security'];
			$roles = array_keys( wp_roles()->role_names );
			if ( isset( $s['roles'] ) && is_array( $s['roles'] ) ) {
				foreach ( $s['roles'] as $r ) {
					if ( is_string( $r ) && in_array( $r, $roles, true ) && ! in_array( $r, $out['security']['roles'], true ) ) {
						$out['security']['roles'][] = $r;
					}
				}
			}
			$out['security']['session_days'] = isset( $s['session_days'] ) ? max( 0, min( 180, (int) $s['session_days'] ) ) : 0;
		}
		return $out;
	}

	/**
	 * Saved config, cleaned.
	 *
	 * @return array
	 */
	public static function config() {
		return self::clean( get_option( self::OPT, array() ) );
	}

	/**
	 * Save one section (features, menus, display, security) over the saved config.
	 *
	 * @param string $section Section name.
	 * @param mixed  $value   Raw section value.
	 * @return array The saved config.
	 */
	public static function save_section( $section, $value ) {
		if ( ! in_array( $section, array( 'features', 'menus', 'display', 'security' ), true ) ) {
			return self::config();
		}
		$cur             = self::config();
		$cur[ $section ] = $value;
		$clean           = self::clean( $cur );
		update_option( self::OPT, $clean, false );
		return $clean;
	}

	/**
	 * Is a feature switched on?
	 *
	 * @param string $key Feature key.
	 * @return bool
	 */
	public static function feature( $key ) {
		$c = self::config();
		return ! isset( $c['features'][ $key ] ) || $c['features'][ $key ];
	}

	/**
	 * Row config with defaults (core rows shown with write; plugin rows hidden, read).
	 *
	 * @param array $cfg  Config.
	 * @param array $row  Snapshot row.
	 * @return array
	 */
	public static function row_cfg( $cfg, $row ) {
		if ( isset( $cfg['menus'][ $row['id'] ] ) ) {
			return $cfg['menus'][ $row['id'] ];
		}
		return empty( $row['core'] ) ? array(
			'show'   => false,
			'access' => 'read',
		) : array(
			'show'   => true,
			'access' => 'write',
		);
	}

	/**
	 * Access level the app gets for a built-in area: off, read or write.
	 *
	 * @param string $area Area key.
	 * @return string
	 */
	public static function access( $area ) {
		if ( '' === $area || ! in_array( $area, self::AREAS, true ) ) {
			return 'write';
		}
		$cfg = self::config();
		if ( empty( $cfg['features'][ $area ] ) ) {
			return 'off';
		}
		$rank  = array(
			'off'   => 0,
			'read'  => 1,
			'write' => 2,
		);
		$level = 'write';
		foreach ( self::tree() as $row ) {
			if ( $row['area'] !== $area || ! isset( $cfg['menus'][ $row['id'] ] ) ) {
				continue;
			}
			$r   = $cfg['menus'][ $row['id'] ];
			$acc = $r['show'] ? $r['access'] : 'off';
			if ( $rank[ $acc ] < $rank[ $level ] ) {
				$level = $acc;
			}
		}
		return $level;
	}

	/**
	 * Built-in area a REST route belongs to ('' = not restricted).
	 *
	 * @param string $route Route like /wpyar/v1/posts/5.
	 * @return string
	 */
	public static function area_for_route( $route ) {
		$path = trim( (string) preg_replace( '#^/' . preg_quote( WPYAR_NS, '#' ) . '#', '', (string) $route ), '/' );
		$seg  = explode( '/', $path )[0];
		$map  = array(
			'posts'      => 'posts',
			'categories' => 'posts',
			'tags'       => 'posts',
			'pages'      => 'pages',
			'media'      => 'media',
			'comments'   => 'comments',
			'forms'      => 'forms',
			'products'   => 'shop',
			'orders'     => 'shop',
			'customers'  => 'shop',
			'coupons'    => 'shop',
			'variations' => 'shop',
			'reports'    => 'shop',
		);
		return isset( $map[ $seg ] ) ? $map[ $seg ] : '';
	}

	/**
	 * Gate used by every device-authenticated route: allowed roles, feature off, read-only.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return true|WP_Error
	 */
	public static function gate( $request ) {
		$cfg = self::config();
		$u   = wp_get_current_user();
		if ( $cfg['security']['roles'] && ! current_user_can( 'manage_options' ) && ! array_intersect( (array) $u->roles, $cfg['security']['roles'] ) ) {
			return new WP_Error( 'wpyar_role', __( 'The app is not enabled for your role.', 'wpyar' ), array( 'status' => 403 ) );
		}
		$acc = self::access( self::area_for_route( $request->get_route() ) );
		if ( 'off' === $acc ) {
			return new WP_Error( 'wpyar_feature_off', __( 'This part is switched off for the app.', 'wpyar' ), array( 'status' => 403 ) );
		}
		if ( 'read' === $acc && ! in_array( $request->get_method(), array( 'GET', 'HEAD' ), true ) ) {
			return new WP_Error( 'wpyar_read_only', __( 'This part is read-only in the app.', 'wpyar' ), array( 'status' => 403 ) );
		}
		return true;
	}

	/**
	 * Idle session length chosen by the admin (0 = default).
	 *
	 * @param int $ttl Default seconds.
	 * @return int
	 */
	public static function token_ttl( $ttl ) {
		$d = (int) self::config()['security']['session_days'];
		return $d > 0 ? $d * DAY_IN_SECONDS : $ttl;
	}

	/**
	 * What the app should show for the current user.
	 *
	 * @return array
	 */
	public static function app_config() {
		$cfg   = self::config();
		$areas = array();
		foreach ( self::AREAS as $a ) {
			$areas[ $a ] = self::access( $a );
		}
		$rows = array();
		foreach ( self::tree() as $row ) {
			$rc = self::row_cfg( $cfg, $row );
			if ( ! $rc['show'] || 'off' === $rc['access'] || ( $row['area'] && 'off' === $areas[ $row['area'] ] ) ) {
				continue;
			}
			if ( $row['cap'] && ! current_user_can( $row['cap'] ) ) {
				continue;
			}
			$kids = array();
			foreach ( $row['children'] as $k ) {
				$kc = isset( $cfg['menus'][ $k['id'] ] ) ? $cfg['menus'][ $k['id'] ] : $rc;
				if ( ! $kc['show'] || 'off' === $kc['access'] || ( $k['cap'] && ! current_user_can( $k['cap'] ) ) ) {
					continue;
				}
				$kids[] = array(
					'id'       => $k['id'],
					'title'    => $k['title'],
					'url'      => $k['url'],
					'access'   => $kc['access'],
					'openable' => class_exists( 'WPyar_Pages' ) && ! is_wp_error( WPyar_Pages::resolve( $k['id'] ) ),
				);
			}
			$rows[] = array(
				'id'       => $row['id'],
				'title'    => $row['title'],
				'url'      => $row['url'],
				'area'     => $row['area'],
				'core'     => (bool) $row['core'],
				'access'   => $rc['access'],
				'openable' => class_exists( 'WPyar_Pages' ) && ! is_wp_error( WPyar_Pages::resolve( $row['id'] ) ),
				'children' => $kids,
			);
		}
		$order = array_flip( $cfg['display']['order'] );
		usort(
			$rows,
			static function ( $a, $b ) use ( $order ) {
				$x = isset( $order[ $a['id'] ] ) ? $order[ $a['id'] ] : 9999;
				$y = isset( $order[ $b['id'] ] ) ? $order[ $b['id'] ] : 9999;
				return $x <=> $y;
			}
		);
		return array(
			'version'      => 1,
			'features'     => $cfg['features'],
			'areas'        => $areas,
			'display'      => $cfg['display'],
			'session_days' => $cfg['security']['session_days'],
			'menus'        => $rows,
		);
	}
}
