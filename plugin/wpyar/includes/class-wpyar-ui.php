<?php
/**
 * Small HTML components for the admin dashboard (all output is escaped here).
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Markup helpers: icons, switches, badges, KPI cards, countdown chips.
 */
class WPyar_UI {

	/**
	 * Inline SVG icon paths (24x24, stroke based, trusted constants).
	 *
	 * @return array<string,string>
	 */
	private static function paths() {
		return array(
			'overview'  => '<rect x="3" y="3" width="7" height="9" rx="1.5"/><rect x="14" y="3" width="7" height="5" rx="1.5"/><rect x="14" y="12" width="7" height="9" rx="1.5"/><rect x="3" y="16" width="7" height="5" rx="1.5"/>',
			'features'  => '<path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="18" r="2"/>',
			'menus'     => '<path d="M4 6h16M4 12h16M4 18h10"/>',
			'display'   => '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>',
			'shield'    => '<path d="M12 3l8 3v6c0 4.5-3.2 8-8 9-4.8-1-8-4.5-8-9V6z"/><path d="M9 12l2 2 4-4"/>',
			'bell'      => '<path d="M6 9a6 6 0 1 1 12 0c0 6 2 7 2 7H4s2-1 2-7"/><path d="M10 20a2 2 0 0 0 4 0"/>',
			'send'      => '<path d="M21 3L10 14"/><path d="M21 3l-7 18-4-7-7-4z"/>',
			'phone'     => '<rect x="7" y="2" width="10" height="20" rx="2.5"/><path d="M11 18h2"/>',
			'check'     => '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
			'alert'     => '<path d="M12 3l10 18H2z"/><path d="M12 10v5M12 18h.01"/>',
			'critical'  => '<circle cx="12" cy="12" r="9"/><path d="M9 9l6 6M15 9l-6 6"/>',
			'info'      => '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
			'copy'      => '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h8"/>',
			'refresh'   => '<path d="M20 11a8 8 0 0 0-14-4L4 9"/><path d="M4 4v5h5"/><path d="M4 13a8 8 0 0 0 14 4l2-2"/><path d="M20 20v-5h-5"/>',
			'clock'     => '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
			'globe'     => '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
			'server'    => '<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>',
			'lock'      => '<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
			'cart'      => '<circle cx="9" cy="20" r="1.5"/><circle cx="18" cy="20" r="1.5"/><path d="M2 3h3l2.5 12h11L21 7H6"/>',
			'form'      => '<rect x="4" y="3" width="16" height="18" rx="2"/><path d="M8 8h8M8 12h8M8 16h5"/>',
			'comment'   => '<path d="M21 12a8 8 0 0 1-11.5 7.2L4 21l1.8-5A8 8 0 1 1 21 12z"/>',
			'calendar'  => '<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M3 10h18M8 3v4M16 3v4"/>',
			'chevron'   => '<path d="M6 9l6 6 6-6"/>',
			'trash'     => '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>',
			'user'      => '<circle cx="12" cy="8" r="4"/><path d="M4 21c0-4 4-6 8-6s8 2 8 6"/>',
			'activity'  => '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
			'qr'        => '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><path d="M14 14h3v3h-3zM20 14v3M14 20h3M20 20h1"/>',
			'arrow'     => '<path d="M5 12h14M13 6l6 6-6 6"/>',
			'palette'   => '<path d="M12 3a9 9 0 1 0 0 18c1.5 0 2-1 1.5-2-.6-1.2.2-2.5 1.6-2.5H17a4 4 0 0 0 4-4C21 6.5 17 3 12 3z"/><path d="M7.5 11h.01M10 7.5h.01M14.5 7.5h.01"/>',
			'key'       => '<circle cx="8" cy="15" r="4"/><path d="M11 12l9-9M16 7l3 3"/>',
			'chat'      => '<path d="M4 5h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H9l-5 4V6a1 1 0 0 1 1-1z"/>',
			'paperclip' => '<path d="M20 11l-8.5 8.5a5 5 0 0 1-7-7L13 4a3.5 3.5 0 0 1 5 5l-8.5 8.5a2 2 0 0 1-3-3L14 7"/>',
			'file'      => '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/>',
			'external'  => '<path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>',
			'close'     => '<path d="M6 6l12 12M18 6L6 18"/>',
			'plus'      => '<path d="M12 5v14M5 12h14"/>',
			'pencil'    => '<path d="M4 20h4L19 9l-4-4L4 16v4zM14 6l4 4"/>',
			'lifebuoy'  => '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3.5"/><path d="M5.6 5.6l3.9 3.9M14.5 14.5l3.9 3.9M18.4 5.6l-3.9 3.9M9.5 14.5l-3.9 3.9"/>',
		);
	}

