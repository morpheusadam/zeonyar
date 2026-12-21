<?php
/**
 * Event queue (orders, comments, forms, low stock, security, expiry, reminders) + push relay interface.
 *
 * @package ZeonYar

// phpcs:disable WordPress.Files.FileName, Generic.Files.OneObjectStructurePerFile
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Push relay contract. A later Sotun relay implements this and is returned by the `wpyar_push_relay` filter.
 */
interface WPyar_Push_Relay {

	/**
	 * Deliver one event to devices.
	 *
	 * @param array $event   Event row (id,type,object_id,title,body,created_at).
	 * @param array $devices Device rows allowed by their preferences (each has id,platform,push_token).
	 * @return void
	 */
	public function send( array $event, array $devices );
}

/**
 * Default relay: does nothing (apps poll).
 */
class WPyar_Push_Relay_Null implements WPyar_Push_Relay {

	/**
	 * No-op.
	 *
	 * @param array $event   Event.
	 * @param array $devices Devices.
	 */
	public function send( array $event, array $devices ) {} // phpcs:ignore Generic.CodeAnalysis.UnusedFunctionParameter
}

/**
 * Records events and serves them.
 */
class WPyar_Events {

	const TYPES = array( 'order', 'comment', 'form', 'low_stock', 'summary', 'security', 'expiry', 'reminder', 'chat_message', 'work' );

