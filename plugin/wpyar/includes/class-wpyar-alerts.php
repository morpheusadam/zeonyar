<?php
/**
 * Smart alerts: morning summary, security alerts (new admin, many failed logins, pending updates)
 * and an optional Telegram / Bale mirror. The bot token lives only in a WP option.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Alert rules, schedules and the chat mirror.
 */
class WPyar_Alerts {

	const OPT       = 'wpyar_alerts';
	const MIRROR    = 'wpyar_mirror';
	const H_SUMMARY = 'wpyar_daily_summary';
	const H_SCAN    = 'wpyar_security_scan';
	const H_MIRROR  = 'wpyar_mirror_send';
	const STATUS    = 'wpyar_mirror_status';
	const BOT       = 'wpyar_mirror_bot';
	const SENT      = 'wpyar_mirror_sent';
	const PROVIDERS = array( 'off', 'telegram', 'bale' );
	/** Switchable chat events: the event types plus two kinds cut out of chat_message and work. */
	const KINDS = array( 'order', 'chat_message', 'update_card', 'form', 'security', 'checklist', 'expiry', 'summary', 'comment', 'low_stock', 'reminder', 'work' );

	/**
	 * Events waiting for the end of the request (id => event row).
	 *
	 * @var array
	 */
	private static $queue = array();

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'init', array( __CLASS__, 'schedule' ) );
		add_action( self::H_SUMMARY, array( __CLASS__, 'run_summary' ) );
		add_action( self::H_SCAN, array( __CLASS__, 'scan_updates' ) );
		add_action( 'wpyar_event_recorded', array( __CLASS__, 'mirror' ), 10, 1 );
		add_action( self::H_MIRROR, array( __CLASS__, 'deliver' ), 10, 2 );
		add_action( 'wp_ajax_wpyar_detect_chat', array( __CLASS__, 'ajax_detect' ) );
		add_action( 'wp_ajax_wpyar_mirror_test', array( __CLASS__, 'ajax_test' ) );
		add_action( 'admin_post_wpyar_alerts', array( __CLASS__, 'handle_save' ) );
		add_action( 'admin_post_wpyar_mirror_test', array( __CLASS__, 'handle_test' ) );
	}

	/**
	 * Default rules.
	 *
	 * @return array
	 */
	public static function defaults() {
		return array(
			'summary'      => true,
			'summary_hour' => 8,
			'security'     => true,
		);
	}

	/**
	 * Clean rules.
	 *
	 * @param array $in Raw values.
	 * @return array
	 */
	public static function sanitize( $in ) {
		$d   = self::defaults();
		$in  = (array) $in;
		$out = array(
			'summary'      => array_key_exists( 'summary', $in ) ? (bool) $in['summary'] : $d['summary'],
			'summary_hour' => isset( $in['summary_hour'] ) ? max( 0, min( 23, (int) $in['summary_hour'] ) ) : $d['summary_hour'],
			'security'     => array_key_exists( 'security', $in ) ? (bool) $in['security'] : $d['security'],
		);
		return $out;
	}

	/**
	 * Saved rules.
	 *
	 * @return array
	 */
	public static function settings() {
		$o = get_option( self::OPT, array() );
		return self::sanitize( is_array( $o ) ? $o : array() );
	}

	/**
	 * Clean mirror settings. An empty token keeps $old's token.
	 *
	 * @param array $in  Raw values.
	 * @param array $old Previous clean values.
	 * @return array
	 */
	public static function sanitize_mirror( $in, $old = array() ) {
		$in    = (array) $in;
		$token = isset( $in['token'] ) ? trim( (string) $in['token'] ) : '';
		if ( '' === $token || ! preg_match( '/^[A-Za-z0-9:_-]{10,120}$/', $token ) ) {
			$token = isset( $old['token'] ) ? (string) $old['token'] : '';
		}
		if ( ! empty( $in['clear_token'] ) ) {
			$token = '';
		}
		$chat = isset( $in['chat'] ) ? trim( (string) $in['chat'] ) : '';
		if ( ! preg_match( '/^(-?\d{3,20}|@[A-Za-z0-9_]{4,64})$/', $chat ) ) {
			$chat = '';
		}
		$prov  = isset( $in['provider'] ) && in_array( $in['provider'], self::PROVIDERS, true ) ? (string) $in['provider'] : 'off';
		$types = array();
		foreach ( (array) ( $in['types'] ?? array() ) as $t ) {
			if ( in_array( $t, self::KINDS, true ) ) {
				$types[] = (string) $t;
			}
		}
		$service = in_array( $prov, array( 'telegram', 'bale' ), true ) ? $prov : ( isset( $old['service'] ) && in_array( $old['service'], array( 'telegram', 'bale' ), true ) ? (string) $old['service'] : 'telegram' );
		return array(
			'provider' => ( '' === $token || '' === $chat ) ? 'off' : $prov,
			'service'  => $service,
			'token'    => $token,
			'chat'     => $chat,
			'types'    => array_values( array_unique( $types ) ),
			'v'        => 2,
		);
	}

	/**
	 * Saved mirror settings.
	 *
	 * @return array
	 */
	public static function mirror_settings() {
		$o = get_option( self::MIRROR, array() );
		$o = is_array( $o ) ? $o : array();
		if ( ! array_key_exists( 'types', $o ) ) {
			$o['types'] = self::KINDS;
		} elseif ( empty( $o['v'] ) ) {
			// Before v2 chat_message / work also covered update cards and checklists.
			foreach ( array(
				'chat_message' => 'update_card',
				'work'         => 'checklist',
			) as $old => $new ) {
				if ( in_array( $old, (array) $o['types'], true ) ) {
					$o['types'][] = $new;
				}
			}
		}
		return self::sanitize_mirror( $o, $o );
	}

	/**
	 * Unix time of the next $hour:00 in the site time zone.
	 *
	 * @param int $hour Hour 0-23.
	 * @param int $now  Current unix time.
	 * @return int
	 */
	public static function next_run( $hour, $now ) {
		$tz = wp_timezone();
		$t  = ( new DateTimeImmutable( '@' . (int) $now ) )->setTimezone( $tz )->setTime( (int) $hour, 0, 0 );
		if ( $t->getTimestamp() <= $now ) {
			$t = $t->modify( '+1 day' );
		}
		return $t->getTimestamp();
	}

	/**
	 * Make sure the cron events exist (or are gone when switched off).
	 */
	public static function schedule() {
		$s = self::settings();
		if ( $s['summary'] && ! wp_next_scheduled( self::H_SUMMARY ) ) {
			wp_schedule_event( self::next_run( $s['summary_hour'], time() ), 'daily', self::H_SUMMARY );
		}
		if ( ! $s['summary'] ) {
			wp_clear_scheduled_hook( self::H_SUMMARY );
		}
		if ( $s['security'] && ! wp_next_scheduled( self::H_SCAN ) ) {
			wp_schedule_event( time() + 300, 'hourly', self::H_SCAN );
		}
		if ( ! $s['security'] ) {
			wp_clear_scheduled_hook( self::H_SCAN );
		}
	}

	/**
	 * Drop the schedules and set them again (after a settings change).
	 */
	public static function reschedule() {
		wp_clear_scheduled_hook( self::H_SUMMARY );
		wp_clear_scheduled_hook( self::H_SCAN );
		self::schedule();
	}

	/**
	 * Numbers behind the morning summary (last 24 hours).
	 *
	 * @param int $now Current unix time.
	 * @return array{orders:int,total:string,comments:int,low:int,out:int}
	 */
	public static function summary_data( $now ) {
		$d = array(
			'orders'   => 0,
			'total'    => '',
			'comments' => (int) get_comments(
				array(
					'status' => 'hold',
					'count'  => true,
				)
			),
			'low'      => 0,
			'out'      => 0,
		);
		if ( function_exists( 'wc_get_orders' ) ) {
			$sum    = 0.0;
			$orders = wc_get_orders(
				array(
					'limit'        => 500,
					'status'       => array( 'wc-pending', 'wc-processing', 'wc-on-hold', 'wc-completed' ),
					'date_created' => '>' . ( (int) $now - DAY_IN_SECONDS ),
				)
			);
			foreach ( $orders as $o ) {
				$sum += (float) $o->get_total();
			}
			$d['orders'] = count( $orders );
			$d['total']  = html_entity_decode( wp_strip_all_tags( wc_price( $sum ) ), ENT_QUOTES, 'UTF-8' );
			global $wpdb;
			$thr = (int) get_option( 'woocommerce_notify_low_stock_amount', 2 );
			// phpcs:disable WordPress.DB.DirectDatabaseQuery
			$d['low'] = (int) $wpdb->get_var( $wpdb->prepare( "SELECT COUNT(*) FROM {$wpdb->prefix}wc_product_meta_lookup l INNER JOIN {$wpdb->posts} p ON p.ID = l.product_id AND p.post_type = 'product' AND p.post_status = 'publish' WHERE stock_quantity IS NOT NULL AND stock_quantity > 0 AND stock_quantity <= %d", $thr ) );
			$d['out'] = (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$wpdb->prefix}wc_product_meta_lookup l INNER JOIN {$wpdb->posts} p ON p.ID = l.product_id AND p.post_type = 'product' AND p.post_status = 'publish' WHERE stock_status = 'outofstock'" );
			// phpcs:enable
		}
		return $d;
	}

	/**
	 * Title and body of the morning summary.
	 *
	 * @param array $d Data from summary_data().
	 * @return array{0:string,1:string}
	 */
	public static function summary_bi( $d ) {
		$parts = array(
			'fa' => array(),
			'en' => array(),
		);
		$add   = static function ( $m ) use ( &$parts ) {
			$parts['fa'][] = $m['fa'];
			$parts['en'][] = $m['en'];
		};
		if ( $d['orders'] > 0 ) {
			$add( WPyar_Notify::plural( '%1$d new order (%2$s)', '%1$d new orders (%2$s)', $d['orders'], $d['orders'], $d['total'] ) );
		}
		if ( $d['comments'] > 0 ) {
			$add( WPyar_Notify::plural( '%d comment waiting', '%d comments waiting', $d['comments'], $d['comments'] ) );
		}
		if ( $d['low'] + $d['out'] > 0 ) {
			$add( WPyar_Notify::plural( '%d product low on stock', '%d products low on stock', $d['low'] + $d['out'], $d['low'] + $d['out'] ) );
		}
		$quiet = WPyar_Notify::msg( 'A quiet night: nothing needs you.' );
		return array(
			WPyar_Notify::msg( 'Good morning: your site summary' ),
			array(
				'fa' => $parts['fa'] ? implode( ' · ', $parts['fa'] ) : $quiet['fa'],
				'en' => $parts['en'] ? implode( ' · ', $parts['en'] ) : $quiet['en'],
			),
		);
	}

	/**
	 * Summary text in the current locale (dashboard preview).
	 *
	 * @param array $d Numbers.
	 * @return array{0:string,1:string}
	 */
	public static function summary_text( $d ) {
		$parts = array();
		if ( $d['orders'] > 0 ) {
			/* translators: 1: order count, 2: money total */
			$parts[] = sprintf( _n( '%1$d new order (%2$s)', '%1$d new orders (%2$s)', $d['orders'], 'wpyar' ), $d['orders'], $d['total'] );
		}
		if ( $d['comments'] > 0 ) {
			/* translators: %d: comment count */
			$parts[] = sprintf( _n( '%d comment waiting', '%d comments waiting', $d['comments'], 'wpyar' ), $d['comments'] );
		}
		if ( $d['low'] + $d['out'] > 0 ) {
			/* translators: %d: product count */
			$parts[] = sprintf( _n( '%d product low on stock', '%d products low on stock', $d['low'] + $d['out'], 'wpyar' ), $d['low'] + $d['out'] );
		}
		$body = $parts ? implode( ' · ', $parts ) : __( 'A quiet night: nothing needs you.', 'wpyar' );
		return array( __( 'Good morning: your site summary', 'wpyar' ), $body );
	}

	/**
	 * Cron: record the summary once a day.
	 */
	public static function run_summary() {
		if ( ! self::settings()['summary'] ) {
			return;
		}
		$key = 'wpyar_sum_' . gmdate( 'Ymd' );
		if ( get_transient( $key ) ) {
			return;
		}
		set_transient( $key, 1, 20 * HOUR_IN_SECONDS );
		list( $title, $body ) = self::summary_bi( self::summary_data( time() ) );
		WPyar_Notify::emit( 'summary', 0, $title, $body );
	}

	/**
	 * Cron: warn when core or plugin updates are waiting (once per change of the pending set).
	 */
	public static function scan_updates() {
		if ( ! self::settings()['security'] ) {
			return;
		}
		$core   = get_site_transient( 'update_core' );
		$plug   = get_site_transient( 'update_plugins' );
		$core_n = 0;
		$core_v = array();
		foreach ( (array) ( $core->updates ?? array() ) as $u ) {
			if ( 'upgrade' === ( $u->response ?? '' ) ) {
				++$core_n;
				$core_v[] = (string) ( $u->current ?? '' );
			}
		}
		$plugins = array_keys( (array) ( $plug->response ?? array() ) );
		sort( $plugins );
		if ( 0 === $core_n && ! $plugins ) {
			delete_option( 'wpyar_updates_sig' );
			return;
		}
		$sig = md5( implode( ',', $core_v ) . '|' . implode( ',', $plugins ) );
		if ( get_option( 'wpyar_updates_sig' ) === $sig ) {
			return;
		}
		update_option( 'wpyar_updates_sig', $sig, false );
		WPyar_Notify::emit(
			'security',
			0,
			WPyar_Notify::msg( 'Updates are waiting' ),
			WPyar_Notify::msg( 'WordPress: %1$d · Plugins: %2$d', $core_n, count( $plugins ) ),
			array(
				'severity' => 'info',
				'target'   => 'security',
			)
		);
	}


	/* ------------------------------------------------------------------ chat API */

	/**
	 * Bot API URL for a provider and method.
	 *
	 * @param string $provider telegram|bale.
	 * @param string $token    Bot token.
	 * @param string $method   Bot API method.
	 * @return string
	 */
	public static function api_url( $provider, $token, $method = 'sendMessage' ) {
		$base = 'bale' === $provider ? 'https://tapi.bale.ai/bot' : 'https://api.telegram.org/bot';
		/**
		 * Filters the Bot API base (everything before the token), e.g. for a proxy or a self-hosted Bot API server.
		 *
		 * @param string $base     Base URL ending in "bot".
		 * @param string $provider telegram|bale.
		 */
		$base = (string) apply_filters( 'wpyar_mirror_api_base', $base, $provider );
		return $base . $token . '/' . $method;
	}

	/**
	 * Call one Bot API method (blocking, short timeout). The token never leaves this function in any text.
	 *
	 * @param array  $m      Settings with provider and token.
	 * @param string $method Bot API method.
	 * @param array  $params Method parameters.
	 * @return array{ok:bool,code:int,description:string,result:mixed}
	 */
	public static function api( $m, $method, $params = array() ) {
		$token = (string) ( $m['token'] ?? '' );
		$prov  = (string) ( $m['provider'] ?? 'telegram' );
		if ( '' === $token ) {
			return array(
				'ok'          => false,
				'code'        => 0,
				'description' => __( 'No bot token is saved.', 'wpyar' ),
				'result'      => null,
			);
		}
		$r    = wp_remote_post(
			self::api_url( $prov, $token, $method ),
			array(
				'timeout' => 5,
				'body'    => $params,
			)
		);
		$code = is_wp_error( $r ) ? 0 : (int) wp_remote_retrieve_response_code( $r );
		$json = is_wp_error( $r ) ? null : json_decode( (string) wp_remote_retrieve_body( $r ), true );
		$json = is_array( $json ) ? $json : array();
		$ok   = 200 === $code && ! empty( $json['ok'] );
		$desc = '';
		if ( ! $ok ) {
			if ( is_wp_error( $r ) ) {
				$desc = $r->get_error_message();
			} else {
				$desc = isset( $json['description'] ) ? (string) $json['description'] : '';
				$desc = '' !== $desc ? $desc . ' (HTTP ' . $code . ')' : 'HTTP ' . $code;
			}
			$desc = mb_substr( str_replace( $token, '***', wp_strip_all_tags( $desc ) ), 0, 200 );
		}
		return array(
			'ok'          => $ok,
			'code'        => $code,
			'description' => $desc,
			'result'      => $json['result'] ?? null,
		);
	}

	/**
	 * Send one message to the chat. Returns true when the Bot API accepted it.
	 *
	 * @param array  $m     Mirror settings.
	 * @param string $text  Message.
	 * @param array  $extra Optional Bot API fields (parse_mode, reply_markup as array).
	 * @return bool
	 */
	public static function send_chat( $m, $text, $extra = array() ) {
		if ( 'off' === $m['provider'] || '' === $m['token'] || '' === $m['chat'] ) {
			return false;
		}
		$params = array(
			'chat_id'                  => $m['chat'],
			'text'                     => mb_substr( $text, 0, 4000 ),
			'disable_web_page_preview' => 'true',
		);
		if ( ! empty( $extra['parse_mode'] ) ) {
			$params['parse_mode'] = (string) $extra['parse_mode'];
		}
		if ( ! empty( $extra['reply_markup'] ) ) {
			$params['reply_markup'] = wp_json_encode( $extra['reply_markup'] );
		}
		$r   = self::api( $m, 'sendMessage', $params );
		$mid = is_array( $r['result'] ) ? (int) ( $r['result']['message_id'] ?? 0 ) : 0;
		update_option(
			self::STATUS,
			array(
				'at'  => time(),
				'ok'  => $r['ok'],
				'msg' => $r['description'],
				'mid' => $mid,
			),
			false
		);
		if ( ! $r['ok'] ) {
			error_log( 'ZeonYar mirror failed: ' . $r['description'] ); // phpcs:ignore WordPress.PHP.DevelopmentFunctions.error_log_error_log
		}
		return $r['ok'];
	}

	/**
	 * Legacy cron job (queued by older versions): deliver one text.
	 *
	 * @param string $text  Message.
	 * @param string $nonce Unused.
	 */
	public static function deliver( $text, $nonce = '' ) {
		unset( $nonce );
		self::send_chat( self::mirror_settings(), (string) $text );
	}

	/**
	 * Last delivery result.
	 *
	 * @return array{at:int,ok:bool,msg:string,mid:int}
	 */
	public static function status() {
		$o = get_option( self::STATUS, array() );
		$o = is_array( $o ) ? $o : array();
		return array(
			'at'  => (int) ( $o['at'] ?? 0 ),
			'ok'  => ! empty( $o['ok'] ),
			'msg' => (string) ( $o['msg'] ?? '' ),
			'mid' => (int) ( $o['mid'] ?? 0 ),
		);
	}

	/**
	 * Result of the last getMe call.
	 *
	 * @return array{ok:bool,username:string,name:string,msg:string,at:int}
	 */
	public static function bot() {
		$o = get_option( self::BOT, array() );
		$o = is_array( $o ) ? $o : array();
		return array(
			'ok'       => ! empty( $o['ok'] ),
			'username' => (string) ( $o['username'] ?? '' ),
			'name'     => (string) ( $o['name'] ?? '' ),
			'msg'      => (string) ( $o['msg'] ?? '' ),
			'at'       => (int) ( $o['at'] ?? 0 ),
		);
	}

	/**
	 * Ask the Bot API who the token belongs to and remember the answer.
	 *
	 * @param array $m Settings with provider/service and token.
	 * @return array Same shape as bot().
	 */
	public static function refresh_bot( $m ) {
		if ( '' === (string) ( $m['token'] ?? '' ) ) {
			delete_option( self::BOT );
			return self::bot();
		}
		$prov = in_array( $m['provider'] ?? '', array( 'telegram', 'bale' ), true ) ? $m['provider'] : ( $m['service'] ?? 'telegram' );
		$r    = self::api(
			array(
				'provider' => $prov,
				'token'    => $m['token'],
			),
			'getMe'
		);
		$res  = is_array( $r['result'] ) ? $r['result'] : array();
		update_option(
			self::BOT,
			array(
				'ok'       => $r['ok'],
				'username' => $r['ok'] ? sanitize_text_field( (string) ( $res['username'] ?? '' ) ) : '',
				'name'     => $r['ok'] ? sanitize_text_field( (string) ( $res['first_name'] ?? '' ) ) : '',
				'msg'      => $r['description'],
				'at'       => time(),
			),
			false
		);
		return self::bot();
	}

	/* ------------------------------------------------------------------ message building */

	/**
	 * Which switch an event belongs to.
	 *
	 * @param array $event Event row.
	 * @return string One of KINDS (or the raw type).
	 */
	public static function kind_of( $event ) {
		$type = (string) ( $event['type'] ?? '' );
		if ( 'chat_message' === $type ) {
			global $wpdb;
			$table = WPyar_DB::table( 'chat' );
			$ct    = $wpdb->get_var( $wpdb->prepare( "SELECT type FROM {$table} WHERE id = %d", (int) ( $event['object_id'] ?? 0 ) ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
			return 'update' === $ct ? 'update_card' : 'chat_message';
		}
		if ( 'work' === $type && 0 === strpos( (string) ( $event['target'] ?? '' ), 'work:checklist' ) ) {
			return 'checklist';
		}
		return $type;
	}

	/**
	 * Title and body of an event in the site language.
	 *
	 * @param array $event Event row.
	 * @return array{0:string,1:string}
	 */
	public static function event_text( $event ) {
		$title = (string) ( $event['title'] ?? '' );
		$body  = (string) ( $event['body'] ?? '' );
		$data  = ! empty( $event['data'] ) ? json_decode( (string) $event['data'], true ) : null;
		$loc   = 0 === strpos( get_locale(), 'fa' ) ? 'fa' : 'en';
		if ( is_array( $data ) && ! empty( $data['i18n'][ $loc ]['title'] ) ) {
			$title = (string) $data['i18n'][ $loc ]['title'];
			$body  = (string) ( $data['i18n'][ $loc ]['body'] ?? '' );
		}
		return array( $title, $body );
	}

	/**
	 * Escape text for Telegram HTML.
	 *
	 * @param string $s Plain text.
	 * @return string
	 */
	private static function h( $s ) {
		return htmlspecialchars( (string) $s, ENT_NOQUOTES | ENT_SUBSTITUTE, 'UTF-8' );
	}

	/**
	 * Plain lines of an order: amount, items, customer.
	 *
	 * @param int $id Order id.
	 * @return array{lines:string[],url:string}|null
	 */
	private static function order_lines( $id ) {
		if ( ! function_exists( 'wc_get_order' ) || $id < 1 ) {
			return null;
		}
		$o = wc_get_order( $id );
		if ( ! $o || ! is_callable( array( $o, 'get_billing_first_name' ) ) ) {
			return null;
		}
		$lines   = array();
		$lines[] = '💰 ' . html_entity_decode( wp_strip_all_tags( $o->get_formatted_order_total() ), ENT_QUOTES, 'UTF-8' );
		$items   = array();
		foreach ( $o->get_items() as $it ) {
			$items[] = (int) $it->get_quantity() . '× ' . wp_strip_all_tags( $it->get_name() );
		}
		if ( $items ) {
			$shown = array_slice( $items, 0, 6 );
			$more  = count( $items ) - count( $shown );
			$line  = '📦 ' . implode( ', ', $shown );
			if ( $more > 0 ) {
				/* translators: %d: number of items not listed */
				$line .= ' ' . sprintf( WPyar_Notify::t( '+%d more' ), $more );
			}
			$lines[] = $line;
		}
		$name = trim( $o->get_billing_first_name() . ' ' . $o->get_billing_last_name() );
		if ( '' === $name ) {
			$name = (string) $o->get_billing_company();
		}
		$who = array_filter( array( $name, (string) $o->get_billing_city() ) );
		if ( $who ) {
			$lines[] = '👤 ' . implode( ' · ', $who );
		}
		$url = method_exists( $o, 'get_edit_order_url' ) ? (string) $o->get_edit_order_url() : admin_url( 'post.php?post=' . $id . '&action=edit' );
		return array(
			'lines' => $lines,
			'url'   => $url,
		);
	}

	/**
	 * Admin link and button label for an event, when one fits.
	 *
	 * @param array  $event Event row.
	 * @param string $kind  Kind of the event.
	 * @return array{0:string,1:string} Label and URL, or two empty strings.
	 */
	private static function event_link( $event, $kind ) {
		$id = (int) ( $event['object_id'] ?? 0 );
		switch ( $kind ) {
			case 'order':
				return array( WPyar_Notify::t( 'Open order' ), admin_url( 'post.php?post=' . $id . '&action=edit' ) );
			case 'comment':
				return array( WPyar_Notify::t( 'Open comment' ), admin_url( 'comment.php?action=editcomment&c=' . $id ) );
			case 'low_stock':
				return array( WPyar_Notify::t( 'Open product' ), admin_url( 'post.php?post=' . $id . '&action=edit' ) );
			case 'expiry':
				$d = ! empty( $event['data'] ) ? json_decode( (string) $event['data'], true ) : null;
				return is_array( $d ) && ! empty( $d['link'] ) ? array( WPyar_Notify::t( 'Renew' ), (string) $d['link'] ) : array( '', '' );
			default:
				return array( '', '' );
		}
	}

	/**
	 * Build the chat message of an event.
	 *
	 * @param array  $event    Event row.
	 * @param string $provider telegram|bale (Bale gets plain text).
	 * @return array{text:string,extra:array}
	 */
	public static function build_message( $event, $provider = 'telegram' ) {
		$html                 = 'bale' !== $provider;
		$kind                 = self::kind_of( $event );
		list( $title, $body ) = self::event_text( $event );
		$site                 = wp_specialchars_decode( get_bloginfo( 'name' ), ENT_QUOTES );
		$label                = '';
		$url                  = '';
		$rows                 = array();
		if ( 'order' === $kind ) {
			$o = self::order_lines( (int) ( $event['object_id'] ?? 0 ) );
			if ( $o ) {
				$rows  = $o['lines'];
				$url   = $o['url'];
				$label = WPyar_Notify::t( 'Open order' );
			}
		}
		if ( ! $rows && '' !== $body ) {
			$rows[] = mb_substr( $body, 0, 1500 );
		}
		if ( '' === $url ) {
			list( $label, $url ) = self::event_link( $event, $kind );
		}
		$title = mb_substr( $title, 0, 300 );
		if ( $html ) {
			$text = '<b>' . self::h( $title ) . '</b>';
			foreach ( $rows as $r ) {
				$text .= "\n" . self::h( $r );
			}
			$text .= "\n<i>" . self::h( $site ) . '</i>';
		} else {
			$text = $title . "\n" . implode( "\n", $rows ) . "\n" . $site;
		}
		$extra = array();
		if ( $html ) {
			$extra['parse_mode'] = 'HTML';
		}
		if ( '' !== $url && '' !== $label && 0 === strpos( $url, 'http' ) ) {
			$extra['reply_markup'] = array(
				'inline_keyboard' => array(
					array(
						array(
							'text' => $label,
							'url'  => $url,
						),
					),
				),
			);
		}
		return array(
			'text'  => $text,
			'extra' => $extra,
		);
	}

	/* ------------------------------------------------------------------ delivery */

	/**
	 * Hook: queue a recorded event for the chat when its switch is on. Sent at the end of the request.
	 *
	 * @param array|null $event Event row.
	 */
	public static function mirror( $event ) {
		if ( ! is_array( $event ) ) {
			return;
		}
		$m = self::mirror_settings();
		if ( 'off' === $m['provider'] || ! in_array( self::kind_of( $event ), $m['types'], true ) ) {
			return;
		}
		$id = (int) ( $event['id'] ?? 0 );
		if ( $id > 0 && isset( self::$queue[ $id ] ) ) {
			return;
		}
		self::$queue[ $id > 0 ? $id : 'n' . count( self::$queue ) ] = $event;
		if ( ! has_action( 'shutdown', array( __CLASS__, 'on_shutdown' ) ) ) {
			add_action( 'shutdown', array( __CLASS__, 'on_shutdown' ), 100 );
		}
	}

	/**
	 * Shutdown: let the visitor go first, then talk to the chat service.
	 */
	public static function on_shutdown() {
		if ( ! self::$queue ) {
			return;
		}
		ignore_user_abort( true );
		if ( function_exists( 'fastcgi_finish_request' ) ) {
			fastcgi_finish_request();
		} elseif ( function_exists( 'litespeed_finish_request' ) ) {
			litespeed_finish_request();
		}
		self::flush();
	}

	/**
	 * Send every queued event now (blocking). Each event id is sent once.
	 *
	 * @return int Number of messages the chat service accepted.
	 */
	public static function flush() {
		$queue       = self::$queue;
		self::$queue = array();
		$sent        = 0;
		$m           = self::mirror_settings();
		if ( 'off' === $m['provider'] ) {
			return 0;
		}
		$done = get_option( self::SENT, array() );
		$done = is_array( $done ) ? $done : array();
		foreach ( $queue as $id => $event ) {
			$id = (int) ( $event['id'] ?? 0 );
			if ( $id > 0 ) {
				if ( in_array( $id, $done, true ) ) {
					continue;
				}
				$done[] = $id;
				update_option( self::SENT, array_slice( $done, -200 ), false );
			}
			try {
				$msg = self::build_message( $event, $m['provider'] );
			} catch ( \Throwable $e ) {
				continue; // A broken message must never take the request down.
			}
			if ( self::send_chat( $m, $msg['text'], $msg['extra'] ) ) {
				++$sent;
			}
		}
		return $sent;
	}

	/**
	 * Send the test message. Returns the Bot API outcome as text for the screen.
	 *
	 * @return array{ok:bool,message:string}
	 */
	public static function run_test() {
		$m = self::mirror_settings();
		if ( 'off' === $m['provider'] ) {
			return array(
				'ok'      => false,
				'message' => WPyar_Notify::t( 'Switch the service on and save the token and chat id first.' ),
			);
		}
		$ok = self::send_chat(
			$m,
			'<b>' . self::h( WPyar_Notify::t( 'ZeonYar test message' ) ) . "</b>\n" . self::h( WPyar_Notify::t( 'Your alerts will arrive here.' ) ) . "\n<i>" . self::h( wp_specialchars_decode( get_bloginfo( 'name' ), ENT_QUOTES ) ) . '</i>',
			array(
				'parse_mode'   => 'bale' === $m['provider'] ? '' : 'HTML',
				'reply_markup' => array(
					'inline_keyboard' => array(
						array(
							array(
								'text' => __( 'Open ZeonYar', 'wpyar' ),
								'url'  => admin_url( 'admin.php?page=wpyar' ),
							),
						),
					),
				),
			)
		);
		$st = self::status();
		return array(
			'ok'      => $ok,
			'message' => $ok ? __( 'Test message sent.', 'wpyar' ) : sprintf(
				/* translators: %s: error from the chat service */
				__( 'The test message could not be sent: %s', 'wpyar' ),
				$st['msg']
			),
		);
	}

	/* ------------------------------------------------------------------ admin actions */

	/**
	 * Save rules and mirror (administrators only).
	 */
	public static function handle_save() {
		check_admin_referer( 'wpyar_alerts' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$raw = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification
		update_option(
			self::OPT,
			self::sanitize(
				array(
					'summary'      => ! empty( $raw['summary'] ),
					'summary_hour' => isset( $raw['summary_hour'] ) ? $raw['summary_hour'] : 8,
					'security'     => ! empty( $raw['security'] ),
				)
			),
			false
		);
		$new = self::sanitize_mirror(
			array(
				'provider'    => isset( $raw['provider'] ) ? $raw['provider'] : 'off',
				'token'       => isset( $raw['token'] ) ? $raw['token'] : '',
				'clear_token' => ! empty( $raw['clear_token'] ),
				'chat'        => isset( $raw['chat'] ) ? $raw['chat'] : '',
				'types'       => isset( $raw['types'] ) && is_array( $raw['types'] ) ? $raw['types'] : array(),
			),
			self::mirror_settings()
		);
		update_option( self::MIRROR, $new, false );
		self::reschedule();
		if ( '' !== $new['token'] ) {
			self::refresh_bot( $new );
		} else {
			delete_option( self::BOT );
		}
		$tok = isset( $raw['token'] ) ? trim( (string) $raw['token'] ) : '';
		wp_safe_redirect(
			add_query_arg(
				array(
					'tab'      => 'alerts',
					'saved'    => 1,
					'badtoken' => ( '' !== $tok && ! preg_match( '/^[A-Za-z0-9:_-]{10,120}$/', $tok ) ) ? 1 : 0,
				),
				admin_url( 'admin.php?page=wpyar' )
			)
		);
		exit;
	}

	/**
	 * Send a test line to the chat (no-JS fallback; administrators only).
	 */
	public static function handle_test() {
		check_admin_referer( 'wpyar_mirror_test' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$r = self::run_test();
		wp_safe_redirect(
			add_query_arg(
				array(
					'tab'    => 'alerts',
					'tested' => $r['ok'] ? 1 : 0,
				),
				admin_url( 'admin.php?page=wpyar' )
			)
		);
		exit;
	}

	/**
	 * AJAX: send the test message.
	 */
	public static function ajax_test() {
		check_ajax_referer( 'wpyar_mirror', 'nonce' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_send_json_error( array( 'message' => __( 'Not allowed.', 'wpyar' ) ), 403 );
		}
		$r = self::run_test();
		wp_send_json( $r );
	}

	/**
	 * AJAX: find the chat id from the messages people sent to the bot.
	 */
	public static function ajax_detect() {
		check_ajax_referer( 'wpyar_mirror', 'nonce' );
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_send_json_error( array( 'message' => __( 'Not allowed.', 'wpyar' ) ), 403 );
		}
		$saved = self::mirror_settings();
		$tok   = isset( $_POST['token'] ) ? trim( (string) wp_unslash( $_POST['token'] ) ) : ''; // phpcs:ignore WordPress.Security.ValidatedSanitizedInput
		if ( ! preg_match( '/^[A-Za-z0-9:_-]{10,120}$/', $tok ) ) {
			$tok = $saved['token'];
		}
		$prov = isset( $_POST['provider'] ) ? sanitize_key( wp_unslash( $_POST['provider'] ) ) : '';
		if ( ! in_array( $prov, array( 'telegram', 'bale' ), true ) ) {
			$prov = $saved['service'];
		}
		$m = array(
			'provider' => $prov,
			'token'    => $tok,
		);
		if ( '' === $tok ) {
			wp_send_json(
				array(
					'ok'      => false,
					'message' => __( 'Paste the bot token first.', 'wpyar' ),
				)
			);
		}
		$me   = self::api( $m, 'getMe' );
		$user = ( $me['ok'] && is_array( $me['result'] ) ) ? (string) ( $me['result']['username'] ?? '' ) : '';
		if ( ! $me['ok'] ) {
			wp_send_json(
				array(
					'ok'      => false,
					'message' => $me['description'],
				)
			);
		}
		$r = self::api( $m, 'getUpdates', array( 'limit' => 100 ) );
		if ( ! $r['ok'] ) {
			wp_send_json(
				array(
					'ok'      => false,
					'message' => $r['description'],
				)
			);
		}
		$chats = array();
		foreach ( array_reverse( (array) $r['result'] ) as $u ) {
			foreach ( array( 'message', 'edited_message', 'channel_post', 'my_chat_member' ) as $k ) {
				if ( empty( $u[ $k ]['chat']['id'] ) ) {
					continue;
				}
				$c  = $u[ $k ]['chat'];
				$id = (string) $c['id'];
				if ( isset( $chats[ $id ] ) ) {
					continue;
				}
				$title = isset( $c['title'] ) ? (string) $c['title'] : trim( ( $c['first_name'] ?? '' ) . ' ' . ( $c['last_name'] ?? '' ) );
				if ( '' === $title && ! empty( $c['username'] ) ) {
					$title = '@' . $c['username'];
				}
				$chats[ $id ] = array(
					'id'    => $id,
					'title' => sanitize_text_field( $title ),
				);
			}
		}
		$chats = array_values( $chats );
		if ( ! $chats ) {
			wp_send_json(
				array(
					'ok'      => false,
					'message' => sprintf(
						/* translators: %s: bot username */
						__( 'No messages yet. Open the bot (@%s), send it /start, then press Detect again.', 'wpyar' ),
						$user
					),
					'bot'     => $user,
				)
			);
		}
		wp_send_json(
			array(
				'ok'    => true,
				'chat'  => $chats[0]['id'],
				'title' => $chats[0]['title'],
				'chats' => $chats,
				'bot'   => $user,
			)
		);
	}

	/**
	 * Load the tab's script and styles (global: the admin swaps pages without reloading).
	 */
	public static function enqueue() {
		wp_enqueue_style( 'wpyar-alerts', WPYAR_URL . 'assets/alerts.css', array( 'wpyar-admin' ), WPyar_Admin::asset_ver( 'alerts.css' ) );
		wp_enqueue_script( 'wpyar-alerts', WPYAR_URL . 'assets/alerts.js', array( 'wpyar-admin' ), WPyar_Admin::asset_ver( 'alerts.js' ), true );
		wp_localize_script(
			'wpyar-alerts',
			'wpyarTg',
			array(
				'ajax'    => admin_url( 'admin-ajax.php' ),
				'nonce'   => wp_create_nonce( 'wpyar_mirror' ),
				'working' => __( 'Working…', 'wpyar' ),
				'found'   => __( 'Chat found', 'wpyar' ),
				'failed'  => __( 'Could not reach the service.', 'wpyar' ),
				'show'    => __( 'Show token', 'wpyar' ),
				'hide'    => __( 'Hide token', 'wpyar' ),
			)
		);
	}

	/* ------------------------------------------------------------------ admin tab */

	/**
	 * Admin tab (the token is never printed back).
	 */
	public static function tab() {
		$s = self::settings();
		$m = self::mirror_settings();
		$b = self::bot();
		if ( isset( $_GET['saved'] ) ) { // phpcs:ignore WordPress.Security.NonceVerification
			echo '<div class="wpyar-flash" role="status" data-kind="success">' . esc_html__( 'Saved.', 'wpyar' ) . '</div>';
		}
		if ( isset( $_GET['tested'] ) ) { // phpcs:ignore WordPress.Security.NonceVerification
			$ok = '1' === sanitize_text_field( wp_unslash( $_GET['tested'] ) ); // phpcs:ignore WordPress.Security.NonceVerification
			echo '<div class="wpyar-flash" role="status" data-kind="' . ( $ok ? 'success' : 'error' ) . '">' . esc_html( $ok ? __( 'Test message sent.', 'wpyar' ) : __( 'The test message could not be sent. Check the token and chat id.', 'wpyar' ) ) . '</div>';
		}
		if ( ! empty( $_GET['badtoken'] ) ) { // phpcs:ignore WordPress.Security.NonceVerification
			echo '<div class="wpyar-flash" role="alert" data-kind="error">' . esc_html__( 'The new bot token is not valid, so the previous token was kept.', 'wpyar' ) . '</div>';
		}
		$st = self::status();
		if ( $st['at'] && ! $st['ok'] ) {
			echo '<div class="wpyar-notice">' . WPyar_UI::icon( 'alert' ) . '<span>' . esc_html( // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
				sprintf(
					/* translators: 1: date and time, 2: error text */
					__( 'The last chat message failed (%1$s): %2$s', 'wpyar' ),
					wp_date( 'Y-m-d H:i', $st['at'] ),
					$st['msg']
				)
			) . '</span></div>';
		}
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" class="wpyar-stack" data-wpyar-form data-wpyar-track>';
		wp_nonce_field( 'wpyar_alerts' );
		echo '<input type="hidden" name="action" value="wpyar_alerts">';

		echo '<section class="wpyar-card">' . WPyar_UI::card_head( __( 'Smart alerts', 'wpyar' ), 'bell' ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo WPyar_UI::toggle( 'summary', __( 'Morning summary', 'wpyar' ), '', ! empty( $s['summary'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<div class="wpyar-field wpyar-sub"><span class="wpyar-field-text"><b>' . esc_html__( 'Send it at (hour, site time)', 'wpyar' ) . '</b></span><input type="number" min="0" max="23" name="summary_hour" aria-label="' . esc_attr__( 'Send it at (hour, site time)', 'wpyar' ) . '" value="' . (int) $s['summary_hour'] . '"></div>';
		echo WPyar_UI::toggle( 'security', __( 'Security alerts (the rules are on the Notifications tab)', 'wpyar' ), '', ! empty( $s['security'] ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '</section>';

		$cur = 'off' !== $m['provider'] ? $m['provider'] : ( '' !== $m['token'] ? $m['service'] : 'off' );
		echo '<section class="wpyar-card wpyar-tg" data-provider="' . esc_attr( $cur ) . '">' . WPyar_UI::card_head( __( 'Telegram or Bale copy', 'wpyar' ), 'send', __( 'Optional. Every alert is also sent to your chat. The token stays on this site and is never sent to the app.', 'wpyar' ) ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.

		echo '<div class="wpyar-seg" role="radiogroup" aria-label="' . esc_attr__( 'Service', 'wpyar' ) . '">';
		foreach ( array(
			'off'      => __( 'Off', 'wpyar' ),
			'telegram' => 'Telegram',
			'bale'     => 'Bale',
		) as $k => $label ) {
			echo '<label class="wpyar-seg-opt"><input type="radio" name="provider" value="' . esc_attr( $k ) . '"' . checked( $cur, $k, false ) . '><span>' . esc_html( $label ) . '</span></label>';
		}
		echo '</div>';

		echo '<div class="wpyar-tg-body">';
		echo '<details class="wpyar-guide"><summary>' . WPyar_UI::icon( 'info' ) . esc_html__( 'How to connect (2 minutes)', 'wpyar' ) . '</summary><ol>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		echo '<li>' . esc_html__( 'In Telegram (or Bale) open @BotFather (or @botfather) and create a bot. Copy the token it gives you.', 'wpyar' ) . '</li>';
		echo '<li>' . esc_html__( 'Paste the token below and save. You will see "Connected as" with your bot name.', 'wpyar' ) . '</li>';
		echo '<li>' . esc_html__( 'Open your bot and send it /start (or add it to a group and write there).', 'wpyar' ) . '</li>';
		echo '<li>' . esc_html__( 'Press "Detect chat id". Then save and press "Send a test message".', 'wpyar' ) . '</li>';
		echo '</ol></details>';

		$ph = '' !== $m['token'] ? __( 'A token is saved. Leave empty to keep it.', 'wpyar' ) : __( 'Bot token', 'wpyar' );
		echo '<div class="wpyar-field"><label class="wpyar-field-text" for="wpyar-token"><b>' . esc_html__( 'Bot token', 'wpyar' ) . '</b></label><span class="wpyar-ctl"><span class="wpyar-tg-row"><input type="password" id="wpyar-token" name="token" autocomplete="off" dir="ltr" class="regular-text" value="" placeholder="' . esc_attr( $ph ) . '"><button type="button" class="wpyar-btn is-ghost" data-wpyar-eye aria-pressed="false">' . esc_html__( 'Show token', 'wpyar' ) . '</button></span>';
		if ( '' !== $m['token'] ) {
			if ( $b['ok'] && '' !== $b['username'] ) {
				echo '<span class="wpyar-badge is-ok" data-wpyar-bot>' . esc_html( sprintf( /* translators: %s: bot username */ __( 'Connected as @%s', 'wpyar' ), $b['username'] ) ) . '</span>';
			} elseif ( $b['at'] ) {
				echo '<span class="wpyar-badge is-crit" data-wpyar-bot>' . esc_html( sprintf( /* translators: %s: error from the chat service */ __( 'Not connected: %s', 'wpyar' ), $b['msg'] ) ) . '</span>';
			}
			echo '<label class="wpyar-inline-switch"><input type="checkbox" name="clear_token" value="1"><span>' . esc_html__( 'Remove the saved token', 'wpyar' ) . '</span></label>';
		}
		echo '</span></div>';

		echo '<div class="wpyar-field"><label class="wpyar-field-text" for="wpyar-chat"><b>' . esc_html__( 'Chat id', 'wpyar' ) . '</b></label><span class="wpyar-ctl"><span class="wpyar-tg-row"><input name="chat" id="wpyar-chat" class="regular-text" dir="ltr" value="' . esc_attr( $m['chat'] ) . '"><button type="button" class="wpyar-btn is-secondary" data-wpyar-detect>' . esc_html__( 'Detect chat id', 'wpyar' ) . '</button></span><span class="wpyar-tg-chips" data-wpyar-chips></span><span class="wpyar-tg-msg" data-wpyar-detect-msg role="status" aria-live="polite"></span></span></div>';

		$names = array(
			'order'        => __( 'Orders', 'wpyar' ),
			'chat_message' => __( 'Chat messages', 'wpyar' ),
			'update_card'  => __( 'Update cards', 'wpyar' ),
			'form'         => __( 'Form messages', 'wpyar' ),
			'security'     => __( 'Security alerts', 'wpyar' ),
			'checklist'    => __( 'Checklist', 'wpyar' ),
			'expiry'       => __( 'Expiry reminders', 'wpyar' ),
			'summary'      => __( 'Daily summary', 'wpyar' ),
			'comment'      => __( 'Comments', 'wpyar' ),
			'low_stock'    => __( 'Low stock', 'wpyar' ),
			'reminder'     => __( 'Your own reminders', 'wpyar' ),
			'work'         => __( 'Project updates', 'wpyar' ),
		);
		echo '<p class="wpyar-tg-h">' . esc_html__( 'What to send', 'wpyar' ) . '</p><div class="wpyar-pills">';
		foreach ( array( 'order', 'chat_message', 'update_card', 'form', 'security', 'checklist', 'expiry', 'summary' ) as $t ) {
			echo WPyar_UI::pill( 'types[]', $names[ $t ], in_array( $t, $m['types'], true ), $t ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '</div><details class="wpyar-more"><summary>' . esc_html__( 'More events', 'wpyar' ) . '</summary><div class="wpyar-pills">';
		foreach ( array( 'comment', 'low_stock', 'reminder', 'work' ) as $t ) {
			echo WPyar_UI::pill( 'types[]', $names[ $t ], in_array( $t, $m['types'], true ), $t ); // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		}
		echo '</div></details>';

		if ( 'off' !== $m['provider'] ) {
			echo '<div class="wpyar-tg-test"><button type="button" class="wpyar-btn is-secondary" data-wpyar-test>' . WPyar_UI::icon( 'send' ) . esc_html__( 'Send a test message', 'wpyar' ) . '</button><span class="wpyar-tg-msg" data-wpyar-test-msg role="status" aria-live="polite"></span></div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
		} else {
			echo '<p class="wpyar-tg-msg">' . esc_html__( 'Save the token and chat id, then you can send a test message.', 'wpyar' ) . '</p>';
		}
		echo '</div></section>';
		WPyar_Admin::savebar();
		echo '</form>';
	}
}