	/**
	 * One inline SVG icon (decorative).
	 *
	 * @param string $name      Icon key.
	 * @param string $css_class Extra CSS class.
	 * @return string Trusted markup.
	 */
	public static function icon( $name, $css_class = '' ) {
		$p = self::paths();
		if ( ! isset( $p[ $name ] ) ) {
			return '';
		}
		return '<svg class="wpyar-ic' . ( '' !== $css_class ? ' ' . esc_attr( $css_class ) : '' ) . '" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">' . $p[ $name ] . '</svg>';
	}

	/**
	 * Level (ok, warn, crit, info, muted) for an event severity.
	 *
	 * @param string $severity info|warning|critical.
	 * @return string
	 */
	public static function level( $severity ) {
		if ( 'critical' === $severity ) {
			return 'crit';
		}
		if ( 'warning' === $severity ) {
			return 'warn';
		}
		return 'info';
	}

	/**
	 * Severity badge: icon plus a text label (never colour alone).
	 *
	 * @param string $severity info|warning|critical.
	 * @return string Escaped markup.
	 */
	public static function severity_badge( $severity ) {
		$labels = array(
			'critical' => __( 'Critical', 'wpyar' ),
			'warning'  => __( 'Warning', 'wpyar' ),
			'info'     => __( 'Info', 'wpyar' ),
		);
		$icons  = array(
			'critical' => 'critical',
			'warning'  => 'alert',
			'info'     => 'info',
		);
		$sev    = isset( $labels[ $severity ] ) ? $severity : 'info';
		return '<span class="wpyar-badge is-' . esc_attr( self::level( $sev ) ) . '">' . self::icon( $icons[ $sev ] ) . esc_html( $labels[ $sev ] ) . '</span>';
	}

	/**
	 * Generic badge.
	 *
	 * @param string $text  Text.
	 * @param string $level ok|warn|crit|info|muted.
	 * @param string $icon  Icon key or ''.
	 * @return string Escaped markup.
	 */
	public static function badge( $text, $level = 'muted', $icon = '' ) {
		return '<span class="wpyar-badge is-' . esc_attr( $level ) . '">' . ( '' !== $icon ? self::icon( $icon ) : '' ) . esc_html( $text ) . '</span>';
	}

	/**
	 * Countdown chip for a number of days left (null = not set).
	 *
	 * @param int|null $days Days left.
	 * @return string Escaped markup.
	 */
	public static function days_chip( $days ) {
		if ( null === $days ) {
			return self::badge( __( 'Not set', 'wpyar' ), 'muted', 'clock' );
		}
		$days = (int) $days;
		if ( $days < 0 ) {
			return self::badge( __( 'Expired', 'wpyar' ), 'crit', 'critical' );
		}
		if ( 0 === $days ) {
			return self::badge( __( 'Expires today', 'wpyar' ), 'crit', 'critical' );
		}
		$txt = sprintf( /* translators: %d: number of days */ _n( '%d day left', '%d days left', $days, 'wpyar' ), $days );
		if ( $days <= 7 ) {
			return self::badge( $txt, 'crit', 'alert' );
		}
		if ( $days <= 30 ) {
			return self::badge( $txt, 'warn', 'alert' );
		}
		return self::badge( $txt, 'ok', 'check' );
	}

	/**
	 * Toggle switch row (a checkbox with role=switch).
	 *
	 * @param string $name    Input name.
	 * @param string $label   Label.
	 * @param string $help    Short helper text or ''.
	 * @param bool   $checked State.
	 * @param string $value   Input value.
	 * @return string Escaped markup.
	 */
	public static function toggle( $name, $label, $help, $checked, $value = '1' ) {
		return '<label class="wpyar-toggle"><span class="wpyar-toggle-text"><b>' . esc_html( $label ) . '</b>' . ( '' !== $help ? '<small>' . esc_html( $help ) . '</small>' : '' ) . '</span>' . self::switch_input( $name, $checked, $value, '' ) . '</label>';
	}

