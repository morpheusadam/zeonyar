<?php
/**
 * Language helper: the plugin admin follows the language of the signed-in dashboard user.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Per-user locale for the plugin text domain, RTL detection and label maps.
 */
class WPyar_I18n {

	/**
	 * Hook up.
	 */
	public static function init() {
		add_action( 'init', array( __CLASS__, 'reload' ), 1 );
	}

	/**
	 * Locale of the current screen (the dashboard user's, else the site's).
	 *
	 * @return string
	 */
	public static function locale() {
		return (string) determine_locale();
	}

	/**
	 * Short language: fa or en.
	 *
	 * @return string
	 */
	public static function lang() {
		return 0 === strpos( self::locale(), 'fa' ) ? 'fa' : 'en';
	}

	/**
	 * Is the current locale right to left.
	 *
	 * @param string $locale Locale, default current.
	 * @return bool
	 */
	public static function is_rtl( $locale = '' ) {
		$locale = '' === $locale ? self::locale() : $locale;
		return (bool) preg_match( '/^(fa|ar|he|ur|ckb|ps)/', $locale );
	}

	/**
	 * At init the signed-in user is known: load the .mo of THEIR locale, not the site locale.
	 */
	public static function reload() {
		if ( ! is_user_logged_in() ) {
			return;
		}
		$loc = self::locale();
		if ( $loc === get_locale() ) {
			return;
		}
		unload_textdomain( 'wpyar' );
		$file = WPYAR_DIR . 'languages/wpyar-' . $loc . '.mo';
		if ( is_readable( $file ) ) {
			load_textdomain( 'wpyar', $file );
		}
	}

	/**
	 * Localized date and time from a UTC mysql or ISO string.
	 *
	 * @param string $utc    UTC date.
	 * @param string $format Format, default site format with time.
	 * @return string
	 */
	public static function date( $utc, $format = '' ) {
		$ts = is_numeric( $utc ) ? (int) $utc : strtotime( (string) $utc . ( preg_match( '/(Z|[+-]\d\d:?\d\d)$/', (string) $utc ) ? '' : ' UTC' ) );
		if ( ! $ts ) {
			return '';
		}
		if ( '' === $format ) {
			$format = get_option( 'date_format' ) . ' ' . get_option( 'time_format' );
		}
		return wp_date( $format, $ts );
	}

	/**
	 * Human label of an event type or audit key.
	 *
	 * @param string $key Key such as product_trashed.
	 * @return string
	 */
	public static function event_label( $key ) {
		$map = self::labels();
		if ( isset( $map[ $key ] ) ) {
			return $map[ $key ];
		}
		return ucfirst( str_replace( '_', ' ', (string) $key ) );
	}

	/**
	 * Key to label map (extend through the wpyar_event_labels filter).
	 *
	 * @return array
	 */
	public static function labels() {
		$map = array(
			'order'            => __( 'New order', 'wpyar' ),
			'form'             => __( 'Form message', 'wpyar' ),
			'comment'          => __( 'New comment', 'wpyar' ),
			'low_stock'        => __( 'Low stock', 'wpyar' ),
			'summary'          => __( 'Daily summary', 'wpyar' ),
			'security'         => __( 'Security', 'wpyar' ),
			'expiry'           => __( 'Expiry reminder', 'wpyar' ),
			'reminder'         => __( 'Reminder', 'wpyar' ),
			'chat_message'     => __( 'Chat message', 'wpyar' ),
			'product_trashed'  => __( 'Product moved to trash', 'wpyar' ),
			'product_deleted'  => __( 'Product deleted', 'wpyar' ),
			'post_trashed'     => __( 'Post moved to trash', 'wpyar' ),
			'post_deleted'     => __( 'Post deleted', 'wpyar' ),
			'login_failed'     => __( 'Failed sign-in attempts', 'wpyar' ),
			'new_admin'        => __( 'New administrator account', 'wpyar' ),
			'role_change'      => __( 'A user became administrator', 'wpyar' ),
			'plugin_activated' => __( 'Plugin activated', 'wpyar' ),
			'plugin_deleted'   => __( 'Plugin deleted', 'wpyar' ),
			'theme_switched'   => __( 'Theme switched', 'wpyar' ),
			'pair'             => __( 'Device paired', 'wpyar' ),
			'revoke'           => __( 'Device removed', 'wpyar' ),
		);
		return (array) apply_filters( 'wpyar_event_labels', $map );
	}

