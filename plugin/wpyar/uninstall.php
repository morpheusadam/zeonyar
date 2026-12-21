<?php
/**
 * Uninstall: remove tables, options and transients (every site on multisite).
 *
 * @package ZeonYar
 */

if ( ! defined( 'WP_UNINSTALL_PLUGIN' ) ) {
	exit;
}

/**
 * Remove the plugin data of the current site.
 */
function wpyar_uninstall_site() {
	global $wpdb;
	foreach ( array( 'devices', 'audit', 'events', 'chat', 'checklists', 'checklist_items', 'invoices' ) as $name ) {
		$wpdb->query( 'DROP TABLE IF EXISTS ' . $wpdb->prefix . 'wpyar_' . $name ); // phpcs:ignore WordPress.DB
	}
	$wpyar_up = wp_upload_dir( null, false );
	if ( ! empty( $wpyar_up['basedir'] ) && is_dir( $wpyar_up['basedir'] . '/wpyar-chat' ) ) {
		$wpyar_it = new RecursiveIteratorIterator( new RecursiveDirectoryIterator( $wpyar_up['basedir'] . '/wpyar-chat', FilesystemIterator::SKIP_DOTS ), RecursiveIteratorIterator::CHILD_FIRST );
		foreach ( $wpyar_it as $wpyar_f ) {
			$wpyar_f->isDir() ? rmdir( $wpyar_f->getPathname() ) : unlink( $wpyar_f->getPathname() ); // phpcs:ignore WordPress.WP.AlternativeFunctions
		}
		rmdir( $wpyar_up['basedir'] . '/wpyar-chat' ); // phpcs:ignore WordPress.WP.AlternativeFunctions
	}
	foreach ( array( 'wpyar_daily_summary', 'wpyar_security_scan', 'wpyar_notify_daily' ) as $hook ) {
		wp_clear_scheduled_hook( $hook );
	}
	wp_unschedule_hook( 'wpyar_mirror_send' );
	delete_metadata( 'user', 0, 'wpyar_known_ips', '', true );
	$wpdb->query( // phpcs:ignore WordPress.DB
		"DELETE FROM {$wpdb->options} WHERE option_name LIKE 'wpyar\_%' OR option_name LIKE '\_transient\_wpyar\_%' OR option_name LIKE '\_transient\_timeout\_wpyar\_%'"
	);
}

if ( is_multisite() ) {
	$wpyar_blogs = get_sites(
		array(
			'fields' => 'ids',
			'number' => 0,
		)
	);
	foreach ( $wpyar_blogs as $wpyar_blog ) {
		switch_to_blog( $wpyar_blog );
		wpyar_uninstall_site();
		restore_current_blog();
	}
} else {
	wpyar_uninstall_site();
}
