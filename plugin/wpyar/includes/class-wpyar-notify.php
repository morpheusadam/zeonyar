<?php
/**
 * Configurable notifications: expiry dates, custom reminders, order/form/comment gating,
 * settings REST endpoint and the admin tab.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Notification settings and daily checks.
 */
class WPyar_Notify {

	const OPT   = 'wpyar_notify';
	const SENT  = 'wpyar_notify_sent';
	const HOOK  = 'wpyar_notify_daily';
	const SSLC  = 'wpyar_ssl_exp';
	const NONCE = 'wpyar_notify_save';

	const FORM_SOURCES = array( 'cf7', 'wpforms', 'gravity', 'elementor', 'fluent', 'generic' );
	const RECIPIENTS   = array( 'expiry', 'reminder', 'order', 'form', 'comment', 'security' );
	const REPEATS      = array( 'none', 'monthly', 'yearly' );

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'init', array( __CLASS__, 'schedule' ) );
		add_action( self::HOOK, array( __CLASS__, 'run_daily' ) );
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
		add_action( 'admin_post_wpyar_notify_save', array( __CLASS__, 'handle_save' ) );
		add_action( 'wp_ajax_wpyar_detect_expiry', array( __CLASS__, 'ajax_detect' ) );
	}

	/**
	 * Schedule the daily check (06:00 site time).
	 */
	public static function schedule() {
		if ( ! wp_next_scheduled( self::HOOK ) ) {
			wp_schedule_event( WPyar_Alerts::next_run( 6, time() ), 'daily', self::HOOK );
		}
	}

	/* ------------------------------------------------------------------ messages */

	/**
	 * Translate a msgid into fa or en (the app gets both).
	 *
	 * @param string $msgid  English text.
	 * @param string $locale fa|en.
	 * @return string
	 */
	public static function tr( $msgid, $locale ) {
		if ( 'fa' !== $locale ) {
			return $msgid;
		}
		static $mo = null;
		if ( null === $mo ) {
			$mo = false;
			$f  = WPYAR_DIR . 'languages/wpyar-fa_IR.mo';
			if ( is_readable( $f ) ) {
				if ( ! class_exists( 'MO' ) ) {
					require_once ABSPATH . WPINC . '/pomo/mo.php';
				}
				$m = new MO();
				if ( $m->import_from_file( $f ) ) {
					$mo = $m;
				}
			}
		}
		if ( ! $mo ) {
			return $msgid;
		}
		$t = $mo->translate( $msgid );
		return is_string( $t ) && '' !== $t ? $t : $msgid;
	}

	/**
	 * Build a bilingual message. Arguments may be strings or arrays with fa/en keys.
	 *
	 * @param string $msgid sprintf format (English).
	 * @param mixed  ...$args Values.
	 * @return array{fa:string,en:string}
	 */
	public static function msg( $msgid, ...$args ) {
		$out = array();
		foreach ( array( 'fa', 'en' ) as $loc ) {
			$a = array();
			foreach ( $args as $x ) {
				$a[] = is_array( $x ) ? (string) ( $x[ $loc ] ?? reset( $x ) ) : $x;
			}
			$t           = self::tr( $msgid, $loc );
			$out[ $loc ] = $a ? vsprintf( $t, $a ) : $t;
		}
		return $out;
	}

	/**
	 * Site locale reduced to fa|en.
	 *
	 * @return string
	 */
	public static function site_loc() {
		return 0 === strpos( get_locale(), 'fa' ) ? 'fa' : 'en';
	}

	/**
	 * Translate one message into the SITE language (not the signed-in user's).
	 *
	 * @param string $msgid English text.
	 * @return string
	 */
	public static function t( $msgid ) {
		return self::tr( $msgid, self::site_loc() );
	}

	/**
	 * Bilingual plural message (fa has one form).
	 *
	 * @param string $one   Singular msgid.
	 * @param string $many  Plural msgid.
	 * @param int    $n     Count.
	 * @param mixed  ...$args sprintf values.
	 * @return array{fa:string,en:string}
	 */
	public static function plural( $one, $many, $n, ...$args ) {
		$en = 1 === (int) $n ? $one : $many;
		return array(
			'fa' => vsprintf( self::tr( $one, 'fa' ), $args ),
			'en' => vsprintf( $en, $args ),
		);
	}

	/**
	 * Pick one locale out of a message (or return a plain string).
	 *
	 * @param mixed  $m   Message array or string.
	 * @param string $loc fa|en.
	 * @return string
	 */
	public static function pick( $m, $loc ) {
		return is_array( $m ) ? (string) ( $m[ $loc ] ?? '' ) : (string) $m;
	}

	/**
	 * Record a bilingual event addressed to the configured recipients.
	 *
	 * @param string $type      Event type.
	 * @param int    $object_id Related id.
	 * @param mixed  $title     Message or string.
	 * @param mixed  $body      Message or string.
	 * @param array  $opts      severity, target.
	 * @return int Event id.
	 */
	public static function emit( $type, $object_id, $title, $body = '', $opts = array() ) {
		$loc   = 0 === strpos( get_locale(), 'fa' ) ? 'fa' : 'en';
		$users = self::settings()['recipients'][ $type ] ?? array();
		$extra = array(
			'severity' => $opts['severity'] ?? WPyar_Events::default_severity( $type ),
			'users'    => $users,
			'i18n'     => array(
				'fa' => array(
					'title' => self::pick( $title, 'fa' ),
					'body'  => self::pick( $body, 'fa' ),
				),
				'en' => array(
					'title' => self::pick( $title, 'en' ),
					'body'  => self::pick( $body, 'en' ),
				),
			),
		);
		if ( ! empty( $opts['target'] ) ) {
			$extra['target'] = $opts['target'];
		}
		if ( ! empty( $opts['link'] ) ) {
			$extra['link'] = $opts['link'];
		}
		return WPyar_Events::record( $type, (int) $object_id, self::pick( $title, $loc ), self::pick( $body, $loc ), $extra );
	}

	/* ------------------------------------------------------------------ settings */

	/**
	 * Default settings.
	 *
	 * @return array
	 */
	public static function defaults() {
		return array(
			'expiry'     => array(
				'enabled'          => true,
				'offsets'          => array( 30, 7, 1, 0 ),
				'domain_name'      => '',
				'domain_date'      => '',
				'domain_provider'  => '',
				'domain_link'      => '',
				'hosting_date'     => '',
				'hosting_provider' => '',
				'hosting_link'     => '',
				'ssl_auto'         => true,
				'ssl_date'         => '',
				'ssl_provider'     => '',
				'ssl_link'         => '',
				'support_date'     => '',
				'support_provider' => '',
				'support_link'     => '',
			),
			'orders'     => array(
				'enabled'  => true,
				'statuses' => array( 'pending', 'processing', 'on-hold' ),
			),
			'forms'      => array(
				'enabled' => true,
				'sources' => array_fill_keys( self::FORM_SOURCES, true ),
			),
			'comments'   => array(
				'enabled'   => true,
				'held_only' => true,
			),
			'chat'       => array(
				'enabled' => true,
			),
			'security'   => array(
				'new_admin'      => true,
				'role_change'    => true,
				'new_login'      => true,
				'failed'         => true,
				'failed_n'       => 10,
				'failed_minutes' => 15,
				'plugins'        => true,
				'files'          => true,
				'url_change'     => true,
			),
			'rules'      => array(),
			'recipients' => array_fill_keys( self::RECIPIENTS, array() ),
		);
	}

	/**
	 * Valid Y-m-d or ''.
	 *
	 * @param mixed $v Value.
	 * @return string
	 */
	public static function clean_date( $v ) {
		$v = is_string( $v ) ? trim( $v ) : '';
		if ( preg_match( '/^(\d{4})-(\d{2})-(\d{2})$/', $v, $m ) && checkdate( (int) $m[2], (int) $m[3], (int) $m[1] ) && (int) $m[1] >= 2000 && (int) $m[1] <= 2100 ) {
			return $v;
		}
		return '';
	}

	/**
	 * Valid http(s) link or ''.
	 *
	 * @param mixed $v Value.
	 * @return string
	 */
	public static function clean_link( $v ) {
		$v = is_string( $v ) ? trim( $v ) : '';
		if ( '' === $v || strlen( $v ) > 300 || ! preg_match( '#^https?://[^\s/]+#i', $v ) ) {
			return '';
		}
		return esc_url_raw( $v, array( 'http', 'https' ) );
	}

	/**
	 * Valid host name or ''.
	 *
	 * @param mixed $v Value.
	 * @return string
	 */
	public static function clean_host( $v ) {
		$v = strtolower( trim( (string) $v ) );
		return preg_match( '/^(?=.{4,253}$)([a-z0-9-]{1,63}\.)+[a-z0-9-]{2,24}$/', $v ) ? $v : '';
	}

	/**
	 * Boolean from a request value.
	 *
	 * @param array  $a   Source.
	 * @param string $k   Key.
	 * @param bool   $def Default.
	 * @return bool
	 */
	private static function flag( $a, $k, $def ) {
		if ( ! is_array( $a ) || ! array_key_exists( $k, $a ) ) {
			return $def;
		}
		return filter_var( $a[ $k ], FILTER_VALIDATE_BOOLEAN );
	}

	/**
	 * Clean settings (silently clamps; missing keys keep defaults).
	 *
	 * @param array $in Raw values.
	 * @return array
	 */
	public static function sanitize( $in ) {
		$d  = self::defaults();
		$in = is_array( $in ) ? $in : array();
		$e  = isset( $in['expiry'] ) && is_array( $in['expiry'] ) ? $in['expiry'] : array();

		$offsets = array();
		foreach ( (array) ( $e['offsets'] ?? $d['expiry']['offsets'] ) as $o ) {
			if ( is_numeric( $o ) && (int) $o >= 0 && (int) $o <= 365 ) {
				$offsets[] = (int) $o;
			}
		}
		$offsets = array_values( array_unique( $offsets ) );
		rsort( $offsets );
		$offsets = array_slice( $offsets, 0, 8 );
		if ( ! $offsets ) {
			$offsets = $d['expiry']['offsets'];
		}
		$out           = $d;
		$out['expiry'] = array(
			'enabled'          => self::flag( $e, 'enabled', $d['expiry']['enabled'] ),
			'offsets'          => $offsets,
			'domain_name'      => self::clean_host( $e['domain_name'] ?? '' ),
			'domain_date'      => self::clean_date( $e['domain_date'] ?? '' ),
			'hosting_date'     => self::clean_date( $e['hosting_date'] ?? '' ),
			'domain_provider'  => substr( sanitize_text_field( (string) ( $e['domain_provider'] ?? '' ) ), 0, 80 ),
			'hosting_provider' => substr( sanitize_text_field( (string) ( $e['hosting_provider'] ?? '' ) ), 0, 80 ),
			'ssl_auto'         => self::flag( $e, 'ssl_auto', $d['expiry']['ssl_auto'] ),
			'ssl_date'         => self::clean_date( $e['ssl_date'] ?? '' ),
			'domain_link'      => self::clean_link( $e['domain_link'] ?? '' ),
			'hosting_link'     => self::clean_link( $e['hosting_link'] ?? '' ),
			'ssl_provider'     => substr( sanitize_text_field( (string) ( $e['ssl_provider'] ?? '' ) ), 0, 80 ),
			'ssl_link'         => self::clean_link( $e['ssl_link'] ?? '' ),
			'support_date'     => self::clean_date( $e['support_date'] ?? '' ),
			'support_provider' => substr( sanitize_text_field( (string) ( $e['support_provider'] ?? '' ) ), 0, 80 ),
			'support_link'     => self::clean_link( $e['support_link'] ?? '' ),
		);

		$o  = isset( $in['orders'] ) && is_array( $in['orders'] ) ? $in['orders'] : array();
		$st = array();
		foreach ( (array) ( $o['statuses'] ?? $d['orders']['statuses'] ) as $x ) {
			$x = strtolower( (string) $x );
			$x = 0 === strpos( $x, 'wc-' ) ? substr( $x, 3 ) : $x;
			if ( preg_match( '/^[a-z0-9_-]{1,40}$/', $x ) ) {
				$st[] = $x;
			}
		}
		$out['orders'] = array(
			'enabled'  => self::flag( $o, 'enabled', true ),
			'statuses' => array_slice( array_values( array_unique( $st ) ), 0, 30 ),
		);

		$f   = isset( $in['forms'] ) && is_array( $in['forms'] ) ? $in['forms'] : array();
		$src = array();
		foreach ( self::FORM_SOURCES as $k ) {
			$src[ $k ] = self::flag( isset( $f['sources'] ) && is_array( $f['sources'] ) ? $f['sources'] : array(), $k, true );
		}
		$out['forms'] = array(
			'enabled' => self::flag( $f, 'enabled', true ),
			'sources' => $src,
		);

		$c               = isset( $in['comments'] ) && is_array( $in['comments'] ) ? $in['comments'] : array();
		$out['comments'] = array(
			'enabled'   => self::flag( $c, 'enabled', true ),
			'held_only' => self::flag( $c, 'held_only', true ),
		);

		$ch          = isset( $in['chat'] ) && is_array( $in['chat'] ) ? $in['chat'] : array();
		$out['chat'] = array(
			'enabled' => self::flag( $ch, 'enabled', true ),
		);

		$s   = isset( $in['security'] ) && is_array( $in['security'] ) ? $in['security'] : array();
		$sec = array();
		foreach ( array( 'new_admin', 'role_change', 'new_login', 'failed', 'plugins', 'files', 'url_change' ) as $k ) {
			$sec[ $k ] = self::flag( $s, $k, true );
		}
		$sec['failed_n']       = isset( $s['failed_n'] ) ? max( 3, min( 100, (int) $s['failed_n'] ) ) : 10;
		$sec['failed_minutes'] = isset( $s['failed_minutes'] ) ? max( 1, min( 1440, (int) $s['failed_minutes'] ) ) : 15;
		$out['security']       = $sec;

		$rules = array();
		foreach ( array_slice( (array) ( $in['rules'] ?? array() ), 0, 50 ) as $r ) {
			if ( ! is_array( $r ) ) {
				continue;
			}
			$title = trim( sanitize_text_field( (string) ( $r['title'] ?? '' ) ) );
			$date  = self::clean_date( $r['date'] ?? '' );
			if ( '' === $title || '' === $date ) {
				continue;
			}
			$id      = isset( $r['id'] ) && preg_match( '/^[a-z0-9]{4,16}$/', (string) $r['id'] ) ? (string) $r['id'] : strtolower( wp_generate_password( 8, false ) );
			$rules[] = array(
				'id'     => $id,
				'title'  => mb_substr( $title, 0, 100 ),
				'date'   => $date,
				'repeat' => in_array( $r['repeat'] ?? 'none', self::REPEATS, true ) ? (string) $r['repeat'] : 'none',
			);
		}
		$out['rules'] = $rules;

		$rc = isset( $in['recipients'] ) && is_array( $in['recipients'] ) ? $in['recipients'] : array();
		foreach ( self::RECIPIENTS as $t ) {
			$ids = array();
			foreach ( (array) ( $rc[ $t ] ?? array() ) as $uid ) {
				if ( is_numeric( $uid ) && (int) $uid > 0 ) {
					$ids[] = (int) $uid;
				}
			}
			$out['recipients'][ $t ] = array_values( array_unique( $ids ) );
		}
		return $out;
	}

	/**
	 * Strict validation of a (possibly partial) settings body. Returns messages keyed by field.
	 *
	 * @param array $in Raw body.
	 * @return array<string,string>
	 */
	public static function validate( $in ) {
		$err = array();
		if ( ! is_array( $in ) ) {
			return array( 'body' => __( 'The settings must be a JSON object.', 'wpyar' ) );
		}
		foreach ( array( 'expiry', 'orders', 'forms', 'comments', 'chat', 'security', 'recipients' ) as $sec ) {
			if ( isset( $in[ $sec ] ) && ! is_array( $in[ $sec ] ) ) {
				$err[ $sec ] = __( 'This section must be an object.', 'wpyar' );
			}
		}
		if ( isset( $in['expiry'] ) && is_array( $in['expiry'] ) ) {
			$e = $in['expiry'];
			foreach ( array( 'domain_date', 'hosting_date', 'ssl_date', 'support_date' ) as $k ) {
				if ( isset( $e[ $k ] ) && '' !== $e[ $k ] && '' === self::clean_date( $e[ $k ] ) ) {
					$err[ 'expiry.' . $k ] = __( 'Use a valid date in the form YYYY-MM-DD.', 'wpyar' );
				}
			}
			foreach ( array( 'domain_link', 'hosting_link', 'ssl_link', 'support_link' ) as $k ) {
				if ( isset( $e[ $k ] ) && '' !== $e[ $k ] && '' === self::clean_link( $e[ $k ] ) ) {
					$err[ 'expiry.' . $k ] = __( 'Use a full web address starting with https://', 'wpyar' );
				}
			}
			if ( isset( $e['domain_name'] ) && '' !== $e['domain_name'] && '' === self::clean_host( $e['domain_name'] ) ) {
				$err['expiry.domain_name'] = __( 'This is not a valid domain name.', 'wpyar' );
			}
			if ( isset( $e['offsets'] ) ) {
				$ok = is_array( $e['offsets'] ) && count( $e['offsets'] ) <= 8;
				if ( $ok ) {
					foreach ( $e['offsets'] as $o ) {
						if ( ! is_int( $o ) || $o < 0 || $o > 365 ) {
							$ok = false;
						}
					}
				}
				if ( ! $ok ) {
					$err['expiry.offsets'] = __( 'Use at most 8 whole numbers of days between 0 and 365.', 'wpyar' );
				}
			}
		}
		if ( isset( $in['orders']['statuses'] ) ) {
			$ok = is_array( $in['orders']['statuses'] );
			if ( $ok ) {
				foreach ( $in['orders']['statuses'] as $x ) {
					if ( ! is_string( $x ) || ! preg_match( '/^(wc-)?[a-z0-9_-]{1,40}$/', $x ) ) {
						$ok = false;
					}
				}
			}
			if ( ! $ok ) {
				$err['orders.statuses'] = __( 'Use a list of order status slugs.', 'wpyar' );
			}
		}
		if ( isset( $in['forms']['sources'] ) ) {
			if ( ! is_array( $in['forms']['sources'] ) || array_diff( array_keys( $in['forms']['sources'] ), self::FORM_SOURCES ) ) {
				$err['forms.sources'] = __( 'Unknown form source.', 'wpyar' );
			}
		}
		if ( isset( $in['security'] ) && is_array( $in['security'] ) ) {
			$s = $in['security'];
			if ( isset( $s['failed_n'] ) && ( ! is_int( $s['failed_n'] ) || $s['failed_n'] < 3 || $s['failed_n'] > 100 ) ) {
				$err['security.failed_n'] = __( 'Use a number of attempts between 3 and 100.', 'wpyar' );
			}
			if ( isset( $s['failed_minutes'] ) && ( ! is_int( $s['failed_minutes'] ) || $s['failed_minutes'] < 1 || $s['failed_minutes'] > 1440 ) ) {
				$err['security.failed_minutes'] = __( 'Use a number of minutes between 1 and 1440.', 'wpyar' );
			}
		}
		if ( isset( $in['rules'] ) ) {
			if ( ! is_array( $in['rules'] ) || count( $in['rules'] ) > 50 ) {
				$err['rules'] = __( 'Use a list of at most 50 reminders.', 'wpyar' );
			} else {
				foreach ( $in['rules'] as $i => $r ) {
					if ( ! is_array( $r ) || '' === trim( (string) ( $r['title'] ?? '' ) ) || '' === self::clean_date( $r['date'] ?? '' ) || ! in_array( $r['repeat'] ?? 'none', self::REPEATS, true ) ) {
						$err[ 'rules.' . (int) $i ] = __( 'Each reminder needs a title, a valid date and a repeat of none, monthly or yearly.', 'wpyar' );
					}
				}
			}
		}
		if ( isset( $in['recipients'] ) && is_array( $in['recipients'] ) ) {
			foreach ( $in['recipients'] as $t => $ids ) {
				$ok = in_array( $t, self::RECIPIENTS, true ) && is_array( $ids );
				if ( $ok ) {
					foreach ( $ids as $uid ) {
						if ( ! is_int( $uid ) || $uid < 1 ) {
							$ok = false;
						}
					}
				}
				if ( ! $ok ) {
					$err[ 'recipients.' . $t ] = __( 'Use a list of user ids for a known notification type.', 'wpyar' );
				}
			}
		}
		return $err;
	}

	/**
	 * Saved settings.
	 *
	 * @return array
	 */
	public static function settings() {
		$o = get_option( self::OPT, array() );
		return self::sanitize( is_array( $o ) ? $o : array() );
	}

	/**
	 * Merge a partial body onto the current settings (lists replace, objects merge) and save.
	 *
	 * @param array $in Validated body.
	 * @return array Saved settings.
	 */
	public static function save_partial( $in ) {
		$cur = self::settings();
		foreach ( $in as $sec => $val ) {
			if ( ! array_key_exists( $sec, $cur ) ) {
				continue;
			}
			$cur[ $sec ] = ( is_array( $val ) && 'rules' !== $sec ) ? array_merge( $cur[ $sec ], $val ) : $val;
		}
		$clean = self::sanitize( $cur );
		update_option( self::OPT, $clean, false );
		self::run_daily();
		return $clean;
	}

	/* ------------------------------------------------------------------ gates */

	/**
	 * Woo order: notify once, only for the chosen statuses.
	 *
	 * @param int $order_id Order id.
	 * @return bool Whether an event was recorded.
	 */
	public static function order_event( $order_id ) {
		$s = self::settings()['orders'];
		if ( ! $s['enabled'] || ! function_exists( 'wc_get_order' ) ) {
			return false;
		}
		$order = wc_get_order( $order_id );
		if ( ! $order || $order->get_meta( '_wpyar_notified' ) || ! in_array( $order->get_status(), $s['statuses'], true ) ) {
			return false;
		}
		$created = $order->get_date_created();
		if ( $created && time() - $created->getTimestamp() > DAY_IN_SECONDS ) {
			return false;
		}
		$order->update_meta_data( '_wpyar_notified', '1' );
		$order->save();
		self::emit(
			'order',
			(int) $order->get_id(),
			self::msg( 'New order #%s', (string) $order->get_order_number() ),
			wp_strip_all_tags( $order->get_formatted_order_total() ),
			array( 'target' => 'order:' . (int) $order->get_id() )
		);
		return true;
	}

	/**
	 * Comment: notify for held comments (or all, by setting).
	 *
	 * @param int        $id      Comment id.
	 * @param WP_Comment $comment Comment.
	 * @return bool
	 */
	public static function comment_event( $id, $comment ) {
		$s = self::settings()['comments'];
		if ( ! $s['enabled'] || ! in_array( $comment->comment_type, array( 'comment', '' ), true ) || 'spam' === $comment->comment_approved ) {
			return false;
		}
		if ( $s['held_only'] && '0' !== (string) $comment->comment_approved ) {
			return false;
		}
		self::emit(
			'comment',
			(int) $id,
			self::msg( 'New comment from %s', (string) $comment->comment_author ),
			wp_trim_words( $comment->comment_content, 20 ),
			array( 'target' => 'comment:' . (int) $id )
		);
		return true;
	}

	/**
	 * Form entry from any supported plugin.
	 *
	 * @param string $source cf7|wpforms|gravity|elementor|fluent|generic.
	 * @param string $name   Form name.
	 * @param int    $id     Entry or form id.
	 * @return bool
	 */
	public static function form_event( $source, $name, $id ) {
		$s = self::settings()['forms'];
		if ( ! $s['enabled'] || empty( $s['sources'][ $source ] ) ) {
			return false;
		}
		self::emit( 'form', (int) $id, self::msg( 'New form message' ), (string) $name, array( 'target' => 'form:' . $source . ':' . (int) $id ) );
		return true;
	}

	/* ------------------------------------------------------------------ expiry */

	/**
	 * Calendar days from $today to $date (negative when past).
	 *
	 * @param string      $date  Y-m-d.
	 * @param string|null $today Y-m-d (site time) or null for now.
	 * @return int
	 */
	public static function days_left( $date, $today = null ) {
		$today = $today ? $today : wp_date( 'Y-m-d' );
		$utc   = new DateTimeZone( 'UTC' );
		$a     = new DateTimeImmutable( $today, $utc );
		$b     = new DateTimeImmutable( $date, $utc );
		return (int) $a->diff( $b )->format( '%r%a' );
	}

	/**
	 * Which offset is due now, or null. -1 means "has expired".
	 *
	 * @param int   $days_left     Days left.
	 * @param int[] $offsets       Reminder offsets.
	 * @param int[] $sent          Offsets already sent for this expiry date.
	 * @param bool  $allow_expired Notify once after the date has passed.
	 * @return int|null
	 */
	public static function due_offset( $days_left, $offsets, $sent, $allow_expired = true ) {
		$sent = array_map( 'intval', (array) $sent );
		if ( $days_left < 0 ) {
			return ( $allow_expired && ! in_array( -1, $sent, true ) ) ? -1 : null;
		}
		$c = array();
		foreach ( (array) $offsets as $o ) {
			if ( (int) $o >= $days_left ) {
				$c[] = (int) $o;
			}
		}
		if ( ! $c ) {
			return null;
		}
		$o = min( $c );
		return in_array( $o, $sent, true ) ? null : $o;
	}

	/**
	 * Next date a custom rule falls on, on or after $today. Null for a one-off in the past.
	 *
	 * @param array  $rule  Rule.
	 * @param string $today Y-m-d.
	 * @return string|null
	 */
	public static function next_occurrence( $rule, $today ) {
		$date = $rule['date'];
		if ( $date >= $today || 'none' === $rule['repeat'] ) {
			return $date >= $today ? $date : null;
		}
		list( $by, $bm, $bd ) = array_map( 'intval', explode( '-', $date ) );
		list( $ty, $tm )      = array_map( 'intval', explode( '-', $today ) );
		if ( 'yearly' === $rule['repeat'] ) {
			for ( $y = $ty; $y <= $ty + 1; $y++ ) {
				$d = sprintf( '%04d-%02d-%02d', $y, $bm, min( $bd, (int) gmdate( 't', gmmktime( 0, 0, 0, $bm, 1, $y ) ) ) );
				if ( $d >= $today ) {
					return $d;
				}
			}
			return null;
		}
		for ( $i = 0; $i <= 1; $i++ ) {
			$ts = gmmktime( 0, 0, 0, $tm + $i, 1, $ty );
			$d  = gmdate( 'Y-m-', $ts ) . sprintf( '%02d', min( $bd, (int) gmdate( 't', $ts ) ) );
			if ( $d >= $today ) {
				return $d;
			}
		}
		unset( $by );
		return null;
	}

	/**
	 * The registrable part of a host (handles common two-level public suffixes).
	 *
	 * @param string $host Host name.
	 * @return string
	 */
	public static function registrable( $host ) {
		$host   = strtolower( preg_replace( '/^www\./', '', trim( (string) $host ) ) );
		$parts  = explode( '.', $host );
		$second = array( 'co.uk', 'org.uk', 'me.uk', 'ac.uk', 'gov.uk', 'com.au', 'net.au', 'org.au', 'co.nz', 'co.za', 'com.br', 'com.tr', 'co.in', 'co.jp', 'com.mx', 'com.sa', 'com.eg' );
		$n      = count( $parts );
		if ( $n >= 3 && in_array( $parts[ $n - 2 ] . '.' . $parts[ $n - 1 ], $second, true ) ) {
			return implode( '.', array_slice( $parts, -3 ) );
		}
		return $n >= 2 ? implode( '.', array_slice( $parts, -2 ) ) : $host;
	}

	/**
	 * Expiry date out of an RDAP response body.
	 *
	 * @param string $json Body.
	 * @return string Y-m-d or ''.
	 */
	public static function parse_rdap( $json ) {
		$d = json_decode( (string) $json, true );
		foreach ( (array) ( $d['events'] ?? array() ) as $ev ) {
			if ( is_array( $ev ) && 'expiration' === ( $ev['eventAction'] ?? '' ) && ! empty( $ev['eventDate'] ) ) {
				$date = self::clean_date( substr( (string) $ev['eventDate'], 0, 10 ) );
				if ( '' !== $date ) {
					return $date;
				}
			}
		}
		return '';
	}

	/**
	 * Look up the domain expiry through RDAP. Never throws.
	 *
	 * @param string $domain Domain (blank = this site).
	 * @return array{ok:bool,date:string,message:string}
	 */
	public static function detect_domain( $domain = '' ) {
		$host = '' !== $domain ? self::clean_host( $domain ) : self::registrable( (string) wp_parse_url( home_url(), PHP_URL_HOST ) );
		if ( '' === $host ) {
			return array(
				'ok'      => false,
				'date'    => '',
				'message' => __( 'This is not a valid domain name.', 'wpyar' ),
			);
		}
		$r = wp_safe_remote_get(
			'https://rdap.org/domain/' . rawurlencode( $host ),
			array(
				'timeout'     => 6,
				'redirection' => 3,
				'headers'     => array( 'Accept' => 'application/rdap+json' ),
			)
		);
		if ( is_wp_error( $r ) || 200 !== (int) wp_remote_retrieve_response_code( $r ) ) {
			return array(
				'ok'      => false,
				'date'    => '',
				'message' => __( 'The expiry date could not be found automatically. Enter it by hand.', 'wpyar' ),
			);
		}
		$date = self::parse_rdap( wp_remote_retrieve_body( $r ) );
		if ( '' === $date ) {
			return array(
				'ok'      => false,
				'date'    => '',
				'message' => __( 'The expiry date could not be found automatically. Enter it by hand.', 'wpyar' ),
			);
		}
		return array(
			'ok'      => true,
			'date'    => $date,
			'message' => __( 'Expiry date found.', 'wpyar' ),
		);
	}

	/**
	 * Read the TLS certificate expiry of a host (port 443). '' on any failure.
	 *
	 * @param string $host Host.
	 * @return string Y-m-d.
	 */
	public static function read_ssl_expiry( $host ) {
		$host = self::clean_host( $host );
		if ( '' === $host || ! function_exists( 'openssl_x509_parse' ) || ! function_exists( 'stream_socket_client' ) ) {
			return '';
		}
		$ctx = stream_context_create(
			array(
				'ssl' => array(
					'capture_peer_cert' => true,
					'verify_peer'       => false,
					'verify_peer_name'  => false,
					'SNI_enabled'       => true,
					'peer_name'         => $host,
				),
			)
		);
		$c   = @stream_socket_client( 'ssl://' . $host . ':443', $en, $es, 5, STREAM_CLIENT_CONNECT, $ctx ); // phpcs:ignore WordPress.PHP.NoSilencedErrors
		if ( ! $c ) {
			return '';
		}
		$p = stream_context_get_params( $c );
		fclose( $c ); // phpcs:ignore WordPress.WP.AlternativeFunctions
		$cert = $p['options']['ssl']['peer_certificate'] ?? null;
		$info = $cert ? openssl_x509_parse( $cert ) : false;
		return ( is_array( $info ) && ! empty( $info['validTo_time_t'] ) ) ? gmdate( 'Y-m-d', (int) $info['validTo_time_t'] ) : '';
	}

	/**
	 * SSL expiry: automatic (https sites) with the manual date as fallback.
	 *
	 * @param array $s Settings.
	 * @return array{date:string,source:string}
	 */
	public static function ssl_info( $s ) {
		$e = $s['expiry'];
		if ( $e['ssl_auto'] ) {
			$pre = apply_filters( 'wpyar_ssl_expiry', null );
			if ( is_string( $pre ) && '' !== self::clean_date( $pre ) ) {
				return array(
					'date'   => $pre,
					'source' => 'auto',
				);
			}
			if ( 'https' === wp_parse_url( home_url(), PHP_URL_SCHEME ) ) {
				$cached = get_transient( self::SSLC );
				if ( false === $cached ) {
					$cached = self::read_ssl_expiry( (string) wp_parse_url( home_url(), PHP_URL_HOST ) );
					set_transient( self::SSLC, $cached, '' === $cached ? HOUR_IN_SECONDS : 12 * HOUR_IN_SECONDS );
				}
				if ( '' !== $cached ) {
					return array(
						'date'   => (string) $cached,
						'source' => 'auto',
					);
				}
			}
		}
		if ( '' !== $e['ssl_date'] ) {
			return array(
				'date'   => $e['ssl_date'],
				'source' => 'manual',
			);
		}
		return array(
			'date'   => '',
			'source' => 'none',
		);
	}

	/**
	 * Everything with a date that can raise a reminder.
	 *
	 * @param array  $s     Settings.
	 * @param string $today Y-m-d.
	 * @return array[]
	 */
	public static function items( $s, $today ) {
		$items = array();
		$e     = $s['expiry'];
		if ( $e['enabled'] ) {
			$ssl  = self::ssl_info( $s );
			$list = array(
				array( 'domain', self::msg( 'Domain name' ), $e['domain_date'] ),
				array( 'hosting', self::msg( 'Hosting' ), $e['hosting_date'] ),
				array( 'ssl', self::msg( 'SSL certificate' ), $ssl['date'] ),
				array( 'support', self::msg( 'Support contract' ), $e['support_date'] ),
			);
			foreach ( $list as $row ) {
				if ( '' !== $row[2] ) {
					$items[] = array(
						'key'      => $row[0],
						'type'     => 'expiry',
						'label'    => $row[1],
						'date'     => $row[2],
						'target'   => 'expiry:' . $row[0],
						'expired'  => true,
						'offsets'  => $e['offsets'],
						'provider' => (string) ( $e[ $row[0] . '_provider' ] ?? '' ),
						'link'     => (string) ( $e[ $row[0] . '_link' ] ?? '' ),
					);
				}
			}
		}
		foreach ( $s['rules'] as $r ) {
			$occ = self::next_occurrence( $r, $today );
			if ( null === $occ ) {
				continue;
			}
			$offs    = 'monthly' === $r['repeat'] ? array_values(
				array_filter(
					$e['offsets'],
					static function ( $o ) {
						return $o <= 7;
					}
				)
			) : $e['offsets'];
			$items[] = array(
				'key'     => 'custom:' . $r['id'],
				'type'    => 'reminder',
				'label'   => $r['title'],
				'date'    => $occ,
				'target'  => 'reminder:' . $r['id'],
				'expired' => false,
				'offsets' => $offs,
			);
		}
		return $items;
	}

	/**
	 * Raise the reminder for one item.
	 *
	 * @param array $it   Item.
	 * @param int   $days Days left.
	 * @return int Event id.
	 */
	private static function emit_item( $it, $days ) {
		if ( 'expiry' === $it['type'] ) {
			if ( $days < 0 ) {
				$t = self::msg( '%s has expired', $it['label'] );
			} elseif ( 0 === $days ) {
				$t = self::msg( '%s expires today', $it['label'] );
			} elseif ( 1 === $days ) {
				$t = self::msg( '%s expires tomorrow', $it['label'] );
			} else {
				$t = self::msg(
					'%1$s expires in %2$d days',
					$it['label'],
					array(
						'fa' => WPyar_Work::fa_digits( $days ),
						'en' => (string) $days,
					)
				);
			}
			$b = self::msg( 'Expiry date: %s', $it['date'] );
			if ( ! empty( $it['provider'] ) ) {
				$b = self::msg( '%1$s. Provider: %2$s', $b, $it['provider'] );
			}
			if ( ! empty( $it['link'] ) ) {
				$b = self::msg( '%1$s. Renew: %2$s', $b, $it['link'] );
			}
			$sev = ( $days <= 1 ) ? 'critical' : ( $days <= 7 ? 'warning' : 'info' );
		} else {
			if ( 0 === $days ) {
				$t = self::msg( 'Reminder: %s is today', $it['label'] );
			} elseif ( 1 === $days ) {
				$t = self::msg( 'Reminder: %s is tomorrow', $it['label'] );
			} else {
				$t = self::msg(
					'Reminder: %1$s in %2$d days',
					$it['label'],
					array(
						'fa' => WPyar_Work::fa_digits( $days ),
						'en' => (string) $days,
					)
				);
			}
			$b   = self::msg( 'Date: %s', $it['date'] );
			$sev = ( $days <= 1 ) ? 'warning' : 'info';
		}
		return self::emit(
			$it['type'],
			0,
			$t,
			$b,
			array(
				'severity' => $sev,
				'target'   => $it['target'],
				'link'     => 'expiry' === $it['type'] ? (string) ( $it['link'] ?? '' ) : '',
			)
		);
	}

	/**
	 * Daily check: raise each reminder once per offset.
	 *
	 * @param string|null $today Y-m-d override (tests).
	 * @return int Number of events raised.
	 */
	public static function run_daily( $today = null ) {
		$today = is_string( $today ) && '' !== self::clean_date( $today ) ? $today : wp_date( 'Y-m-d' );
		$s     = self::settings();
		$sent  = get_option( self::SENT, array() );
		$sent  = is_array( $sent ) ? $sent : array();
		$keep  = array();
		$count = 0;
		foreach ( self::items( $s, $today ) as $it ) {
			$k    = $it['key'] . '|' . $it['date'];
			$done = array_map( 'intval', (array) ( $sent[ $k ] ?? array() ) );
			$days = self::days_left( $it['date'], $today );
			$o    = self::due_offset( $days, $it['offsets'], $done, $it['expired'] );
			if ( null !== $o ) {
				$done[]     = $o;
				$keep[ $k ] = $done;
				update_option( self::SENT, array_merge( $sent, $keep ), false );
				self::emit_item( $it, $days );
				++$count;
			}
			$keep[ $k ] = $done;
		}
		if ( $keep !== $sent ) {
			update_option( self::SENT, $keep, false );
		}
		return $count;
	}

	/**
	 * Status block for the admin page and the REST response.
	 *
	 * @param array $s Settings.
	 * @return array
	 */
	public static function status( $s ) {
		$ssl   = self::ssl_info( $s );
		$today = wp_date( 'Y-m-d' );
		$row   = static function ( $date, $source ) use ( $today ) {
			return array(
				'date'      => $date,
				'days_left' => '' !== $date ? self::days_left( $date, $today ) : null,
				'source'    => $source,
			);
		};
		$e     = $s['expiry'];
		return array(
			'domain'  => $row( $e['domain_date'], '' !== $e['domain_date'] ? 'manual' : 'none' ) + array(
				'provider' => $e['domain_provider'],
				'link'     => $e['domain_link'],
			),
			'hosting' => $row( $e['hosting_date'], '' !== $e['hosting_date'] ? 'manual' : 'none' ) + array(
				'provider' => $e['hosting_provider'],
				'link'     => $e['hosting_link'],
			),
			'ssl'     => $row( $ssl['date'], $ssl['source'] ) + array(
				'provider' => $e['ssl_provider'],
				'link'     => $e['ssl_link'],
			),
			'support' => $row( $e['support_date'], '' !== $e['support_date'] ? 'manual' : 'none' ) + array(
				'provider' => $e['support_provider'],
				'link'     => $e['support_link'],
			),
		);
	}

	/**
	 * Paired users (have a device that is not revoked).
	 *
	 * @return array<int,string> id => display name.
	 */
	public static function paired_users() {
		$out = array();
		foreach ( WPyar_Auth::devices() as $d ) {
			if ( empty( $d['revoked'] ) && ! isset( $out[ $d['user_id'] ] ) ) {
				$u = get_userdata( (int) $d['user_id'] );
				if ( $u ) {
					$out[ (int) $d['user_id'] ] = $u->display_name;
				}
			}
		}
		return $out;
	}

	/**
	 * Order statuses (slug => label).
	 *
	 * @return array<string,string>
	 */
	public static function order_statuses() {
		if ( ! function_exists( 'wc_get_order_statuses' ) ) {
			return array();
		}
		$out = array();
		foreach ( wc_get_order_statuses() as $k => $label ) {
			$key         = 0 === strpos( $k, 'wc-' ) ? substr( $k, 3 ) : $k;
			$out[ $key ] = $label;
		}
		return $out;
	}

	/* ------------------------------------------------------------------ REST + AJAX */

	/**
	 * Settings payload (shared by GET and PUT).
	 *
	 * @return array
	 */
	public static function payload() {
		$s = self::settings();
		return array(
			'settings' => $s,
			'status'   => self::status( $s ),
			'options'  => array(
				'order_statuses' => self::order_statuses(),
				'users'          => self::paired_users(),
				'form_sources'   => self::FORM_SOURCES,
				'recipients'     => self::RECIPIENTS,
				'repeats'        => self::REPEATS,
			),
		);
	}

	/**
	 * REST routes.
	 */
	public static function routes() {
		register_rest_route(
			WPYAR_NS,
			'/notifications/settings',
			array(
				array(
					'methods'             => WP_REST_Server::READABLE,
					'callback'            => array( __CLASS__, 'rest_get' ),
					'permission_callback' => WPyar_Auth::guard( 'manage_options' ),
				),
				array(
					'methods'             => WP_REST_Server::EDITABLE,
					'callback'            => array( __CLASS__, 'rest_put' ),
					'permission_callback' => WPyar_Auth::guard( 'manage_options' ),
				),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/notifications/detect',
			array(
				'methods'             => WP_REST_Server::CREATABLE,
				'callback'            => array( __CLASS__, 'rest_detect' ),
				'permission_callback' => WPyar_Auth::guard( 'manage_options' ),
			)
		);
	}

	/**
	 * GET settings.
	 *
	 * @return WP_REST_Response
	 */
	public static function rest_get() {
		return rest_ensure_response( self::payload() );
	}

	/**
	 * PUT settings (partial bodies are merged).
	 *
	 * @param WP_REST_Request $request Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function rest_put( $request ) {
		$in  = $request->get_json_params();
		$err = self::validate( $in );
		if ( $err ) {
			return new WP_Error(
				'wpyar_invalid',
				__( 'Some settings are not valid.', 'wpyar' ),
				array(
					'status' => 400,
					'errors' => $err,
				)
			);
		}
		self::save_partial( $in );
		return rest_ensure_response( self::payload() );
	}

	/**
	 * POST detect: what = domain|ssl.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return WP_REST_Response
	 */
	public static function rest_detect( $request ) {
		return rest_ensure_response( self::detect( (string) $request->get_param( 'what' ), (string) $request->get_param( 'domain' ) ) );
	}

	/**
	 * Run a detection.
	 *
	 * @param string $what   domain|ssl.
	 * @param string $domain Optional domain.
	 * @return array
	 */
	public static function detect( $what, $domain = '' ) {
		if ( 'ssl' === $what ) {
			delete_transient( self::SSLC );
			$d = self::read_ssl_expiry( (string) wp_parse_url( home_url(), PHP_URL_HOST ) );
			return array(
				'ok'      => '' !== $d,
				'date'    => $d,
				'message' => '' !== $d ? __( 'Expiry date found.', 'wpyar' ) : __( 'The certificate could not be read. Enter the date by hand.', 'wpyar' ),
			);
		}
		return self::detect_domain( $domain );
	}

	/**
	 * Admin AJAX detect (administrators only).
	 */
	public static function ajax_detect() {
		check_ajax_referer( 'wpyar_detect', 'nonce' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_send_json_error( array( 'message' => __( 'Not allowed.', 'wpyar' ) ), 403 );
		}
		$what   = isset( $_POST['what'] ) ? sanitize_key( wp_unslash( $_POST['what'] ) ) : 'domain';
		$domain = isset( $_POST['domain'] ) ? sanitize_text_field( wp_unslash( $_POST['domain'] ) ) : '';
		wp_send_json_success( self::detect( $what, $domain ) );
	}

	/* ------------------------------------------------------------------ admin */

	/**
	 * Save from the admin form.
	 */
	public static function handle_save() {
		check_admin_referer( self::NONCE );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$raw = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification
		$e   = isset( $raw['expiry'] ) && is_array( $raw['expiry'] ) ? $raw['expiry'] : array();
		$in  = array();

		$offsets = array();
		foreach ( explode( ',', isset( $e['offsets'] ) ? (string) $e['offsets'] : '' ) as $o ) {
			$o = trim( $o );
			if ( '' !== $o && ctype_digit( $o ) ) {
				$offsets[] = (int) $o;
			}
		}
		$in['expiry'] = array(
			'enabled'          => ! empty( $e['enabled'] ),
			'offsets'          => $offsets,
			'domain_name'      => isset( $e['domain_name'] ) ? (string) $e['domain_name'] : '',
			'domain_date'      => isset( $e['domain_date'] ) ? (string) $e['domain_date'] : '',
			'hosting_date'     => isset( $e['hosting_date'] ) ? (string) $e['hosting_date'] : '',
			'domain_provider'  => isset( $e['domain_provider'] ) ? (string) $e['domain_provider'] : (string) ( self::settings()['expiry']['domain_provider'] ?? '' ),
			'hosting_provider' => isset( $e['hosting_provider'] ) ? (string) $e['hosting_provider'] : (string) ( self::settings()['expiry']['hosting_provider'] ?? '' ),
			'ssl_auto'         => ! empty( $e['ssl_auto'] ),
			'ssl_date'         => isset( $e['ssl_date'] ) ? (string) $e['ssl_date'] : '',
			'support_date'     => isset( $e['support_date'] ) ? (string) $e['support_date'] : '',
		);
		// Provider and link fields are edited on the Overview cards; keep what is stored.
		$keep = self::settings()['expiry'];
		foreach ( array( 'domain_link', 'hosting_link', 'ssl_provider', 'ssl_link', 'support_provider', 'support_link' ) as $k ) {
			$in['expiry'][ $k ] = isset( $e[ $k ] ) ? (string) $e[ $k ] : (string) ( $keep[ $k ] ?? '' );
		}

		$in['orders'] = array(
			'enabled'  => ! empty( $raw['orders']['enabled'] ),
			'statuses' => isset( $raw['orders']['statuses'] ) && is_array( $raw['orders']['statuses'] ) ? array_map( 'strval', $raw['orders']['statuses'] ) : array(),
		);

		$src = array();
		foreach ( self::FORM_SOURCES as $k ) {
			$src[ $k ] = ! empty( $raw['forms']['sources'][ $k ] );
		}
		$in['forms']    = array(
			'enabled' => ! empty( $raw['forms']['enabled'] ),
			'sources' => $src,
		);
		$in['comments'] = array(
			'enabled'   => ! empty( $raw['comments']['enabled'] ),
			'held_only' => ! empty( $raw['comments']['held_only'] ),
		);
		$in['chat']     = array(
			'enabled' => ! empty( $raw['chat']['enabled'] ),
		);

		$sec = array();
		foreach ( array( 'new_admin', 'role_change', 'new_login', 'failed', 'plugins', 'files', 'url_change' ) as $k ) {
			$sec[ $k ] = ! empty( $raw['security'][ $k ] );
		}
		$sec['failed_n']       = isset( $raw['security']['failed_n'] ) ? (int) $raw['security']['failed_n'] : 10;
		$sec['failed_minutes'] = isset( $raw['security']['failed_minutes'] ) ? (int) $raw['security']['failed_minutes'] : 15;
		$in['security']        = $sec;

		$rules = array();
		foreach ( (array) ( $raw['rules'] ?? array() ) as $r ) {
			if ( ! is_array( $r ) || ! empty( $r['delete'] ) ) {
				continue;
			}
			$rules[] = $r;
		}
		$in['rules'] = $rules;

		$rec = array();
		foreach ( self::RECIPIENTS as $t ) {
			$rec[ $t ] = isset( $raw['recipients'][ $t ] ) && is_array( $raw['recipients'][ $t ] ) ? array_map( 'intval', $raw['recipients'][ $t ] ) : array();
		}
		$in['recipients'] = $rec;

		update_option( self::OPT, self::sanitize( $in ), false );
		delete_transient( self::SSLC );
		self::run_daily();
		wp_safe_redirect(
			add_query_arg(
				array(
					'tab'   => 'notifications',
					'saved' => 1,
				),
				admin_url( 'admin.php?page=wpyar' )
			)
		);
		exit;
	}

	/**
	 * Security alert rules: key => array( label, help ).
	 *
	 * @return array
	 */
	public static function security_rules() {
		return array(
			'new_admin'   => array( __( 'A new administrator is created', 'wpyar' ), __( 'Someone with full control was added. Check it was you.', 'wpyar' ) ),
			'role_change' => array( __( 'A user is made an administrator', 'wpyar' ), __( 'An existing account gained full control.', 'wpyar' ) ),
			'new_login'   => array( __( 'An administrator signs in from a new network', 'wpyar' ), __( 'Catches a stolen password used from somewhere unusual.', 'wpyar' ) ),
			'plugins'     => array( __( 'A plugin or theme is installed, activated or deleted', 'wpyar' ), __( 'Unexpected code is the usual sign of a hack.', 'wpyar' ) ),
			'files'       => array( __( 'WordPress, plugin or theme files change (checked daily)', 'wpyar' ), __( 'A daily check compares files with their original versions.', 'wpyar' ) ),
			'url_change'  => array( __( 'The site address is changed', 'wpyar' ), __( 'A changed address can send visitors somewhere else.', 'wpyar' ) ),
			'failed'      => array( __( 'Many failed sign-ins', 'wpyar' ), __( 'Looks like someone guessing passwords. Set the limits below.', 'wpyar' ) ),
		);
	}

	/**
	 * One date row with an optional detect button.
	 *
	 * @param string $name   Field name.
	 * @param string $label  Label.
	 * @param string $value  Value.
	 * @param string $detect Detect kind or ''.
	 * @param string $note   Muted note.
	 */
	private static function date_row( $name, $label, $value, $detect = '', $note = '' ) {
		echo '<div class="wpyar-field"><span class="wpyar-field-text"><b>' . esc_html( $label ) . '</b>' . ( '' !== $note ? '<small>' . esc_html( $note ) . '</small>' : '' ) . '</span><span class="wpyar-ctl">';
		echo '<input type="date" name="' . esc_attr( $name ) . '" aria-label="' . esc_attr( $label ) . '" value="' . esc_attr( $value ) . '" data-wpyar-date="' . esc_attr( $detect ) . '">';
		if ( '' !== $detect ) {
			echo '<button type="button" class="wpyar-btn is-secondary is-sm" data-wpyar-detect="' . esc_attr( $detect ) . '"><span class="wpyar-spin" aria-hidden="true"></span>' . WPyar_UI::icon( 'refresh' ) . '<span class="wpyar-btn-label">' . esc_html__( 'Auto-detect', 'wpyar' ) . '</span></button>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '</span></div>';
		if ( '' !== $detect ) {
			echo '<p class="wpyar-detect-msg wpyar-muted" data-wpyar-msg="' . esc_attr( $detect ) . '" aria-live="polite"></p>';
		}
	}

	/**
	 * Admin tab (administrators only): one card per category.
	 */
	public static function tab() {
		$s  = self::settings();
		$st = self::status( $s );
		$e  = $s['expiry'];
		if ( isset( $_GET['saved'] ) ) { // phpcs:ignore WordPress.Security.NonceVerification
			echo '<div class="wpyar-flash" role="status" data-kind="success">' . esc_html__( 'Saved.', 'wpyar' ) . '</div>';
		}
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" class="wpyar-notify wpyar-stack" data-wpyar-form data-wpyar-track>';
		wp_nonce_field( self::NONCE );
		echo '<input type="hidden" name="action" value="wpyar_notify_save">';

		// Expiry.
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Expiry dates', 'wpyar' ), 'calendar', __( 'The app is told before your domain, hosting or SSL certificate runs out.', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo WPyar_UI::toggle( 'expiry[enabled]', __( 'Send expiry reminders', 'wpyar' ), '', ! empty( $e['enabled'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<div class="wpyar-field"><span class="wpyar-field-text"><b>' . esc_html__( 'Domain name', 'wpyar' ) . '</b><small>' . esc_html__( 'Leave empty to use this site.', 'wpyar' ) . '</small></span><input type="text" dir="ltr" name="expiry[domain_name]" aria-label="' . esc_attr__( 'Domain name', 'wpyar' ) . '" value="' . esc_attr( $e['domain_name'] ) . '" placeholder="example.com" data-wpyar-domain></div>';
		self::date_row( 'expiry[domain_date]', __( 'Domain expires on', 'wpyar' ), $e['domain_date'], 'domain', __( 'Auto-detect asks the public RDAP service. If it fails, enter the date by hand.', 'wpyar' ) );
		echo '<input type="hidden" name="expiry[domain_provider]" value="' . esc_attr( $e['domain_provider'] ) . '"><input type="hidden" name="expiry[hosting_provider]" value="' . esc_attr( $e['hosting_provider'] ) . '">';
		self::date_row( 'expiry[hosting_date]', __( 'Hosting expires on', 'wpyar' ), $e['hosting_date'] );
		self::date_row( 'expiry[support_date]', __( 'Support contract ends on', 'wpyar' ), $e['support_date'] );
		echo WPyar_UI::toggle( 'expiry[ssl_auto]', __( 'Read the SSL certificate automatically', 'wpyar' ), '', ! empty( $e['ssl_auto'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		/* translators: %s: date */
		$ssl_note = 'none' === $st['ssl']['source'] ? __( 'No certificate date found yet.', 'wpyar' ) : sprintf( __( 'Current date: %s', 'wpyar' ), $st['ssl']['date'] );
		self::date_row( 'expiry[ssl_date]', __( 'SSL expires on (used when automatic reading fails)', 'wpyar' ), $e['ssl_date'], 'ssl', $ssl_note );
		echo '<div class="wpyar-field"><span class="wpyar-field-text"><b>' . esc_html__( 'Remind me this many days before', 'wpyar' ) . '</b><small>' . esc_html__( 'Comma separated, for example 30, 7, 1, 0. Use 0 for the day itself.', 'wpyar' ) . '</small></span><input type="text" dir="ltr" name="expiry[offsets]" aria-label="' . esc_attr__( 'Remind me this many days before', 'wpyar' ) . '" value="' . esc_attr( implode( ', ', $e['offsets'] ) ) . '"></div>';
		echo '</section>';

		// Orders.
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Orders', 'wpyar' ), 'cart', __( 'New WooCommerce order', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo WPyar_UI::toggle( 'orders[enabled]', __( 'New WooCommerce order', 'wpyar' ), '', ! empty( $s['orders']['enabled'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		$sts = self::order_statuses();
		if ( $sts ) {
			echo '<p class="wpyar-help">' . esc_html__( 'Tell me when an order has one of these statuses:', 'wpyar' ) . '</p><div class="wpyar-pills">';
			foreach ( $sts as $slug => $label ) {
				echo WPyar_UI::pill( 'orders[statuses][]', $label, in_array( $slug, $s['orders']['statuses'], true ), $slug ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			}
			echo '</div>';
		} else {
			echo '<p class="wpyar-empty">' . esc_html__( 'WooCommerce is not active.', 'wpyar' ) . '</p>';
			foreach ( $s['orders']['statuses'] as $slug ) {
				echo '<input type="hidden" name="orders[statuses][]" value="' . esc_attr( $slug ) . '">';
			}
		}
		echo '</section>';

		// Forms.
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Forms', 'wpyar' ), 'form', __( 'New form entry', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo WPyar_UI::toggle( 'forms[enabled]', __( 'New form entry', 'wpyar' ), '', ! empty( $s['forms']['enabled'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		$names = array(
			'cf7'       => 'Contact Form 7',
			'wpforms'   => 'WPForms',
			'gravity'   => 'Gravity Forms',
			'elementor' => 'Elementor Forms',
			'fluent'    => 'Fluent Forms',
			'generic'   => __( 'Other forms (wpyar_form_submitted hook)', 'wpyar' ),
		);
		echo '<div class="wpyar-pills">';
		foreach ( self::FORM_SOURCES as $k ) {
			echo WPyar_UI::pill( 'forms[sources][' . $k . ']', $names[ $k ], ! empty( $s['forms']['sources'][ $k ] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '</div></section>';

		// Comments.
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Comments', 'wpyar' ), 'comment' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo WPyar_UI::toggle( 'comments[enabled]', __( 'New comment', 'wpyar' ), '', ! empty( $s['comments']['enabled'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo WPyar_UI::toggle( 'comments[held_only]', __( 'Only comments waiting for moderation', 'wpyar' ), '', ! empty( $s['comments']['held_only'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '</section>';

		// Chat.
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Chat', 'wpyar' ), 'chat' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo WPyar_UI::toggle( 'chat[enabled]', __( 'New chat message from the dashboard', 'wpyar' ), __( 'Sends a notification to the app when you write to a device from the Chat tab.', 'wpyar' ), ! empty( $s['chat']['enabled'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '</section>';

		// Security rules.
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Security rules', 'wpyar' ), 'shield' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		if ( ! WPyar_Alerts::settings()['security'] ) {
			echo '<div class="wpyar-notice">' . WPyar_UI::icon( 'alert' ) . '<span>' . esc_html__( 'Security alerts are switched off on the Alerts tab, so none of these rules will notify.', 'wpyar' ) . '</span></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		} else {
			echo '<p class="wpyar-help">' . esc_html__( 'The master switch for security alerts is on the Alerts tab.', 'wpyar' ) . '</p>';
		}
		foreach ( self::security_rules() as $k => $r ) {
			echo WPyar_UI::toggle( 'security[' . $k . ']', $r[0], $r[1], ! empty( $s['security'][ $k ] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '<div class="wpyar-field wpyar-sub"><span class="wpyar-field-text"><b>' . esc_html__( 'Alert after this many failed sign-ins', 'wpyar' ) . '</b></span><input type="number" min="3" max="100" name="security[failed_n]" aria-label="' . esc_attr__( 'Alert after this many failed sign-ins', 'wpyar' ) . '" value="' . (int) $s['security']['failed_n'] . '"></div>';
		echo '<div class="wpyar-field wpyar-sub"><span class="wpyar-field-text"><b>' . esc_html__( 'within this many minutes', 'wpyar' ) . '</b></span><input type="number" min="1" max="1440" name="security[failed_minutes]" aria-label="' . esc_attr__( 'within this many minutes', 'wpyar' ) . '" value="' . (int) $s['security']['failed_minutes'] . '"></div>';
		echo '</section>';

		// Custom reminders.
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Your own reminders', 'wpyar' ), 'clock', __( 'Anything with a date: a renewal, a licence, a tax deadline. It uses the same reminder days as above.', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		$rules   = $s['rules'];
		$rules[] = array(
			'id'     => '',
			'title'  => '',
			'date'   => '',
			'repeat' => 'none',
		);
		$rules[] = array(
			'id'     => '',
			'title'  => '',
			'date'   => '',
			'repeat' => 'none',
		);
		$labels  = array(
			'none'    => __( 'Does not repeat', 'wpyar' ),
			'monthly' => __( 'Every month', 'wpyar' ),
			'yearly'  => __( 'Every year', 'wpyar' ),
		);
		foreach ( $rules as $i => $r ) {
			echo '<div class="wpyar-rule">';
			echo '<input type="hidden" name="rules[' . (int) $i . '][id]" value="' . esc_attr( $r['id'] ) . '">';
			echo '<input type="text" name="rules[' . (int) $i . '][title]" value="' . esc_attr( $r['title'] ) . '" placeholder="' . esc_attr__( 'Title', 'wpyar' ) . '" maxlength="100" aria-label="' . esc_attr__( 'Title', 'wpyar' ) . '">';
			echo '<input type="date" name="rules[' . (int) $i . '][date]" value="' . esc_attr( $r['date'] ) . '" aria-label="' . esc_attr__( 'Date', 'wpyar' ) . '">';
			echo '<select name="rules[' . (int) $i . '][repeat]" aria-label="' . esc_attr__( 'Repeat', 'wpyar' ) . '">';
			foreach ( $labels as $k => $label ) {
				echo '<option value="' . esc_attr( $k ) . '"' . selected( $r['repeat'], $k, false ) . '>' . esc_html( $label ) . '</option>';
			}
			echo '</select>';
			if ( '' !== $r['id'] ) {
				echo '<label class="wpyar-muted"><input type="checkbox" name="rules[' . (int) $i . '][delete]" value="1"> ' . esc_html__( 'Delete', 'wpyar' ) . '</label>';
			}
			echo '</div>';
		}
		echo '<p class="wpyar-help">' . esc_html__( 'Save to add more empty rows.', 'wpyar' ) . '</p></section>';

		// Recipients.
		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Who receives what', 'wpyar' ), 'user' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		$users = self::paired_users();
		if ( ! $users ) {
			echo '<p class="wpyar-empty">' . esc_html__( 'No one has paired the app yet.', 'wpyar' ) . '</p>';
		} else {
			echo '<p class="wpyar-help">' . esc_html__( 'Leave a row empty to notify everyone who is allowed to see it.', 'wpyar' ) . '</p>';
			$tn = array(
				'expiry'   => __( 'Expiry reminders', 'wpyar' ),
				'reminder' => __( 'Your own reminders', 'wpyar' ),
				'order'    => __( 'Orders', 'wpyar' ),
				'form'     => __( 'Form entries', 'wpyar' ),
				'comment'  => __( 'Comments', 'wpyar' ),
				'security' => __( 'Security alerts', 'wpyar' ),
			);
			foreach ( self::RECIPIENTS as $t ) {
				echo '<div class="wpyar-who"><b>' . esc_html( $tn[ $t ] ) . '</b><div class="wpyar-pills">';
				foreach ( $users as $uid => $name ) {
					echo WPyar_UI::pill( 'recipients[' . $t . '][]', $name, in_array( $uid, $s['recipients'][ $t ], true ), (string) (int) $uid ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
				}
				echo '</div></div>';
			}
		}
		echo '</section>';
		WPyar_Admin::savebar();
		echo '</form>';
	}
}
