<?php
class CoreTest extends WPyarTestCase {

	public function test_health_is_public() {
		$d = $this->ok( $this->req( 'GET', '/health' ) );
		$this->assertTrue( $d['ok'] );
	}

	public function test_brand_is_cleaned_and_needs_a_device() {
		$this->assertSame( 401, $this->req( 'GET', '/brand' )->get_status() );
		update_option(
			'wpyar_brand',
			array(
				'name'   => 'Acme Co',
				'accent' => '#12ab34',
				'logo'   => 'http://insecure.test/l.png',
			)
		);
		$d = $this->ok( $this->req( 'GET', '/brand', array(), $this->token() ) );
		$this->assertSame( 'Acme Co', $d['name'] );
		$this->assertSame( '12AB34', $d['accent'] );
		$this->assertSame( '', $d['logo'] );
		$this->assertSame( '', WPyar_Admin::clean_brand( array( 'accent' => 'red' ) )['accent'] );
		delete_option( 'wpyar_brand' );
	}

	public function test_pair_code_is_one_time_and_token_is_hashed() {
		global $wpdb;
		$uid = $this->user();
		$c   = WPyar_Auth::create_code( $uid );
		$this->assertSame( 8, strlen( $c['code'] ) );
		$res = $this->req(
			'POST',
			'/pair',
			array(
				'code'        => $c['code'],
				'device_name' => 'Pixel',
				'platform'    => 'android',
			)
		);
		$d   = $this->ok( $res );
		$this->assertStringStartsWith( 'wpy_', $d['token'] );
		$this->assertArrayHasKey( 'site', $d );
		$again = $this->req( 'POST', '/pair', array( 'code' => $c['code'] ) );
		$this->assertSame( 403, $again->get_status() );
		$row = $wpdb->get_row( $wpdb->prepare( 'SELECT * FROM ' . WPyar_DB::table( 'devices' ) . ' WHERE id = %d', $d['device_id'] ), ARRAY_A );
		$this->assertNotSame( $d['token'], $row['token_hash'] );
		$this->assertSame( 64, strlen( $row['token_hash'] ) );
		$this->assertStringNotContainsString( $d['token'], wp_json_encode( $row ) );
	}

	public function test_expired_code_rejected() {
		$uid = $this->user();
		$c   = WPyar_Auth::create_code( $uid );
		delete_transient( 'wpyar_pc_' . hash( 'sha256', $c['code'] ) ); // same as expiry.
		$res = $this->req( 'POST', '/pair', array( 'code' => $c['code'] ) );
		$this->assertSame( 403, $res->get_status() );
	}

	public function test_pair_rate_limit() {
		$last = 0;
		for ( $i = 0; $i < 12; $i++ ) {
			$last = $this->req( 'POST', '/pair', array( 'code' => 'ZZZZZZZZ' ) )->get_status();
		}
		$this->assertSame( 429, $last );
	}

	public function test_subscriber_cannot_pair() {
		$uid = $this->user( 'subscriber' );
		$c   = WPyar_Auth::create_code( $uid );
		$this->assertSame( 403, $this->req( 'POST', '/pair', array( 'code' => $c['code'] ) )->get_status() );
	}

	public function test_routes_need_token() {
		$this->assertSame( 401, $this->req( 'GET', '/site' )->get_status() );
		$this->assertSame( 401, $this->req( 'GET', '/dashboard' )->get_status() );
		$this->assertSame( 401, $this->req( 'GET', '/posts' )->get_status() );
		$this->assertSame( 401, $this->req( 'GET', '/events' )->get_status() );
		$this->assertSame( 401, $this->req( 'GET', '/site', array(), 'wpy_' . str_repeat( 'a', 48 ) )->get_status() );
	}

	public function test_site_info() {
		$d = $this->ok( $this->req( 'GET', '/site', array(), $this->token() ) );
		foreach ( array( 'name', 'logo', 'woocommerce', 'forms', 'currency', 'timezone', 'locale' ) as $k ) {
			$this->assertArrayHasKey( $k, $d );
		}
		$this->assertTrue( $d['woocommerce'] );
	}

	public function test_site_logo_sync() {
		$d = $this->ok( $this->req( 'GET', '/site', array(), $this->token() ) );
		$this->assertArrayHasKey( 'logo_url', $d );
		$this->assertArrayHasKey( 'logo_hash', $d );
		$this->assertSame( '', $d['logo_url'] );
		$this->assertSame( '', $d['logo_hash'] );
		$l = $this->ok( $this->req( 'GET', '/site/logo', array(), $this->token() ) );
		$this->assertSame( '', $l['data_uri'] );
		$this->assertSame( 401, $this->req( 'GET', '/site/logo' )->get_status() );
	}

