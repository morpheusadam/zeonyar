<?php
/**
 * Database tables.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Creates and upgrades the plugin tables.
 */
class WPyar_DB {

	const DB_VERSION = '5';

	/**
	 * Table name helper.
	 *
	 * @param string $name devices|audit|events|chat.
	 * @return string
	 */
	public static function table( $name ) {
		global $wpdb;
		return $wpdb->prefix . 'wpyar_' . $name;
	}

	/**
	 * Run the installer when the stored schema version is old.
	 */
	public static function maybe_upgrade() {
		if ( get_option( 'wpyar_db_version' ) !== self::DB_VERSION ) {
			self::install();
		}
	}

	/**
	 * Create tables.
	 */
	public static function install() {
		global $wpdb;
		require_once ABSPATH . 'wp-admin/includes/upgrade.php';
		$charset = $wpdb->get_charset_collate();
		$dev     = self::table( 'devices' );
		$audit   = self::table( 'audit' );
		$events  = self::table( 'events' );
		$chat    = self::table( 'chat' );

		dbDelta(
			"CREATE TABLE {$dev} (
			id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
			user_id bigint(20) unsigned NOT NULL,
			name varchar(120) NOT NULL DEFAULT '',
			platform varchar(20) NOT NULL DEFAULT '',
			token_hash char(64) NOT NULL,
			token_hint varchar(12) NOT NULL DEFAULT '',
			prefs longtext NULL,
			push_token varchar(500) NOT NULL DEFAULT '',
			created_at datetime NOT NULL,
			last_seen datetime NULL,
			last_ip varchar(64) NOT NULL DEFAULT '',
			revoked_at datetime NULL,
			expires_at datetime NULL,
			PRIMARY KEY  (id),
			UNIQUE KEY token_hash (token_hash),
			KEY user_id (user_id)
			) {$charset};"
		);
		dbDelta(
			"CREATE TABLE {$audit} (
			id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
			created_at datetime NOT NULL,
			user_id bigint(20) unsigned NOT NULL DEFAULT 0,
			device_id bigint(20) unsigned NOT NULL DEFAULT 0,
			action varchar(60) NOT NULL,
			detail text NULL,
			ip varchar(64) NOT NULL DEFAULT '',
			PRIMARY KEY  (id),
			KEY created_at (created_at)
			) {$charset};"
		);
		dbDelta(
			"CREATE TABLE {$events} (
			id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
			type varchar(30) NOT NULL,
			object_id bigint(20) unsigned NOT NULL DEFAULT 0,
			title varchar(200) NOT NULL DEFAULT '',
			body text NULL,
			severity varchar(10) NOT NULL DEFAULT 'info',
			target varchar(120) NOT NULL DEFAULT '',
			data longtext NULL,
			created_at datetime NOT NULL,
			PRIMARY KEY  (id),
			KEY type_id (type,id)
			) {$charset};"
		);
		dbDelta(
			"CREATE TABLE {$chat} (
			id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
			device_id bigint(20) unsigned NOT NULL,
			sender varchar(10) NOT NULL DEFAULT 'site',
			author_user_id bigint(20) unsigned NULL,
			author_name varchar(120) NOT NULL DEFAULT '',
			type varchar(10) NOT NULL DEFAULT 'text',
			title varchar(200) NULL,
			body longtext NULL,
			file_path varchar(255) NULL,
			file_name varchar(255) NULL,
			file_mime varchar(100) NULL,
			file_size bigint(20) unsigned NULL,
			created_at datetime NOT NULL,
			deleted_at datetime NULL,
			read_at datetime NULL,
			PRIMARY KEY  (id),
			KEY device_id (device_id,id)
			) {$charset};"
		);
		update_option( 'wpyar_db_version', self::DB_VERSION );
	}
}
