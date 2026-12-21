<?php
/**
 * Manual scheduled notifications and the Overview expiry editor handler.
 *
 * The admin (or the app) writes a title and message, picks a date and time in the site timezone,
 * an optional repeat and a target, and WP-Cron sends it through the normal push pipeline
 * (event -> relay -> FCM). Items live in one option.
 *
 * @package WPyar
 */

defined( 'ABSPATH' ) || exit;

/**
 * Scheduled notifications.
 */
class WPyar_Sched {

	const OPT      = 'wpyar_sched';
	const HOOK     = 'wpyar_sched_tick';
	const NONCE    = 'wpyar_sched';
	const XKEYS    = array( 'domain', 'hosting', 'ssl', 'support' );
	const REPEATS  = array( 'none', 'daily', 'weekly', 'monthly' );
	const MAX_ITEM = 200;

	/**
	 * Hooks.
	 */
	public static function init() {
		add_filter( 'cron_schedules', array( __CLASS__, 'schedules' ) ); // phpcs:ignore WordPress.WP.CronInterval -- one-minute tick on purpose.
		add_action( 'init', array( __CLASS__, 'schedule' ) );
		add_action( self::HOOK, array( __CLASS__, 'tick' ) );
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
		add_action( 'admin_post_wpyar_sched', array( __CLASS__, 'handle' ) );
		add_action( 'admin_post_wpyar_expiry_save', array( __CLASS__, 'handle_expiry' ) );
		add_action( 'wp_ajax_wpyar_expiry_ajax', array( __CLASS__, 'ajax_expiry' ) );
	}

	/**
	 * One-minute cron interval.
	 *
	 * @param array $s Schedules.
	 * @return array
	 */
	public static function schedules( $s ) {
		$s['wpyar_minute'] = array(
			'interval' => 60,
			'display'  => 'Every minute (ZeonYar)',
		);
		return $s;
	}

	/**
	 * Make sure the tick is scheduled.
	 */
	public static function schedule() {
		if ( ! wp_next_scheduled( self::HOOK ) ) {
			wp_schedule_event( time() + 30, 'wpyar_minute', self::HOOK );
		}
	}

	/**
	 * All items, newest time first.
	 *
	 * @return array<int,array>
	 */
	public static function all() {
		$o = get_option( self::OPT, array() );
		$o = is_array( $o ) ? $o : array();
		uasort(
			$o,
			static function ( $a, $b ) {
				return (int) $b['ts'] <=> (int) $a['ts'];
			}
		);
		return $o;
	}

	/**
	 * Persist items.
	 *
	 * @param array $items Items keyed by id.
	 */
	private static function save( $items ) {
		if ( count( $items ) > self::MAX_ITEM ) {
			uasort(
				$items,
				static function ( $a, $b ) {
					return (int) $b['ts'] <=> (int) $a['ts'];
				}
			);
			$items = array_slice( $items, 0, self::MAX_ITEM, true );
		}
		update_option( self::OPT, $items, false );
	}

	/**
	 * Parse a site-timezone "Y-m-d H:i" or "Y-m-dTH:i" string into a UTC timestamp (0 when invalid).
	 *
	 * @param mixed $v Value.
	 * @return int
	 */
	public static function parse_when( $v ) {
		$v = trim( str_replace( 'T', ' ', (string) $v ) );
		if ( ! preg_match( '/^(\d{4})-(\d{2})-(\d{2}) (\d{2}):(\d{2})$/', $v, $m ) || ! checkdate( (int) $m[2], (int) $m[3], (int) $m[1] ) ) {
			return 0;
		}
		if ( (int) $m[4] > 23 || (int) $m[5] > 59 ) {
			return 0;
		}
		try {
			$d = new DateTimeImmutable( sprintf( '%s-%s-%s %s:%s:00', $m[1], $m[2], $m[3], $m[4], $m[5] ), wp_timezone() );
		} catch ( Exception $e ) {
			return 0;
		}
		return $d->getTimestamp();
	}

	/**
	 * Format a timestamp in the site timezone.
	 *
	 * @param int    $ts  Timestamp.
	 * @param string $fmt Date format.
	 * @return string
	 */
	public static function fmt( $ts, $fmt = 'Y-m-d H:i' ) {
		return wp_date( $fmt, (int) $ts );
	}

