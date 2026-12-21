<?php
/**
 * Dashboard-to-app chat: one conversation per paired device.
 *
 * App side: REST routes in `wpyar/v1` (device token). Dashboard side: REST routes in
 * `wpyar-admin/v1` (cookie + nonce, `manage_options`). Files live in
 * `uploads/wpyar-chat/<random>/` behind a deny rule and are served only through the
 * authenticated endpoints.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Chat storage, REST API (app + dashboard) and feed events.
 */
class WPyar_Chat {

	const ADMIN_NS  = 'wpyar-admin/v1';
	const DIR       = 'wpyar-chat';
	const MAX_BODY  = 4000;
	const MAX_TITLE = 200;

	/**
	 * Raw file response being served (identity check in the serve filter).
	 *
	 * @var WP_REST_Response|null
	 */
	private static $raw = null;

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
		add_action( 'admin_notices', array( __CLASS__, 'unread_notice' ) );
		add_action( 'admin_enqueue_scripts', array( __CLASS__, 'heartbeat_enqueue' ) );
		add_filter( 'heartbeat_received', array( __CLASS__, 'heartbeat_received' ), 10, 2 );
		add_action( 'admin_footer', array( __CLASS__, 'heartbeat_js' ) );
		add_filter( 'rest_pre_serve_request', array( __CLASS__, 'serve_raw' ), 10, 3 );
	}

	/**
	 * Capability needed to use the dashboard side (filterable).
	 *
	 * @return string
	 */
	public static function cap() {
		return (string) apply_filters( 'wpyar_chat_capability', 'manage_options' );
	}

	/**
	 * Permission callback of the dashboard routes.
	 *
	 * @return bool
	 */
	public static function admin_can() {
		return is_user_logged_in() && current_user_can( self::cap() );
	}

	/**
	 * Largest accepted file in bytes (filterable).
	 *
	 * @return int
	 */
	public static function max_bytes() {
		return max( 1024, (int) apply_filters( 'wpyar_chat_max_bytes', 10 * MB_IN_BYTES ) );
	}

	/**
	 * Accepted file types: extension => array( canonical mime, accepted detected mimes (trailing * = prefix) ).
	 *
	 * @return array
	 */
	public static function allowed_types() {
		$office_zip = array( 'application/zip', 'application/x-zip', 'application/x-zip-compressed', 'application/octet-stream' );
		$ole        = array( 'application/x-ole-storage', 'application/CDFV2', 'application/vnd.ms-office', 'application/octet-stream' );
		$types      = array(
			'jpg'  => array( 'image/jpeg', array( 'image/jpeg' ) ),
			'jpeg' => array( 'image/jpeg', array( 'image/jpeg' ) ),
			'png'  => array( 'image/png', array( 'image/png' ) ),
			'gif'  => array( 'image/gif', array( 'image/gif' ) ),
			'webp' => array( 'image/webp', array( 'image/webp' ) ),
			'pdf'  => array( 'application/pdf', array( 'application/pdf' ) ),
			'txt'  => array( 'text/plain', array( 'text/*' ) ),
			'csv'  => array( 'text/csv', array( 'text/*', 'application/csv' ) ),
			'zip'  => array( 'application/zip', array( 'application/zip', 'application/x-zip-compressed', 'application/x-zip' ) ),
			'doc'  => array( 'application/msword', array_merge( array( 'application/msword' ), $ole ) ),
			'xls'  => array( 'application/vnd.ms-excel', array_merge( array( 'application/vnd.ms-excel' ), $ole ) ),
			'ppt'  => array( 'application/vnd.ms-powerpoint', array_merge( array( 'application/vnd.ms-powerpoint' ), $ole ) ),
			'docx' => array( 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', array_merge( array( 'application/vnd.openxmlformats-officedocument.*' ), $office_zip ) ),
			'xlsx' => array( 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', array_merge( array( 'application/vnd.openxmlformats-officedocument.*' ), $office_zip ) ),
			'pptx' => array( 'application/vnd.openxmlformats-officedocument.presentationml.presentation', array_merge( array( 'application/vnd.openxmlformats-officedocument.*' ), $office_zip ) ),
			'odt'  => array( 'application/vnd.oasis.opendocument.text', array_merge( array( 'application/vnd.oasis.opendocument.*' ), $office_zip ) ),
			'ods'  => array( 'application/vnd.oasis.opendocument.spreadsheet', array_merge( array( 'application/vnd.oasis.opendocument.*' ), $office_zip ) ),
		);
		return (array) apply_filters( 'wpyar_chat_allowed_types', $types );
	}

	// -----------------------------------------------------------------
	// Storage.
	// -----------------------------------------------------------------

	/**
	 * Table name.
	 *
	 * @return string
	 */
	private static function table() {
		return WPyar_DB::table( 'chat' );
	}

	/**
	 * One message row.
	 *
	 * @param int $id Message id.
	 * @return array|null
	 */
	public static function get( $id ) {
		global $wpdb;
		$t = self::table();
		return $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE id = %d", (int) $id ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
	}

	/**
	 * Messages of a conversation. before_id pages back, after_id syncs forward, neither returns the latest page. Always ascending.
	 *
	 * @param int $device_id Device id.
	 * @param int $after     Only ids greater than this.
	 * @param int $before    Only ids lower than this.
	 * @param int $limit     1-100.
	 * @return array Rows.
	 */
	public static function messages( $device_id, $after = 0, $before = 0, $limit = 50 ) {
		global $wpdb;
		$t     = self::table();
		$limit = max( 1, min( 100, (int) $limit ) );
		if ( $after > 0 && $before <= 0 ) {
			$rows = $wpdb->get_results( $wpdb->prepare( "SELECT * FROM {$t} WHERE device_id = %d AND id > %d ORDER BY id ASC LIMIT %d", (int) $device_id, (int) $after, $limit ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
			return is_array( $rows ) ? $rows : array();
		}
		if ( $before > 0 ) {
			$rows = $wpdb->get_results( $wpdb->prepare( "SELECT * FROM {$t} WHERE device_id = %d AND id < %d ORDER BY id DESC LIMIT %d", (int) $device_id, (int) $before, $limit ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		} else {
			$rows = $wpdb->get_results( $wpdb->prepare( "SELECT * FROM {$t} WHERE device_id = %d ORDER BY id DESC LIMIT %d", (int) $device_id, $limit ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		}
		return array_reverse( is_array( $rows ) ? $rows : array() );
	}

	/**
	 * Latest message of a conversation (for the device list).
	 *
	 * @param int $device_id Device id.
	 * @return array|null
	 */
	public static function last_message( $device_id ) {
		global $wpdb;
		$t = self::table();
		return $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE device_id = %d ORDER BY id DESC LIMIT 1", (int) $device_id ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
	}

	/**
	 * Unread count of one side of a conversation.
	 *
	 * @param int    $device_id Device id.
	 * @param string $sender    Sender whose messages are counted: 'site' (unread by the app) or 'app' (unread by the dashboard).
	 * @return int
	 */
	public static function unread( $device_id, $sender ) {
		global $wpdb;
		$t = self::table();
		return (int) $wpdb->get_var( $wpdb->prepare( "SELECT COUNT(*) FROM {$t} WHERE device_id = %d AND sender = %s AND read_at IS NULL AND deleted_at IS NULL", (int) $device_id, 'app' === $sender ? 'app' : 'site' ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
	}

	/**
	 * Messages from apps that the dashboard has not read yet (active devices only).
	 *
	 * @return int
	 */
	public static function unread_total() {
		global $wpdb;
		$t = self::table();
		$d = WPyar_DB::table( 'devices' );
		// Table names come from $wpdb->prefix via WPyar_DB::table(); no user input.
		return (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$t} c INNER JOIN {$d} d ON d.id = c.device_id AND d.revoked_at IS NULL WHERE c.sender = 'app' AND c.read_at IS NULL AND c.deleted_at IS NULL" ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.NotPrepared,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
	}

	/**
	 * Mark messages of one sender up to an id as read.
	 *
	 * @param int    $device_id Device id.
	 * @param string $sender    'site' (read by the app) or 'app' (read by the dashboard).
	 * @param int    $last_id   Highest id to mark.
	 */
	public static function mark_read( $device_id, $sender, $last_id ) {
		global $wpdb;
		$t = self::table();
		$wpdb->query( $wpdb->prepare( "UPDATE {$t} SET read_at = %s WHERE device_id = %d AND sender = %s AND id <= %d AND read_at IS NULL", gmdate( 'Y-m-d H:i:s' ), (int) $device_id, 'app' === $sender ? 'app' : 'site', (int) $last_id ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
	}

	/**
	 * Insert a message and, for site messages, emit the feed event.
	 *
	 * @param int    $device_id Device id (the conversation).
	 * @param string $sender    'site' or 'app'.
	 * @param array  $f         type, title, body, author_user_id, author_name, file (path,name,mime,size).
	 * @return array|WP_Error Message row.
	 */
	public static function add( $device_id, $sender, $f ) {
		global $wpdb;
		$type  = in_array( $f['type'] ?? 'text', array( 'text', 'image', 'file', 'update' ), true ) ? $f['type'] : 'text';
		$title = isset( $f['title'] ) && '' !== trim( (string) $f['title'] ) ? self::cut( sanitize_text_field( (string) $f['title'] ), self::MAX_TITLE ) : null;
		$body  = self::cut( trim( sanitize_textarea_field( (string) ( $f['body'] ?? '' ) ) ), self::MAX_BODY );
		$file  = $f['file'] ?? null;
		if ( 'update' === $type && null === $title ) {
			return new WP_Error( 'wpyar_chat_title', __( 'An update needs a title.', 'wpyar' ), array( 'status' => 400 ) );
		}
		if ( in_array( $type, array( 'text', 'update' ), true ) && '' === $body && ! ( 'update' === $type && null !== $title ) ) {
			return new WP_Error( 'wpyar_chat_empty', __( 'The message is empty.', 'wpyar' ), array( 'status' => 400 ) );
		}
		if ( in_array( $type, array( 'image', 'file' ), true ) && empty( $file['path'] ) ) {
			return new WP_Error( 'wpyar_chat_nofile', __( 'No file was sent.', 'wpyar' ), array( 'status' => 400 ) );
		}
		$row = array(
			'device_id'      => (int) $device_id,
			'sender'         => 'app' === $sender ? 'app' : 'site',
			'author_user_id' => ! empty( $f['author_user_id'] ) ? (int) $f['author_user_id'] : null,
			'author_name'    => self::cut( sanitize_text_field( (string) ( $f['author_name'] ?? '' ) ), 120 ),
			'type'           => $type,
			'title'          => $title,
			'body'           => $body,
			'file_path'      => $file ? (string) $file['path'] : null,
			'file_name'      => $file ? (string) $file['name'] : null,
			'file_mime'      => $file ? (string) $file['mime'] : null,
			'file_size'      => $file ? (int) $file['size'] : null,
			'created_at'     => gmdate( 'Y-m-d H:i:s' ),
		);
		$ok  = $wpdb->insert( self::table(), $row ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery
		if ( ! $ok ) {
			return new WP_Error( 'wpyar_chat_db', __( 'The message could not be saved.', 'wpyar' ), array( 'status' => 500 ) );
		}
		$msg = self::get( (int) $wpdb->insert_id );
		if ( 'site' === $msg['sender'] ) {
			self::emit( $msg );
		}
		return $msg;
	}

	/**
	 * Turn a message into a tombstone and remove its file.
	 *
	 * @param array $row Message row.
	 */
	public static function tombstone( $row ) {
		global $wpdb;
		self::remove_file( $row );
		$wpdb->update( // phpcs:ignore WordPress.DB.DirectDatabaseQuery
			self::table(),
			array(
				'deleted_at' => gmdate( 'Y-m-d H:i:s' ),
				'body'       => '',
				'title'      => null,
				'file_path'  => null,
				'file_name'  => null,
				'file_mime'  => null,
				'file_size'  => null,
			),
			array( 'id' => (int) $row['id'] )
		);
	}

	/**
	 * Delete every conversation of a device (used when a device is removed).
	 *
	 * @param int $device_id Device id.
	 */
	public static function purge_device( $device_id ) {
		global $wpdb;
		$t    = self::table();
		$rows = $wpdb->get_results( $wpdb->prepare( "SELECT * FROM {$t} WHERE device_id = %d AND file_path IS NOT NULL", (int) $device_id ), ARRAY_A ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery,WordPress.DB.PreparedSQL.InterpolatedNotPrepared
		foreach ( (array) $rows as $r ) {
			self::remove_file( $r );
		}
		$wpdb->delete( $t, array( 'device_id' => (int) $device_id ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery
	}

	/**
	 * Shorten a string by characters.
	 *
	 * @param string $s   Text.
	 * @param int    $max Max characters.
	 * @return string
	 */
	private static function cut( $s, $max ) {
		return mb_strlen( $s ) > $max ? mb_substr( $s, 0, $max ) : $s;
	}

	/**
	 * ISO 8601 UTC from a MySQL UTC datetime.
	 *
	 * @param string|null $mysql Datetime.
	 * @return string|null
	 */
	private static function iso( $mysql ) {
		return $mysql ? str_replace( ' ', 'T', $mysql ) . 'Z' : null;
	}

	/**
	 * Public message shape.
	 *
	 * @param array  $r   Row.
	 * @param string $ctx 'app' (device token URLs) or 'admin' (cookie + nonce URLs).
	 * @return array
	 */
	public static function format( $r, $ctx = 'app' ) {
		$deleted = ! empty( $r['deleted_at'] );
		$file    = null;
		if ( ! $deleted && ! empty( $r['file_path'] ) ) {
			$url  = 'admin' === $ctx
				? add_query_arg( '_wpnonce', wp_create_nonce( 'wp_rest' ), rest_url( self::ADMIN_NS . '/chat/file/' . (int) $r['id'] ) )
				: rest_url( WPYAR_NS . '/chat/file/' . (int) $r['id'] );
			$file = array(
				'name' => (string) $r['file_name'],
				'mime' => (string) $r['file_mime'],
				'size' => (int) $r['file_size'],
				'url'  => $url,
			);
		}
		return array(
			'id'         => (int) $r['id'],
			'sender'     => (string) $r['sender'],
			'author'     => (string) $r['author_name'],
			'type'       => (string) $r['type'],
			'title'      => $deleted || null === $r['title'] || '' === $r['title'] ? null : (string) $r['title'],
			'body'       => $deleted ? '' : (string) $r['body'],
			'file'       => $file,
			'created_at' => self::iso( $r['created_at'] ),
			'deleted'    => $deleted,
			'read'       => ! empty( $r['read_at'] ),
		);
	}

	// -----------------------------------------------------------------
	// Files.
	// -----------------------------------------------------------------

	/**
	 * Base folder of chat files (created with its deny rules on first use).
	 *
	 * @return string Absolute path, no trailing slash ('' on failure).
	 */
	public static function base_dir() {
		$up   = wp_upload_dir( null, false );
		$base = rtrim( (string) $up['basedir'], '/\\' ) . '/' . self::DIR;
		if ( ! is_dir( $base ) && ! wp_mkdir_p( $base ) ) {
			return '';
		}
		if ( ! file_exists( $base . '/index.php' ) ) {
			file_put_contents( $base . '/index.php', "<?php\n// Silence is golden.\n" ); // phpcs:ignore WordPress.WP.AlternativeFunctions
		}
		if ( ! file_exists( $base . '/.htaccess' ) ) {
			file_put_contents( $base . '/.htaccess', "<IfModule mod_authz_core.c>\nRequire all denied\n</IfModule>\n<IfModule !mod_authz_core.c>\nOrder allow,deny\nDeny from all\n</IfModule>\n" ); // phpcs:ignore WordPress.WP.AlternativeFunctions
		}
		return $base;
	}

	/**
	 * Whether a detected mime is accepted by a pattern list.
	 *
	 * @param string $mime     Detected mime.
	 * @param array  $patterns Patterns (trailing * = prefix).
	 * @return bool
	 */
	private static function mime_ok( $mime, $patterns ) {
		foreach ( $patterns as $p ) {
			if ( '*' === substr( $p, -1 ) ? 0 === strpos( $mime, substr( $p, 0, -1 ) ) : $mime === $p ) {
				return true;
			}
		}
		return false;
	}

	/**
	 * Validate an uploaded file and store it.
	 *
	 * @param array $file $_FILES-style entry (name, tmp_name, size, error).
	 * @return array|WP_Error path (relative), name, mime, size, image(bool).
	 */
	public static function store_upload( $file ) {
		if ( ! is_array( $file ) || empty( $file['tmp_name'] ) || ! empty( $file['error'] ) ) {
			return new WP_Error( 'wpyar_chat_nofile', __( 'No file was sent.', 'wpyar' ), array( 'status' => 400 ) );
		}
		$size = (int) ( $file['size'] ?? 0 );
		if ( $size <= 0 || ! is_readable( $file['tmp_name'] ) ) {
			return new WP_Error( 'wpyar_chat_nofile', __( 'The file is empty.', 'wpyar' ), array( 'status' => 400 ) );
		}
		if ( $size > self::max_bytes() ) {
			return new WP_Error( 'wpyar_chat_too_big', __( 'The file is too large.', 'wpyar' ), array( 'status' => 413 ) );
		}
		$name  = sanitize_file_name( wp_basename( (string) ( $file['name'] ?? 'file' ) ) );
		$ext   = strtolower( pathinfo( $name, PATHINFO_EXTENSION ) );
		$types = self::allowed_types();
		if ( '' === $ext || ! isset( $types[ $ext ] ) ) {
			return new WP_Error( 'wpyar_chat_bad_type', __( 'This file type is not allowed.', 'wpyar' ), array( 'status' => 415 ) );
		}
		$detected = '';
		if ( function_exists( 'finfo_open' ) ) {
			$fi = finfo_open( FILEINFO_MIME_TYPE );
			if ( $fi ) {
				$detected = (string) finfo_file( $fi, $file['tmp_name'] );
				finfo_close( $fi );
			}
		}
		if ( '' === $detected || ! self::mime_ok( $detected, $types[ $ext ][1] ) ) {
			return new WP_Error( 'wpyar_chat_bad_type', __( 'This file type is not allowed.', 'wpyar' ), array( 'status' => 415 ) );
		}
		$base = self::base_dir();
		if ( '' === $base ) {
			return new WP_Error( 'wpyar_chat_storage', __( 'The upload folder is not writable.', 'wpyar' ), array( 'status' => 500 ) );
		}
		$rand = bin2hex( random_bytes( 12 ) );
		$dir  = $base . '/' . $rand;
		if ( ! wp_mkdir_p( $dir ) ) {
			return new WP_Error( 'wpyar_chat_storage', __( 'The upload folder is not writable.', 'wpyar' ), array( 'status' => 500 ) );
		}
		file_put_contents( $dir . '/index.php', "<?php\n// Silence is golden.\n" ); // phpcs:ignore WordPress.WP.AlternativeFunctions
		$dest  = $dir . '/file.' . $ext;
		$moved = false;
		if ( is_uploaded_file( $file['tmp_name'] ) ) {
			$moved = move_uploaded_file( $file['tmp_name'], $dest );
		} elseif ( apply_filters( 'wpyar_chat_trust_tmp', false ) ) {
			$moved = copy( $file['tmp_name'], $dest ); // phpcs:ignore WordPress.WP.AlternativeFunctions
		}
		if ( ! $moved ) {
			@unlink( $dir . '/index.php' ); // phpcs:ignore WordPress.PHP.NoSilencedErrors,WordPress.WP.AlternativeFunctions
			@rmdir( $dir ); // phpcs:ignore WordPress.PHP.NoSilencedErrors,WordPress.WP.AlternativeFunctions
			return new WP_Error( 'wpyar_chat_storage', __( 'The file could not be stored.', 'wpyar' ), array( 'status' => 500 ) );
		}
		@chmod( $dest, 0644 ); // phpcs:ignore WordPress.PHP.NoSilencedErrors,WordPress.WP.AlternativeFunctions
		$mime = $types[ $ext ][0];
		return array(
			'path'  => $rand . '/file.' . $ext,
			'name'  => self::cut( $name, 200 ),
			'mime'  => $mime,
			'size'  => $size,
			'image' => 0 === strpos( $mime, 'image/' ),
		);
	}

	/**
	 * Absolute path of a message's file, only when it is inside the chat folder.
	 *
	 * @param array $row Message row.
	 * @return string '' when missing.
	 */
	public static function abs_path( $row ) {
		if ( empty( $row['file_path'] ) ) {
			return '';
		}
		$base = self::base_dir();
		if ( '' === $base ) {
			return '';
		}
		$real = realpath( $base . '/' . $row['file_path'] );
		$root = realpath( $base );
		if ( ! $real || ! $root || 0 !== strpos( $real, $root . DIRECTORY_SEPARATOR ) || ! is_file( $real ) ) {
			return '';
		}
		return $real;
	}

	/**
	 * Remove a message's file and its folder.
	 *
	 * @param array $row Message row.
	 */
	private static function remove_file( $row ) {
		$path = self::abs_path( $row );
		if ( '' === $path ) {
			return;
		}
		@unlink( $path ); // phpcs:ignore WordPress.PHP.NoSilencedErrors,WordPress.WP.AlternativeFunctions
		$dir = dirname( $path );
		@unlink( $dir . '/index.php' ); // phpcs:ignore WordPress.PHP.NoSilencedErrors,WordPress.WP.AlternativeFunctions
		@rmdir( $dir ); // phpcs:ignore WordPress.PHP.NoSilencedErrors,WordPress.WP.AlternativeFunctions
	}

	/**
	 * Response carrying a message's file bytes.
	 *
	 * @param array $row Message row.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function file_response( $row ) {
		$path = empty( $row['deleted_at'] ) ? self::abs_path( $row ) : '';
		if ( '' === $path ) {
			return new WP_Error( 'wpyar_chat_nofile', __( 'File not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		$bytes = file_get_contents( $path ); // phpcs:ignore WordPress.WP.AlternativeFunctions
		if ( false === $bytes ) {
			return new WP_Error( 'wpyar_chat_nofile', __( 'File not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		$inline = 0 === strpos( (string) $row['file_mime'], 'image/' );
		$fname  = str_replace( array( '"', '\\', "\r", "\n" ), '', (string) $row['file_name'] );
		$res    = new WP_REST_Response( $bytes, 200 );
		$res->header( 'Content-Type', (string) $row['file_mime'] );
		$res->header( 'Content-Length', (string) strlen( $bytes ) );
		$res->header( 'Content-Disposition', ( $inline ? 'inline' : 'attachment' ) . '; filename="' . $fname . '"; filename*=UTF-8\'\'' . rawurlencode( $fname ) );
		$res->header( 'X-Content-Type-Options', 'nosniff' );
		$res->header( 'Cache-Control', 'private, max-age=3600' );
		self::$raw = $res;
		return $res;
	}

	/**
	 * Write the raw bytes of a file response instead of JSON.
	 *
	 * @param bool             $served  Already served.
	 * @param WP_HTTP_Response $result  Response.
	 * @param WP_REST_Request  $request Request.
	 * @return bool
	 */
	public static function serve_raw( $served, $result, $request ) {
		unset( $request );
		if ( null !== self::$raw && $result === self::$raw ) {
			self::$raw = null;
			echo $result->get_data(); // phpcs:ignore WordPress.Security.EscapeOutput
			return true;
		}
		return $served;
	}

	// -----------------------------------------------------------------
	// Feed event.
	// -----------------------------------------------------------------

	/**
	 * Short preview of a message, bilingual.
	 *
	 * @param array $m Message row.
	 * @return array{fa:string,en:string}
	 */
	public static function preview( $m ) {
		if ( ! empty( $m['file_name'] ) ) {
			$p = '📎 ' . $m['file_name'];
			return array(
				'fa' => $p,
				'en' => $p,
			);
		}
		if ( 'update' === $m['type'] ) {
			return WPyar_Notify::msg( 'Update: %s', (string) $m['title'] );
		}
		$b = self::cut( preg_replace( '/\s+/u', ' ', (string) $m['body'] ), 140 );
		return array(
			'fa' => $b,
			'en' => $b,
		);
	}

	/**
	 * Emit the `chat_message` feed event for a site message (honours the notification setting).
	 *
	 * @param array $m Message row.
	 * @return int Event id (0 when off).
	 */
	private static function emit( $m ) {
		$s = WPyar_Notify::settings();
		if ( isset( $s['chat'] ) && empty( $s['chat']['enabled'] ) ) {
			return 0;
		}
		$p = self::preview( $m );
		return WPyar_Events::record(
			'chat_message',
			(int) $m['id'],
			(string) $m['author_name'],
			$p['en'],
			array(
				'target'  => 'chat',
				'devices' => array( (int) $m['device_id'] ),
				'i18n'    => array(
					'fa' => array(
						'title' => (string) $m['author_name'],
						'body'  => $p['fa'],
					),
					'en' => array(
						'title' => (string) $m['author_name'],
						'body'  => $p['en'],
					),
				),
			)
		);
	}

	// -----------------------------------------------------------------
	// Routes.
	// -----------------------------------------------------------------

	/**
	 * Register app and dashboard routes.
	 */
	public static function routes() {
		$guard = WPyar_Auth::guard();
		$id    = array(
			'type'     => 'integer',
			'required' => true,
		);
		// App side (wpyar/v1, device token).
		register_rest_route(
			WPYAR_NS,
			'/chat/messages',
			array(
				array(
					'methods'             => 'GET',
					'callback'            => array( __CLASS__, 'app_list' ),
					'permission_callback' => $guard,
					'args'                => array(
						'after_id'  => array(
							'type'    => 'integer',
							'default' => 0,
						),
						'before_id' => array( 'type' => 'integer' ),
						'limit'     => array(
							'type'    => 'integer',
							'default' => 50,
						),
					),
				),
				array(
					'methods'             => 'POST',
					'callback'            => array( __CLASS__, 'app_send' ),
					'permission_callback' => $guard,
				),
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/chat/upload',
			array(
				'methods'             => 'POST',
				'callback'            => array( __CLASS__, 'app_upload' ),
				'permission_callback' => $guard,
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/chat/messages/(?P<id>\d+)',
			array(
				'methods'             => 'DELETE',
				'callback'            => array( __CLASS__, 'app_delete' ),
				'permission_callback' => $guard,
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/chat/read',
			array(
				'methods'             => 'POST',
				'callback'            => array( __CLASS__, 'app_read' ),
				'permission_callback' => $guard,
			)
		);
		register_rest_route(
			WPYAR_NS,
			'/chat/file/(?P<id>\d+)',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'app_file' ),
				'permission_callback' => $guard,
			)
		);

		// Dashboard side (wpyar-admin/v1, cookie + nonce).
		$can = array( __CLASS__, 'admin_can' );
		register_rest_route(
			self::ADMIN_NS,
			'/chat/devices',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'admin_devices' ),
				'permission_callback' => $can,
			)
		);
		register_rest_route(
			self::ADMIN_NS,
			'/chat/messages',
			array(
				array(
					'methods'             => 'GET',
					'callback'            => array( __CLASS__, 'admin_list' ),
					'permission_callback' => $can,
					'args'                => array(
						'device_id' => $id,
						'after_id'  => array(
							'type'    => 'integer',
							'default' => 0,
						),
						'before_id' => array( 'type' => 'integer' ),
						'limit'     => array(
							'type'    => 'integer',
							'default' => 50,
						),
					),
				),
				array(
					'methods'             => 'POST',
					'callback'            => array( __CLASS__, 'admin_send' ),
					'permission_callback' => $can,
				),
			)
		);
		register_rest_route(
			self::ADMIN_NS,
			'/chat/upload',
			array(
				'methods'             => 'POST',
				'callback'            => array( __CLASS__, 'admin_upload' ),
				'permission_callback' => $can,
			)
		);
		register_rest_route(
			self::ADMIN_NS,
			'/chat/messages/(?P<id>\d+)',
			array(
				'methods'             => 'DELETE',
				'callback'            => array( __CLASS__, 'admin_delete' ),
				'permission_callback' => $can,
			)
		);
		register_rest_route(
			self::ADMIN_NS,
			'/chat/read',
			array(
				'methods'             => 'POST',
				'callback'            => array( __CLASS__, 'admin_read' ),
				'permission_callback' => $can,
			)
		);
		register_rest_route(
			self::ADMIN_NS,
			'/chat/unread',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'admin_unread' ),
				'permission_callback' => $can,
			)
		);
		register_rest_route(
			self::ADMIN_NS,
			'/chat/file/(?P<id>\d+)',
			array(
				'methods'             => 'GET',
				'callback'            => array( __CLASS__, 'admin_file' ),
				'permission_callback' => $can,
			)
		);
	}

	// -----------------------------------------------------------------
	// App callbacks.
	// -----------------------------------------------------------------

	/**
	 * Current device id.
	 *
	 * @return int
	 */
	private static function dev_id() {
		$d = WPyar_Auth::current_device();
		return $d ? (int) $d['id'] : 0;
	}

	/**
	 * Author name shown for the app user.
	 *
	 * @return string
	 */
	private static function app_author() {
		$u = wp_get_current_user();
		if ( $u && $u->exists() && '' !== $u->display_name ) {
			return (string) $u->display_name;
		}
		$d = WPyar_Auth::current_device();
		return $d ? (string) $d['name'] : '';
	}

	/**
	 * GET chat/messages.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return array
	 */
	public static function app_list( $req ) {
		$did  = self::dev_id();
		$rows = self::messages( $did, (int) $req->get_param( 'after_id' ), (int) $req->get_param( 'before_id' ), (int) $req->get_param( 'limit' ) );
		return array(
			'messages'  => array_map( array( __CLASS__, 'format' ), $rows ),
			'unread'    => self::unread( $did, 'site' ),
			'site_name' => wp_specialchars_decode( (string) get_option( 'blogname' ), ENT_QUOTES ),
		);
	}

	/**
	 * Rate limit for sending.
	 *
	 * @param string $who Bucket suffix.
	 * @return true|WP_Error
	 */
	private static function limit( $who ) {
		if ( ! WPyar_Auth::rate_ok( 'chat_' . $who, 60, 60 ) ) {
			return new WP_Error( 'wpyar_rate', __( 'Too many messages. Try again in a minute.', 'wpyar' ), array( 'status' => 429 ) );
		}
		return true;
	}

	/**
	 * POST chat/messages (text only).
	 *
	 * @param WP_REST_Request $req Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function app_send( $req ) {
		$did = self::dev_id();
		$ok  = self::limit( 'd' . $did );
		if ( is_wp_error( $ok ) ) {
			return $ok;
		}
		$type = (string) ( $req->get_param( 'type' ) ?? 'text' );
		if ( 'text' !== $type ) {
			return new WP_Error( 'wpyar_chat_type', __( 'The app can only send text messages.', 'wpyar' ), array( 'status' => 400 ) );
		}
		$msg = self::add(
			$did,
			'app',
			array(
				'type'           => 'text',
				'body'           => (string) $req->get_param( 'body' ),
				'author_user_id' => get_current_user_id(),
				'author_name'    => self::app_author(),
			)
		);
		if ( is_wp_error( $msg ) ) {
			return $msg;
		}
		return new WP_REST_Response( self::format( $msg ), 201 );
	}

	/**
	 * POST chat/upload.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function app_upload( $req ) {
		$did = self::dev_id();
		$ok  = self::limit( 'u' . $did );
		if ( is_wp_error( $ok ) ) {
			return $ok;
		}
		$files  = $req->get_file_params();
		$stored = self::store_upload( $files['file'] ?? null );
		if ( is_wp_error( $stored ) ) {
			return $stored;
		}
		$msg = self::add(
			$did,
			'app',
			array(
				'type'           => $stored['image'] ? 'image' : 'file',
				'body'           => (string) $req->get_param( 'body' ),
				'author_user_id' => get_current_user_id(),
				'author_name'    => self::app_author(),
				'file'           => $stored,
			)
		);
		if ( is_wp_error( $msg ) ) {
			return $msg;
		}
		return new WP_REST_Response( self::format( $msg ), 201 );
	}

	/**
	 * DELETE chat/messages/<id>.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return array|WP_Error
	 */
	public static function app_delete( $req ) {
		$row = self::get( (int) $req['id'] );
		if ( ! $row || self::dev_id() !== (int) $row['device_id'] ) {
			return new WP_Error( 'wpyar_chat_missing', __( 'Message not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		if ( 'app' !== $row['sender'] ) {
			return new WP_Error( 'wpyar_chat_forbidden', __( 'You can only delete your own messages.', 'wpyar' ), array( 'status' => 403 ) );
		}
		if ( empty( $row['deleted_at'] ) ) {
			self::tombstone( $row );
		}
		return array(
			'deleted' => true,
			'id'      => (int) $row['id'],
		);
	}

	/**
	 * POST chat/read.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return array
	 */
	public static function app_read( $req ) {
		$did = self::dev_id();
		self::mark_read( $did, 'site', (int) $req->get_param( 'last_id' ) );
		return array( 'unread' => self::unread( $did, 'site' ) );
	}

	/**
	 * GET chat/file/<id>.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function app_file( $req ) {
		$row = self::get( (int) $req['id'] );
		if ( ! $row || self::dev_id() !== (int) $row['device_id'] ) {
			return new WP_Error( 'wpyar_chat_missing', __( 'File not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		return self::file_response( $row );
	}

	// -----------------------------------------------------------------
	// Dashboard callbacks.
	// -----------------------------------------------------------------

	/**
	 * Active device row or error.
	 *
	 * @param int $id Device id.
	 * @return array|WP_Error
	 */
	private static function device_or_error( $id ) {
		$d = WPyar_Auth::get_device( (int) $id );
		if ( ! $d || ! empty( $d['revoked_at'] ) ) {
			return new WP_Error( 'wpyar_chat_device', __( 'Device not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		return $d;
	}

	/**
	 * Author fields for the current dashboard user.
	 *
	 * @return array
	 */
	private static function site_author() {
		$u = wp_get_current_user();
		return array(
			'author_user_id' => (int) $u->ID,
			'author_name'    => '' !== (string) $u->display_name ? (string) $u->display_name : (string) $u->user_login,
		);
	}

	/**
	 * Devices with their last message and unread count.
	 *
	 * @return array
	 */
	public static function admin_devices() {
		$out = array();
		foreach ( WPyar_Auth::devices() as $d ) {
			if ( ! empty( $d['revoked'] ) ) {
				continue;
			}
			$last  = self::last_message( (int) $d['id'] );
			$user  = get_userdata( (int) $d['user_id'] );
			$out[] = array(
				'id'       => (int) $d['id'],
				'name'     => (string) $d['name'],
				'platform' => (string) $d['platform'],
				'user'     => $user ? (string) $user->display_name : '',
				'unread'   => self::unread( (int) $d['id'], 'app' ),
				'last'     => $last ? array(
					'sender'     => $last['sender'],
					'type'       => $last['type'],
					'deleted'    => ! empty( $last['deleted_at'] ),
					'preview'    => empty( $last['deleted_at'] ) ? self::preview( $last ) : array(
						'fa' => '',
						'en' => '',
					),
					'created_at' => self::iso( $last['created_at'] ),
				) : null,
			);
		}
		usort(
			$out,
			static function ( $a, $b ) {
				return strcmp( (string) ( $b['last']['created_at'] ?? '' ), (string) ( $a['last']['created_at'] ?? '' ) );
			}
		);
		return array( 'devices' => $out );
	}

	/**
	 * GET admin chat/messages.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return array|WP_Error
	 */
	public static function admin_list( $req ) {
		$d = self::device_or_error( $req->get_param( 'device_id' ) );
		if ( is_wp_error( $d ) ) {
			return $d;
		}
		$rows = self::messages( (int) $d['id'], (int) $req->get_param( 'after_id' ), (int) $req->get_param( 'before_id' ), (int) $req->get_param( 'limit' ) );
		return array(
			'messages' => array_map(
				static function ( $r ) {
					return self::format( $r, 'admin' );
				},
				$rows
			),
			'unread'   => self::unread( (int) $d['id'], 'app' ),
		);
	}

	/**
	 * POST admin chat/messages: text or update card.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function admin_send( $req ) {
		$d = self::device_or_error( $req->get_param( 'device_id' ) );
		if ( is_wp_error( $d ) ) {
			return $d;
		}
		$type = 'update' === $req->get_param( 'type' ) ? 'update' : 'text';
		$msg  = self::add(
			(int) $d['id'],
			'site',
			array_merge(
				self::site_author(),
				array(
					'type'  => $type,
					'title' => 'update' === $type ? (string) $req->get_param( 'title' ) : '',
					'body'  => (string) $req->get_param( 'body' ),
				)
			)
		);
		if ( is_wp_error( $msg ) ) {
			return $msg;
		}
		return new WP_REST_Response( self::format( $msg, 'admin' ), 201 );
	}

	/**
	 * POST admin chat/upload.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function admin_upload( $req ) {
		$d = self::device_or_error( $req->get_param( 'device_id' ) );
		if ( is_wp_error( $d ) ) {
			return $d;
		}
		$files  = $req->get_file_params();
		$stored = self::store_upload( $files['file'] ?? null );
		if ( is_wp_error( $stored ) ) {
			return $stored;
		}
		$msg = self::add(
			(int) $d['id'],
			'site',
			array_merge(
				self::site_author(),
				array(
					'type'  => $stored['image'] ? 'image' : 'file',
					'body'  => (string) $req->get_param( 'body' ),
					'title' => 'update' === $req->get_param( 'type' ) ? (string) $req->get_param( 'title' ) : '',
					'file'  => $stored,
				)
			)
		);
		if ( is_wp_error( $msg ) ) {
			return $msg;
		}
		return new WP_REST_Response( self::format( $msg, 'admin' ), 201 );
	}

	/**
	 * DELETE admin chat/messages/<id> (site messages only).
	 *
	 * @param WP_REST_Request $req Request.
	 * @return array|WP_Error
	 */
	public static function admin_delete( $req ) {
		$row = self::get( (int) $req['id'] );
		if ( ! $row ) {
			return new WP_Error( 'wpyar_chat_missing', __( 'Message not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		if ( 'site' !== $row['sender'] ) {
			return new WP_Error( 'wpyar_chat_forbidden', __( 'You can only delete messages sent from the dashboard.', 'wpyar' ), array( 'status' => 403 ) );
		}
		if ( empty( $row['deleted_at'] ) ) {
			self::tombstone( $row );
		}
		return array(
			'deleted' => true,
			'id'      => (int) $row['id'],
		);
	}

	/**
	 * POST admin chat/read.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return array|WP_Error
	 */
	public static function admin_read( $req ) {
		$d = self::device_or_error( $req->get_param( 'device_id' ) );
		if ( is_wp_error( $d ) ) {
			return $d;
		}
		self::mark_read( (int) $d['id'], 'app', (int) $req->get_param( 'last_id' ) );
		return array(
			'unread' => self::unread( (int) $d['id'], 'app' ),
			'total'  => self::unread_total(),
		);
	}

	/**
	 * GET admin chat/unread.
	 *
	 * @return array
	 */
	public static function admin_unread() {
		return array( 'total' => self::unread_total() );
	}

	/**
	 * GET admin chat/file/<id>.
	 *
	 * @param WP_REST_Request $req Request.
	 * @return WP_REST_Response|WP_Error
	 */
	public static function admin_file( $req ) {
		$row = self::get( (int) $req['id'] );
		if ( ! $row ) {
			return new WP_Error( 'wpyar_chat_missing', __( 'File not found.', 'wpyar' ), array( 'status' => 404 ) );
		}
		return self::file_response( $row );
	}

	/**
	 * Menu badge markup (unread messages from the app).
	 *
	 * @return string
	 */
	public static function menu_badge() {
		if ( ! self::admin_can() ) {
			return '';
		}
		$n = self::unread_total();
		return ' <span class="update-plugins count-' . (int) $n . '" data-wpyar-chat-badge' . ( $n ? '' : ' hidden' ) . '><span class="plugin-count">' . (int) $n . '</span></span>';
	}

	/**
	 * Strings and settings handed to assets/chat.js.
	 *
	 * @return array
	 */
	public static function js_config() {
		$loc = determine_locale();
		return array(
			'root'   => esc_url_raw( rest_url( self::ADMIN_NS . '/' ) ),
			'nonce'  => wp_create_nonce( 'wp_rest' ),
			'locale' => str_replace( '_', '-', $loc ),
			'lang'   => 0 === strpos( $loc, 'fa' ) ? 'fa' : 'en',
			'max'    => self::max_bytes(),
			'poll'   => 5000,
			'i18n'   => array(
				'today'       => __( 'Today', 'wpyar' ),
				'yesterday'   => __( 'Yesterday', 'wpyar' ),
				'you'         => __( 'You', 'wpyar' ),
				'noMessages'  => __( 'No messages yet. Say hello to start the conversation.', 'wpyar' ),
				'pickDevice'  => __( 'Choose a device to start chatting.', 'wpyar' ),
				'deleted'     => __( 'This message was deleted.', 'wpyar' ),
				'delete'      => __( 'Delete', 'wpyar' ),
				'confirmDel'  => __( 'Delete this message?', 'wpyar' ),
				'yes'         => __( 'Yes, delete', 'wpyar' ),
				'no'          => __( 'Cancel', 'wpyar' ),
				'earlier'     => __( 'Load earlier messages', 'wpyar' ),
				'sending'     => __( 'Sending...', 'wpyar' ),
				'failed'      => __( 'The message could not be sent. Try again.', 'wpyar' ),
				'tooBig'      => __( 'That file is too large.', 'wpyar' ),
				'loadFailed'  => __( 'Could not load the conversation. Retrying...', 'wpyar' ),
				'noPreview'   => __( 'No messages yet', 'wpyar' ),
				'update'      => __( 'Update', 'wpyar' ),
				'unread'      => __( 'unread', 'wpyar' ),
				'read'        => __( 'Read', 'wpyar' ),
				'sent'        => __( 'Sent', 'wpyar' ),
				'download'    => __( 'Open file', 'wpyar' ),
				'removeFile'  => __( 'Remove the attached file', 'wpyar' ),
				'deleteFail'  => __( 'The message could not be deleted.', 'wpyar' ),
				'photo'       => __( 'Photo', 'wpyar' ),
				'titleNeeded' => __( 'Give the update card a title.', 'wpyar' ),
				'msgNeeded'   => __( 'Write the update text first.', 'wpyar' ),
				'back'        => __( 'Back to conversations', 'wpyar' ),
			),
		);
	}

	/**
	 * Admin tab: conversations with paired devices.
	 */
	public static function tab() {
		$devices = array();
		foreach ( WPyar_Auth::devices() as $d ) {
			if ( empty( $d['revoked'] ) ) {
				$devices[] = $d;
			}
		}
		if ( ! $devices ) {
			echo '<section class="wpyar-card"><p class="wpyar-empty">' . WPyar_UI::icon( 'phone' ) . ' ' . esc_html__( 'No paired devices yet. Pair the app from the Overview tab, then you can chat with its owner here.', 'wpyar' ) . '</p></section>'; // phpcs:ignore WordPress.Security.EscapeOutput -- escaped helper.
			return;
		}
		$accept = '.' . implode( ',.', array_keys( self::allowed_types() ) );
		?>
		<div class="wpyar-chat" data-wpyar-chat>
			<aside class="wpyar-chat-side" aria-label="<?php esc_attr_e( 'Devices', 'wpyar' ); ?>">
				<div class="wpyar-chat-side-h"><?php echo WPyar_UI::icon( 'phone' ); // phpcs:ignore WordPress.Security.EscapeOutput ?><span><?php esc_html_e( 'Devices', 'wpyar' ); ?></span></div>
				<ul class="wpyar-chat-devs" data-chat-devs></ul>
			</aside>
			<section class="wpyar-chat-pane" aria-label="<?php esc_attr_e( 'Conversation', 'wpyar' ); ?>">
				<header class="wpyar-chat-head" data-chat-head></header>
				<div class="wpyar-chat-scroll" data-chat-scroll tabindex="0"></div>
				<form class="wpyar-chat-composer" data-chat-form autocomplete="off">
					<div class="wpyar-chat-pending" data-chat-pending hidden></div>
					<div class="wpyar-chat-update" data-chat-update-row hidden>
						<input type="text" data-chat-title maxlength="<?php echo (int) self::MAX_TITLE; ?>" placeholder="<?php esc_attr_e( 'Update title', 'wpyar' ); ?>" aria-label="<?php esc_attr_e( 'Update title', 'wpyar' ); ?>">
					</div>
					<div class="wpyar-chat-row">
						<button type="button" class="wpyar-chat-icon" data-chat-attach title="<?php esc_attr_e( 'Attach a file', 'wpyar' ); ?>" aria-label="<?php esc_attr_e( 'Attach a file', 'wpyar' ); ?>"><?php echo WPyar_UI::icon( 'paperclip' ); // phpcs:ignore WordPress.Security.EscapeOutput ?></button>
						<input type="file" data-chat-file accept="<?php echo esc_attr( $accept ); ?>" hidden>
						<textarea rows="1" data-chat-input maxlength="<?php echo (int) self::MAX_BODY; ?>" placeholder="<?php esc_attr_e( 'Write a message...', 'wpyar' ); ?>" aria-label="<?php esc_attr_e( 'Message', 'wpyar' ); ?>"></textarea>
						<button type="button" class="wpyar-chat-mode" data-chat-mode aria-pressed="false" title="<?php esc_attr_e( 'Send as a highlighted update card', 'wpyar' ); ?>"><?php echo WPyar_UI::icon( 'bell' ); // phpcs:ignore WordPress.Security.EscapeOutput ?><span><?php esc_html_e( 'Update card', 'wpyar' ); ?></span></button>
						<button type="submit" class="wpyar-btn is-primary" data-chat-send><?php echo WPyar_UI::icon( 'send' ); // phpcs:ignore WordPress.Security.EscapeOutput ?><span><?php esc_html_e( 'Send', 'wpyar' ); ?></span></button>
					</div>
					<p class="wpyar-chat-hint"><?php esc_html_e( 'Enter sends, Shift+Enter adds a new line.', 'wpyar' ); ?></p>
				</form>
			</section>
		</div>
		<?php
	}

	/**
	 * Unread badge inside the Chat nav link.
	 *
	 * @return string
	 */
	public static function nav_badge() {
		$n = self::unread_total();
		return '<b class="wpyar-nav-badge" data-wpyar-chat-badge' . ( $n ? '' : ' hidden' ) . '>' . (int) $n . '</b>';
	}

	/**
	 * Notice on the Dashboard and the plugin Overview: new messages from the app.
	 */
	public static function unread_notice() {
		global $pagenow;
		if ( ! self::admin_can() ) {
			return;
		}
		$on_dash   = 'index.php' === $pagenow;
		$page      = isset( $_GET['page'] ) ? sanitize_key( wp_unslash( $_GET['page'] ) ) : ''; // phpcs:ignore WordPress.Security.NonceVerification
		$tab       = isset( $_GET['tab'] ) ? sanitize_key( wp_unslash( $_GET['tab'] ) ) : 'connect'; // phpcs:ignore WordPress.Security.NonceVerification
		$on_plugin = 'wpyar' === $page && 'chat' !== $tab;
		if ( ! $on_dash && ! $on_plugin ) {
			return;
		}
		$n = self::unread_total();
		/* translators: %d: number of unread chat messages. */
		$one = __( '%d new message from the app', 'wpyar' );
		/* translators: %d: number of unread chat messages. */
		$many = __( '%d new messages from the app', 'wpyar' );
		echo '<div class="notice notice-info" data-wpyar-unread-notice' . ( $n ? '' : ' hidden' ) . '><p><strong data-wpyar-unread-text>' . esc_html( sprintf( 1 === $n ? $one : $many, $n ) ) . '</strong> <a href="' . esc_url( admin_url( 'admin.php?page=wpyar&tab=chat' ) ) . '">' . esc_html__( 'Open Chat', 'wpyar' ) . '</a></p></div>';
	}

	/**
	 * Load the Heartbeat script in wp-admin.
	 */
	public static function heartbeat_enqueue() {
		if ( self::admin_can() ) {
			wp_enqueue_script( 'heartbeat' );
		}
	}

	/**
	 * Heartbeat response: unread count.
	 *
	 * @param array $response Response.
	 * @param array $data     Sent data.
	 * @return array
	 */
	public static function heartbeat_received( $response, $data ) {
		if ( ! empty( $data['wpyar_unread'] ) && self::admin_can() ) {
			$response['wpyar_unread'] = self::unread_total();
		}
		return $response;
	}

	/**
	 * Live badge/notice update through Heartbeat (no reload).
	 */
	public static function heartbeat_js() {
		if ( ! self::admin_can() ) {
			return;
		}
		/* translators: %d: number of unread chat messages. */
		$one = __( '%d new message from the app', 'wpyar' );
		/* translators: %d: number of unread chat messages. */
		$many  = __( '%d new messages from the app', 'wpyar' );
		$notif = __( 'New message from the app', 'wpyar' );
		?>
		<script>
		(function(){
			if(!window.jQuery){return;}
			var $=window.jQuery,one=<?php echo wp_json_encode( $one ); ?>,many=<?php echo wp_json_encode( $many ); ?>,nt=<?php echo wp_json_encode( $notif ); ?>,last=null;
			$(document).on('heartbeat-send',function(e,d){d.wpyar_unread=1;});
			$(document).on('heartbeat-tick',function(e,d){
				if(typeof d.wpyar_unread==='undefined'){return;}
				var n=parseInt(d.wpyar_unread,10)||0;
				$('[data-wpyar-chat-badge]').each(function(){var b=$(this);b.prop('hidden',!n);b.find('.plugin-count').text(n);if(!b.find('.plugin-count').length){b.text(n);}});
				var box=$('[data-wpyar-unread-notice]');
				box.prop('hidden',!n).find('[data-wpyar-unread-text]').text((n===1?one:many).replace('%d',n));
				if(last!==null&&n>last&&window.Notification&&Notification.permission==='granted'){try{new Notification(nt);}catch(x){}}
				last=n;
			});
			$(function(){if(window.wp&&wp.heartbeat){wp.heartbeat.interval('fast');}});
		})();
		</script>
		<?php
	}
}
