<?php
/**
 * Dashboard-to-app chat: REST contract, files, delete rules, read state, feed event, capability.
 */
class ChatTest extends WPyarTestCase {

	private $tmp = array();

	protected function setUp(): void {
		parent::setUp();
		add_filter( 'wpyar_chat_trust_tmp', '__return_true' );
		WPyar_DB::install();
	}

	protected function tearDown(): void {
		global $wpdb;
		remove_filter( 'wpyar_chat_trust_tmp', '__return_true' );
		remove_all_filters( 'wpyar_chat_max_bytes' );
		remove_all_filters( 'wpyar_chat_capability' );
		$wpdb->query( 'DELETE FROM ' . WPyar_DB::table( 'chat' ) ); // phpcs:ignore WordPress.DB.PreparedSQL.NotPrepared
		foreach ( $this->tmp as $f ) {
			if ( file_exists( $f ) ) {
				unlink( $f );
			}
		}
		$opt = get_option( WPyar_Notify::OPT, array() );
		if ( isset( $opt['chat'] ) ) {
			unset( $opt['chat'] );
			update_option( WPyar_Notify::OPT, $opt );
		}
		parent::tearDown();
	}

	/** Write a temp file and return a $_FILES-style entry. */
	private function file( $name, $bytes ) {
		$p = tempnam( sys_get_temp_dir(), 'wpyc' );
		file_put_contents( $p, $bytes );
		$this->tmp[] = $p;
		return array(
			'file' => array(
				'name'     => $name,
				'tmp_name' => $p,
				'size'     => strlen( $bytes ),
				'error'    => 0,
				'type'     => '',
			),
		);
	}

