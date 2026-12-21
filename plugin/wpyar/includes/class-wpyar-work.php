<?php
/**
 * Project feature: checklists, done-work timeline and invoices.
 *
 * The site owner manages everything in WP admin (tab "Project"); the app reads it
 * through read-only REST routes. Drafts are never visible to the app.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Work data layer, REST routes, admin AJAX and events.
 */
class WPyar_Work {

	const DB_VERSION = '1';
	const OPT_DB     = 'wpyar_work_db_version';
	const OPT_REV    = 'wpyar_work_rev';
	const OPT_TICKS  = 'wpyar_work_ticks';
	const DEBOUNCE   = 60;
	const STATUSES   = array( 'draft', 'sent', 'paid', 'cancelled' );

	/**
	 * Hooks.
	 */
	public static function init() {
		self::maybe_upgrade();
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
		add_filter( 'rest_pre_serve_request', array( __CLASS__, 'serve_304' ), 10, 3 );
		add_action( 'wp_ajax_wpyar_work', array( __CLASS__, 'ajax' ) );
		add_action( 'wp_ajax_wpyar_work_print', array( __CLASS__, 'ajax_print' ) );
		add_action( 'wpyar_work_flush', array( __CLASS__, 'flush_ticks' ) );
		add_action( 'admin_post_wpyar_work_notify', array( __CLASS__, 'save_notify' ) );
	}

	/* ---------------------------------------------------------------- DB */

	/**
	 * Table name.
	 *
	 * @param string $name checklists|checklist_items|invoices.
	 * @return string
	 */
	public static function table( $name ) {
		return WPyar_DB::table( $name );
	}