	const SEVERITIES = array( 'info', 'warning', 'critical' );

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'woocommerce_new_order', array( __CLASS__, 'on_order' ), 10, 1 );
		add_action( 'woocommerce_order_status_changed', array( __CLASS__, 'on_order' ), 10, 1 );
		add_action( 'wp_insert_comment', array( __CLASS__, 'on_comment' ), 10, 2 );
		add_action( 'save_post_flamingo_inbound', array( __CLASS__, 'on_flamingo' ), 10, 3 );
		add_action( 'fluentform/submission_inserted', array( __CLASS__, 'on_fluent' ), 10, 1 );
		add_action( 'wpforms_process_entry_save', array( __CLASS__, 'on_wpforms' ), 10, 4 );
		add_action( 'woocommerce_low_stock', array( __CLASS__, 'on_low_stock' ), 10, 1 );
		add_action( 'woocommerce_no_stock', array( __CLASS__, 'on_low_stock' ), 10, 1 );
		add_action( 'gform_after_submission', array( __CLASS__, 'on_gravity' ), 10, 2 );
		add_action( 'elementor_pro/forms/new_record', array( __CLASS__, 'on_elementor' ), 10, 1 );
		add_action( 'wpcf7_mail_sent', array( __CLASS__, 'on_cf7' ), 10, 1 );
		add_action( 'wpyar_form_submitted', array( __CLASS__, 'on_generic_form' ), 10, 2 );
	}

	/**
	 * Default per-device preferences.
	 *
	 * @return array
	 */
	public static function default_prefs() {
		return array(
			'types'       => array_fill_keys( self::TYPES, true ),
			'quiet_hours' => array(
				'enabled' => false,
				'from'    => '22:00',
				'to'      => '07:00',
			),
			'sound'       => true,
		);
	}

	/**
	 * Validate and normalise preferences coming from the app.
	 *
	 * @param array $in Raw input.
	 * @return array
	 */
	public static function sanitize_prefs( $in ) {
		$out = self::default_prefs();
		$in  = (array) $in;
		if ( isset( $in['types'] ) && is_array( $in['types'] ) ) {
			foreach ( self::TYPES as $t ) {
				if ( array_key_exists( $t, $in['types'] ) ) {
					$out['types'][ $t ] = (bool) $in['types'][ $t ];
				}
			}
		}
		if ( isset( $in['quiet_hours'] ) && is_array( $in['quiet_hours'] ) ) {
			$q = $in['quiet_hours'];
			if ( isset( $q['enabled'] ) ) {
				$out['quiet_hours']['enabled'] = (bool) $q['enabled'];
			}
			foreach ( array( 'from', 'to' ) as $k ) {
				if ( isset( $q[ $k ] ) && preg_match( '/^([01]\d|2[0-3]):[0-5]\d$/', (string) $q[ $k ] ) ) {
					$out['quiet_hours'][ $k ] = (string) $q[ $k ];
				}
			}
		}
		if ( isset( $in['sound'] ) ) {
			$out['sound'] = (bool) $in['sound'];
		}
		return $out;
	}

	/**
	 * Device preferences from a row.
	 *
	 * @param array $device Device row.
	 * @return array
	 */
	public static function device_prefs( $device ) {
		$p = json_decode( (string) ( $device['prefs'] ?? '' ), true );
		return self::sanitize_prefs( is_array( $p ) ? $p : array() );
	}

	/**
	 * Default severity for a type.
	 *
	 * @param string $type Event type.
	 * @return string
	 */
	public static function default_severity( $type ) {
		return in_array( $type, array( 'security', 'low_stock' ), true ) ? 'warning' : 'info';
	}

	/**
	 * Default deep-link target for a type.
	 *
	 * @param string $type      Event type.
	 * @param int    $object_id Related id.
	 * @return string
	 */
	public static function default_target( $type, $object_id ) {
		$id = (int) $object_id;
		switch ( $type ) {
			case 'order':
				return $id ? 'order:' . $id : 'orders';
			case 'comment':
				return $id ? 'comment:' . $id : 'comments';
			case 'form':
				return $id ? 'form:' . $id : 'forms';
			case 'low_stock':
				return $id ? 'product:' . $id : 'products';
			case 'security':
				return 'security';
			case 'chat_message':
				return 'chat';
			case 'work':
				return 'work';
			default:
				return 'dashboard';
		}
	}

	/**
	 * Store an event and hand it to the relay.
	 *
	 * @param string $type      One of TYPES.
	 * @param int    $object_id Related id.
	 * @param string $title     Short title.
	 * @param string $body      Short body.
	 * @param array  $extra     Optional: severity (info|warning|critical), target (deep link), i18n (fa/en title+body), users (recipient user ids; empty = everyone), devices (recipient device ids; empty = every device).
	 * @return int Event id.
	 */
	public static function record( $type, $object_id, $title, $body = '', $extra = array() ) {
		global $wpdb;
		$extra    = (array) $extra;
		$severity = isset( $extra['severity'] ) && in_array( $extra['severity'], self::SEVERITIES, true ) ? (string) $extra['severity'] : self::default_severity( $type );
		$target   = isset( $extra['target'] ) && '' !== (string) $extra['target'] ? (string) $extra['target'] : self::default_target( $type, $object_id );
		$data     = array();
		if ( ! empty( $extra['i18n'] ) && is_array( $extra['i18n'] ) ) {
			$data['i18n'] = array();
			foreach ( array( 'fa', 'en' ) as $loc ) {
				if ( isset( $extra['i18n'][ $loc ] ) && is_array( $extra['i18n'][ $loc ] ) ) {
					$data['i18n'][ $loc ] = array(
						'title' => substr( wp_strip_all_tags( (string) ( $extra['i18n'][ $loc ]['title'] ?? '' ) ), 0, 200 ),
						'body'  => substr( wp_strip_all_tags( (string) ( $extra['i18n'][ $loc ]['body'] ?? '' ) ), 0, 500 ),
					);
				}
			}
		}
		if ( ! empty( $extra['link'] ) && preg_match( '~^https?://~i', (string) $extra['link'] ) ) {
			$data['link'] = esc_url_raw( (string) $extra['link'] );
		}
		if ( ! empty( $extra['users'] ) && is_array( $extra['users'] ) ) {
			$users = array_values( array_unique( array_filter( array_map( 'intval', $extra['users'] ) ) ) );
			if ( $users ) {
				$data['users'] = $users;
			}
		}
		if ( ! empty( $extra['devices'] ) && is_array( $extra['devices'] ) ) {
			$devs = array_values( array_unique( array_filter( array_map( 'intval', $extra['devices'] ) ) ) );
			if ( $devs ) {
				$data['devices'] = $devs;
			}
		}
		$row = array(
			'type'       => $type,
			'object_id'  => (int) $object_id,
			'title'      => substr( wp_strip_all_tags( $title ), 0, 200 ),
			'body'       => substr( wp_strip_all_tags( $body ), 0, 500 ),
			'severity'   => $severity,
			'target'     => substr( sanitize_text_field( $target ), 0, 120 ),
			'created_at' => gmdate( 'Y-m-d H:i:s' ),
		);
		if ( $data ) {
			$row['data'] = wp_json_encode( $data );
		}
		$wpdb->insert( WPyar_DB::table( 'events' ), $row ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery
		$id = (int) $wpdb->insert_id;
		if ( 0 === $id % 50 ) {
			$table = WPyar_DB::table( 'events' );
			$wpdb->query( $wpdb->prepare( "DELETE FROM {$table} WHERE created_at < %s", gmdate( 'Y-m-d H:i:s', time() - 14 * DAY_IN_SECONDS ) ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		}
		$event = self::get( $id );
		do_action( 'wpyar_event_recorded', $event );
		self::relay( $event );
		return $id;
	}

	/**
	 * One event row.
	 *
	 * @param int $id Event id.
	 * @return array|null
	 */
	public static function get( $id ) {
		global $wpdb;
		$table = WPyar_DB::table( 'events' );
		return $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$table} WHERE id = %d", (int) $id ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
	}

	/**
	 * Whether the device's WP user may see events of this type (orders, leads, comments).
	 *
	 * @param array  $device Device row.
	 * @param string $type   Event type.
	 * @return bool
	 */
	public static function user_may_see( $device, $type ) {
		$caps = array(
			'order'     => 'edit_shop_orders',
			'form'      => 'edit_others_posts',
			'comment'   => 'moderate_comments',
			'low_stock' => 'edit_products',
			'summary'   => class_exists( 'WooCommerce' ) ? 'edit_shop_orders' : 'edit_others_posts', // phpcs:ignore WordPress.WP.Capabilities.Unknown
			'security'  => 'manage_options',
			'expiry'    => 'manage_options',
			'reminder'  => 'manage_options',
		);
		if ( ! isset( $caps[ $type ] ) ) {
			return true;
		}
		return user_can( (int) $device['user_id'], $caps[ $type ] );
	}

	/**
	 * Decoded `data` column of an event row.
	 *
	 * @param array $row Event row.
	 * @return array
	 */
	public static function row_data( $row ) {
		$d = json_decode( (string) ( $row['data'] ?? '' ), true );
		return is_array( $d ) ? $d : array();
	}

	/**
	 * Whether the event is addressed to the device's user (empty list = everyone).
	 *
	 * @param array $device Device row.
	 * @param array $row    Event row.
	 * @return bool
	 */
	public static function addressed_to( $device, $row ) {
		$data  = self::row_data( $row );
		$users = $data['users'] ?? array();
		$devs  = $data['devices'] ?? array();
		if ( $devs && ! in_array( (int) ( $device['id'] ?? 0 ), array_map( 'intval', $devs ), true ) ) {
			return false;
		}
		return ! $users || in_array( (int) $device['user_id'], array_map( 'intval', $users ), true );
	}

	/**
	 * Hand the event to the push relay for devices whose prefs allow the type.
	 * The `wpyar_push_dispatch` filter runs for every event (any push service can hook it);
	 * returning false there skips the built-in relay.
	 *
	 * @param array $event Event.
	 */
	private static function relay( $event ) {
		$devices = array();
		foreach ( WPyar_Auth::devices() as $d ) {
			$row = WPyar_Auth::get_device( $d['id'] );
			if ( $row && empty( $row['revoked_at'] ) && '' !== $row['push_token'] && self::user_may_see( $row, $event['type'] ) && ! empty( self::device_prefs( $row )['types'][ $event['type'] ] ) && self::addressed_to( $row, $event ) ) {
				$devices[] = array(
					'id'         => (int) $row['id'],
					'platform'   => $row['platform'],
					'push_token' => $row['push_token'],
				);
			}
		}
		/**
		 * Filter: dispatch an event to push services.
		 *
		 * @param bool  $use_builtin Return false to skip the built-in relay.
		 * @param array $payload     Public event (see docs/notifications-contract.md).
		 * @param array $devices     Eligible devices (id, platform, push_token).
		 */
		$use_builtin = apply_filters( 'wpyar_push_dispatch', true, self::public_event( $event ), $devices );
		if ( false === $use_builtin || ! $devices || ! WPyar_Menus::feature( 'push' ) ) {
			return;
		}
		$relay = apply_filters( 'wpyar_push_relay', new WPyar_Push_Relay_Null() );
		if ( $relay instanceof WPyar_Push_Relay ) {
			$relay->send( $event, $devices );
		}
	}

	/**
	 * Event as the app sees it.
	 *
	 * @param array $r Event row.
	 * @return array
	 */
	public static function public_event( $r ) {
		$data = self::row_data( $r );
		return array(
			'id'         => (int) $r['id'],
			'type'       => $r['type'],
			'category'   => 'chat_message' === $r['type'] ? 'chat' : $r['type'],
			'object_id'  => (int) $r['object_id'],
			'severity'   => in_array( $r['severity'] ?? '', self::SEVERITIES, true ) ? $r['severity'] : 'info',
			'title'      => $r['title'],
			'body'       => (string) $r['body'],
			'target'     => '' !== (string) ( $r['target'] ?? '' ) ? (string) $r['target'] : self::default_target( $r['type'], (int) $r['object_id'] ),
			'i18n'       => $data['i18n'] ?? null,
			'created_at' => $r['created_at'],
		);
	}

	/**
	 * Events newer than $since, filtered by the device prefs.
	 *
	 * @param int   $since  Last seen event id.
	 * @param array $device Device row.
	 * @param int   $limit  Max rows.
	 * @return array{events:array,next:int}
	 */
	public static function since( $since, $device, $limit = 100 ) {
		global $wpdb;
		$table = WPyar_DB::table( 'events' );
		$rows  = $wpdb->get_results( $wpdb->prepare( "SELECT * FROM {$table} WHERE id > %d ORDER BY id ASC LIMIT %d", (int) $since, (int) $limit ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		$types = self::device_prefs( $device )['types'];
		$next  = (int) $since;
		$out   = array();
		foreach ( (array) $rows as $r ) {
			$next = max( $next, (int) $r['id'] );
			if ( ! empty( $types[ $r['type'] ] ) && self::user_may_see( $device, $r['type'] ) && self::addressed_to( $device, $r ) ) {
				$out[] = self::public_event( $r );
			}
		}
		return array(
			'events' => $out,
			'next'   => $next,
			'icon'   => WPyar_Rest_Core::logo_url(),
		);
	}

	/**
	 * Woo order created or its status changed (notified once, only for the chosen statuses).
	 *
	 * @param int $order_id Order id.
	 */
	public static function on_order( $order_id ) {
		WPyar_Notify::order_event( $order_id );
	}

	/**
	 * Comment inserted.
	 *
	 * @param int        $id      Comment id.
	 * @param WP_Comment $comment Comment.
	 */
	public static function on_comment( $id, $comment ) {
		WPyar_Notify::comment_event( $id, $comment );
	}

	/**
	 * Flamingo inbound message (Contact Form 7).
	 *
	 * @param int     $post_id Post id.
	 * @param WP_Post $post    Post.
	 * @param bool    $update  Is update.
	 */
	public static function on_flamingo( $post_id, $post, $update ) {
		if ( ! $update ) {
			WPyar_Notify::form_event( 'cf7', (string) $post->post_title, $post_id );
		}
	}

	/**
	 * Fluent Forms submission.
	 *
	 * @param int $id Submission id.
	 */
	public static function on_fluent( $id ) {
		WPyar_Notify::form_event( 'fluent', '', (int) $id );
	}

	/**
	 * WPForms entry.
	 *
	 * @param array $fields    Fields.
	 * @param array $entry     Entry.
	 * @param int   $form_id   Form id.
	 * @param array $form_data Form data.
	 */
	public static function on_wpforms( $fields, $entry, $form_id, $form_data = array() ) {
		unset( $fields, $entry );
		WPyar_Notify::form_event( 'wpforms', (string) ( $form_data['settings']['form_title'] ?? '' ), (int) $form_id );
	}

	/**
	 * Gravity Forms entry.
	 *
	 * @param array $entry Entry.
	 * @param array $form  Form.
	 */
	public static function on_gravity( $entry, $form ) {
		WPyar_Notify::form_event( 'gravity', (string) ( is_array( $form ) ? ( $form['title'] ?? '' ) : '' ), (int) ( is_array( $entry ) ? ( $entry['id'] ?? 0 ) : 0 ) );
	}

	/**
	 * Elementor Pro form record.
	 *
	 * @param object $record Form record.
	 */
	public static function on_elementor( $record ) {
		$name = is_object( $record ) && method_exists( $record, 'get_form_settings' ) ? (string) $record->get_form_settings( 'form_name' ) : '';
		WPyar_Notify::form_event( 'elementor', $name, 0 );
	}

	/**
	 * Contact Form 7 mail sent (only when Flamingo is not storing messages, to avoid a double event).
	 *
	 * @param object $form CF7 form.
	 */
	public static function on_cf7( $form ) {
		if ( class_exists( 'Flamingo_Inbound_Message' ) ) {
			return;
		}
		WPyar_Notify::form_event( 'cf7', is_object( $form ) && method_exists( $form, 'title' ) ? (string) $form->title() : '', is_object( $form ) && method_exists( $form, 'id' ) ? (int) $form->id() : 0 );
	}

	/**
	 * Generic hook: do_action( 'wpyar_form_submitted', 'Form name', $entry_id ).
	 *
	 * @param string $name  Form name.
	 * @param int    $entry Entry id.
	 */
	public static function on_generic_form( $name = '', $entry = 0 ) {
		WPyar_Notify::form_event( 'generic', (string) $name, (int) $entry );
	}

	/**
	 * Low or no stock.
	 *
	 * @param WC_Product $product Product.
	 */
	public static function on_low_stock( $product ) {
		$key = 'wpyar_ls_' . $product->get_id() . '_' . gmdate( 'Ymd' );
		if ( get_transient( $key ) ) {
			return;
		}
		set_transient( $key, 1, DAY_IN_SECONDS );
		$qty = (int) wc_stock_amount( $product->get_stock_quantity() );
		WPyar_Notify::emit(
			'low_stock',
			$product->get_id(),
			WPyar_Notify::msg( 'Low stock: %s', $product->get_name() ),
			array(
				'fa' => WPyar_Work::fa_digits( $qty ),
				'en' => (string) $qty,
			)
		);
	}
}
