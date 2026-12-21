<?php
/**
 * Form message adapters: Flamingo (CF7), Fluent Forms, WPForms (entries table when present).
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Read-only access to stored form messages.
 */
class WPyar_Forms {

	/**
	 * Active adapters.
	 *
	 * @return string[]
	 */
	public static function active_plugins() {
		$out = array();
		if ( post_type_exists( 'flamingo_inbound' ) || class_exists( 'Flamingo_Inbound_Message' ) ) {
			$out[] = 'flamingo';
		}
		if ( self::table_exists( 'fluentform_submissions' ) ) {
			$out[] = 'fluentform';
		}
		if ( self::table_exists( 'wpforms_entries' ) ) {
			$out[] = 'wpforms';
		}
		return $out;
	}

	/**
	 * Does a table exist.
	 *
	 * @param string $name Name without prefix.
	 * @return bool
	 */
	private static function table_exists( $name ) {
		global $wpdb;
		$t = $wpdb->prefix . $name;
		return $t === $wpdb->get_var( $wpdb->prepare( 'SHOW TABLES LIKE %s', $wpdb->esc_like( $t ) ) ); // phpcs:ignore WordPress.DB.DirectDatabaseQuery
	}

	/**
	 * Count unread/new messages.
	 *
	 * @return int
	 */
	public static function unread_count() {
		global $wpdb;
		$n = 0;
		foreach ( self::active_plugins() as $p ) {
			if ( 'flamingo' === $p ) {
				$q  = new WP_Query(
					array(
						'post_type'      => 'flamingo_inbound',
						'post_status'    => 'publish',
						'posts_per_page' => 1,
						'fields'         => 'ids',
						'meta_query'     => array( // phpcs:ignore WordPress.DB.SlowDBQuery
							array(
								'key'     => '_wpyar_read',
								'compare' => 'NOT EXISTS',
							),
						),
					)
				);
				$n += (int) $q->found_posts;
			} elseif ( 'fluentform' === $p ) {
				$t  = $wpdb->prefix . 'fluentform_submissions';
				$n += (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$t} WHERE status = 'unread'" ); // phpcs:ignore WordPress.DB
			} elseif ( 'wpforms' === $p ) {
				$t  = $wpdb->prefix . 'wpforms_entries';
				$n += (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$t} WHERE viewed = 0 AND status <> 'trash'" ); // phpcs:ignore WordPress.DB
			}
		}
		return $n;
	}

	/**
	 * Newest messages across adapters.
	 *
	 * @param int $page     Page (1-based).
	 * @param int $per_page Per page.
	 * @return array{items:array,total:int}
	 */
	public static function list_messages( $page = 1, $per_page = 20 ) {
		$all  = array();
		$page = min( 50, max( 1, (int) $page ) );
		$cap  = $page * $per_page;
		foreach ( self::active_plugins() as $p ) {
			$all = array_merge( $all, self::fetch( $p, $cap ) );
		}
		usort(
			$all,
			static function ( $a, $b ) {
				return strcmp( $b['date'], $a['date'] );
			}
		);
		return array(
			'items' => array_slice( $all, ( $page - 1 ) * $per_page, $per_page ),
			'total' => self::total(),
		);
	}

	/**
	 * Total messages.
	 *
	 * @return int
	 */
	private static function total() {
		global $wpdb;
		$n = 0;
		foreach ( self::active_plugins() as $p ) {
			if ( 'flamingo' === $p ) {
				$n += (int) wp_count_posts( 'flamingo_inbound' )->publish;
			} elseif ( 'fluentform' === $p ) {
				$t  = $wpdb->prefix . 'fluentform_submissions';
				$n += (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$t} WHERE status <> 'trashed'" ); // phpcs:ignore WordPress.DB
			} else {
				$t  = $wpdb->prefix . 'wpforms_entries';
				$n += (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$t} WHERE status <> 'trash'" ); // phpcs:ignore WordPress.DB
			}
		}
		return $n;
	}

	/**
	 * Fetch newest rows of one adapter.
	 *
	 * @param string $p     Adapter.
	 * @param int    $limit Max rows.
	 * @return array
	 */
	private static function fetch( $p, $limit ) {
		global $wpdb;
		$out = array();
		if ( 'flamingo' === $p ) {
			$q = new WP_Query(
				array(
					'post_type'      => 'flamingo_inbound',
					'post_status'    => 'publish',
					'posts_per_page' => $limit,
					'orderby'        => 'date',
					'order'          => 'DESC',
					'no_found_rows'  => true,
				)
			);
			foreach ( $q->posts as $post ) {
				$out[] = self::flamingo_row( $post, false );
			}
		} elseif ( 'fluentform' === $p ) {
			$t = $wpdb->prefix . 'fluentform_submissions';
			foreach ( (array) $wpdb->get_results( $wpdb->prepare( "SELECT * FROM {$t} WHERE status <> 'trashed' ORDER BY id DESC LIMIT %d", $limit ), ARRAY_A ) as $r ) { // phpcs:ignore WordPress.DB
				$out[] = self::fluent_row( $r, false );
			}
		} else {
			$t = $wpdb->prefix . 'wpforms_entries';
			foreach ( (array) $wpdb->get_results( $wpdb->prepare( "SELECT * FROM {$t} WHERE status <> 'trash' ORDER BY entry_id DESC LIMIT %d", $limit ), ARRAY_A ) as $r ) { // phpcs:ignore WordPress.DB
				$out[] = self::wpforms_row( $r, false );
			}
		}
		return $out;
	}