	/**
	 * Bare switch control.
	 *
	 * @param string $name       Input name.
	 * @param bool   $checked    State.
	 * @param string $value      Value.
	 * @param string $aria_label Accessible name when there is no visible label.
	 * @return string Escaped markup.
	 */
	public static function switch_input( $name, $checked, $value = '1', $aria_label = '' ) {
		return '<span class="wpyar-switch"><input type="checkbox" role="switch" name="' . esc_attr( $name ) . '" value="' . esc_attr( $value ) . '"' . ( $checked ? ' checked' : '' ) . ( '' !== $aria_label ? ' aria-label="' . esc_attr( $aria_label ) . '"' : '' ) . '><span class="wpyar-switch-ui" aria-hidden="true"></span></span>';
	}

	/**
	 * Pill checkbox (roles, recipients, form sources).
	 *
	 * @param string $name    Input name.
	 * @param string $label   Label.
	 * @param bool   $checked State.
	 * @param string $value   Value.
	 * @return string Escaped markup.
	 */
	public static function pill( $name, $label, $checked, $value = '1' ) {
		return '<label class="wpyar-pill-opt"><input type="checkbox" name="' . esc_attr( $name ) . '" value="' . esc_attr( $value ) . '"' . ( $checked ? ' checked' : '' ) . '><span>' . self::icon( 'check' ) . esc_html( $label ) . '</span></label>';
	}

	/**
	 * KPI card.
	 *
	 * @param string $label Label.
	 * @param string $value Big value (plain text).
	 * @param string $sub   Small line.
	 * @param string $icon  Icon key.
	 * @param string $level ok|warn|crit|info|muted.
	 * @return string Escaped markup.
	 */
	public static function kpi( $label, $value, $sub, $icon, $level = 'info' ) {
		return '<div class="wpyar-kpi"><span class="wpyar-tile is-' . esc_attr( $level ) . '">' . self::icon( $icon ) . '</span><div><span class="wpyar-kpi-label">' . esc_html( $label ) . '</span><b class="wpyar-kpi-value">' . esc_html( $value ) . '</b>' . ( '' !== $sub ? '<span class="wpyar-kpi-sub">' . esc_html( $sub ) . '</span>' : '' ) . '</div></div>';
	}

	/**
	 * Card header (opening tag of the card is left to the caller).
	 *
	 * @param string $title Title.
	 * @param string $icon  Icon key.
	 * @param string $sub   Sub line or ''.
	 * @param string $right Trusted, already escaped markup for the right side.
	 * @return string Escaped markup.
	 */
	public static function card_head( $title, $icon, $sub = '', $right = '' ) {
		return '<div class="wpyar-card-head"><span class="wpyar-tile">' . self::icon( $icon ) . '</span><div class="wpyar-card-title"><h3>' . esc_html( $title ) . '</h3>' . ( '' !== $sub ? '<p>' . esc_html( $sub ) . '</p>' : '' ) . '</div>' . ( '' !== $right ? '<div class="wpyar-card-right">' . $right . '</div>' : '' ) . '</div>'; // phpcs:ignore WordPress.Security.EscapeOutput -- $right is built from escaped helpers.
	}

	/**
	 * Save button.
	 *
	 * @param string $label Label.
	 * @param string $kind  primary|secondary|danger|ghost.
	 * @return string Escaped markup.
	 */
	public static function button( $label, $kind = 'primary' ) {
		return '<button type="submit" class="wpyar-btn is-' . esc_attr( $kind ) . '"><span class="wpyar-spin" aria-hidden="true"></span><span class="wpyar-btn-label">' . esc_html( $label ) . '</span></button>';
	}

	/**
	 * Human relative time for a UTC MySQL datetime.
	 *
	 * @param string $mysql_utc Y-m-d H:i:s in UTC.
	 * @return string Escaped markup (a <time> element).
	 */
	public static function ago( $mysql_utc ) {
		$ts = strtotime( (string) $mysql_utc . ' UTC' );
		if ( ! $ts ) {
			return '';
		}
		return '<time datetime="' . esc_attr( gmdate( 'c', $ts ) ) . '" title="' . esc_attr( get_date_from_gmt( gmdate( 'Y-m-d H:i:s', $ts ), 'Y-m-d H:i' ) ) . '">' . esc_html( sprintf( /* translators: %s: time span like "5 mins" */ __( '%s ago', 'wpyar' ), WPyar_I18n::span( $ts ) ) ) . '</time>';
	}
}