	/**
	 * Validate an input body. Returns errors keyed by field.
	 *
	 * @param mixed $in    Input (title, message, when|ts, repeat, device).
	 * @param bool  $patch Partial update: missing fields are fine.
	 * @return array
	 */
	public static function validate( $in, $patch = false ) {
		$err = array();
		if ( ! is_array( $in ) ) {
			return array( 'body' => __( 'The request must be a JSON object.', 'wpyar' ) );
		}
		if ( ! $patch || isset( $in['title'] ) ) {
			if ( '' === trim( wp_strip_all_tags( (string) ( $in['title'] ?? '' ) ) ) ) {
				$err['title'] = __( 'Write a title.', 'wpyar' );
			}
		}
		if ( ! $patch || isset( $in['when'] ) || isset( $in['ts'] ) ) {
			$ts = isset( $in['ts'] ) ? (int) $in['ts'] : self::parse_when( $in['when'] ?? '' );
			if ( $ts <= 0 ) {
				$err['when'] = __( 'Pick a valid date and time.', 'wpyar' );
			}
		}
		if ( isset( $in['repeat'] ) && ! in_array( (string) $in['repeat'], self::REPEATS, true ) ) {
			$err['repeat'] = __( 'Choose none, daily, weekly or monthly.', 'wpyar' );
		}
		if ( isset( $in['device'] ) && (int) $in['device'] > 0 && ! self::device_ok( (int) $in['device'] ) ) {
			$err['device'] = __( 'This device is not paired.', 'wpyar' );
		}
		return $err;
	}

	/**
	 * Whether the id is a paired, not revoked device.
	 *
	 * @param int $id Device id.
	 * @return bool
	 */
	public static function device_ok( $id ) {
		foreach ( WPyar_Auth::devices() as $d ) {
			if ( (int) $d['id'] === (int) $id && empty( $d['revoked'] ) ) {
				return true;
			}
		}
		return false;
	}

	/**
	 * Create an item.
	 *
	 * @param array  $in     Validated input.
	 * @param string $source admin or app.
	 * @return array
	 */
	public static function create( $in, $source = 'admin' ) {
		$items = self::all();
		$id    = (int) get_option( 'wpyar_sched_seq', 0 ) + 1;
		update_option( 'wpyar_sched_seq', $id, false );
		$item         = self::normalize(
			array(
				'id'      => $id,
				'status'  => 'scheduled',
				'source'  => 'app' === $source ? 'app' : 'admin',
				'created' => time(),
			),
			$in
		);
		$items[ $id ] = $item;
		self::save( $items );
		return $item;
	}

	/**
	 * Update an item. A finished one goes back to scheduled when its time is in the future.
	 *
	 * @param int   $id Id.
	 * @param array $in Validated input.
	 * @return array|null
	 */
	public static function update( $id, $in ) {
		$items = self::all();
		if ( ! isset( $items[ $id ] ) ) {
			return null;
		}
		$item = self::normalize( $items[ $id ], $in );
		if ( 'scheduled' !== $item['status'] && $item['ts'] > time() ) {
			$item['status'] = 'scheduled';
			$item['error']  = '';
		}
		$items[ $id ] = $item;
		self::save( $items );
		return $item;
	}

	/**
	 * Merge input into an item.
	 *
	 * @param array $item Current item.
	 * @param array $in   Input.
	 * @return array
	 */
	private static function normalize( $item, $in ) {
		$item = array_merge(
			array(
				'title'   => '',
				'body'    => '',
				'ts'      => 0,
				'repeat'  => 'none',
				'device'  => 0,
				'sent_at' => 0,
				'error'   => '',
			),
			$item
		);
		if ( isset( $in['title'] ) ) {
			$item['title'] = substr( sanitize_text_field( (string) $in['title'] ), 0, 120 );
		}
		if ( isset( $in['message'] ) || isset( $in['body'] ) ) {
			$item['body'] = substr( sanitize_textarea_field( (string) ( $in['message'] ?? $in['body'] ) ), 0, 400 );
		}
		if ( isset( $in['ts'] ) || isset( $in['when'] ) ) {
			$item['ts'] = isset( $in['ts'] ) ? (int) $in['ts'] : self::parse_when( $in['when'] );
		}
		if ( isset( $in['repeat'] ) && in_array( (string) $in['repeat'], self::REPEATS, true ) ) {
			$item['repeat'] = (string) $in['repeat'];
		}
		if ( isset( $in['device'] ) ) {
			$item['device'] = max( 0, (int) $in['device'] );
		}
		return $item;
	}

	/**
	 * Cancel an item.
	 *
	 * @param int $id Id.
	 * @return bool
	 */
	public static function cancel( $id ) {
		$items = self::all();
		if ( ! isset( $items[ $id ] ) ) {
			return false;
		}
		$items[ $id ]['status'] = 'cancelled';
		self::save( $items );
		return true;
	}

	/**
	 * Remove an item.
	 *
	 * @param int $id Id.
	 * @return bool
	 */
	public static function remove( $id ) {
		$items = self::all();
		if ( ! isset( $items[ $id ] ) ) {
			return false;
		}
		unset( $items[ $id ] );
		self::save( $items );
		return true;
	}

