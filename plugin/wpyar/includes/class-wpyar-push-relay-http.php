<?php
/**
 * HTTP push relay: posts a signed event to the ZeonYar relay (which alone holds the FCM key).
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Sends events to the relay configured by options `wpyar_relay_url` + `wpyar_relay_secret`.
 */
class WPyar_Push_Relay_Http implements WPyar_Push_Relay {

	/**
	 * Relay base URL.
	 *
	 * @var string
	 */
	private $url;

	/**
	 * Shared secret for the HMAC signature.
	 *
	 * @var string
	 */
	private $secret;

	/**
	 * Constructor.
	 *
	 * @param string $url    Relay URL.
	 * @param string $secret Shared secret.
	 */
	public function __construct( $url, $secret ) {
		$this->url    = untrailingslashit( $url );
		$this->secret = $secret;
	}

	/**
	 * Register the filter: use this relay only when a URL and secret are configured.
	 */
	public static function init() {
		add_filter(
			'wpyar_push_relay',
			static function ( $fallback ) {
				$url    = (string) get_option( 'wpyar_relay_url', '' );
				$secret = (string) get_option( 'wpyar_relay_secret', '' );
				if ( '' === $url || '' === $secret || ! preg_match( '~^(https://|http://(localhost|127\.0\.0\.1)([:/]|$))~i', $url ) ) {
					return $fallback;
				}
				return new WPyar_Push_Relay_Http( $url, $secret );
			}
		);
	}

	/**
	 * Build the signed request body (public for tests).
	 *
	 * @param array $event   Event row.
	 * @param array $devices Allowed devices.
	 * @return string JSON.
	 */
	public function payload( array $event, array $devices ) {
		// Privacy: FCM/APNs see only a generic title; names, totals and message text stay on the site (the app fetches them).
		$labels = array(
			'order'        => WPyar_Notify::t( 'New order' ),
			'comment'      => WPyar_Notify::t( 'New comment' ),
			'form'         => WPyar_Notify::t( 'New message' ),
			'low_stock'    => WPyar_Notify::t( 'Low stock' ),
			'summary'      => WPyar_Notify::t( 'Daily summary' ),
			'security'     => WPyar_Notify::t( 'Security alert' ),
			'chat_message' => WPyar_Notify::t( 'New chat message' ),
			'work'         => WPyar_Notify::t( 'Project update' ),
			'expiry'       => WPyar_Notify::t( 'Expiry reminder' ),
			'reminder'     => WPyar_Notify::t( 'Reminder' ),
		);
		$full   = (bool) apply_filters( 'wpyar_push_full_text', false );
		$data   = array(
			'site'    => home_url(),
			'nonce'   => bin2hex( random_bytes( 12 ) ),
			'icon'    => WPyar_Rest_Core::logo_url(),
			'event'   => array(
				'id'        => (int) $event['id'],
				'type'      => $event['type'],
				'object_id' => (int) ( $event['object_id'] ?? 0 ),
				'title'     => $full ? $event['title'] : ( $labels[ $event['type'] ] ?? 'ZeonYar' ),
				'body'      => $full ? $event['body'] : '',
			),
			'devices' => array_map(
				static function ( $d ) {
					return array(
						'platform' => $d['platform'],
						'token'    => $d['push_token'],
					);
				},
				$devices
			),
			'ts'      => time(),
		);
		return wp_json_encode( $data );
	}

	/**
	 * Deliver (non-blocking-ish: short timeout, failures ignored; the app polls as fallback).
	 *
	 * @param array $event   Event.
	 * @param array $devices Devices.
	 */
	public function send( array $event, array $devices ) {
		$body = $this->payload( $event, $devices );
		wp_remote_post(
			$this->url . '/v1/push',
			array(
				'timeout'  => 5,
				'blocking' => true,
				'headers'  => array(
					'Content-Type'      => 'application/json',
					'X-Wpyar-Signature' => hash_hmac( 'sha256', $body, $this->secret ),
				),
				'body'     => $body,
			)
		);
	}
}
