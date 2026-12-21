<?php

class SecurityTest extends WPyarTestCase {

	public function test_contributor_future_date_does_not_schedule_publish() {
		$t = $this->token( 'contributor' );
		$r = $this->req(
			'POST',
			'/posts',
			array(
				'title'   => 'sneaky',
				'content' => 'x',
				'date'    => gmdate( 'c', time() + 86400 ),
			),
			$t
		);
		$d = $r->get_data();
		$this->assertContains( $r->get_status(), array( 200, 201 ), wp_json_encode( $d ) );
		$id = (int) ( $d['id'] ?? 0 );
		$this->assertGreaterThan( 0, $id );
		$this->posts[] = $id;
		$this->assertNotContains( get_post_status( $id ), array( 'future', 'publish' ) );
	}

	public function test_pairing_code_cannot_be_redeemed_twice_even_with_claim_held() {
		$uid = $this->user( 'editor' );
		$c   = WPyar_Auth::create_code( $uid );
		$key = 'wpyar_pc_' . hash( 'sha256', strtoupper( preg_replace( '/[^A-Za-z0-9]/', '', $c['code'] ) ) );
		add_option( 'wpyar_claim_' . md5( $key ), 1, '', 'no' ); // a parallel request already claimed it.
		$r = WPyar_Auth::exchange( $c['code'], 'x', 'android' );
		$this->assertInstanceOf( WP_Error::class, $r );
		delete_option( 'wpyar_claim_' . md5( $key ) );
	}

	public function test_author_does_not_get_comment_events_but_editor_does() {
		$ta   = $this->token( 'author' );
		$te   = $this->token( 'editor' );
		$base = 0;
		do {
			$e0   = $this->ok( $this->req( 'GET', '/events', array( 'since' => $base ), $te ) );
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
		$ea               = $this->ok( $this->req( 'GET', '/events', array( 'since' => $base ), $ta ) );
		$ee               = $this->ok( $this->req( 'GET', '/events', array( 'since' => $base ), $te ) );
		$this->assertSame( array(), $ea['events'] );
		$this->assertSame( 'comment', $ee['events'][0]['type'] );
	}

	public function test_junk_token_flood_does_not_lock_out_valid_device() {
		$t  = $this->token( 'editor' );
		$ip = WPyar_Auth::client_ip();
		set_transient( 'wpyar_rl_' . md5( 'bad_' . $ip ), 99, 60 );
		$bad = $this->req( 'GET', '/site', array(), 'wpy_' . str_repeat( 'a', 48 ) );
		$this->assertSame( 429, $bad->get_status() );
		$this->ok( $this->req( 'GET', '/site', array(), $t ) );
		delete_transient( 'wpyar_rl_' . md5( 'bad_' . $ip ) );
	}

	public function test_forms_page_is_clamped() {
		$this->assertIsArray( WPyar_Forms::list_messages( 1000000, 20 ) );
	}

	public function test_token_expires_when_idle_and_slides_on_use() {
		$p = $this->pair( $this->user( 'editor' ) );
		global $wpdb;
		$tbl = WPyar_DB::table( 'devices' );
		$row = WPyar_Auth::get_device( $p['device_id'] );
		$this->assertNotEmpty( $row['expires_at'] );
		$this->assertGreaterThan( time() + 170 * DAY_IN_SECONDS, strtotime( $row['expires_at'] . ' UTC' ) );
		$wpdb->update( $tbl, array( 'expires_at' => gmdate( 'Y-m-d H:i:s', time() - 5 ) ), array( 'id' => $p['device_id'] ) );
		$res = $this->req( 'GET', '/devices', array(), $p['token'] );
		$this->assertSame( 401, $res->get_status() );
		$this->assertSame( 'wpyar_token_expired', $res->get_data()['code'] );
		// A live token that was last seen long ago gets its expiry pushed out again.
		$wpdb->update(
			$tbl,
			array(
				'expires_at' => gmdate( 'Y-m-d H:i:s', time() + 3600 ),
				'last_seen'  => gmdate( 'Y-m-d H:i:s', time() - 3600 ),
			),
			array( 'id' => $p['device_id'] )
		);
		$res = $this->req( 'GET', '/devices', array(), $p['token'] );
		$this->assertSame( 200, $res->get_status() );
		$row = WPyar_Auth::get_device( $p['device_id'] );
		$this->assertGreaterThan( time() + 170 * DAY_IN_SECONDS, strtotime( $row['expires_at'] . ' UTC' ) );
	}

	public function test_dynamic_block_round_trips_raw() {
		$src = '<!-- wp:latest-posts {"postsToShow":3} /-->';
		$b   = WPyar_Blocks::from_content( $src );
		$this->assertSame( 'html', $b[0]['type'] );
		$this->assertSame( 'core/latest-posts', $b[0]['name'] );
		$this->assertStringContainsString( 'wp:latest-posts', $b[0]['html'] );
		wp_set_current_user( $this->user( 'administrator' ) );
		$back = WPyar_Blocks::to_content( $b );
		$this->assertStringContainsString( '<!-- wp:latest-posts {"postsToShow":3} /-->', $back );
	}
}
