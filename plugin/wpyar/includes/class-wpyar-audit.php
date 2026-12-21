<?php
/**
 * Audit log.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Writes and reads audit rows. Never stores tokens or codes.
 */
class WPyar_Audit {

	/**
	 * Add a row.
	 *
	 * @param string $action    Short action key.
	 * @param string $detail    Human detail (no secrets).
	 * @param int    $user_id   WP user.
	 * @param int    $device_id Device id.
	 */
	public static function log( $action, $detail = '', $user_id = 0, $device_id = 0 ) {
		global $wpdb;
		if ( 1 === wp_rand( 1, 100 ) ) {
			$wpdb->query( // phpcs:ignore WordPress.DB.DirectDatabaseQuery
				$wpdb->prepare( 'DELETE FROM ' . WPyar_DB::table( 'audit' ) . ' WHERE created_at < %s', gmdate( 'Y-m-d H:i:s', time() - 90 * DAY_IN_SECONDS ) ) // phpcs:ignore WordPress.DB.PreparedSQL.NotPrepared
			);
		}
		$wpdb->insert( // phpcs:ignore WordPress.DB.DirectDatabaseQuery.DirectQuery
			WPyar_DB::table( 'audit' ),
			array(
				'created_at' => gmdate( 'Y-m-d H:i:s' ),
				'user_id'    => (int) $user_id,
				'device_id'  => (int) $device_id,
				'action'     => substr( sanitize_key( $action ), 0, 60 ),
				'detail'     => substr( wp_strip_all_tags( $detail ), 0, 500 ),
				'ip'         => WPyar_Auth::client_ip(),
			)
		);
	}

	/**
	 * Latest rows.
	 *
	 * @param int $limit Max rows.
	 * @return array
	 */
	public static function recent( $limit = 50 ) {
		global $wpdb;
		$table = WPyar_DB::table( 'audit' );
		return $wpdb->get_results( // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
			$wpdb->prepare( "SELECT * FROM {$table} ORDER BY id DESC LIMIT %d", (int) $limit ), // phpcs:ignore WordPress.DB.PreparedSQL.InterpolatedNotPrepared
			ARRAY_A
		);
	}
}
