<?php
/**
 * Project feature: checklists, done-work timeline and invoices.
 */
class WorkTest extends WPyarTestCase {

	private $event_floor = 0;

	protected function setUp(): void {
		global $wpdb;
		WPyar_Work::maybe_upgrade();
		update_option(
			'wpyar_work_notify',
			array(
				'created' => 0,
				'ticked'  => 1,
			),
			false
		);
		$this->event_floor = (int) $wpdb->get_var( 'SELECT COALESCE(MAX(id),0) FROM ' . WPyar_DB::table( 'events' ) ); // phpcs:ignore WordPress.DB
		$this->wipe();
	}

	protected function tearDown(): void {
		global $wpdb;
		delete_option( 'wpyar_work_notify' );
		$this->wipe();
		$wpdb->query( $wpdb->prepare( 'DELETE FROM ' . WPyar_DB::table( 'events' ) . " WHERE type = 'work' AND id > %d", $this->event_floor ) ); // phpcs:ignore WordPress.DB
		parent::tearDown();
	}

	public function test_creating_a_list_notifies_unless_switched_off() {
		global $wpdb;
		$tbl = WPyar_DB::table( 'events' );
		update_option(
			'wpyar_work_notify',
			array(
				'created' => 1,
				'ticked'  => 1,
			),
			false
		);
		$before = (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$tbl} WHERE type='work'" ); // phpcs:ignore WordPress.DB
		WPyar_Work::list_add( 'Notify me' );
		$this->assertSame( $before + 1, (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$tbl} WHERE type='work'" ) ); // phpcs:ignore WordPress.DB
		update_option(
			'wpyar_work_notify',
			array(
				'created' => 0,
				'ticked'  => 1,
			),
			false
		);
		WPyar_Work::list_add( 'Quiet one' );
		$this->assertSame( $before + 1, (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$tbl} WHERE type='work'" ) ); // phpcs:ignore WordPress.DB
		$this->assertTrue( WPyar_Work::notify_on( 'ticked' ) );
	}

	private function assertWPError( $v, $msg = '' ) {
		$this->assertInstanceOf( WP_Error::class, $v, $msg );
	}

	private function wipe() {
		global $wpdb;
		foreach ( array( 'checklist_items', 'checklists', 'invoices' ) as $t ) {
			$wpdb->query( 'DELETE FROM ' . WPyar_Work::table( $t ) ); // phpcs:ignore WordPress.DB
		}
		delete_option( WPyar_Work::OPT_TICKS );
		delete_option( WPyar_Work::OPT_REV );
		wp_clear_scheduled_hook( 'wpyar_work_flush' );
	}

	private function work_events() {
		global $wpdb;
		return $wpdb->get_results( $wpdb->prepare( 'SELECT * FROM ' . WPyar_DB::table( 'events' ) . " WHERE type = 'work' AND id > %d ORDER BY id", $this->event_floor ), ARRAY_A ); // phpcs:ignore WordPress.DB
	}

	private function lines() {
		return array(
			array(
				'desc'  => 'Logo design',
				'qty'   => 2,
				'price' => 150,
			),
			array(
				'desc'  => 'Hosting',
				'qty'   => 1,
				'price' => 50,
			),
		);
	}

	private function invoice( $status = 'draft', $number = '' ) {
		$id = WPyar_Work::invoice_save(
			array(
				'number'   => $number,
				'title'    => 'Website',
				'currency' => 'USD',
				'items'    => $this->lines(),
			)
		);
		$this->assertIsInt( $id );
		if ( 'draft' !== $status ) {
			$this->assertTrue( WPyar_Work::invoice_status( $id, 'sent' ) );
			if ( 'paid' === $status ) {
				$this->assertTrue( WPyar_Work::invoice_status( $id, 'paid' ) );
			}
		}
		return $id;
	}

	/* ---------------------------------------------------------------- auth */

	public function test_routes_need_a_device_token() {
		foreach ( array( '/work/summary', '/work/checklists', '/work/timeline', '/work/invoices', '/work/invoices/1' ) as $r ) {
			$res = $this->req( 'GET', $r );
			$this->assertSame( 401, $res->get_status(), $r );
		}
		$res = $this->req( 'GET', '/work/summary', array(), 'wpyar_bogus_token' );
		$this->assertSame( 401, $res->get_status() );
	}

	/* --------------------------------------------------------- checklists */

	public function test_checklists_shape_and_progress() {
		$l = WPyar_Work::list_add( 'Launch' );
		$a = WPyar_Work::item_add( $l, 'Buy domain', 'note a' );
		$b = WPyar_Work::item_add( $l, 'Install theme' );
		WPyar_Work::item_toggle( $a, true );

		$d = $this->ok( $this->req( 'GET', '/work/checklists', array(), $this->token() ) );
		$this->assertCount( 1, $d['checklists'] );
		$c = $d['checklists'][0];
		$this->assertSame( 'Launch', $c['title'] );
		$this->assertSame(
			array(
				'done'  => 1,
				'total' => 2,
			),
			$c['progress']
		);
		$this->assertCount( 2, $c['items'] );
		$this->assertSame( 'Buy domain', $c['items'][0]['title'] );
		$this->assertTrue( $c['items'][0]['done'] );
		$this->assertMatchesRegularExpression( '/^\d{4}-\d{2}-\d{2}T[\d:]+/', $c['items'][0]['done_at'] );
		$this->assertSame( 'note a', $c['items'][0]['note'] );
		$this->assertFalse( $c['items'][1]['done'] );
		$this->assertNull( $c['items'][1]['done_at'] );
		$this->assertArrayHasKey( 'updated_at', $d );
		$this->assertSame( $b, $c['items'][1]['id'] );
	}

	public function test_reorder_and_delete() {
		$l1 = WPyar_Work::list_add( 'One' );
		$l2 = WPyar_Work::list_add( 'Two' );
		WPyar_Work::list_move( $l2, 'up' );
		$d = $this->ok( $this->req( 'GET', '/work/checklists', array(), $this->token() ) );
		$this->assertSame( array( 'Two', 'One' ), wp_list_pluck( $d['checklists'], 'title' ) );

		$i1 = WPyar_Work::item_add( $l1, 'A' );
		$i2 = WPyar_Work::item_add( $l1, 'B' );
		WPyar_Work::item_move( $i2, 'up' );
		$d   = $this->ok( $this->req( 'GET', '/work/checklists', array(), $this->token() ) );
		$one = $d['checklists'][1];
		$this->assertSame( array( 'B', 'A' ), wp_list_pluck( $one['items'], 'title' ) );

		WPyar_Work::list_delete( $l1 );
		$d = $this->ok( $this->req( 'GET', '/work/checklists', array(), $this->token() ) );
		$this->assertCount( 1, $d['checklists'] );
		$this->assertNull( WPyar_Work::item( $i1 ) );
	}

	public function test_empty_title_is_rejected() {
		$this->assertWPError( WPyar_Work::list_add( '   ' ) );
		$l = WPyar_Work::list_add( 'X' );
		$this->assertWPError( WPyar_Work::item_add( $l, '' ) );
	}

	public function test_timeline_orders_by_done_at_and_clamps_limit() {
		global $wpdb;
		$l = WPyar_Work::list_add( 'Plan' );
		$a = WPyar_Work::item_add( $l, 'First' );
		$b = WPyar_Work::item_add( $l, 'Second' );
		$c = WPyar_Work::item_add( $l, 'Never' );
		WPyar_Work::item_toggle( $a, true );
		WPyar_Work::item_toggle( $b, true );
		$wpdb->update( WPyar_Work::table( 'checklist_items' ), array( 'done_at' => '2026-01-01 10:00:00' ), array( 'id' => $a ) ); // phpcs:ignore WordPress.DB
		$wpdb->update( WPyar_Work::table( 'checklist_items' ), array( 'done_at' => '2026-01-02 10:00:00' ), array( 'id' => $b ) ); // phpcs:ignore WordPress.DB

		$tok = $this->token();
		$d   = $this->ok( $this->req( 'GET', '/work/timeline', array(), $tok ) );
		$this->assertSame( array( 'Second', 'First' ), wp_list_pluck( $d['items'], 'title' ) );
		$this->assertSame( 'Plan', $d['items'][0]['checklist'] );
		$this->assertSame( array( 'id', 'title', 'checklist', 'done_at' ), array_keys( $d['items'][0] ) );
		$this->assertNotContains( $c, wp_list_pluck( $d['items'], 'id' ) );

		$d = $this->ok( $this->req( 'GET', '/work/timeline', array( 'limit' => 1 ), $tok ) );
		$this->assertCount( 1, $d['items'] );
		$d = $this->ok( $this->req( 'GET', '/work/timeline', array( 'limit' => 9999 ), $tok ) );
		$this->assertLessThanOrEqual( 200, count( $d['items'] ) );
	}

	/* ------------------------------------------------------------ invoices */

	public function test_drafts_are_hidden_from_the_app() {
		$draft = $this->invoice( 'draft', 'D-1' );
		$sent  = $this->invoice( 'sent', 'S-1' );
		$tok   = $this->token();

		$d = $this->ok( $this->req( 'GET', '/work/invoices', array(), $tok ) );
		$this->assertSame( array( 'S-1' ), wp_list_pluck( $d['invoices'], 'number' ) );
		$this->assertSame(
			array( 'id', 'number', 'title', 'status', 'currency', 'total', 'issued_at', 'due_at' ),
			array_keys( $d['invoices'][0] )
		);
		$this->assertSame( 'sent', $d['invoices'][0]['status'] );
		$this->assertEquals( 350, $d['invoices'][0]['total'] );

		$this->assertSame( 404, $this->req( 'GET', '/work/invoices/' . $draft, array(), $tok )->get_status() );
		$this->assertSame( 404, $this->req( 'GET', '/work/invoices/999999', array(), $tok )->get_status() );

		$one = $this->ok( $this->req( 'GET', '/work/invoices/' . $sent, array(), $tok ) );
		$this->assertSame( 'S-1', $one['number'] );
		$this->assertCount( 2, $one['items'] );
		$this->assertSame( array( 'desc', 'qty', 'price', 'amount' ), array_keys( $one['items'][0] ) );
		$this->assertEquals( 300, $one['items'][0]['amount'] );
		foreach ( array( 'discount', 'tax_percent', 'note', 'site' ) as $k ) {
			$this->assertArrayHasKey( $k, $one );
		}
		$this->assertArrayHasKey( 'name', $one['site'] );
		$this->assertArrayHasKey( 'logo', $one['site'] );
	}

	public function test_totals_with_discount_and_tax() {
		$id  = WPyar_Work::invoice_save(
			array(
				'number'      => 'T-1',
				'currency'    => 'usd',
				'items'       => $this->lines(),
				'discount'    => 50,
				'tax_percent' => 10,
			)
		);
		$inv = WPyar_Work::invoice( $id );
		// (350 - 50) * 1.10 = 330.
		$this->assertEquals( 330, $inv['total'] );
		$this->assertSame( 'USD', $inv['currency'] );
	}

	public function test_status_transitions_and_locks() {
		$id = $this->invoice( 'draft', 'L-1' );
		$this->assertWPError( WPyar_Work::invoice_status( $id, 'paid' ), 'draft cannot jump to paid' );
		$this->assertTrue( WPyar_Work::invoice_status( $id, 'sent' ) );
		$this->assertTrue( WPyar_Work::invoice_status( $id, 'paid' ) );

		$res = WPyar_Work::invoice_save(
			array(
				'id'    => $id,
				'title' => 'changed',
			)
		);
		$this->assertWPError( $res );
		$this->assertSame( 409, $res->get_error_data()['status'] );
		$this->assertWPError( WPyar_Work::invoice_delete( $id ), 'paid invoices stay' );

		$empty = WPyar_Work::invoice_save( array( 'number' => 'E-1' ) );
		$this->assertWPError( WPyar_Work::invoice_status( $empty, 'sent' ), 'sending needs a line' );
	}

	public function test_duplicate_number_is_a_conflict() {
		$this->invoice( 'draft', 'DUP' );
		$res = WPyar_Work::invoice_save(
			array(
				'number' => 'DUP',
				'items'  => $this->lines(),
			)
		);
		$this->assertWPError( $res );
		$this->assertSame( 409, $res->get_error_data()['status'] );
	}

	public function test_automatic_numbers_increase() {
		$a = WPyar_Work::invoice( $this->invoice() );
		$b = WPyar_Work::invoice( $this->invoice() );
		$this->assertMatchesRegularExpression( '/^INV-\d{4}$/', $a['number'] );
		$this->assertNotSame( $a['number'], $b['number'] );
	}

	/* ------------------------------------------------------------- summary */

	public function test_summary_counts() {
		$l = WPyar_Work::list_add( 'S' );
		$a = WPyar_Work::item_add( $l, 'a' );
		WPyar_Work::item_add( $l, 'b' );
		WPyar_Work::item_toggle( $a, true );
		$this->invoice( 'sent', 'U-1' );
		$this->invoice( 'paid', 'U-2' );
		$this->invoice( 'draft', 'U-3' );

		$d = $this->ok( $this->req( 'GET', '/work/summary', array(), $this->token() ) );
		$this->assertSame(
			array(
				'total_items' => 2,
				'done_items'  => 1,
			),
			$d['checklists']
		);
		$this->assertSame( 1, $d['invoices']['unpaid_count'] );
		$this->assertEquals( 350, $d['invoices']['unpaid_total'] );
		$this->assertSame( 'USD', $d['invoices']['currency'] );
		$this->assertArrayHasKey( 'updated_at', $d );
		$this->assertArrayHasKey( 'rev', $d );
	}

	public function test_rev_changes_on_edit_only() {
		$tok = $this->token();
		$r0  = $this->ok( $this->req( 'GET', '/work/summary', array(), $tok ) )['rev'];
		$r1  = $this->ok( $this->req( 'GET', '/work/summary', array(), $tok ) )['rev'];
		$this->assertSame( $r0, $r1 );
		WPyar_Work::list_add( 'Bump' );
		$r2 = $this->ok( $this->req( 'GET', '/work/summary', array(), $tok ) )['rev'];
		$this->assertNotSame( $r0, $r2 );
	}

	public function test_etag_gives_304_until_something_changes() {
		$tok = $this->token();
		WPyar_Work::list_add( 'Tagged' );
		foreach ( array( '/work/summary', '/work/checklists', '/work/invoices' ) as $route ) {
			$first = $this->req( 'GET', $route, array(), $tok );
			$this->assertSame( 200, $first->get_status(), $route );
			$etag = $first->get_headers()['ETag'];
			$this->assertNotEmpty( $etag );
			$this->assertStringContainsString( 'no-cache', $first->get_headers()['Cache-Control'] );

			WPyar_Auth::reset();
			wp_set_current_user( 0 );
			$r = new WP_REST_Request( 'GET', '/' . WPYAR_NS . $route );
			$r->set_header( 'Authorization', 'Bearer ' . $tok );
			$r->set_header( 'If-None-Match', $etag );
			$again = rest_do_request( $r );
			$this->assertSame( 304, $again->get_status(), $route );
			$this->assertNull( $again->get_data() );
		}

		$first = $this->req( 'GET', '/work/checklists', array(), $tok );
		$etag  = $first->get_headers()['ETag'];
		WPyar_Work::list_add( 'Changed' );
		WPyar_Auth::reset();
		$r = new WP_REST_Request( 'GET', '/' . WPYAR_NS . '/work/checklists' );
		$r->set_header( 'Authorization', 'Bearer ' . $tok );
		$r->set_header( 'If-None-Match', $etag );
		$this->assertSame( 200, rest_do_request( $r )->get_status() );
	}

	/* -------------------------------------------------------------- events */

	public function test_ticks_are_debounced_into_one_event() {
		$l   = WPyar_Work::list_add( 'Batch' );
		$ids = array();
		for ( $i = 1; $i <= 3; $i++ ) {
			$ids[] = WPyar_Work::item_add( $l, 'Task ' . $i );
		}
		foreach ( $ids as $id ) {
			WPyar_Work::item_toggle( $id, true );
		}
		$this->assertCount( 0, $this->work_events(), 'nothing is recorded before the debounce window ends' );
		$this->assertNotFalse( wp_next_scheduled( 'wpyar_work_flush' ) );

		$this->assertGreaterThan( 0, WPyar_Work::flush_ticks() );
		$ev = $this->work_events();
		$this->assertCount( 1, $ev );
		$this->assertSame( 'work:checklist', $ev[0]['target'] );
		$this->assertStringContainsString( '3', $ev[0]['title'] );
		$this->assertSame( 'Batch', $ev[0]['body'] );
		$this->assertSame( 0, WPyar_Work::flush_ticks(), 'second flush has nothing left' );
	}

	public function test_single_tick_event_and_untick_cancels() {
		$l = WPyar_Work::list_add( 'Solo' );
		$a = WPyar_Work::item_add( $l, 'Write copy' );
		$b = WPyar_Work::item_add( $l, 'Oops' );
		WPyar_Work::item_toggle( $a, true );
		WPyar_Work::item_toggle( $b, true );
		WPyar_Work::item_toggle( $b, false );
		WPyar_Work::flush_ticks();
		$ev = $this->work_events();
		$this->assertCount( 1, $ev );
		$this->assertSame( '✓ Write copy', $ev[0]['title'] );
		$this->assertSame( 'Solo', $ev[0]['body'] );
	}

	public function test_sending_an_invoice_emits_one_event() {
		$id = $this->invoice( 'draft', 'EV-1' );
		$this->assertCount( 0, $this->work_events(), 'a draft is silent' );
		WPyar_Work::invoice_status( $id, 'sent' );
		$ev = $this->work_events();
		$this->assertCount( 1, $ev );
		$this->assertSame( 'work:invoice:' . $id, $ev[0]['target'] );
		$this->assertSame( $id, (int) $ev[0]['object_id'] );
		$data = json_decode( (string) $ev[0]['data'], true );
		$this->assertStringContainsString( 'EV-1', $data['i18n']['fa']['title'] );
		$this->assertStringContainsString( 'EV-1', $data['i18n']['en']['title'] );

		WPyar_Work::invoice_status( $id, 'cancelled' );
		WPyar_Work::invoice_status( $id, 'draft' );
		WPyar_Work::invoice_status( $id, 'sent' );
		$this->assertCount( 1, $this->work_events(), 'sending again does not repeat the event' );
	}

	public function test_work_events_reach_the_feed_for_a_paired_device() {
		$tok = $this->token();
		WPyar_Work::invoice_status( $this->invoice( 'draft', 'FD-1' ), 'sent' );
		$d     = $this->ok( $this->req( 'GET', '/events', array( 'since' => $this->event_floor ), $tok ) );
		$types = wp_list_pluck( isset( $d['events'] ) ? $d['events'] : array(), 'type' );
		$this->assertContains( 'work', $types );
	}

	/* ---------------------------------------------------------- admin AJAX */

	private function ajax_call( $fields, $uid, $nonce = true ) {
		wp_set_current_user( $uid );
		$_POST    = $fields;
		$_REQUEST = $fields;
		if ( $nonce ) {
			$_POST['nonce'] = $_REQUEST['nonce'] = wp_create_nonce( 'wpyar_work' );
		}
		add_filter(
			'wp_die_ajax_handler',
			static function () {
				return static function () {
					throw new RuntimeException( 'wp_die' );
				};
			},
			99
		);
		add_filter( 'wp_doing_ajax', '__return_true' );
		ob_start();
		try {
			WPyar_Work::ajax();
		} catch ( RuntimeException $e ) {
			unset( $e );
		}
		$out = ob_get_clean();
		remove_all_filters( 'wp_die_ajax_handler' );
		remove_filter( 'wp_doing_ajax', '__return_true' );
		$_POST = $_REQUEST = array();
		return json_decode( $out, true );
	}

	public function test_ajax_needs_nonce_and_manage_options() {
		$admin  = $this->user( 'administrator' );
		$editor = $this->user( 'editor' );

		$no = $this->ajax_call( array( 'op' => 'load' ), $admin, false );
		$this->assertFalse( $no['success'] );

		$ed = $this->ajax_call(
			array(
				'op'    => 'list_add',
				'title' => 'Nope',
			),
			$editor
		);
		$this->assertFalse( $ed['success'] );
		$this->assertCount( 0, WPyar_Work::lists() );

		$ok = $this->ajax_call(
			array(
				'op'    => 'list_add',
				'title' => 'Yes',
			),
			$admin
		);
		$this->assertTrue( $ok['success'] );
		$this->assertCount( 1, WPyar_Work::lists() );
	}

	public function test_ajax_errors_use_the_error_status() {
		$admin = $this->user( 'administrator' );
		$res   = $this->ajax_call(
			array(
				'op'    => 'list_add',
				'title' => '',
			),
			$admin
		);
		$this->assertFalse( $res['success'] );
		$this->assertNotEmpty( $res['data']['message'] );
	}

	public function test_admin_state_lists_drafts_but_app_does_not() {
		$this->invoice( 'draft', 'A-1' );
		$st = WPyar_Work::admin_state();
		$this->assertArrayHasKey( 'checklists', $st );
		$this->assertArrayHasKey( 'invoices', $st );
		$this->assertCount( 1, $st['invoices'] );
	}

	public function test_print_view_is_escaped() {
		$id   = WPyar_Work::invoice_save(
			array(
				'number' => 'P-1',
				'title'  => '<script>alert(1)</script>',
				'items'  => array(
					array(
						'desc'  => '<b>x</b>',
						'qty'   => 1,
						'price' => 5,
					),
				),
			)
		);
		$html = WPyar_Work::print_html( WPyar_Work::invoice( $id ) );
		$this->assertStringNotContainsString( '<script>alert', $html );
		$this->assertStringNotContainsString( '<b>x</b>', $html );
		$this->assertStringContainsString( 'P-1', $html );
	}
}
