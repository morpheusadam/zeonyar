<?php

class RelayTest extends WPyarTestCase {

	protected function setUp(): void {
		parent::setUp();
		remove_all_filters( 'wpyar_push_relay' );
		WPyar_Push_Relay_Http::init();
	}

	public function test_http_relay_signs_and_filters_devices() {
		update_option( 'wpyar_relay_url', 'https://relay.invalid' );
		update_option( 'wpyar_relay_secret', 's3cret' );
		$relay = apply_filters( 'wpyar_push_relay', new WPyar_Push_Relay_Null() );
		$this->assertInstanceOf( WPyar_Push_Relay_Http::class, $relay );

		$captured = null;
		add_filter(
			'pre_http_request',
			static function ( $pre, $args, $url ) use ( &$captured ) {
				$captured = array( $args, $url );
				return array(
					'response' => array( 'code' => 200 ),
					'body'     => '{}',
					'headers'  => array(),
					'cookies'  => array(),
					'filename' => null,
				);
			},
			10,
			3
		);
		$relay->send(
			array(
				'id'        => 5,
				'type'      => 'order',
				'object_id' => 77,
				'title'     => 'New order',
				'body'      => '2 items',
			),
			array(
				array(
					'id'         => 1,
					'platform'   => 'android',
					'push_token' => 'tok1',
				),
			)
		);
		remove_all_filters( 'pre_http_request' );

		$this->assertSame( 'https://relay.invalid/v1/push', $captured[1] );
		$body = $captured[0]['body'];
		$this->assertSame( hash_hmac( 'sha256', $body, 's3cret' ), $captured[0]['headers']['X-Wpyar-Signature'] );
		$d = json_decode( $body, true );
		$this->assertSame( 77, $d['event']['object_id'] );
		$this->assertSame( 'tok1', $d['devices'][0]['token'] );
		$this->assertArrayNotHasKey( 'id', $d['devices'][0], 'device ids are not sent to the relay' );
		delete_option( 'wpyar_relay_url' );
		delete_option( 'wpyar_relay_secret' );
	}

	public function test_plain_http_relay_url_is_ignored() {
		update_option( 'wpyar_relay_url', 'http://relay.invalid' );
		update_option( 'wpyar_relay_secret', 's3cret' );
		$relay = apply_filters( 'wpyar_push_relay', new WPyar_Push_Relay_Null() );
		$this->assertInstanceOf( WPyar_Push_Relay_Null::class, $relay );
		delete_option( 'wpyar_relay_url' );
		delete_option( 'wpyar_relay_secret' );
	}

	public function test_no_relay_when_unconfigured() {
		delete_option( 'wpyar_relay_url' );
		$relay = apply_filters( 'wpyar_push_relay', new WPyar_Push_Relay_Null() );
		$this->assertInstanceOf( WPyar_Push_Relay_Null::class, $relay );
	}

	public function test_payload_is_minimised_unless_full_text_is_enabled() {
		$relay = new WPyar_Push_Relay_Http( 'https://relay.invalid', 's' );
		$ev    = array(
			'id'        => 5,
			'type'      => 'order',
			'object_id' => 77,
			'title'     => 'Order #77 Jane Doe 120 GBP',
			'body'      => 'Jane Doe, 3 items',
		);
		$dev   = array(
			array(
				'platform'   => 'android',
				'push_token' => 'tok1',
			),
		);
		$d     = json_decode( $relay->payload( $ev, $dev ), true );
		$this->assertSame( 'New order', $d['event']['title'] );
		$this->assertSame( '', $d['event']['body'] );
		$this->assertNotEmpty( $d['nonce'] );
		$this->assertNotSame( $d['nonce'], json_decode( $relay->payload( $ev, $dev ), true )['nonce'] );
		add_filter( 'wpyar_push_full_text', '__return_true' );
		$d = json_decode( $relay->payload( $ev, $dev ), true );
		remove_filter( 'wpyar_push_full_text', '__return_true' );
		$this->assertSame( 'Jane Doe, 3 items', $d['event']['body'] );
	}
}