	private function png() {
		return base64_decode( 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==' ); // phpcs:ignore WordPress.PHP.DiscouragedPHPFunctions
	}

	/** Dashboard-side request as a given user (cookie auth: nonce is checked by the server layer, not by rest_do_request). */
	private function admin( $method, $route, $params, $uid, $files = null ) {
		WPyar_Auth::reset();
		wp_set_current_user( $uid );
		$r = new WP_REST_Request( $method, '/' . WPyar_Chat::ADMIN_NS . $route );
		if ( 'GET' === $method ) {
			$r->set_query_params( $params );
		} else {
			$r->set_header( 'content-type', 'application/json' );
			$r->set_body( wp_json_encode( $params ) );
		}
		if ( $files ) {
			$r->set_file_params( $files );
		}
		return rest_do_request( $r );
	}

	/** @var int Event id cursor taken at the start of a test (the dev database keeps old events). */
	private $mark = 0;

	private function last_event_id() {
		global $wpdb;
		$t = WPyar_DB::table( 'events' );
		return (int) $wpdb->get_var( "SELECT MAX(id) FROM {$t}" ); // phpcs:ignore
	}

	public function test_app_routes_need_a_token() {
		foreach ( array(
			array( 'GET', '/chat/messages' ),
			array( 'POST', '/chat/messages' ),
			array( 'POST', '/chat/upload' ),
			array( 'DELETE', '/chat/messages/1' ),
			array( 'POST', '/chat/read' ),
			array( 'GET', '/chat/file/1' ),
		) as $c ) {
			$this->assertSame( 401, $this->req( $c[0], $c[1] )->get_status(), $c[0] . ' ' . $c[1] );
		}
	}

	public function test_send_and_list_contract_shape() {
		$p = $this->pair( $this->user( 'editor' ), 'Phone A' );
		$s = $this->req(
			'POST',
			'/chat/messages',
			array(
				'type' => 'text',
				'body' => 'Hello <b>there</b>',
			),
			$p['token']
		);
		$this->assertSame( 201, $s->get_status() );
		$m = $s->get_data();
		foreach ( array( 'id', 'sender', 'author', 'type', 'title', 'body', 'file', 'created_at', 'deleted', 'read' ) as $k ) {
			$this->assertArrayHasKey( $k, $m );
		}
		$this->assertSame( 'app', $m['sender'] );
		$this->assertSame( 'text', $m['type'] );
		$this->assertSame( 'Hello there', $m['body'] );
		$this->assertNull( $m['title'] );
		$this->assertNull( $m['file'] );
		$this->assertFalse( $m['deleted'] );
		$this->assertFalse( $m['read'] );
		$this->assertMatchesRegularExpression( '/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/', $m['created_at'] );

		$l = $this->ok( $this->req( 'GET', '/chat/messages', array(), $p['token'] ) );
		$this->assertCount( 1, $l['messages'] );
		$this->assertSame( 0, $l['unread'] );
		$this->assertArrayHasKey( 'site_name', $l['messages'] ? $l : array() );
	}

	public function test_app_can_send_text_only_and_not_empty() {
		$t = $this->token();
		$this->assertSame(
			400,
			$this->req(
				'POST',
				'/chat/messages',
				array(
					'type'  => 'update',
					'title' => 'x',
					'body'  => 'y',
				),
				$t
			)->get_status()
		);
		$this->assertSame(
			400,
			$this->req(
				'POST',
				'/chat/messages',
				array(
					'type' => 'text',
					'body' => '   ',
				),
				$t
			)->get_status()
		);
	}

	public function test_list_pagination_is_ascending() {
		$p   = $this->pair( $this->user(), 'P' );
		$ids = array();
		for ( $i = 1; $i <= 5; $i++ ) {
			$ids[] = $this->req( 'POST', '/chat/messages', array( 'body' => "m$i" ), $p['token'] )->get_data()['id'];
		}
		$after = $this->ok( $this->req( 'GET', '/chat/messages', array( 'after_id' => $ids[1] ), $p['token'] ) )['messages'];
		$this->assertSame( array( $ids[2], $ids[3], $ids[4] ), wp_list_pluck( $after, 'id' ) );
		$before = $this->ok(
			$this->req(
				'GET',
				'/chat/messages',
				array(
					'before_id' => $ids[3],
					'limit'     => 2,
				),
				$p['token']
			)
		)['messages'];
		$this->assertSame( array( $ids[1], $ids[2] ), wp_list_pluck( $before, 'id' ) );
		$latest = $this->ok( $this->req( 'GET', '/chat/messages', array( 'limit' => 2 ), $p['token'] ) )['messages'];
		$this->assertSame( array( $ids[3], $ids[4] ), wp_list_pluck( $latest, 'id' ) );
	}

	public function test_conversations_are_isolated_per_device() {
		$a = $this->pair( $this->user(), 'A' );
		$b = $this->pair( $this->user(), 'B' );
		$this->req( 'POST', '/chat/messages', array( 'body' => 'secret A' ), $a['token'] );
		$l = $this->ok( $this->req( 'GET', '/chat/messages', array(), $b['token'] ) );
		$this->assertCount( 0, $l['messages'] );
	}

	public function test_upload_image_and_serve_file() {
		$p = $this->pair( $this->user(), 'A' );
		$r = $this->req( 'POST', '/chat/upload', array( 'body' => 'look' ), $p['token'], $this->file( 'shot.png', $this->png() ) );
		$this->assertSame( 201, $r->get_status(), wp_json_encode( $r->get_data() ) );
		$m = $r->get_data();
		$this->assertSame( 'image', $m['type'] );
		$this->assertSame( 'look', $m['body'] );
		$this->assertSame( 'shot.png', $m['file']['name'] );
		$this->assertSame( 'image/png', $m['file']['mime'] );
		$this->assertStringContainsString( '/chat/file/' . $m['id'], $m['file']['url'] );

		$f = $this->req( 'GET', '/chat/file/' . $m['id'], array(), $p['token'] );
		$this->assertSame( 200, $f->get_status() );
		$this->assertSame( $this->png(), $f->get_data() );
		$h = $f->get_headers();
		$this->assertSame( 'image/png', $h['Content-Type'] );
		$this->assertStringStartsWith( 'inline;', $h['Content-Disposition'] );

		$other = $this->token();
		$this->assertSame( 404, $this->req( 'GET', '/chat/file/' . $m['id'], array(), $other )->get_status() );

		$row = WPyar_Chat::get( $m['id'] );
		$this->assertFileExists( WPyar_Chat::abs_path( $row ) );
		$base = WPyar_Chat::base_dir();
		$this->assertFileExists( $base . '/.htaccess' );
		$this->assertFileExists( $base . '/index.php' );
	}

	public function test_upload_pdf_is_a_file_with_attachment_disposition() {
		$p = $this->pair( $this->user(), 'A' );
		$r = $this->req( 'POST', '/chat/upload', array(), $p['token'], $this->file( 'doc.pdf', "%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF" ) );
		$this->assertSame( 201, $r->get_status(), wp_json_encode( $r->get_data() ) );
		$this->assertSame( 'file', $r->get_data()['type'] );
		$f = $this->req( 'GET', '/chat/file/' . $r->get_data()['id'], array(), $p['token'] );
		$this->assertStringStartsWith( 'attachment;', $f->get_headers()['Content-Disposition'] );
	}

	public function test_upload_rejects_bad_type_fake_image_and_too_big() {
		$t = $this->token();
		$this->assertSame( 415, $this->req( 'POST', '/chat/upload', array(), $t, $this->file( 'x.php', '<?php echo 1;' ) )->get_status() );
		$this->assertSame( 415, $this->req( 'POST', '/chat/upload', array(), $t, $this->file( 'x.svg', '<svg xmlns="http://www.w3.org/2000/svg"/>' ) )->get_status() );
		$this->assertSame( 415, $this->req( 'POST', '/chat/upload', array(), $t, $this->file( 'fake.png', '<?php echo 1;' ) )->get_status() );
		$this->assertSame( 400, $this->req( 'POST', '/chat/upload', array(), $t )->get_status() );
		add_filter(
			'wpyar_chat_max_bytes',
			static function () {
				return 1024;
			}
		);
		$this->assertSame( 413, $this->req( 'POST', '/chat/upload', array(), $t, $this->file( 'big.txt', str_repeat( 'a', 2048 ) ) )->get_status() );
	}

	public function test_delete_rules_and_tombstone() {
		$a    = $this->pair( $this->user(), 'A' );
		$b    = $this->pair( $this->user(), 'B' );
		$up   = $this->req( 'POST', '/chat/upload', array( 'body' => 'cap' ), $a['token'], $this->file( 'a.png', $this->png() ) )->get_data();
		$path = WPyar_Chat::abs_path( WPyar_Chat::get( $up['id'] ) );
		$this->assertNotSame( '', $path );

		// Another device cannot delete it.
		$this->assertSame( 404, $this->req( 'DELETE', '/chat/messages/' . $up['id'], array(), $b['token'] )->get_status() );
		// Own delete: tombstone.
		$d = $this->ok( $this->req( 'DELETE', '/chat/messages/' . $up['id'], array(), $a['token'] ) );
		$this->assertSame(
			array(
				'deleted' => true,
				'id'      => $up['id'],
			),
			$d
		);
		$this->assertFileDoesNotExist( $path );
		$m = $this->ok( $this->req( 'GET', '/chat/messages', array(), $a['token'] ) )['messages'][0];
		$this->assertTrue( $m['deleted'] );
		$this->assertSame( '', $m['body'] );
		$this->assertNull( $m['file'] );
		$this->assertSame( 404, $this->req( 'GET', '/chat/file/' . $up['id'], array(), $a['token'] )->get_status() );

		// A site message cannot be deleted from the app.
		$admin = $this->user( 'administrator' );
		$site  = $this->admin(
			'POST',
			'/chat/messages',
			array(
				'device_id' => $a['device_id'],
				'body'      => 'hi',
			),
			$admin
		)->get_data();
		$this->assertSame( 403, $this->req( 'DELETE', '/chat/messages/' . $site['id'], array(), $a['token'] )->get_status() );
	}

	public function test_read_state() {
		$p     = $this->pair( $this->user(), 'A' );
		$admin = $this->user( 'administrator' );
		$m1    = $this->admin(
			'POST',
			'/chat/messages',
			array(
				'device_id' => $p['device_id'],
				'body'      => 'one',
			),
			$admin
		)->get_data();
		$m2    = $this->admin(
			'POST',
			'/chat/messages',
			array(
				'device_id' => $p['device_id'],
				'body'      => 'two',
			),
			$admin
		)->get_data();
		$l     = $this->ok( $this->req( 'GET', '/chat/messages', array(), $p['token'] ) );
		$this->assertSame( 2, $l['unread'] );
		$r = $this->ok( $this->req( 'POST', '/chat/read', array( 'last_id' => $m1['id'] ), $p['token'] ) );
		$this->assertSame( 1, $r['unread'] );
		$r = $this->ok( $this->req( 'POST', '/chat/read', array( 'last_id' => $m2['id'] ), $p['token'] ) );
		$this->assertSame( 0, $r['unread'] );
		$l = $this->ok( $this->req( 'GET', '/chat/messages', array(), $p['token'] ) );
		$this->assertTrue( $l['messages'][0]['read'] );

		// App message unread for the dashboard until it reads.
		$this->req( 'POST', '/chat/messages', array( 'body' => 'from app' ), $p['token'] );
		$this->assertSame( 1, WPyar_Chat::unread_total() );
		$last = $this->admin( 'GET', '/chat/messages', array( 'device_id' => $p['device_id'] ), $admin )->get_data();
		$this->assertSame( 1, $last['unread'] );
		$this->admin(
			'POST',
			'/chat/read',
			array(
				'device_id' => $p['device_id'],
				'last_id'   => end( $last['messages'] )['id'],
			),
			$admin
		);
		$this->assertSame( 0, WPyar_Chat::unread_total() );
	}

	public function test_unread_heartbeat_and_notice() {
		$admin = $this->user( 'administrator' );
		wp_set_current_user( $admin );
		$out = WPyar_Chat::heartbeat_received( array(), array( 'wpyar_unread' => 1 ) );
		$this->assertArrayHasKey( 'wpyar_unread', $out );
		$this->assertSame( 0, $out['wpyar_unread'] );
		$this->assertSame( array(), WPyar_Chat::heartbeat_received( array(), array() ) );
		$GLOBALS['pagenow'] = 'index.php';
		ob_start();
		WPyar_Chat::unread_notice();
		$html = ob_get_clean();
		$this->assertStringContainsString( 'data-wpyar-unread-notice', $html );
		$this->assertStringContainsString( 'tab=chat', $html );
		$GLOBALS['pagenow'] = 'edit.php';
		ob_start();
		WPyar_Chat::unread_notice();
		$this->assertSame( '', ob_get_clean() );
	}

	public function test_update_card_and_feed_event() {
		$this->mark = $this->last_event_id();
		$p          = $this->pair( $this->user(), 'A' );
		$other      = $this->pair( $this->user(), 'B' );
		$admin      = $this->user( 'administrator' );
		wp_update_user(
			array(
				'ID'           => $admin,
				'display_name' => 'Freelancer Sam',
			)
		);

		$r = $this->admin(
			'POST',
			'/chat/messages',
			array(
				'device_id' => $p['device_id'],
				'type'      => 'update',
				'title'     => 'Site is live',
				'body'      => 'Launched today',
			),
			$admin
		);
		$this->assertSame( 201, $r->get_status(), wp_json_encode( $r->get_data() ) );
		$m = $r->get_data();
		$this->assertSame( 'update', $m['type'] );
		$this->assertSame( 'Site is live', $m['title'] );
		$this->assertSame( 'site', $m['sender'] );
		$this->assertSame( 'Freelancer Sam', $m['author'] );

		$ev   = $this->ok( $this->req( 'GET', '/events', array( 'since' => $this->mark ), $p['token'] ) )['events'];
		$chat = array_values(
			array_filter(
				$ev,
				static function ( $e ) {
					return 'chat_message' === $e['type'];
				}
			)
		);
		$this->assertCount( 1, $chat );
		$this->assertSame( 'chat', $chat[0]['category'] );
		$this->assertSame( 'chat', $chat[0]['target'] );
		$this->assertSame( 'Freelancer Sam', $chat[0]['title'] );
		$this->assertSame( 'Update: Site is live', $chat[0]['body'] );
		$this->assertSame( $m['id'], $chat[0]['object_id'] );
		$this->assertArrayHasKey( 'fa', $chat[0]['i18n'] );

		// Addressed to one device only.
		$ev2 = $this->ok( $this->req( 'GET', '/events', array( 'since' => $this->mark ), $other['token'] ) )['events'];
		$this->assertCount(
			0,
			array_filter(
				$ev2,
				static function ( $e ) {
					return 'chat_message' === $e['type'];
				}
			)
		);

		// A file message previews as the file name.
		$this->admin( 'POST', '/chat/upload', array( 'device_id' => $p['device_id'] ), $admin, $this->file( 'plan.pdf', "%PDF-1.4\n%%EOF" ) );
		$ev     = $this->ok( $this->req( 'GET', '/events', array( 'since' => $this->mark ), $p['token'] ) )['events'];
		$bodies = wp_list_pluck( $ev, 'body' );
		$this->assertContains( "\u{1F4CE} plan.pdf", $bodies );
	}

	public function test_chat_toggle_off_emits_nothing() {
		$this->mark  = $this->last_event_id();
		$p           = $this->pair( $this->user(), 'A' );
		$admin       = $this->user( 'administrator' );
		$opt         = get_option( WPyar_Notify::OPT, array() );
		$opt['chat'] = array( 'enabled' => false );
		update_option( WPyar_Notify::OPT, $opt );
		$this->assertFalse( WPyar_Notify::settings()['chat']['enabled'] );
		$this->admin(
			'POST',
			'/chat/messages',
			array(
				'device_id' => $p['device_id'],
				'body'      => 'quiet',
			),
			$admin
		);
		$ev = $this->ok( $this->req( 'GET', '/events', array( 'since' => $this->mark ), $p['token'] ) )['events'];
		$this->assertCount(
			0,
			array_filter(
				$ev,
				static function ( $e ) {
					return 'chat_message' === $e['type'];
				}
			)
		);
		$this->assertTrue( WPyar_Notify::defaults()['chat']['enabled'] );
	}

	public function test_dashboard_routes_need_the_capability() {
		$p      = $this->pair( $this->user(), 'A' );
		$editor = $this->user( 'editor' );
		$admin  = $this->user( 'administrator' );
		foreach ( array(
			array( 'GET', '/chat/devices', array() ),
			array( 'GET', '/chat/messages', array( 'device_id' => $p['device_id'] ) ),
			array(
				'POST',
				'/chat/messages',
				array(
					'device_id' => $p['device_id'],
					'body'      => 'x',
				),
			),
			array(
				'POST',
				'/chat/read',
				array(
					'device_id' => $p['device_id'],
					'last_id'   => 1,
				),
			),
			array( 'GET', '/chat/unread', array() ),
		) as $c ) {
			$this->assertSame( 403, $this->admin( $c[0], $c[1], $c[2], $editor )->get_status(), 'editor ' . $c[1] );
			$this->assertSame( 401, $this->admin( $c[0], $c[1], $c[2], 0 )->get_status(), 'anon ' . $c[1] );
		}
		$d = $this->admin( 'GET', '/chat/devices', array(), $admin );
		$this->assertSame( 200, $d->get_status() );
		$this->assertContains( $p['device_id'], wp_list_pluck( $d->get_data()['devices'], 'id' ) );

		// The capability is filterable.
		add_filter(
			'wpyar_chat_capability',
			static function () {
				return 'edit_posts';
			}
		);
		$this->assertSame( 200, $this->admin( 'GET', '/chat/unread', array(), $editor )->get_status() );
	}

	public function test_dashboard_can_delete_only_site_messages() {
		$p     = $this->pair( $this->user(), 'A' );
		$admin = $this->user( 'administrator' );
		$app   = $this->req( 'POST', '/chat/messages', array( 'body' => 'from phone' ), $p['token'] )->get_data();
		$site  = $this->admin(
			'POST',
			'/chat/messages',
			array(
				'device_id' => $p['device_id'],
				'body'      => 'from site',
			),
			$admin
		)->get_data();
		$this->assertSame( 403, $this->admin( 'DELETE', '/chat/messages/' . $app['id'], array(), $admin )->get_status() );
		$d = $this->admin( 'DELETE', '/chat/messages/' . $site['id'], array(), $admin );
		$this->assertSame( 200, $d->get_status() );
		$this->assertTrue( $d->get_data()['deleted'] );
		$this->assertTrue( WPyar_Chat::format( WPyar_Chat::get( $site['id'] ) )['deleted'] );
	}

	public function test_dashboard_file_url_and_unknown_device() {
		$p     = $this->pair( $this->user(), 'A' );
		$admin = $this->user( 'administrator' );
		$m     = $this->admin( 'POST', '/chat/upload', array( 'device_id' => $p['device_id'] ), $admin, $this->file( 'a.png', $this->png() ) )->get_data();
		$this->assertSame( 'image', $m['type'] );
		$this->assertStringContainsString( 'wpyar-admin/v1/chat/file/' . $m['id'], rawurldecode( $m['file']['url'] ) );
		$this->assertStringContainsString( '_wpnonce=', $m['file']['url'] );
		$f = $this->admin( 'GET', '/chat/file/' . $m['id'], array(), $admin );
		$this->assertSame( 200, $f->get_status() );
		$this->assertSame( $this->png(), $f->get_data() );
		$this->assertSame(
			404,
			$this->admin(
				'POST',
				'/chat/messages',
				array(
					'device_id' => 999999,
					'body'      => 'x',
				),
				$admin
			)->get_status()
		);
	}
}