	/**
	 * Create or upgrade the work tables (own version option).
	 */
	public static function maybe_upgrade() {
		if ( get_option( self::OPT_DB ) === self::DB_VERSION ) {
			return;
		}
		global $wpdb;
		require_once ABSPATH . 'wp-admin/includes/upgrade.php';
		$cs = $wpdb->get_charset_collate();
		$l  = self::table( 'checklists' );
		$i  = self::table( 'checklist_items' );
		$v  = self::table( 'invoices' );
		dbDelta(
			"CREATE TABLE {$l} (
  id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  title varchar(200) NOT NULL DEFAULT '',
  position int(11) NOT NULL DEFAULT 0,
  created_at datetime NOT NULL,
  updated_at datetime NOT NULL,
  PRIMARY KEY  (id)
) {$cs};"
		);
		dbDelta(
			"CREATE TABLE {$i} (
  id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  checklist_id bigint(20) unsigned NOT NULL DEFAULT 0,
  title varchar(300) NOT NULL DEFAULT '',
  note text NULL,
  position int(11) NOT NULL DEFAULT 0,
  done tinyint(1) NOT NULL DEFAULT 0,
  done_at datetime NULL,
  updated_at datetime NOT NULL,
  PRIMARY KEY  (id),
  KEY checklist_id (checklist_id),
  KEY done_at (done_at)
) {$cs};"
		);
		dbDelta(
			"CREATE TABLE {$v} (
  id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  number varchar(40) NOT NULL DEFAULT '',
  title varchar(200) NOT NULL DEFAULT '',
  status varchar(12) NOT NULL DEFAULT 'draft',
  currency varchar(8) NOT NULL DEFAULT '',
  items longtext NULL,
  discount decimal(16,2) NOT NULL DEFAULT 0,
  tax_percent decimal(5,2) NOT NULL DEFAULT 0,
  total decimal(16,2) NOT NULL DEFAULT 0,
  issued_at date NULL,
  due_at date NULL,
  note text NULL,
  created_at datetime NOT NULL,
  updated_at datetime NOT NULL,
  sent_at datetime NULL,
  paid_at datetime NULL,
  PRIMARY KEY  (id),
  UNIQUE KEY number (number),
  KEY status (status)
) {$cs};"
		);
		update_option( self::OPT_DB, self::DB_VERSION );
	}

	/* ------------------------------------------------------------ helpers */

	/**
	 * UTC MySQL datetime to ISO 8601 (Z), or null.
	 *
	 * @param string|null $mysql Datetime.
	 * @return string|null
	 */
	public static function iso( $mysql ) {
		if ( empty( $mysql ) || '0000-00-00 00:00:00' === $mysql ) {
			return null;
		}
		$t = strtotime( $mysql . ' UTC' );
		return $t ? gmdate( 'Y-m-d\TH:i:s\Z', $t ) : null;
	}

	/**
	 * Date column to Y-m-d or null.
	 *
	 * @param string|null $d Date.
	 * @return string|null
	 */
	private static function day( $d ) {
		return ( empty( $d ) || '0000-00-00' === $d ) ? null : substr( (string) $d, 0, 10 );
	}

	/**
	 * Current revision (bumps on every change; drives cheap polling and ETags).
	 *
	 * @return array{n:int,at:string}
	 */
	public static function rev() {
		$r = get_option( self::OPT_REV, array() );
		if ( ! is_array( $r ) || ! isset( $r['n'] ) ) {
			$r = array(
				'n'  => 0,
				'at' => gmdate( 'Y-m-d H:i:s' ),
			);
		}
		return $r;
	}

	/**
	 * Mark the data as changed.
	 */
	public static function touch() {
		$r = self::rev();
		update_option(
			self::OPT_REV,
			array(
				'n'  => (int) $r['n'] + 1,
				'at' => gmdate( 'Y-m-d H:i:s' ),
			),
			false
		);
	}

	/**
	 * Default currency (WooCommerce when active, else filterable).
	 *
	 * @return string
	 */
	public static function default_currency() {
		$c = function_exists( 'get_woocommerce_currency' ) ? (string) get_woocommerce_currency() : 'IRT';
		return self::clean_currency( apply_filters( 'wpyar_work_default_currency', $c ) );
	}

	/**
	 * Currency code: 3 to 5 upper-case letters, fallback default.
	 *
	 * @param string $c Raw.
	 * @return string
	 */
	public static function clean_currency( $c ) {
		$c = strtoupper( preg_replace( '/[^A-Za-z]/', '', (string) $c ) );
		return ( strlen( $c ) >= 3 && strlen( $c ) <= 5 ) ? $c : 'USD';
	}

	/**
	 * Invoice totals.
	 *
	 * @param array        $items       Clean items (qty, price).
	 * @param float|string $discount    Flat discount.
	 * @param float|string $tax_percent Tax percent.
	 * @return array subtotal, discount, tax, total.
	 */
	public static function compute( $items, $discount, $tax_percent ) {
		$sub = 0.0;
		foreach ( $items as $it ) {
			$sub += round( (float) $it['qty'] * (float) $it['price'], 2 );
		}
		$disc = min( max( 0.0, (float) $discount ), $sub );
		$base = $sub - $disc;
		$tax  = round( $base * max( 0.0, (float) $tax_percent ) / 100, 2 );
		return array(
			'subtotal' => round( $sub, 2 ),
			'discount' => round( $disc, 2 ),
			'tax'      => $tax,
			'total'    => round( $base + $tax, 2 ),
		);
	}

	/**
	 * Clean a list of invoice lines.
	 *
	 * @param mixed $raw Array or JSON string.
	 * @return array
	 */
	public static function clean_items( $raw ) {
		if ( is_string( $raw ) ) {
			$raw = json_decode( $raw, true );
		}
		$out = array();
		if ( ! is_array( $raw ) ) {
			return $out;
		}
		foreach ( array_slice( $raw, 0, 100 ) as $it ) {
			if ( ! is_array( $it ) ) {
				continue;
			}
			$desc = isset( $it['desc'] ) ? mb_substr( trim( sanitize_text_field( (string) $it['desc'] ) ), 0, 200 ) : '';
			$qty  = isset( $it['qty'] ) ? min( 1000000.0, max( 0.0, (float) $it['qty'] ) ) : 1.0;
			$pr   = isset( $it['price'] ) ? min( 1000000000000.0, max( 0.0, (float) $it['price'] ) ) : 0.0;
			if ( '' === $desc ) {
				continue;
			}
			$out[] = array(
				'desc'  => $desc,
				'qty'   => round( $qty, 3 ),
				'price' => round( $pr, 2 ),
			);
		}
		return $out;
	}

	/* -------------------------------------------------------- checklists */

	/**
	 * Every list with its items (admin shape; includes positions).
	 *
	 * @return array
	 */
	public static function lists() {
		global $wpdb;
		$l    = self::table( 'checklists' );
		$i    = self::table( 'checklist_items' );
		$rows = $wpdb->get_results( "SELECT * FROM {$l} ORDER BY position ASC, id ASC", ARRAY_A ); // phpcs:ignore WordPress.DB
		$its  = $wpdb->get_results( "SELECT * FROM {$i} ORDER BY position ASC, id ASC", ARRAY_A ); // phpcs:ignore WordPress.DB
		$by   = array();
		foreach ( (array) $its as $it ) {
			$by[ (int) $it['checklist_id'] ][] = array(
				'id'       => (int) $it['id'],
				'title'    => (string) $it['title'],
				'note'     => (string) $it['note'],
				'position' => (int) $it['position'],
				'done'     => (bool) $it['done'],
				'done_at'  => $it['done'] ? self::iso( $it['done_at'] ) : null,
			);
		}
		$out = array();
		foreach ( (array) $rows as $r ) {
			$items = isset( $by[ (int) $r['id'] ] ) ? $by[ (int) $r['id'] ] : array();
			$done  = count( array_filter( wp_list_pluck( $items, 'done' ) ) );
			$out[] = array(
				'id'       => (int) $r['id'],
				'title'    => (string) $r['title'],
				'position' => (int) $r['position'],
				'progress' => array(
					'done'  => $done,
					'total' => count( $items ),
				),
				'items'    => $items,
			);
		}
		return $out;
	}

	/**
	 * Create a list.
	 *
	 * @param string $title Title.
	 * @return int|WP_Error
	 */
	public static function list_add( $title ) {
		global $wpdb;
		$title = mb_substr( trim( sanitize_text_field( (string) $title ) ), 0, 200 );
		if ( '' === $title ) {
			return new WP_Error( 'wpyar_work_title', __( 'Enter a title.', 'wpyar' ), array( 'status' => 400 ) );
		}
		$t   = self::table( 'checklists' );
		$pos = (int) $wpdb->get_var( "SELECT COALESCE(MAX(position),0)+1 FROM {$t}" ); // phpcs:ignore WordPress.DB
		$now = gmdate( 'Y-m-d H:i:s' );
		$wpdb->insert( // phpcs:ignore WordPress.DB
			$t,
			array(
				'title'      => $title,
				'position'   => $pos,
				'created_at' => $now,
				'updated_at' => $now,
			)
		);
		$new_id = (int) $wpdb->insert_id;
		self::touch();
		if ( $new_id && self::notify_on( 'created' ) ) {
			WPyar_Events::record(
				'work',
				$new_id,
				'+ ' . $title,
				'',
				array(
					'target' => 'work:checklist',
					'i18n'   => array(
						'fa' => array(
							'title' => 'چک‌لیست تازه: ' . $title,
							'body'  => '',
						),
						'en' => array(
							'title' => 'New checklist: ' . $title,
							'body'  => '',
						),
					),
				)
			);
		}
		return $new_id;
	}

	/**
	 * Rename a list.
	 *
	 * @param int    $id    List id.
	 * @param string $title Title.
	 * @return true|WP_Error
	 */
	public static function list_rename( $id, $title ) {
		global $wpdb;
		$title = mb_substr( trim( sanitize_text_field( (string) $title ) ), 0, 200 );
		if ( '' === $title ) {
			return new WP_Error( 'wpyar_work_title', __( 'Enter a title.', 'wpyar' ), array( 'status' => 400 ) );
		}
		// phpcs:ignore WordPress.DB.DirectDatabaseQuery
		$wpdb->update(
			self::table( 'checklists' ),
			array(
				'title'      => $title,
				'updated_at' => gmdate( 'Y-m-d H:i:s' ),
			),
			array( 'id' => (int) $id )
		);
		self::touch();
		return true;
	}

	/**
	 * Delete a list and its items.
	 *
	 * @param int $id List id.
	 */
	public static function list_delete( $id ) {
		global $wpdb;
		$wpdb->delete( self::table( 'checklist_items' ), array( 'checklist_id' => (int) $id ) ); // phpcs:ignore WordPress.DB
		$wpdb->delete( self::table( 'checklists' ), array( 'id' => (int) $id ) ); // phpcs:ignore WordPress.DB
		self::drop_pending( 0, (int) $id );
		self::touch();
	}

	/**
	 * Move a row up or down inside its group by swapping positions.
	 *
	 * @param string $table Table key.
	 * @param int    $id    Row id.
	 * @param string $dir   up|down.
	 * @param string $scope Extra WHERE (prepared) or ''.
	 */
	private static function move( $table, $id, $dir, $scope = '' ) {
		global $wpdb;
		$t   = self::table( $table );
		$ids = $wpdb->get_col( "SELECT id FROM {$t} WHERE 1=1 {$scope} ORDER BY position ASC, id ASC" ); // phpcs:ignore WordPress.DB
		$ids = array_map( 'intval', (array) $ids );
		$k   = array_search( (int) $id, $ids, true );
		if ( false === $k ) {
			return;
		}
		$j = 'up' === $dir ? $k - 1 : $k + 1;
		if ( $j < 0 || $j >= count( $ids ) ) {
			return;
		}
		$tmp       = $ids[ $k ];
		$ids[ $k ] = $ids[ $j ];
		$ids[ $j ] = $tmp;
		foreach ( $ids as $pos => $rid ) {
			$wpdb->update( $t, array( 'position' => $pos + 1 ), array( 'id' => $rid ) ); // phpcs:ignore WordPress.DB
		}
		self::touch();
	}

	/**
	 * Move a list.
	 *
	 * @param int    $id  List id.
	 * @param string $dir up|down.
	 */
	public static function list_move( $id, $dir ) {
		self::move( 'checklists', $id, $dir );
	}

	/**
	 * One item row.
	 *
	 * @param int $id Item id.
	 * @return array|null
	 */
	public static function item( $id ) {
		global $wpdb;
		$t = self::table( 'checklist_items' );
		return $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE id = %d", (int) $id ), ARRAY_A ); // phpcs:ignore WordPress.DB
	}

	/**
	 * Add an item to a list.
	 *
	 * @param int    $list_id List id.
	 * @param string $title   Title.
	 * @param string $note    Note.
	 * @return int|WP_Error
	 */
	public static function item_add( $list_id, $title, $note = '' ) {
		global $wpdb;
		$title = mb_substr( trim( sanitize_text_field( (string) $title ) ), 0, 300 );
		if ( '' === $title ) {
			return new WP_Error( 'wpyar_work_title', __( 'Enter a title.', 'wpyar' ), array( 'status' => 400 ) );
		}
		$l = self::table( 'checklists' );
		if ( ! $wpdb->get_var( $wpdb->prepare( "SELECT id FROM {$l} WHERE id = %d", (int) $list_id ) ) ) { // phpcs:ignore WordPress.DB
			return new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		$t   = self::table( 'checklist_items' );
		$pos = (int) $wpdb->get_var( $wpdb->prepare( "SELECT COALESCE(MAX(position),0)+1 FROM {$t} WHERE checklist_id = %d", (int) $list_id ) ); // phpcs:ignore WordPress.DB
		$wpdb->insert( // phpcs:ignore WordPress.DB
			$t,
			array(
				'checklist_id' => (int) $list_id,
				'title'        => $title,
				'note'         => mb_substr( sanitize_textarea_field( (string) $note ), 0, 1000 ),
				'position'     => $pos,
				'done'         => 0,
				'updated_at'   => gmdate( 'Y-m-d H:i:s' ),
			)
		);
		$new_id = (int) $wpdb->insert_id;
		self::touch();
		return $new_id;
	}

	/**
	 * Edit an item's title and note.
	 *
	 * @param int    $id    Item id.
	 * @param string $title Title.
	 * @param string $note  Note.
	 * @return true|WP_Error
	 */
	public static function item_edit( $id, $title, $note ) {
		global $wpdb;
		$title = mb_substr( trim( sanitize_text_field( (string) $title ) ), 0, 300 );
		if ( '' === $title ) {
			return new WP_Error( 'wpyar_work_title', __( 'Enter a title.', 'wpyar' ), array( 'status' => 400 ) );
		}
		$wpdb->update( // phpcs:ignore WordPress.DB
			self::table( 'checklist_items' ),
			array(
				'title'      => $title,
				'note'       => mb_substr( sanitize_textarea_field( (string) $note ), 0, 1000 ),
				'updated_at' => gmdate( 'Y-m-d H:i:s' ),
			),
			array( 'id' => (int) $id )
		);
		self::touch();
		return true;
	}

	/**
	 * Delete an item.
	 *
	 * @param int $id Item id.
	 */
	public static function item_delete( $id ) {
		global $wpdb;
		$wpdb->delete( self::table( 'checklist_items' ), array( 'id' => (int) $id ) ); // phpcs:ignore WordPress.DB
		self::drop_pending( (int) $id, 0 );
		self::touch();
	}

	/**
	 * Move an item inside its list.
	 *
	 * @param int    $id  Item id.
	 * @param string $dir up|down.
	 */
	public static function item_move( $id, $dir ) {
		global $wpdb;
		$it = self::item( $id );
		if ( $it ) {
			self::move( 'checklist_items', $id, $dir, $wpdb->prepare( ' AND checklist_id = %d', (int) $it['checklist_id'] ) );
		}
	}

	/**
	 * Tick or untick an item (records done_at; feeds the debounced event).
	 *
	 * @param int  $id   Item id.
	 * @param bool $done Done.
	 * @return true|WP_Error
	 */
	public static function item_toggle( $id, $done ) {
		global $wpdb;
		$it = self::item( $id );
		if ( ! $it ) {
			return new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		$done = (bool) $done;
		if ( (bool) $it['done'] === $done ) {
			return true;
		}
		$now = gmdate( 'Y-m-d H:i:s' );
		$wpdb->update( // phpcs:ignore WordPress.DB
			self::table( 'checklist_items' ),
			array(
				'done'       => $done ? 1 : 0,
				'done_at'    => $done ? $now : null,
				'updated_at' => $now,
			),
			array( 'id' => (int) $id )
		);
		self::touch();
		if ( $done ) {
			self::queue_tick( (int) $id );
		} else {
			self::drop_pending( (int) $id, 0 );
		}
		return true;
	}

	/* ------------------------------------------------------------- events */

	/**
	 * Queue a ticked item; many ticks inside DEBOUNCE seconds become one event.
	 *
	 * @param int $item_id Item id.
	 */
	private static function queue_tick( $item_id ) {
		$p = get_option( self::OPT_TICKS, array() );
		$p = is_array( $p ) ? $p : array();
		if ( empty( $p['items'] ) ) {
			$p = array(
				'at'    => time(),
				'items' => array(),
			);
		}
		if ( ! in_array( $item_id, $p['items'], true ) ) {
			$p['items'][] = $item_id;
		}
		update_option( self::OPT_TICKS, $p, false );
		if ( ! wp_next_scheduled( 'wpyar_work_flush' ) ) {
			wp_schedule_single_event( time() + self::DEBOUNCE, 'wpyar_work_flush' );
		}
	}

	/**
	 * Forget queued ticks of a deleted/unticked item or list.
	 *
	 * @param int $item_id Item id (0 = ignore).
	 * @param int $list_id List id (0 = ignore).
	 */
	private static function drop_pending( $item_id, $list_id ) {
		$p = get_option( self::OPT_TICKS, array() );
		if ( ! is_array( $p ) || empty( $p['items'] ) ) {
			return;
		}
		$keep = array();
		foreach ( $p['items'] as $id ) {
			$it = self::item( $id );
			if ( (int) $id === $item_id || ! $it || ( $list_id && (int) $it['checklist_id'] === $list_id ) || ! $it['done'] ) {
				continue;
			}
			$keep[] = (int) $id;
		}
		$p['items'] = $keep;
		update_option( self::OPT_TICKS, $p, false );
	}

	/**
	 * Emit the combined "work done" event for queued ticks.
	 *
	 * @return int Event id (0 when nothing to send).
	 */
	public static function flush_ticks() {
		$p = get_option( self::OPT_TICKS, array() );
		delete_option( self::OPT_TICKS );
		if ( ! is_array( $p ) || empty( $p['items'] ) ) {
			return 0;
		}
		if ( ! self::notify_on( 'ticked' ) ) {
			return 0;
		}
		$rows  = array();
		$lists = array();
		foreach ( $p['items'] as $id ) {
			$it = self::item( $id );
			if ( ! $it || ! $it['done'] ) {
				continue;
			}
			$rows[] = $it;
			global $wpdb;
			$lt = self::table( 'checklists' );
			$lt = (string) $wpdb->get_var( $wpdb->prepare( "SELECT title FROM {$lt} WHERE id = %d", (int) $it['checklist_id'] ) ); // phpcs:ignore WordPress.DB
			if ( '' !== $lt && ! in_array( $lt, $lists, true ) ) {
				$lists[] = $lt;
			}
		}
		if ( ! $rows ) {
			return 0;
		}
		$ltxt = implode( ', ', $lists );
		if ( 1 === count( $rows ) ) {
			$t  = '✓ ' . $rows[0]['title'];
			$fa = array(
				'title' => $t,
				'body'  => $ltxt,
			);
			$en = $fa;
		} else {
			$n  = count( $rows );
			$fa = array(
				'title' => sprintf( '✓ %s کار انجام شد', self::fa_digits( $n ) ),
				'body'  => $ltxt,
			);
			$en = array(
				'title' => sprintf( '✓ %d tasks done', $n ),
				'body'  => $ltxt,
			);
			$t  = $en['title'];
		}
		return WPyar_Events::record(
			'work',
			(int) $rows[0]['checklist_id'],
			$t,
			$ltxt,
			array(
				'target' => 'work:checklist',
				'i18n'   => array(
					'fa' => $fa,
					'en' => $en,
				),
			)
		);
	}

	/**
	 * Western digits to Persian digits.
	 *
	 * @param int|string $n Number.
	 * @return string
	 */
	public static function fa_digits( $n ) {
		return strtr( (string) $n, '0123456789', '۰۱۲۳۴۵۶۷۸۹' );
	}

	/**
	 * Money text for events and print: grouped, no trailing zeros.
	 *
	 * @param float  $v        Amount.
	 * @param string $currency Currency code.
	 * @return string
	 */
	public static function money( $v, $currency ) {
		$s = number_format( (float) $v, ( floor( (float) $v ) === (float) $v ) ? 0 : 2, '.', ',' );
		return $s . ' ' . $currency;
	}

	/* ------------------------------------------------------------ invoices */

	/**
	 * Raw row to the admin/API shape.
	 *
	 * @param array $r Row.
	 * @return array
	 */
	private static function inv_shape( $r ) {
		$items = json_decode( (string) $r['items'], true );
		$items = is_array( $items ) ? $items : array();
		$calc  = self::compute( $items, $r['discount'], $r['tax_percent'] );
		$lines = array();
		foreach ( $items as $it ) {
			$lines[] = array(
				'desc'   => (string) $it['desc'],
				'qty'    => (float) $it['qty'],
				'price'  => (float) $it['price'],
				'amount' => round( (float) $it['qty'] * (float) $it['price'], 2 ),
			);
		}
		return array(
			'id'          => (int) $r['id'],
			'number'      => (string) $r['number'],
			'title'       => (string) $r['title'],
			'status'      => (string) $r['status'],
			'currency'    => (string) $r['currency'],
			'items'       => $lines,
			'subtotal'    => $calc['subtotal'],
			'discount'    => (float) $r['discount'],
			'tax_percent' => (float) $r['tax_percent'],
			'tax'         => $calc['tax'],
			'total'       => (float) $r['total'],
			'issued_at'   => self::day( $r['issued_at'] ),
			'due_at'      => self::day( $r['due_at'] ),
			'paid_at'     => self::iso( $r['paid_at'] ),
			'sent_at'     => self::iso( $r['sent_at'] ),
			'note'        => (string) $r['note'],
		);
	}

	/**
	 * One invoice (admin sees drafts too).
	 *
	 * @param int  $id          Id.
	 * @param bool $include_draft Include drafts.
	 * @return array|null
	 */
	public static function invoice( $id, $include_draft = true ) {
		global $wpdb;
		$t = self::table( 'invoices' );
		$r = $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE id = %d", (int) $id ), ARRAY_A ); // phpcs:ignore WordPress.DB
		if ( ! $r || ( ! $include_draft && 'draft' === $r['status'] ) ) {
			return null;
		}
		return self::inv_shape( $r );
	}

	/**
	 * Invoices (newest first).
	 *
	 * @param bool $include_draft Include drafts.
	 * @return array
	 */
	public static function invoices( $include_draft = true ) {
		global $wpdb;
		$t     = self::table( 'invoices' );
		$where = $include_draft ? '' : " WHERE status <> 'draft'";
		$rows  = $wpdb->get_results( "SELECT * FROM {$t}{$where} ORDER BY id DESC LIMIT 500", ARRAY_A ); // phpcs:ignore WordPress.DB
		return array_map( array( __CLASS__, 'inv_shape' ), (array) $rows );
	}

	/**
	 * Next free invoice number.
	 *
	 * @return string
	 */
	public static function next_number() {
		global $wpdb;
		$t = self::table( 'invoices' );
		$n = (int) $wpdb->get_var( "SELECT COALESCE(MAX(id),0) FROM {$t}" ) + 1; // phpcs:ignore WordPress.DB
		do {
			$num = sprintf( 'INV-%04d', $n++ );
		} while ( $wpdb->get_var( $wpdb->prepare( "SELECT id FROM {$t} WHERE number = %s", $num ) ) ); // phpcs:ignore WordPress.DB
		return $num;
	}

	/**
	 * Create or update an invoice (draft/sent only; paid and cancelled are locked).
	 *
	 * @param array $in Fields: id, number, title, currency, items, discount, tax_percent, issued_at, due_at, note.
	 * @return int|WP_Error Invoice id.
	 */
	public static function invoice_save( $in ) {
		global $wpdb;
		$t   = self::table( 'invoices' );
		$id  = isset( $in['id'] ) ? (int) $in['id'] : 0;
		$old = $id ? $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE id = %d", $id ), ARRAY_A ) : null; // phpcs:ignore WordPress.DB
		if ( $id && ! $old ) {
			return new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		if ( $old && ! in_array( $old['status'], array( 'draft', 'sent' ), true ) ) {
			return new WP_Error( 'wpyar_work_locked', __( 'A paid or cancelled invoice cannot be edited.', 'wpyar' ), array( 'status' => 409 ) );
		}
		$number = isset( $in['number'] ) ? mb_substr( trim( sanitize_text_field( (string) $in['number'] ) ), 0, 40 ) : '';
		if ( '' === $number ) {
			$number = $old ? (string) $old['number'] : self::next_number();
		}
		$dup = $wpdb->get_var( $wpdb->prepare( "SELECT id FROM {$t} WHERE number = %s AND id <> %d", $number, $id ) ); // phpcs:ignore WordPress.DB
		if ( $dup ) {
			return new WP_Error( 'wpyar_work_number', __( 'This invoice number is already used.', 'wpyar' ), array( 'status' => 409 ) );
		}
		$items = self::clean_items( isset( $in['items'] ) ? $in['items'] : array() );
		$disc  = isset( $in['discount'] ) ? max( 0.0, (float) $in['discount'] ) : 0.0;
		$tax   = isset( $in['tax_percent'] ) ? min( 100.0, max( 0.0, (float) $in['tax_percent'] ) ) : 0.0;
		$calc  = self::compute( $items, $disc, $tax );
		$now   = gmdate( 'Y-m-d H:i:s' );
		$date  = static function ( $v ) {
			$v = isset( $v ) ? trim( (string) $v ) : '';
			return preg_match( '/^\d{4}-\d{2}-\d{2}$/', $v ) ? $v : null;
		};
		$row   = array(
			'number'      => $number,
			'title'       => isset( $in['title'] ) ? mb_substr( trim( sanitize_text_field( (string) $in['title'] ) ), 0, 200 ) : '',
			'currency'    => self::clean_currency( isset( $in['currency'] ) && '' !== $in['currency'] ? $in['currency'] : self::default_currency() ),
			'items'       => wp_json_encode( $items ),
			'discount'    => $calc['discount'],
			'tax_percent' => $tax,
			'total'       => $calc['total'],
			'issued_at'   => $date( isset( $in['issued_at'] ) ? $in['issued_at'] : null ),
			'due_at'      => $date( isset( $in['due_at'] ) ? $in['due_at'] : null ),
			'note'        => isset( $in['note'] ) ? mb_substr( sanitize_textarea_field( (string) $in['note'] ), 0, 2000 ) : '',
			'updated_at'  => $now,
		);
		if ( $old ) {
			$wpdb->update( $t, $row, array( 'id' => $id ) ); // phpcs:ignore WordPress.DB
		} else {
			$row['status']     = 'draft';
			$row['created_at'] = $now;
			$wpdb->insert( $t, $row ); // phpcs:ignore WordPress.DB
			$id = (int) $wpdb->insert_id;
		}
		self::touch();
		return $id;
	}

	/**
	 * Change status: send, paid, cancelled (a draft can also be reopened from cancelled).
	 *
	 * @param int    $id     Invoice id.
	 * @param string $status Target status.
	 * @return true|WP_Error
	 */
	public static function invoice_status( $id, $status ) {
		global $wpdb;
		$t = self::table( 'invoices' );
		$r = $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE id = %d", (int) $id ), ARRAY_A ); // phpcs:ignore WordPress.DB
		if ( ! $r ) {
			return new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		if ( ! in_array( $status, self::STATUSES, true ) ) {
			return new WP_Error( 'wpyar_work_status', __( 'Unknown status.', 'wpyar' ), array( 'status' => 400 ) );
		}
		$from = (string) $r['status'];
		$ok   = array(
			'sent'      => array( 'draft', 'cancelled' ),
			'paid'      => array( 'sent' ),
			'cancelled' => array( 'draft', 'sent' ),
			'draft'     => array( 'cancelled' ),
		);
		if ( $from === $status ) {
			return true;
		}
		if ( ! isset( $ok[ $status ] ) || ! in_array( $from, $ok[ $status ], true ) ) {
			return new WP_Error( 'wpyar_work_status', __( 'This change is not allowed.', 'wpyar' ), array( 'status' => 409 ) );
		}
		$now = gmdate( 'Y-m-d H:i:s' );
		$set = array(
			'status'     => $status,
			'updated_at' => $now,
		);
		if ( 'sent' === $status ) {
			$lines = json_decode( (string) $r['items'], true );
			if ( empty( $lines ) ) {
				return new WP_Error( 'wpyar_work_empty', __( 'Add at least one line before sending.', 'wpyar' ), array( 'status' => 400 ) );
			}
			$first = empty( $r['sent_at'] );
			if ( $first ) {
				$set['sent_at'] = $now;
			}
			if ( empty( $r['issued_at'] ) ) {
				$set['issued_at'] = gmdate( 'Y-m-d' );
			}
		}
		if ( 'paid' === $status ) {
			$set['paid_at'] = $now;
		}
		$wpdb->update( $t, $set, array( 'id' => (int) $id ) ); // phpcs:ignore WordPress.DB
		self::touch();
		if ( 'sent' === $status && empty( $r['sent_at'] ) ) {
			self::emit_invoice_sent( (int) $id );
		}
		return true;
	}

	/**
	 * Delete an invoice (drafts and cancelled only).
	 *
	 * @param int $id Invoice id.
	 * @return true|WP_Error
	 */
	public static function invoice_delete( $id ) {
		global $wpdb;
		$t = self::table( 'invoices' );
		$s = $wpdb->get_var( $wpdb->prepare( "SELECT status FROM {$t} WHERE id = %d", (int) $id ) ); // phpcs:ignore WordPress.DB
		if ( ! $s ) {
			return new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		if ( ! in_array( $s, array( 'draft', 'cancelled' ), true ) ) {
			return new WP_Error( 'wpyar_work_locked', __( 'Only drafts and cancelled invoices can be deleted.', 'wpyar' ), array( 'status' => 409 ) );
		}
		$wpdb->delete( $t, array( 'id' => (int) $id ) ); // phpcs:ignore WordPress.DB
		self::touch();
		return true;
	}

	/**
	 * Event for an invoice sent to the client.
	 *
	 * @param int $id Invoice id.
	 * @return int Event id.
	 */
	private static function emit_invoice_sent( $id ) {
		$inv = self::invoice( $id );
		if ( ! $inv ) {
			return 0;
		}
		$amount = self::money( $inv['total'], $inv['currency'] );
		return WPyar_Events::record(
			'work',
			$id,
			'New invoice ' . $inv['number'],
			$amount,
			array(
				'target' => 'work:invoice:' . $id,
				'i18n'   => array(
					'fa' => array(
						'title' => 'فاکتور جدید ' . $inv['number'],
						'body'  => $amount,
					),
					'en' => array(
						'title' => 'New invoice ' . $inv['number'],
						'body'  => $amount,
					),
				),
			)
		);
	}

	/* ---------------------------------------------------------------- REST */

	/**
	 * Summary payload.
	 *
	 * @return array
	 */
	public static function summary() {
		global $wpdb;
		$i    = self::table( 'checklist_items' );
		$v    = self::table( 'invoices' );
		$tot  = (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$i}" ); // phpcs:ignore WordPress.DB
		$done = (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$i} WHERE done = 1" ); // phpcs:ignore WordPress.DB
		$rows = $wpdb->get_results( "SELECT currency, COUNT(*) AS n, SUM(total) AS s FROM {$v} WHERE status = 'sent' GROUP BY currency ORDER BY n DESC, s DESC", ARRAY_A ); // phpcs:ignore WordPress.DB
		$cur  = $rows ? (string) $rows[0]['currency'] : self::default_currency();
		$cnt  = $rows ? (int) $rows[0]['n'] : 0;
		$sum  = $rows ? (float) $rows[0]['s'] : 0.0;
		$rev  = self::rev();
		return array(
			'checklists' => array(
				'total_items' => $tot,
				'done_items'  => $done,
			),
			'invoices'   => array(
				'unpaid_count' => $cnt,
				'unpaid_total' => $sum,
				'currency'     => $cur,
			),
			'rev'        => (int) $rev['n'],
			'updated_at' => self::iso( $rev['at'] ),
		);
	}

	/**
	 * Checklists as the app sees them.
	 *
	 * @return array
	 */
	public static function app_checklists() {
		$out = array();
		foreach ( self::lists() as $l ) {
			foreach ( $l['items'] as &$it ) {
				unset( $it['position'] );
			}
			unset( $it );
			unset( $l['position'] );
			$out[] = $l;
		}
		$rev = self::rev();
		return array(
			'checklists' => $out,
			'rev'        => (int) $rev['n'],
			'updated_at' => self::iso( $rev['at'] ),
		);
	}

	/**
	 * Done-work timeline.
	 *
	 * @param int $limit Max rows.
	 * @return array
	 */
	public static function timeline( $limit = 50 ) {
		global $wpdb;
		$i     = self::table( 'checklist_items' );
		$l     = self::table( 'checklists' );
		$limit = min( 200, max( 1, (int) $limit ) );
		$rows  = $wpdb->get_results( $wpdb->prepare( "SELECT i.id, i.title, i.done_at, l.title AS checklist FROM {$i} i LEFT JOIN {$l} l ON l.id = i.checklist_id WHERE i.done = 1 ORDER BY i.done_at DESC, i.id DESC LIMIT %d", $limit ), ARRAY_A ); // phpcs:ignore WordPress.DB
		$out   = array();
		foreach ( (array) $rows as $r ) {
			$out[] = array(
				'id'        => (int) $r['id'],
				'title'     => (string) $r['title'],
				'checklist' => (string) $r['checklist'],
				'done_at'   => self::iso( $r['done_at'] ),
			);
		}
		return array( 'items' => $out );
	}

	/**
	 * Register routes.
	 */
	public static function routes() {
		$guard = WPyar_Auth::guard();
		$route = static function ( $path, $cb, $args = array() ) use ( $guard ) {
			register_rest_route(
				WPYAR_NS,
				$path,
				array(
					'methods'             => 'GET',
					'callback'            => $cb,
					'permission_callback' => $guard,
					'args'                => $args,
				)
			);
		};
		$route( '/work/summary', array( __CLASS__, 'rest_summary' ) );
		$route( '/work/checklists', array( __CLASS__, 'rest_checklists' ) );
		$route(
			'/work/timeline',
			array( __CLASS__, 'rest_timeline' ),
			array(
				'limit' => array(
					'type'    => 'integer',
					'default' => 50,
				),
			)
		);
		$route( '/work/invoices', array( __CLASS__, 'rest_invoices' ) );
		$route( '/work/invoices/(?P<id>\d+)', array( __CLASS__, 'rest_invoice' ) );
	}

	/**
	 * Answer with an ETag; a matching If-None-Match gets 304 without a body.
	 *
	 * @param WP_REST_Request $request Request.
	 * @param array           $payload Payload.
	 * @return WP_REST_Response
	 */
	private static function reply( $request, $payload ) {
		$etag = '"' . md5( (string) wp_json_encode( $payload ) ) . '"';
		$inm  = (string) $request->get_header( 'if_none_match' );
		if ( '' !== $inm && trim( str_replace( 'W/', '', $inm ) ) === $etag ) {
			$res = new WP_REST_Response( null, 304 );
		} else {
			$res = new WP_REST_Response( $payload, 200 );
		}
		$res->header( 'ETag', $etag );
		$res->header( 'Cache-Control', 'private, no-cache' );
		return $res;
	}

	/**
	 * Skip the JSON body of a 304.
	 *
	 * @param bool             $served  Already served.
	 * @param WP_HTTP_Response $result  Result.
	 * @param WP_REST_Request  $request Request.
	 * @return bool
	 */
	public static function serve_304( $served, $result, $request ) {
		if ( $result instanceof WP_REST_Response && 304 === $result->get_status() && 0 === strpos( (string) $request->get_route(), '/' . WPYAR_NS . '/work/' ) ) {
			return true;
		}
		return $served;
	}

	/**
	 * GET work/summary.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return WP_REST_Response
	 */
	public static function rest_summary( $request ) {
		return self::reply( $request, self::summary() );
	}

	/**
	 * GET work/checklists.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return WP_REST_Response
	 */
	public static function rest_checklists( $request ) {
		return self::reply( $request, self::app_checklists() );
	}

	/**
	 * GET work/timeline.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return WP_REST_Response
	 */
	public static function rest_timeline( $request ) {
		return self::reply( $request, self::timeline( (int) $request->get_param( 'limit' ) ) );
	}

	/**
	 * GET work/invoices (no drafts).
	 *
	 * @param WP_REST_Request $request Request.
	 * @return WP_REST_Response
	 */
	public static function rest_invoices( $request ) {
		$out = array();
		foreach ( self::invoices( false ) as $v ) {
			$out[] = array(
				'id'        => $v['id'],
				'number'    => $v['number'],
				'title'     => $v['title'],
				'status'    => $v['status'],
				'currency'  => $v['currency'],
				'total'     => $v['total'],
				'issued_at' => $v['issued_at'],
				'due_at'    => $v['due_at'],
			);
		}
		return self::reply( $request, array( 'invoices' => $out ) );
	}

	/**
	 * GET work/invoices/<id>.
	 *
	 * @param WP_REST_Request $request Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function rest_invoice( $request ) {
		$v = self::invoice( (int) $request['id'], false );
		if ( ! $v ) {
			return new WP_Error( 'wpyar_not_found', __( 'Not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		$b         = WPyar_Admin::brand();
		$v['site'] = array(
			'name' => '' !== $b['name'] ? $b['name'] : get_bloginfo( 'name' ),
			'logo' => '' !== $b['logo'] ? $b['logo'] : (string) get_site_icon_url( 128 ),
		);
		return self::reply( $request, $v );
	}

	/* ------------------------------------------------------------ admin AJAX */

	/**
	 * Run one admin operation (separated from the AJAX plumbing for tests).
	 *
	 * @param string $op Operation.
	 * @param array  $in Unslashed input.
	 * @return array|WP_Error
	 */
	public static function dispatch( $op, $in ) {
		$id  = isset( $in['id'] ) ? (int) $in['id'] : 0;
		$str = static function ( $k ) use ( $in ) {
			return isset( $in[ $k ] ) ? (string) $in[ $k ] : '';
		};
		$r   = true;
		switch ( $op ) {
			case 'load':
				return self::admin_state();
			case 'list_add':
				$r = self::list_add( $str( 'title' ) );
				break;
			case 'list_rename':
				$r = self::list_rename( $id, $str( 'title' ) );
				break;
			case 'list_delete':
				self::list_delete( $id );
				break;
			case 'list_move':
				self::list_move( $id, 'up' === $str( 'dir' ) ? 'up' : 'down' );
				break;
			case 'item_add':
				$r = self::item_add( (int) $str( 'list_id' ), $str( 'title' ), $str( 'note' ) );
				break;
			case 'item_edit':
				$r = self::item_edit( $id, $str( 'title' ), $str( 'note' ) );
				break;
			case 'item_delete':
				self::item_delete( $id );
				break;
			case 'item_move':
				self::item_move( $id, 'up' === $str( 'dir' ) ? 'up' : 'down' );
				break;
			case 'item_toggle':
				$r = self::item_toggle( $id, '1' === $str( 'done' ) || 'true' === $str( 'done' ) );
				break;
			case 'inv_save':
				$r = self::invoice_save( $in );
				if ( ! is_wp_error( $r ) ) {
					$state          = self::admin_state();
					$state['saved'] = (int) $r;
					return $state;
				}
				break;
			case 'inv_status':
				$r = self::invoice_status( $id, $str( 'status' ) );
				break;
			case 'inv_delete':
				$r = self::invoice_delete( $id );
				break;
			default:
				return new WP_Error( 'wpyar_work_op', __( 'Unknown action.', 'wpyar' ), array( 'status' => 400 ) );
		}
		if ( is_wp_error( $r ) ) {
			return $r;
		}
		return self::admin_state();
	}

	/**
	 * Everything the admin screen needs.
	 *
	 * @return array
	 */
	public static function admin_state() {
		$rev = self::rev();
		return array(
			'checklists' => self::lists(),
			'invoices'   => self::invoices( true ),
			'currency'   => self::default_currency(),
			'next'       => self::next_number(),
			'rev'        => (int) $rev['n'],
		);
	}

	/**
	 * Admin AJAX endpoint (nonce + manage_options).
	 */
	public static function ajax() {
		if ( ! check_ajax_referer( 'wpyar_work', 'nonce', false ) ) {
			wp_send_json_error( array( 'message' => __( 'Your session expired. Reload the page.', 'wpyar' ) ), 403 );
		}
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_send_json_error( array( 'message' => __( 'Not allowed.', 'wpyar' ) ), 403 );
		}
		$in  = wp_unslash( $_POST ); // phpcs:ignore WordPress.Security.NonceVerification -- checked above.
		$op  = isset( $in['op'] ) ? sanitize_key( $in['op'] ) : '';
		$res = self::dispatch( $op, is_array( $in ) ? $in : array() );
		if ( is_wp_error( $res ) ) {
			$st = (int) ( $res->get_error_data()['status'] ?? 400 );
			wp_send_json_error( array( 'message' => $res->get_error_message() ), $st );
		}
		wp_send_json_success( $res );
	}

	/**
	 * Printable invoice page (nonce + manage_options).
	 */
	public static function ajax_print() {
		if ( ! current_user_can( 'manage_options' ) || ! isset( $_GET['_wpnonce'] ) || ! wp_verify_nonce( sanitize_text_field( wp_unslash( $_GET['_wpnonce'] ) ), 'wpyar_work' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		$inv = self::invoice( isset( $_GET['id'] ) ? (int) $_GET['id'] : 0 );
		if ( ! $inv ) {
			wp_die( esc_html__( 'Not found.', 'wpyar' ), 404 );
		}
		echo self::print_html( $inv ); // phpcs:ignore WordPress.Security.EscapeOutput -- built with esc_*.
		exit;
	}

	/**
	 * Standalone printable HTML for one invoice.
	 *
	 * @param array $inv Invoice shape.
	 * @return string
	 */
	public static function print_html( $inv ) {
		$b    = WPyar_Admin::brand();
		$site = '' !== $b['name'] ? $b['name'] : get_bloginfo( 'name' );
		$rtl  = is_rtl();
		$cur  = $inv['currency'];
		$rows = '';
		foreach ( $inv['items'] as $l ) {
			$rows .= '<tr><td>' . esc_html( $l['desc'] ) . '</td><td class="n">' . esc_html( (string) $l['qty'] ) . '</td><td class="n">' . esc_html( self::money( $l['price'], $cur ) ) . '</td><td class="n">' . esc_html( self::money( $l['amount'], $cur ) ) . '</td></tr>';
		}
		$tot = '<tr><td colspan="3">' . esc_html__( 'Subtotal', 'wpyar' ) . '</td><td class="n">' . esc_html( self::money( $inv['subtotal'], $cur ) ) . '</td></tr>';
		if ( $inv['discount'] > 0 ) {
			$tot .= '<tr><td colspan="3">' . esc_html__( 'Discount', 'wpyar' ) . '</td><td class="n">-' . esc_html( self::money( $inv['discount'], $cur ) ) . '</td></tr>';
		}
		if ( $inv['tax_percent'] > 0 ) {
			$tot .= '<tr><td colspan="3">' . esc_html__( 'Tax', 'wpyar' ) . ' ' . esc_html( (string) $inv['tax_percent'] ) . '%</td><td class="n">' . esc_html( self::money( $inv['tax'], $cur ) ) . '</td></tr>';
		}
		$tot .= '<tr class="t"><td colspan="3">' . esc_html__( 'Total', 'wpyar' ) . '</td><td class="n">' . esc_html( self::money( $inv['total'], $cur ) ) . '</td></tr>';
		$meta = '<p>' . esc_html__( 'Issued', 'wpyar' ) . ': ' . esc_html( (string) $inv['issued_at'] ) . ' &middot; ' . esc_html__( 'Due', 'wpyar' ) . ': ' . esc_html( (string) $inv['due_at'] ) . '</p>';
		$css  = 'body{font:14px/1.6 system-ui,Tahoma,sans-serif;color:#14181C;margin:32px auto;max-width:760px;padding:0 16px}h1{font-size:22px;margin:0}table{width:100%;border-collapse:collapse;margin-top:18px}th,td{padding:8px 10px;border-bottom:1px solid #D3D8DE;text-align:start}td.n,th.n{text-align:end;white-space:nowrap}tr.t td{font-weight:700;border-top:2px solid #14181C}.s{color:#5A6570}button{margin-top:20px;padding:10px 18px;border-radius:8px;border:1px solid #14181C;background:#fff;font:inherit;cursor:pointer}@media print{button{display:none}}';
		return '<!doctype html><html lang="' . esc_attr( get_bloginfo( 'language' ) ) . '" dir="' . ( $rtl ? 'rtl' : 'ltr' ) . '"><head><meta charset="utf-8"><title>' . esc_html( $inv['number'] ) . '</title><style>' . $css . '</style></head><body><h1>' . esc_html( $site ) . '</h1><p class="s">' . esc_html__( 'Invoice', 'wpyar' ) . ' ' . esc_html( $inv['number'] ) . ' &middot; ' . esc_html( $inv['title'] ) . '</p>' . $meta . '<table><thead><tr><th>' . esc_html__( 'Description', 'wpyar' ) . '</th><th class="n">' . esc_html__( 'Qty', 'wpyar' ) . '</th><th class="n">' . esc_html__( 'Unit price', 'wpyar' ) . '</th><th class="n">' . esc_html__( 'Amount', 'wpyar' ) . '</th></tr></thead><tbody>' . $rows . $tot . '</tbody></table>' . ( '' !== $inv['note'] ? '<p class="s">' . nl2br( esc_html( $inv['note'] ) ) . '</p>' : '' ) . '<button type="button" onclick="window.print()">' . esc_html__( 'Print', 'wpyar' ) . '</button></body></html>';
	}

	/* ------------------------------------------------------------ admin screen */

	/**
	 * Strings used by work.js (translated here so the .po covers them).
	 *
	 * @return array
	 */
	private static function strings() {
		return array(
			'checklists'    => __( 'Checklists', 'wpyar' ),
			'invoices'      => __( 'Invoices', 'wpyar' ),
			'newList'       => __( 'New checklist', 'wpyar' ),
			'listTitle'     => __( 'Checklist title', 'wpyar' ),
			'create'        => __( 'Create', 'wpyar' ),
			'addItem'       => __( 'Add an item', 'wpyar' ),
			'add'           => __( 'Add', 'wpyar' ),
			'save'          => __( 'Save', 'wpyar' ),
			'cancel'        => __( 'Cancel', 'wpyar' ),
			'edit'          => __( 'Edit', 'wpyar' ),
			'delete'        => __( 'Delete', 'wpyar' ),
			'sure'          => __( 'Delete for good?', 'wpyar' ),
			'yesDelete'     => __( 'Yes, delete', 'wpyar' ),
			'up'            => __( 'Move up', 'wpyar' ),
			'down'          => __( 'Move down', 'wpyar' ),
			'note'          => __( 'Note', 'wpyar' ),
			'itemTitle'     => __( 'Item', 'wpyar' ),
			'emptyLists'    => __( 'No checklists yet. Create the first one above.', 'wpyar' ),
			'emptyItems'    => __( 'No items yet.', 'wpyar' ),
			'emptyInvoices' => __( 'No invoices yet.', 'wpyar' ),
			'newInvoice'    => __( 'New invoice', 'wpyar' ),
			'number'        => __( 'Number', 'wpyar' ),
			'title'         => __( 'Title', 'wpyar' ),
			'currency'      => __( 'Currency', 'wpyar' ),
			'issued'        => __( 'Issue date', 'wpyar' ),
			'due'           => __( 'Due date', 'wpyar' ),
			'lines'         => __( 'Lines', 'wpyar' ),
			'desc'          => __( 'Description', 'wpyar' ),
			'qty'           => __( 'Qty', 'wpyar' ),
			'price'         => __( 'Unit price', 'wpyar' ),
			'amount'        => __( 'Amount', 'wpyar' ),
			'addLine'       => __( 'Add a line', 'wpyar' ),
			'removeLine'    => __( 'Remove line', 'wpyar' ),
			'discount'      => __( 'Discount', 'wpyar' ),
			'tax'           => __( 'Tax %', 'wpyar' ),
			'subtotal'      => __( 'Subtotal', 'wpyar' ),
			'total'         => __( 'Total', 'wpyar' ),
			'saveDraft'     => __( 'Save draft', 'wpyar' ),
			'saveChanges'   => __( 'Save changes', 'wpyar' ),
			'send'          => __( 'Send to client', 'wpyar' ),
			'markPaid'      => __( 'Mark paid', 'wpyar' ),
			'cancelInvoice' => __( 'Cancel invoice', 'wpyar' ),
			'reopen'        => __( 'Back to draft', 'wpyar' ),
			'print'         => __( 'Print view', 'wpyar' ),
			'back'          => __( 'Back to list', 'wpyar' ),
			'saved'         => __( 'Saved.', 'wpyar' ),
			'failed'        => __( 'Something went wrong. Try again.', 'wpyar' ),
			'draft'         => __( 'Draft', 'wpyar' ),
			'sent'          => __( 'Sent', 'wpyar' ),
			'paid'          => __( 'Paid', 'wpyar' ),
			'cancelled'     => __( 'Cancelled', 'wpyar' ),
			'done'          => __( 'done', 'wpyar' ),
			'of'            => __( 'of', 'wpyar' ),
			'visibleNote'   => __( 'Drafts are hidden from the app. Sending shows the invoice to the client.', 'wpyar' ),
		);
	}

	/**
	 * Load the admin assets (called from the shared admin enqueue).
	 */
	public static function enqueue() {
		$tab = isset( $_GET['tab'] ) ? sanitize_key( wp_unslash( $_GET['tab'] ) ) : ''; // phpcs:ignore WordPress.Security.NonceVerification
		if ( 'work' !== $tab ) {
			return;
		}
		wp_enqueue_style( 'wpyar-work', WPYAR_URL . 'assets/work.css', array( 'wpyar-admin' ), WPyar_Admin::asset_ver( 'work.css' ) );
		wp_enqueue_script( 'wpyar-work', WPYAR_URL . 'assets/work.js', array(), WPyar_Admin::asset_ver( 'work.js' ), true );
		wp_localize_script(
			'wpyar-work',
			'wpyarWork',
			array(
				'ajax'     => admin_url( 'admin-ajax.php' ),
				'nonce'    => wp_create_nonce( 'wpyar_work' ),
				'print'    => admin_url( 'admin-ajax.php?action=wpyar_work_print' ),
				'currency' => self::default_currency(),
				'today'    => gmdate( 'Y-m-d' ),
				'rtl'      => is_rtl(),
				'i18n'     => self::strings(),
			)
		);
	}

	/**
	 * Render the admin tab (the screen itself is built by work.js).
	 */
	/**
	 * Whether the app is notified about checklist changes.
	 *
	 * @param string $key created|ticked.
	 * @return bool
	 */
	public static function notify_on( $key ) {
		$o = get_option( 'wpyar_work_notify', array() );
		$o = is_array( $o ) ? $o : array();
		return ! isset( $o[ $key ] ) || ! empty( $o[ $key ] );
	}

	/**
	 * Save the checklist notification switches (nonce + manage_options).
	 */
	public static function save_notify() {
		if ( ! current_user_can( 'manage_options' ) ) {
			wp_die( esc_html__( 'Not allowed.', 'wpyar' ), 403 );
		}
		check_admin_referer( 'wpyar_work_notify' );
		update_option(
			'wpyar_work_notify',
			array(
				'created' => empty( $_POST['created'] ) ? 0 : 1,
				'ticked'  => empty( $_POST['ticked'] ) ? 0 : 1,
			),
			false
		);
		wp_safe_redirect(
			add_query_arg(
				array(
					'page'  => 'wpyar',
					'tab'   => 'work',
					'saved' => 1,
				),
				admin_url( 'admin.php' )
			)
		);
		exit;
	}

	/**
	 * Render the Work tab.
	 *
	 * @return void
	 */
	public static function render_tab() {
		?>
		<form class="wpyar-card wpyar-work-notify" method="post" action="<?php echo esc_url( admin_url( 'admin-post.php' ) ); ?>" style="margin-bottom:16px;padding:14px 16px">
			<input type="hidden" name="action" value="wpyar_work_notify">
			<?php wp_nonce_field( 'wpyar_work_notify' ); ?>
			<strong><?php esc_html_e( 'App notifications', 'wpyar' ); ?></strong>
			<p style="margin:8px 0"><label><input type="checkbox" name="created" value="1" <?php checked( self::notify_on( 'created' ) ); ?>> <?php esc_html_e( 'Notify the app when a checklist is created', 'wpyar' ); ?></label></p>
			<p style="margin:8px 0"><label><input type="checkbox" name="ticked" value="1" <?php checked( self::notify_on( 'ticked' ) ); ?>> <?php esc_html_e( 'Notify the app when a checklist item is ticked', 'wpyar' ); ?></label></p>
			<button type="submit" class="wpyar-btn is-primary"><?php esc_html_e( 'Save', 'wpyar' ); ?></button>
		</form>
		<?php
		echo '<div id="wpyar-work" class="wpyar-work" dir="' . ( is_rtl() ? 'rtl' : 'ltr' ) . '"><noscript>' . esc_html__( 'This page needs JavaScript.', 'wpyar' ) . '</noscript></div>';
	}
}