	/**
	 * Next time of a repeating item strictly after $now.
	 *
	 * @param int    $ts     Last time.
	 * @param string $repeat daily, weekly or monthly.
	 * @param int    $now    Now.
	 * @return int
	 */
	public static function next_ts( $ts, $repeat, $now ) {
		$step = array(
			'daily'   => '+1 day',
			'weekly'  => '+1 week',
			'monthly' => '+1 month',
		);
		if ( ! isset( $step[ $repeat ] ) ) {
			return 0;
		}
		$d   = ( new DateTimeImmutable( '@' . (int) $ts ) )->setTimezone( wp_timezone() );
		$cur = $d->getTimestamp();
		for ( $i = 0; $i < 800 && $cur <= $now; $i++ ) {
			$d   = $d->modify( $step[ $repeat ] );
			$cur = $d->getTimestamp();
		}
		return $d->getTimestamp();
	}

	/**
	 * Send one item now through the push pipeline.
	 *
	 * @param int $id Id.
	 * @return bool
	 */
	public static function send( $id ) {
		$items = self::all();
		if ( ! isset( $items[ $id ] ) ) {
			return false;
		}
		$it      = $items[ $id ];
		$devices = array();
		if ( (int) $it['device'] > 0 ) {
			if ( ! self::device_ok( (int) $it['device'] ) ) {
				$items[ $id ]['status'] = 'failed';
				$items[ $id ]['error']  = 'device';
				self::save( $items );
				return false;
			}
			$devices = array( (int) $it['device'] );
		}
		$title = '' !== $it['title'] ? $it['title'] : WPyar_Notify::t( 'Reminder' );
		$tfa   = '' !== $it['title'] ? $it['title'] : WPyar_Notify::tr( 'Reminder', 'fa' );
		$ten   = '' !== $it['title'] ? $it['title'] : 'Reminder';

		$extra = array(
			'devices' => $devices,
			'i18n'    => array(
				'fa' => array(
					'title' => $tfa,
					'body'  => $it['body'],
				),
				'en' => array(
					'title' => $ten,
					'body'  => $it['body'],
				),
			),
		);

		$ev = WPyar_Events::record( 'reminder', (int) $id, $title, $it['body'], $extra );

		$now                     = time();
		$items[ $id ]['sent_at'] = $now;
		if ( $ev ) {
			$items[ $id ]['error'] = '';
			if ( 'none' !== $it['repeat'] ) {
				$items[ $id ]['ts']     = self::next_ts( (int) $it['ts'], $it['repeat'], $now );
				$items[ $id ]['status'] = 'scheduled';
			} else {
				$items[ $id ]['status'] = 'sent';
			}
		} else {
			$items[ $id ]['status'] = 'failed';
			$items[ $id ]['error']  = 'record';
		}
		self::save( $items );
		return (bool) $ev;
	}

	/**
	 * Cron: send everything due.
	 *
	 * @return int Number sent.
	 */
	public static function tick() {
		$n   = 0;
		$now = time();
		foreach ( self::all() as $id => $it ) {
			if ( 'scheduled' === $it['status'] && (int) $it['ts'] <= $now ) {
				if ( self::send( (int) $id ) ) {
					++$n;
				}
			}
		}
		return $n;
	}

	/* ------------------------------------------------------------------ REST */