	public function test_site_logo_falls_back_to_site_icon() {
		$png = base64_decode( 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==' ); // phpcs:ignore WordPress.PHP.DiscouragedPHPFunctions.obfuscation_base64_decode
		$up  = wp_upload_bits( 'wpyar-logo.png', null, $png );
		$id  = empty( $up['error'] ) ? wp_insert_attachment(
			array(
				'post_mime_type' => 'image/png',
				'post_title'     => 'logo',
				'post_status'    => 'inherit',
			),
			$up['file']
		) : 0;
		if ( ! $id ) {
			$this->markTestSkipped( 'no sample image' );
		}
		update_option( 'site_icon', $id );
		$d = $this->ok( $this->req( 'GET', '/site', array(), $this->token() ) );
		$this->assertNotSame( '', $d['logo_url'] );
		$this->assertSame( $d['logo_url'], $d['logo'] );
		$this->assertSame( 32, strlen( $d['logo_hash'] ) );
		$l = $this->ok( $this->req( 'GET', '/site/logo', array(), $this->token() ) );
		$this->assertSame( $d['logo_hash'], $l['hash'] );
		$this->assertStringStartsWith( 'data:image/', $l['data_uri'] );
		delete_option( 'site_icon' );
	}

	public function test_revoke_device_blocks_token_and_is_scoped() {
		$a   = $this->pair( $this->user() );
		$b   = $this->pair( $this->user() );
		$del = $this->req( 'DELETE', '/devices/' . $b['device_id'], array(), $a['token'] );
		$this->assertSame( 404, $del->get_status(), 'editor cannot revoke someone else device' );
		$this->ok( $this->req( 'DELETE', '/devices/' . $a['device_id'], array(), $a['token'] ) );
		$this->assertSame( 401, $this->req( 'GET', '/site', array(), $a['token'] )->get_status() );
		$this->ok( $this->req( 'GET', '/site', array(), $b['token'] ) );
	}

	public function test_admin_sees_all_devices() {
		$ed  = $this->pair( $this->user() );
		$ad  = $this->pair( $this->user( 'administrator' ) );
		$d   = $this->ok( $this->req( 'GET', '/devices', array(), $ad['token'] ) );
		$ids = wp_list_pluck( $d['devices'], 'id' );
		$this->assertContains( $ed['device_id'], $ids );
		$e = $this->ok( $this->req( 'GET', '/devices', array(), $ed['token'] ) );
		$this->assertNotContains( $ad['device_id'], wp_list_pluck( $e['devices'], 'id' ) );
	}

	public function test_audit_admin_only() {
		$this->assertSame( 403, $this->req( 'GET', '/audit', array(), $this->token() )->get_status() );
		$d = $this->ok( $this->req( 'GET', '/audit', array(), $this->token( 'administrator' ) ) );
		$this->assertNotEmpty( $d );
	}

	public function test_prefs_roundtrip_and_events_filter() {
		$p = $this->pair( $this->user( 'administrator' ) );
		$this->ok( $this->req( 'PUT', '/devices/current/prefs', array( 'types' => array( 'comment' => false ) ), $p['token'] ) );
		$pr = $this->ok( $this->req( 'GET', '/devices/current/prefs', array(), $p['token'] ) );
		$this->assertFalse( $pr['types']['comment'] );
		$this->assertTrue( $pr['types']['order'] );
		$base = 0;
		do { // events table grows across runs (page size 100): walk to the newest id.
			$e0   = $this->ok( $this->req( 'GET', '/events', array( 'since' => $base ), $p['token'] ) );
			$prev = $base;
			$base = $e0['next'];
		} while ( $base > $prev );
		$pid              = $this->post();
		$cid              = wp_insert_comment(
			array(
				'comment_post_ID'  => $pid,
				'comment_content'  => 'hi',
				'comment_author'   => 'A',
				'comment_approved' => 0,
			)
		);
		$this->comments[] = $cid;
		$e                = $this->ok( $this->req( 'GET', '/events', array( 'since' => $base ), $p['token'] ) );
		$this->assertSame( array(), $e['events'], 'comment events muted by prefs' );
		$this->assertGreaterThan( $base, $e['next'] );
		$this->ok( $this->req( 'PUT', '/devices/current/prefs', array( 'types' => array( 'comment' => true ) ), $p['token'] ) );
		$e2 = $this->ok( $this->req( 'GET', '/events', array( 'since' => $base ), $p['token'] ) );
		$this->assertSame( 'comment', $e2['events'][0]['type'] );
	}

	public function test_push_relay_interface_is_called() {
		$seen  = array();
		$relay = new class( $seen ) implements WPyar_Push_Relay {
			public $got;
			public function __construct( &$s ) {
				$this->got = &$s;
			}
			public function send( array $event, array $devices ) {
				$this->got[] = $event['type'];
			}
		};
		add_filter(
			'wpyar_push_relay',
			static function () use ( $relay ) {
				return $relay;
			}
		);
		$p = $this->pair( $this->user( 'editor' ) );
		$this->ok( $this->req( 'PUT', '/devices/current/push-token', array( 'push_token' => 'tok-123456789' ), $p['token'] ) );
		$this->ok( $this->req( 'PUT', '/devices/current/prefs', array( 'types' => array( 'comment' => true ) ), $p['token'] ) );
		$this->post();
		$cid              = wp_insert_comment(
			array(
				'comment_post_ID'  => $this->posts[0],
				'comment_content'  => 'x',
				'comment_author'   => 'A',
				'comment_approved' => 0,
			)
		);
		$this->comments[] = $cid;
		remove_all_filters( 'wpyar_push_relay' );
		$this->assertContains( 'comment', $seen );
	}

	public function test_admin_page_renders_qr_and_escapes() {
		$uid = $this->user( 'administrator' );
		wp_set_current_user( $uid );
		$c = WPyar_Auth::create_code( $uid );
		set_transient( 'wpyar_show_' . $uid, $c, 600 );
		ob_start();
		WPyar_Admin::page();
		$html = ob_get_clean();
		$this->assertStringContainsString( 'wpyar-qr', $html );
		$this->assertStringContainsString( $c['code'], $html );
		$payload = json_decode( WPyar_Auth::qr_payload( $c['code'] ), true );
		$this->assertSame( 1, $payload['v'] );
		$this->assertSame( $c['code'], $payload['code'] );
	}
}