	/**
	 * Human label of an activity-log action key (product_trashed, paired, ...).
	 *
	 * @param string $key Audit action.
	 * @return string
	 */
	public static function audit_label( $key ) {
		$key = (string) $key;
		$map = array(
			'paired'             => __( 'Device paired', 'wpyar' ),
			'pair_failed'        => __( 'Pairing failed', 'wpyar' ),
			'revoked'            => __( 'Device removed', 'wpyar' ),
			'post_created'       => __( 'Post created', 'wpyar' ),
			'post_updated'       => __( 'Post updated', 'wpyar' ),
			'post_trashed'       => __( 'Post moved to trash', 'wpyar' ),
			'product_created'    => __( 'Product created', 'wpyar' ),
			'product_updated'    => __( 'Product updated', 'wpyar' ),
			'product_trashed'    => __( 'Product moved to trash', 'wpyar' ),
			'variation_updated'  => __( 'Product variation updated', 'wpyar' ),
			'order_status'       => __( 'Order status changed', 'wpyar' ),
			'coupon_created'     => __( 'Coupon created', 'wpyar' ),
			'code_created'       => __( 'Pairing code created', 'wpyar' ),
			'media_uploaded'     => __( 'Media uploaded', 'wpyar' ),
			'page_open'          => __( 'Admin page opened in the app', 'wpyar' ),
			'page_open_denied'   => __( 'Admin page open denied', 'wpyar' ),
			'page_blocked'       => __( 'Admin page blocked', 'wpyar' ),
			'page_link_failed'   => __( 'Admin page link failed', 'wpyar' ),
			'page_session'       => __( 'Admin page session started', 'wpyar' ),
			'comment_approved'   => __( 'Comment approved', 'wpyar' ),
			'comment_unapprove'  => __( 'Comment set to pending', 'wpyar' ),
			'comment_restore'    => __( 'Comment restored', 'wpyar' ),
			'comment_approve'    => __( 'Comment approved', 'wpyar' ),
			'comment_hold'       => __( 'Comment set to pending', 'wpyar' ),
			'comment_unapproved' => __( 'Comment set to pending', 'wpyar' ),
			'comment_spam'       => __( 'Comment marked as spam', 'wpyar' ),
			'comment_trash'      => __( 'Comment moved to trash', 'wpyar' ),
			'comment_trashed'    => __( 'Comment moved to trash', 'wpyar' ),
			'comment_deleted'    => __( 'Comment deleted', 'wpyar' ),
			'comment_replied'    => __( 'Comment reply sent', 'wpyar' ),
			'comment_reply'      => __( 'Comment reply sent', 'wpyar' ),
		);
		$map = (array) apply_filters( 'wpyar_audit_labels', $map );
		if ( isset( $map[ $key ] ) ) {
			return $map[ $key ];
		}
		return ucfirst( str_replace( '_', ' ', $key ) );
	}

	/**
	 * Localised version of an activity-log detail text (stored in English).
	 *
	 * @param string $action Audit action key.
	 * @param string $detail Stored detail.
	 * @return string
	 */
	public static function audit_detail( $action, $detail ) {
		$detail = (string) $detail;
		$fixed  = array(
			'Pairing code created' => '',
			'Device revoked'       => '',
			'Bad or expired code'  => __( 'Bad or expired code', 'wpyar' ),
			'Code already used'    => __( 'Code already used', 'wpyar' ),
		);
		if ( isset( $fixed[ $detail ] ) ) {
			return $fixed[ $detail ];
		}
		if ( 0 === strpos( $detail, 'Device paired: ' ) ) {
			return substr( $detail, 15 );
		}
		if ( preg_match( '/^(Post|Attachment|Comment|Variation|Coupon|Product|Order) (\d+)(?: to (\S+))?$/', $detail, $m ) ) {
			$noun = array(
				'Post'       => __( 'Post', 'wpyar' ),
				'Attachment' => __( 'Attachment', 'wpyar' ),
				'Comment'    => __( 'Comment', 'wpyar' ),
				'Variation'  => __( 'Variation', 'wpyar' ),
				'Coupon'     => __( 'Coupon', 'wpyar' ),
				'Product'    => __( 'Product', 'wpyar' ),
				'Order'      => __( 'Order', 'wpyar' ),
			);
			$out  = $noun[ $m[1] ] . ' ' . $m[2];
			if ( isset( $m[3] ) && '' !== $m[3] ) {
				$out .= ' → ' . $m[3];
			}
			return $out;
		}
		return $detail;
	}

	/**
	 * Localised "5 minutes" style time span (own strings, so it works without a core language pack).
	 *
	 * @param int $ts Unix timestamp in the past.
	 * @return string
	 */
	public static function span( $ts ) {
		$d = max( 0, time() - (int) $ts );
		if ( $d < 60 ) {
			return __( 'less than a minute', 'wpyar' );
		}
		if ( $d < 3600 ) {
			$n = (int) round( $d / 60 );
			/* translators: %s: number of minutes */
			return sprintf( _n( '%s minute', '%s minutes', $n, 'wpyar' ), number_format_i18n( $n ) );
		}
		if ( $d < 86400 ) {
			$n = (int) round( $d / 3600 );
			/* translators: %s: number of hours */
			return sprintf( _n( '%s hour', '%s hours', $n, 'wpyar' ), number_format_i18n( $n ) );
		}
		$n = (int) round( $d / 86400 );
		/* translators: %s: number of days */
		return sprintf( _n( '%s day', '%s days', $n, 'wpyar' ), number_format_i18n( $n ) );
	}
}