	/**
	 * Routes (same auth as the notification settings).
	 */
	public static function routes() {
		$guard = WPyar_Auth::guard( 'manage_options' );
		register_rest_route(
			WPYAR_NS,
			'/scheduled',
			array(
				array(
					'methods'             => WP_REST_Server::READABLE,
					'callback'            => array( __CLASS__, 'rest_list' ),
					'permission_callback' => $guard,
				),
				array(
					'methods'             => WP_REST_Server::CREATABLE,
					'callback'            => array( __CLASS__, 'rest_create' ),
					'permission_callback' => $guard,
				),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/scheduled/(?P<id>\d+)',
			array(
				array(
					'methods'             => WP_REST_Server::EDITABLE,
					'callback'            => array( __CLASS__, 'rest_update' ),
					'permission_callback' => $guard,
				),
				array(
					'methods'             => WP_REST_Server::DELETABLE,
					'callback'            => array( __CLASS__, 'rest_cancel' ),
					'permission_callback' => $guard,
				),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/scheduled/(?P<id>\d+)/send',
			array(
				'methods'             => WP_REST_Server::CREATABLE,
				'callback'            => array( __CLASS__, 'rest_send' ),
				'permission_callback' => $guard,
			)
		);
	}

	/**
	 * Public shape of an item.
	 *
	 * @param array $it Item.
	 * @return array
	 */
	public static function public_item( $it ) {
		return array(
			'id'      => (int) $it['id'],
			'title'   => $it['title'],
			'message' => $it['body'],
			'ts'      => (int) $it['ts'],
			'when'    => self::fmt( $it['ts'], 'Y-m-d\TH:i' ),
			'repeat'  => $it['repeat'],
			'device'  => (int) $it['device'],
			'status'  => $it['status'],
			'sent_at' => (int) $it['sent_at'],
			'error'   => $it['error'],
			'source'  => $it['source'] ?? 'admin',
		);
	}

	/**
	 * Device label.
	 *
	 * @param array $d Device row.
	 * @return string
	 */
	public static function device_name( $d ) {
		foreach ( array( 'name', 'label', 'device_name' ) as $k ) {
			if ( ! empty( $d[ $k ] ) ) {
				return (string) $d[ $k ];
			}
		}
		return '#' . (int) $d['id'];
	}

	/**
	 * GET list.
	 *
	 * @return WP_REST_Response
	 */
	public static function rest_list() {
		$out = array();
		foreach ( self::all() as $it ) {
			$out[] = self::public_item( $it );
		}
		$devs = array();
		foreach ( WPyar_Auth::devices() as $d ) {
			if ( empty( $d['revoked'] ) ) {
				$devs[] = array(
					'id'   => (int) $d['id'],
					'name' => self::device_name( $d ),
				);
			}
		}
		return rest_ensure_response(
			array(
				'items'   => $out,
				'devices' => $devs,
				'now'     => time(),
			)
		);
	}

	/**
	 * POST create.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function rest_create( $r ) {
		$in  = $r->get_json_params();
		$err = self::validate( $in );
		if ( $err ) {
			return new WP_Error(
				'wpyar_invalid',
				__( 'Some fields are not valid.', 'wpyar' ),
				array(
					'status' => 400,
					'errors' => $err,
				)
			);
		}
		return new WP_REST_Response( self::public_item( self::create( $in, 'app' ) ), 201 );
	}

	/**
	 * PUT or PATCH update.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function rest_update( $r ) {
		$in  = $r->get_json_params();
		$err = self::validate( $in, true );
		if ( $err ) {
			return new WP_Error(
				'wpyar_invalid',
				__( 'Some fields are not valid.', 'wpyar' ),
				array(
					'status' => 400,
					'errors' => $err,
				)
			);
		}
		$it = self::update( (int) $r['id'], $in );
		return $it ? rest_ensure_response( self::public_item( $it ) ) : new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
	}

	/**
	 * DELETE = cancel.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function rest_cancel( $r ) {
		return self::cancel( (int) $r['id'] ) ? rest_ensure_response( array( 'ok' => true ) ) : new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
	}

	/**
	 * POST send now.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function rest_send( $r ) {
		$id = (int) $r['id'];
		if ( ! isset( self::all()[ $id ] ) ) {
			return new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		return rest_ensure_response( array( 'ok' => self::send( $id ) ) );
	}

	/* ----------------------------------------------------------------- admin */

	/**
	 * Admin POST handler: add, update, cancel, send, delete.
	 */
	public static function handle() {
		check_admin_referer( self::NONCE );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$raw = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification
		$op  = isset( $raw['op'] ) ? sanitize_key( $raw['op'] ) : '';
		$id  = isset( $raw['id'] ) ? (int) $raw['id'] : 0;
		$in  = array(
			'title'   => $raw['title'] ?? '',
			'message' => $raw['message'] ?? '',
			'when'    => $raw['when'] ?? '',
			'repeat'  => $raw['repeat'] ?? 'none',
			'device'  => $raw['device'] ?? 0,
		);
		$res = 'saved';
		if ( 'add' === $op || 'update' === $op ) {
			if ( self::validate( $in ) ) {
				$res = 'invalid';
			} elseif ( 'add' === $op ) {
				self::create( $in, 'admin' );
			} elseif ( ! self::update( $id, $in ) ) {
				$res = 'missing';
			}
		} elseif ( 'cancel' === $op ) {
			self::cancel( $id );
		} elseif ( 'delete' === $op ) {
			self::remove( $id );
		} elseif ( 'send' === $op ) {
			$res = self::send( $id ) ? 'sentnow' : 'failed';
		}
		wp_safe_redirect( add_query_arg( 'wpyar_sched', $res, admin_url( 'admin.php?page=wpyar&tab=notifications' ) ) . '#wpyar-sched' );
		exit;
	}

	/**
	 * Admin POST handler for the Overview expiry card (same storage as the app's expiry editor).
	 */
	public static function handle_expiry() {
		check_admin_referer( 'wpyar_expiry' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$raw = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification
		$key = sanitize_key( (string) ( $raw['key'] ?? '' ) );
		$res = 'expiry_invalid';
		if ( in_array( $key, self::XKEYS, true ) ) {
			$in = self::expiry_input( $raw, $key );
			if ( ! WPyar_Notify::validate( $in ) ) {
				WPyar_Notify::save_partial( $in );
				$res = 'expiry_saved';
			}
		}
		wp_safe_redirect( add_query_arg( 'wpyar_msg', $res, admin_url( 'admin.php?page=wpyar&tab=overview' ) ) );
		exit;
	}

	/**
	 * Admin AJAX: save one expiry item and return its refreshed card.
	 */
	public static function ajax_expiry() {
		check_ajax_referer( 'wpyar_expiry', '_wpnonce' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_send_json_error( array( 'message' => __( 'Not allowed.', 'wpyar' ) ), 403 );
		}
		$raw = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification
		$key = sanitize_key( (string) ( $raw['key'] ?? '' ) );
		if ( ! in_array( $key, self::XKEYS, true ) ) {
			wp_send_json_error( array( 'message' => __( 'Unknown item.', 'wpyar' ) ), 400 );
		}
		$in  = self::expiry_input( $raw, $key );
		$err = WPyar_Notify::validate( $in );
		if ( $err ) {
			wp_send_json_error( array( 'message' => (string) reset( $err ) ), 422 );
		}
		WPyar_Notify::save_partial( $in );
		$st = WPyar_Notify::status( WPyar_Notify::settings() );
		wp_send_json_success( array( 'html' => self::expiry_card( $key, $st[ $key ], true ) ) );
	}

	/**
	 * Settings body for one expiry item from the card editor fields.
	 *
	 * @param array  $raw Unslashed request.
	 * @param string $key domain|hosting|ssl|support.
	 * @return array
	 */
	private static function expiry_input( $raw, $key ) {
		$e = array(
			$key . '_date'     => (string) ( $raw['date'] ?? '' ),
			$key . '_provider' => (string) ( $raw['provider'] ?? '' ),
			$key . '_link'     => (string) ( $raw['link'] ?? '' ),
		);
		if ( 'ssl' === $key ) {
			$e['ssl_auto'] = ! empty( $raw['ssl_auto'] );
		}
		return array( 'expiry' => $e );
	}

	/**
	 * The "Scheduled notifications" section of the Notifications tab (outside the settings form).
	 */
	public static function section() {
		$msg = isset( $_GET['wpyar_sched'] ) ? sanitize_key( wp_unslash( $_GET['wpyar_sched'] ) ) : ''; // phpcs:ignore WordPress.Security.NonceVerification
		$map = array(
			'saved'   => array( __( 'Saved.', 'wpyar' ), 'success' ),
			'sentnow' => array( __( 'Sent.', 'wpyar' ), 'success' ),
			'failed'  => array( __( 'Could not send. Check that the device is still paired.', 'wpyar' ), 'error' ),
			'invalid' => array( __( 'Write a title and pick a valid date and time.', 'wpyar' ), 'error' ),
			'missing' => array( __( 'Not found.', 'wpyar' ), 'error' ),
		);
		echo '<section class="wpyar-card" id="wpyar-sched">';
		echo '<h3>' . esc_html__( 'Scheduled notifications', 'wpyar' ) . '</h3>';
		echo '<p class="wpyar-help">' . esc_html__( 'Write a message and the app shows it at the time you pick.', 'wpyar' ) . '</p>';
		if ( isset( $map[ $msg ] ) ) {
			echo '<div class="notice notice-' . esc_attr( $map[ $msg ][1] ) . ' inline" role="status"><p>' . esc_html( $map[ $msg ][0] ) . '</p></div>';
		}
		$devs = array();
		foreach ( WPyar_Auth::devices() as $d ) {
			if ( empty( $d['revoked'] ) ) {
				$devs[ (int) $d['id'] ] = self::device_name( $d );
			}
		}
		$labels = array(
			'scheduled' => __( 'Scheduled', 'wpyar' ),
			'sent'      => __( 'Sent', 'wpyar' ),
			'failed'    => __( 'Failed', 'wpyar' ),
			'cancelled' => __( 'Cancelled', 'wpyar' ),
		);
		$rep    = array(
			'none'    => __( 'Does not repeat', 'wpyar' ),
			'daily'   => __( 'Every day', 'wpyar' ),
			'weekly'  => __( 'Every week', 'wpyar' ),
			'monthly' => __( 'Every month', 'wpyar' ),
		);
		$items  = self::all();
		if ( $items ) {
			echo '<table class="widefat striped wpyar-sched-table"><thead><tr><th>' . esc_html__( 'Message', 'wpyar' ) . '</th><th>' . esc_html__( 'When', 'wpyar' ) . '</th><th>' . esc_html__( 'Status', 'wpyar' ) . '</th><th></th></tr></thead><tbody>';
			foreach ( $items as $it ) {
				$id  = (int) $it['id'];
				$dev = (int) $it['device'] > 0 ? ( $devs[ (int) $it['device'] ] ?? '#' . (int) $it['device'] ) : __( 'All paired devices', 'wpyar' );
				echo '<tr><td><b>' . esc_html( $it['title'] ) . '</b><br><small>' . esc_html( $it['body'] ) . '</small></td>';
				echo '<td>' . esc_html( self::fmt( $it['ts'] ) ) . '<br><small>' . esc_html( $rep[ $it['repeat'] ] . ' / ' . $dev ) . '</small></td>';
				echo '<td>' . esc_html( $labels[ $it['status'] ] ?? $it['status'] ) . '</td><td>';
				foreach ( array(
					'send'   => __( 'Send now', 'wpyar' ),
					'cancel' => __( 'Cancel', 'wpyar' ),
					'delete' => __( 'Delete', 'wpyar' ),
				) as $op => $lab ) {
					if ( 'cancel' === $op && 'scheduled' !== $it['status'] ) {
						continue;
					}
					echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" style="display:inline">';
					wp_nonce_field( self::NONCE );
					echo '<input type="hidden" name="action" value="wpyar_sched"><input type="hidden" name="op" value="' . esc_attr( $op ) . '"><input type="hidden" name="id" value="' . esc_attr( (string) $id ) . '">';
					echo '<button type="submit" class="button button-small">' . esc_html( $lab ) . '</button></form> ';
				}
				echo '<details style="margin-top:6px"><summary class="button button-small">' . esc_html__( 'Edit', 'wpyar' ) . '</summary>';
				self::form( 'update', $it, $devs, $rep );
				echo '</details></td></tr>';
			}
			echo '</tbody></table>';
		} else {
			echo '<p class="wpyar-help">' . esc_html__( 'Nothing scheduled yet.', 'wpyar' ) . '</p>';
		}
		echo '<h4>' . esc_html__( 'New scheduled notification', 'wpyar' ) . '</h4>';
		self::form(
			'add',
			array(
				'id'     => 0,
				'title'  => '',
				'body'   => '',
				'ts'     => time() + 3600,
				'repeat' => 'none',
				'device' => 0,
			),
			$devs,
			$rep
		);
		/* translators: %s: timezone name */
		echo '<p class="wpyar-help">' . esc_html( sprintf( __( 'Times use the site timezone (%s). WordPress sends the message when someone visits the site or when a real cron job calls wp-cron.php, so for exact timing set up a server cron job.', 'wpyar' ), wp_timezone_string() ) ) . '</p>';
		echo '</section>';
	}

	/**
	 * Add or edit form.
	 *
	 * @param string $op   add or update.
	 * @param array  $it   Item.
	 * @param array  $devs Devices id => name.
	 * @param array  $rep  Repeat labels.
	 */
	private static function form( $op, $it, $devs, $rep ) {
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" class="wpyar-sched-form wpyar-sfgrid">';
		wp_nonce_field( self::NONCE );
		echo '<input type="hidden" name="action" value="wpyar_sched"><input type="hidden" name="op" value="' . esc_attr( $op ) . '"><input type="hidden" name="id" value="' . esc_attr( (string) (int) $it['id'] ) . '">';
		echo '<label class="wpyar-sf"><span>' . esc_html__( 'Title', 'wpyar' ) . '</span><input type="text" name="title" maxlength="120" required value="' . esc_attr( $it['title'] ) . '"></label>';
		echo '<label class="wpyar-sf"><span>' . esc_html__( 'Message', 'wpyar' ) . '</span><textarea name="message" rows="2" maxlength="400">' . esc_textarea( $it['body'] ) . '</textarea></label>';
		echo '<label class="wpyar-sf"><span>' . esc_html__( 'Date and time', 'wpyar' ) . '</span><input type="datetime-local" name="when" required value="' . esc_attr( self::fmt( $it['ts'], 'Y-m-d\TH:i' ) ) . '"></label>';
		echo '<label class="wpyar-sf"><span>' . esc_html__( 'Repeat', 'wpyar' ) . '</span><select name="repeat">';
		foreach ( $rep as $k => $lab ) {
			echo '<option value="' . esc_attr( $k ) . '"' . selected( $it['repeat'], $k, false ) . '>' . esc_html( $lab ) . '</option>';
		}
		echo '</select></label>';
		echo '<label class="wpyar-sf"><span>' . esc_html__( 'Send to', 'wpyar' ) . '</span><select name="device"><option value="0">' . esc_html__( 'All paired devices', 'wpyar' ) . '</option>';
		foreach ( $devs as $did => $dn ) {
			echo '<option value="' . esc_attr( (string) $did ) . '"' . selected( (int) $it['device'], $did, false ) . '>' . esc_html( $dn ) . '</option>';
		}
		echo '</select></label>';
		echo '<div class="wpyar-sfoot"><button type="submit" class="wpyar-btn is-primary">' . esc_html( 'add' === $op ? __( 'Schedule', 'wpyar' ) : __( 'Save', 'wpyar' ) ) . '</button></div></form>';
	}

	/**
	 * Inline editor for the Overview "Upcoming expiries" card.
	 *
	 * @param array $s Notify settings.
	 */
	public static function expiry_form( $s ) {
		$st  = WPyar_Notify::status( $s );
		$can = current_user_can( 'manage_options' );
		echo '<div class="wpyar-xgrid">';
		foreach ( self::XKEYS as $k ) {
			echo self::expiry_card( $k, $st[ $k ], $can ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped inside.
		}
		echo '</div>';
		if ( ! $can ) {
			return;
		}
		$ssl_auto = ! empty( $s['expiry']['ssl_auto'] );
		$loc      = 0 === strpos( get_locale(), 'fa' ) ? 'fa' : 'en';
		$data     = array(
			'ajax'    => admin_url( 'admin-ajax.php' ),
			'loc'     => $loc,
			'ok'      => __( 'Saved.', 'wpyar' ),
			'fail'    => __( 'Could not save. Try again.', 'wpyar' ),
			'badlink' => __( 'Use a full web address starting with https://', 'wpyar' ),
			'baddate' => __( 'Pick a valid date.', 'wpyar' ),
			'left'    => __( 'days left', 'wpyar' ),
			'over'    => __( 'days overdue', 'wpyar' ),
			'today'   => __( 'Expires today', 'wpyar' ),
			'add'     => __( 'Add expiry date', 'wpyar' ),
			'auto'    => $ssl_auto ? '1' : '',
		);
		$attrs    = '';
		foreach ( $data as $k => $v ) {
			$attrs .= ' data-' . $k . '="' . esc_attr( $v ) . '"';
		}
		echo '<dialog class="wpyar-xdlg" id="wpyar-xdlg" aria-labelledby="wpyar-xdlg-t"' . $attrs . '>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped above.
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" class="wpyar-xform" novalidate>';
		wp_nonce_field( 'wpyar_expiry' );
		echo '<input type="hidden" name="action" value="wpyar_expiry_save"><input type="hidden" name="key" value="">';
		echo '<div class="wpyar-xhead"><h3 id="wpyar-xdlg-t"></h3><button type="button" class="wpyar-btn is-ghost is-sm wpyar-xclose" data-xclose aria-label="' . esc_attr__( 'Close', 'wpyar' ) . '">' . WPyar_UI::icon( 'close' ) . '</button></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<div class="wpyar-xbody">';
		echo '<label class="wpyar-xlbl" for="wpyar-xdate">' . esc_html__( 'Expiry date', 'wpyar' ) . '</label>';
		echo '<input type="date" id="wpyar-xdate" name="date" aria-describedby="wpyar-xjal wpyar-xerr">';
		echo '<output id="wpyar-xjal" class="wpyar-xjal" aria-live="polite"></output>';
		echo '<div class="wpyar-xpresets" role="group" aria-label="' . esc_attr__( 'Quick dates', 'wpyar' ) . '">';
		foreach ( array(
			'1m'    => __( '+1 month', 'wpyar' ),
			'6m'    => __( '+6 months', 'wpyar' ),
			'1y'    => __( '+1 year', 'wpyar' ),
			'today' => __( 'Renewed today', 'wpyar' ),
		) as $p => $lab ) {
			echo '<button type="button" class="wpyar-chipbtn" data-xpreset="' . esc_attr( $p ) . '">' . esc_html( $lab ) . '</button>';
		}
		echo '</div>';
		echo '<label class="wpyar-xlbl" for="wpyar-xprov">' . esc_html__( 'Provider (optional)', 'wpyar' ) . '</label>';
		echo '<input type="text" id="wpyar-xprov" name="provider" maxlength="80" autocomplete="off">';
		echo '<label class="wpyar-xlbl" for="wpyar-xlink">' . esc_html__( 'Renewal link (optional)', 'wpyar' ) . '</label>';
		echo '<input type="url" id="wpyar-xlink" name="link" dir="ltr" maxlength="300" placeholder="https://" autocomplete="off" aria-describedby="wpyar-xerr">';
		echo '<label class="wpyar-xauto" data-xssl hidden><input type="checkbox" name="ssl_auto" value="1"' . checked( $ssl_auto, true, false ) . '> <span>' . esc_html__( 'Read the SSL certificate automatically', 'wpyar' ) . '</span></label>';
		echo '<p class="wpyar-xerr" id="wpyar-xerr" role="alert" hidden></p>';
		echo '</div>';
		echo '<div class="wpyar-xfoot"><button type="button" class="wpyar-btn is-danger is-sm" data-xclear>' . esc_html__( 'Clear date', 'wpyar' ) . '</button><span class="wpyar-xsp"></span><button type="button" class="wpyar-btn is-secondary" data-xclose>' . esc_html__( 'Cancel', 'wpyar' ) . '</button><button type="submit" class="wpyar-btn is-primary"><span class="wpyar-spin" aria-hidden="true"></span><span class="wpyar-btn-label">' . esc_html__( 'Save', 'wpyar' ) . '</span></button></div>';
		echo '</form></dialog>';
	}

	/**
	 * One expiry card (countdown ring, days left, status). A button for admins, a plain block otherwise.
	 *
	 * @param string $key  domain|hosting|ssl|support.
	 * @param array  $row  Row from WPyar_Notify::status().
	 * @param bool   $edit Whether the card opens the editor.
	 * @return string Escaped markup.
	 */
	public static function expiry_card( $key, $row, $edit ) {
		$names = array(
			'domain'  => array( __( 'Domain', 'wpyar' ), 'globe' ),
			'hosting' => array( __( 'Hosting', 'wpyar' ), 'server' ),
			'ssl'     => array( __( 'SSL certificate', 'wpyar' ), 'lock' ),
			'support' => array( __( 'Support contract', 'wpyar' ), 'lifebuoy' ),
		);
		$date  = (string) ( $row['date'] ?? '' );
		$days  = isset( $row['days_left'] ) ? $row['days_left'] : null;
		$prov  = (string) ( $row['provider'] ?? '' );
		$link  = (string) ( $row['link'] ?? '' );
		$circ  = 163.36;
		if ( '' === $date || null === $days ) {
			$lvl = 'empty';
			$off = $circ;
			$num = '+';
			$lab = '';
			$sub = __( 'Add expiry date', 'wpyar' );
		} else {
			$days = (int) $days;
			$lvl  = $days < 0 ? 'crit' : ( $days <= 30 ? 'warn' : 'ok' );
			$off  = $circ * ( 1 - ( $days < 0 ? 1 : min( 1, $days / 365 ) ) );
			$num  = (string) abs( $days );
			$lab  = $days < 0 ? __( 'days overdue', 'wpyar' ) : ( 0 === $days ? __( 'Expires today', 'wpyar' ) : __( 'days left', 'wpyar' ) );
			$sub  = $date;
		}
		$status = array(
			'empty' => __( 'Not set', 'wpyar' ),
			'ok'    => __( 'OK', 'wpyar' ),
			'warn'  => __( 'Soon', 'wpyar' ),
			'crit'  => __( 'Overdue', 'wpyar' ),
		);
		$tag    = $edit ? 'button type="button"' : 'div';
		$close  = $edit ? 'button' : 'div';
		$attrs  = $edit ? ' data-wpyar-xedit="' . esc_attr( $key ) . '" data-date="' . esc_attr( $date ) . '" data-provider="' . esc_attr( $prov ) . '" data-link="' . esc_attr( $link ) . '" data-title="' . esc_attr( $names[ $key ][0] ) . '" aria-haspopup="dialog"' : '';
		$aria   = $names[ $key ][0] . ': ' . ( 'empty' === $lvl ? $sub : $date . ', ' . $num . ' ' . $lab . ', ' . $status[ $lvl ] );
		$out    = '<div class="wpyar-xcard is-' . esc_attr( $lvl ) . '" data-key="' . esc_attr( $key ) . '"><' . $tag . ' class="wpyar-xcard-in"' . $attrs . ' aria-label="' . esc_attr( $aria ) . '">'; // phpcs:ignore WordPress.Security.EscapeOutput -- fixed tag names.
		$out   .= '<span class="wpyar-ring" aria-hidden="true"><svg viewBox="0 0 60 60" width="64" height="64"><circle class="trk" cx="30" cy="30" r="26"/><circle class="val" cx="30" cy="30" r="26" stroke-dasharray="' . esc_attr( (string) $circ ) . '" stroke-dashoffset="' . esc_attr( (string) round( $off, 2 ) ) . '"/></svg><span class="wpyar-ring-n">' . esc_html( $num ) . '</span></span>';
		$out   .= '<span class="wpyar-xtxt"><span class="wpyar-xname">' . WPyar_UI::icon( $names[ $key ][1] ) . '<b>' . esc_html( $names[ $key ][0] ) . '</b></span>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		$out   .= '<span class="wpyar-xdate"' . ( '' !== $date ? ' data-iso="' . esc_attr( $date ) . '"' : '' ) . '>' . esc_html( $sub ) . '</span>';
		if ( '' !== $lab ) {
			$out .= '<span class="wpyar-xlab">' . esc_html( $lab ) . '</span>';
		}
		if ( '' !== $prov ) {
			$out .= '<span class="wpyar-xprov">' . esc_html( $prov ) . '</span>';
		}
		$out .= '</span><span class="wpyar-xstat">' . esc_html( $status[ $lvl ] ) . '</span></' . $close . '>';
		if ( '' !== $link ) {
			$out .= '<a class="wpyar-xlink" href="' . esc_url( $link ) . '" target="_blank" rel="noopener noreferrer">' . esc_html__( 'Renew', 'wpyar' ) . WPyar_UI::icon( 'external' ) . '</a>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		return $out . '</div>';
	}
}