	/**
	 * One message by composite id ("flamingo:12").
	 *
	 * @param string $cid Composite id.
	 * @return array|null
	 */
	public static function get( $cid ) {
		global $wpdb;
		list( $p, $id ) = array_pad( explode( ':', (string) $cid, 2 ), 2, '0' );
		$id             = (int) $id;
		if ( ! in_array( $p, self::active_plugins(), true ) ) {
			return null;
		}
		if ( 'flamingo' === $p ) {
			$post = get_post( $id );
			return $post && 'flamingo_inbound' === $post->post_type ? self::flamingo_row( $post, true ) : null;
		}
		if ( 'fluentform' === $p ) {
			$t = $wpdb->prefix . 'fluentform_submissions';
			$r = $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE id = %d", $id ), ARRAY_A ); // phpcs:ignore WordPress.DB
			return $r ? self::fluent_row( $r, true ) : null;
		}
		$t = $wpdb->prefix . 'wpforms_entries';
		$r = $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE entry_id = %d", $id ), ARRAY_A ); // phpcs:ignore WordPress.DB
		return $r ? self::wpforms_row( $r, true ) : null;
	}

	/**
	 * Mark a message read (own flag for Flamingo, native column elsewhere).
	 *
	 * @param string $cid Composite id.
	 * @return bool
	 */
	public static function mark_read( $cid ) {
		global $wpdb;
		list( $p, $id ) = array_pad( explode( ':', (string) $cid, 2 ), 2, '0' );
		$id             = (int) $id;
		if ( 'flamingo' === $p && get_post_type( $id ) === 'flamingo_inbound' ) {
			update_post_meta( $id, '_wpyar_read', 1 );
			return true;
		}
		if ( 'fluentform' === $p ) {
			return false !== $wpdb->update( $wpdb->prefix . 'fluentform_submissions', array( 'status' => 'read' ), array( 'id' => $id ) ); // phpcs:ignore WordPress.DB
		}
		if ( 'wpforms' === $p ) {
			return false !== $wpdb->update( $wpdb->prefix . 'wpforms_entries', array( 'viewed' => 1 ), array( 'entry_id' => $id ) ); // phpcs:ignore WordPress.DB
		}
		return false;
	}

	/**
	 * Flamingo row.
	 *
	 * @param WP_Post $post Post.
	 * @param bool    $full Include fields.
	 * @return array
	 */
	private static function flamingo_row( $post, $full ) {
		$id  = $post->ID;
		$row = array(
			'id'      => 'flamingo:' . $id,
			'source'  => 'flamingo',
			'form'    => (string) get_post_meta( $id, '_channel', true ),
			'subject' => (string) get_post_meta( $id, '_subject', true ),
			'name'    => (string) get_post_meta( $id, '_from_name', true ),
			'email'   => (string) get_post_meta( $id, '_from_email', true ),
			'excerpt' => wp_trim_words( wp_strip_all_tags( $post->post_content ), 25 ),
			'date'    => get_gmt_from_date( $post->post_date ),
			'read'    => (bool) get_post_meta( $id, '_wpyar_read', true ),
		);
		if ( $full ) {
			$fields = array();
			foreach ( (array) get_post_meta( $id ) as $k => $v ) {
				if ( 0 === strpos( $k, '_field_' ) ) {
					$fields[ substr( $k, 7 ) ] = is_array( maybe_unserialize( $v[0] ) ) ? implode( ', ', maybe_unserialize( $v[0] ) ) : (string) $v[0];
				}
			}
			$row['fields'] = $fields;
			$row['body']   = $post->post_content;
		}
		return $row;
	}

	/**
	 * Fluent Forms row.
	 *
	 * @param array $r    DB row.
	 * @param bool  $full Include fields.
	 * @return array
	 */
	private static function fluent_row( $r, $full ) {
		$resp = json_decode( (string) $r['response'], true );
		$resp = is_array( $resp ) ? $resp : array();
		$row  = array(
			'id'      => 'fluentform:' . $r['id'],
			'source'  => 'fluentform',
			'form'    => (string) $r['form_id'],
			'subject' => '',
			'name'    => (string) ( is_array( $resp['names'] ?? null ) ? implode( ' ', $resp['names'] ) : ( $resp['names'] ?? $resp['name'] ?? '' ) ),
			'email'   => (string) ( $resp['email'] ?? '' ),
			'excerpt' => wp_trim_words( wp_strip_all_tags( implode( ' ', array_filter( $resp, 'is_scalar' ) ) ), 25 ),
			'date'    => (string) $r['created_at'],
			'read'    => 'unread' !== $r['status'],
		);
		if ( $full ) {
			$row['fields'] = array_map(
				static function ( $v ) {
					return is_scalar( $v ) ? (string) $v : wp_json_encode( $v );
				},
				$resp
			);
		}
		return $row;
	}

	/**
	 * WPForms row.
	 *
	 * @param array $r    DB row.
	 * @param bool  $full Include fields.
	 * @return array
	 */
	private static function wpforms_row( $r, $full ) {
		$f    = json_decode( (string) $r['fields'], true );
		$f    = is_array( $f ) ? $f : array();
		$flat = array();
		foreach ( $f as $fd ) {
			$flat[ (string) ( $fd['name'] ?? $fd['id'] ?? '' ) ] = (string) ( $fd['value'] ?? '' );
		}
		$row = array(
			'id'      => 'wpforms:' . $r['entry_id'],
			'source'  => 'wpforms',
			'form'    => (string) $r['form_id'],
			'subject' => '',
			'name'    => '',
			'email'   => '',
			'excerpt' => wp_trim_words( implode( ' ', $flat ), 25 ),
			'date'    => (string) $r['date'],
			'read'    => ! empty( $r['viewed'] ),
		);
		if ( $full ) {
			$row['fields'] = $flat;
		}
		return $row;
	}
}
