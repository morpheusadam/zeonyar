<?php

class SchedTest extends WPyarTestCase {

	protected function setUp(): void {
		parent::setUp();
		delete_option( WPyar_Sched::OPT );
		delete_option( WPyar_Notify::OPT );
		add_filter(
			'pre_http_request',
			static function () {
				return new WP_Error( 'blocked', 'No network in tests.' );
			}
		);
	}

	protected function tearDown(): void {
		remove_all_filters( 'pre_http_request' );
		delete_option( WPyar_Sched::OPT );
		delete_option( WPyar_Notify::OPT );
		parent::tearDown();
	}

	private function n_reminders() {
		global $wpdb;
		$t = WPyar_DB::table( 'events' );
		return (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$t} WHERE type = 'reminder'" ); // phpcs:ignore
	}

	public function test_validate_requires_title_and_time() {
		$this->assertArrayHasKey( 'title', WPyar_Sched::validate( array( 'when' => '2030-01-01 10:00' ) ) );
		$this->assertArrayHasKey(
			'when',
			WPyar_Sched::validate(
				array(
					'title' => 'x',
					'when'  => 'nope',
				)
			)
		);
		$this->assertArrayHasKey(
			'repeat',
			WPyar_Sched::validate(
				array(
					'title'  => 'x',
					'when'   => '2030-01-01 10:00',
					'repeat' => 'hourly',
				)
			)
		);
		$this->assertSame(
			array(),
			WPyar_Sched::validate(
				array(
					'title' => 'x',
					'when'  => '2030-01-01T10:00',
				)
			)
		);
	}

	public function test_create_and_tick_sends_due_item_once() {
		$it = WPyar_Sched::create(
			array(
				'title'   => 'Pay hosting',
				'message' => 'Today',
				'ts'      => time() - 5,
			),
			'app'
		);
		$this->assertSame( 'scheduled', $it['status'] );
		$before = $this->n_reminders();
		$this->assertSame( 1, WPyar_Sched::tick() );
		$this->assertSame( $before + 1, $this->n_reminders() );
		$this->assertSame( 'sent', WPyar_Sched::all()[ $it['id'] ]['status'] );
		$this->assertSame( 0, WPyar_Sched::tick() );
	}

	public function test_future_item_waits_and_cancel_stops_it() {
		$it = WPyar_Sched::create(
			array(
				'title' => 'Later',
				'ts'    => time() + 3600,
			)
		);
		$this->assertSame( 0, WPyar_Sched::tick() );
		WPyar_Sched::cancel( $it['id'] );
		$this->assertSame( 'cancelled', WPyar_Sched::all()[ $it['id'] ]['status'] );
	}

	public function test_repeat_moves_to_next_slot() {
		$it = WPyar_Sched::create(
			array(
				'title'  => 'Daily',
				'ts'     => time() - 10,
				'repeat' => 'daily',
			)
		);
		WPyar_Sched::tick();
		$row = WPyar_Sched::all()[ $it['id'] ];
		$this->assertSame( 'scheduled', $row['status'] );
		$this->assertGreaterThan( time(), $row['ts'] );
		$this->assertLessThanOrEqual( time() + DAY_IN_SECONDS + 5, $row['ts'] );
	}

	public function test_send_now_and_remove() {
		$it = WPyar_Sched::create(
			array(
				'title' => 'Now',
				'ts'    => time() + 9999,
			)
		);
		$this->assertTrue( WPyar_Sched::send( $it['id'] ) );
		$this->assertSame( 'sent', WPyar_Sched::all()[ $it['id'] ]['status'] );
		$this->assertTrue( WPyar_Sched::remove( $it['id'] ) );
		$this->assertArrayNotHasKey( $it['id'], WPyar_Sched::all() );
	}

	public function test_unpaired_device_is_rejected() {
		$this->assertArrayHasKey(
			'device',
			WPyar_Sched::validate(
				array(
					'title'  => 'x',
					'when'   => '2030-01-01 10:00',
					'device' => 999999,
				)
			)
		);
	}

	public function test_expiry_providers_share_the_app_storage() {
		WPyar_Notify::save_partial(
			array(
				'expiry' => array(
					'domain_date'      => '2031-02-03',
					'domain_provider'  => 'Namecheap',
					'hosting_date'     => '2031-04-05',
					'hosting_provider' => 'Hostinger',
				),
			)
		);
		$s = WPyar_Notify::settings();
		$this->assertSame( '2031-02-03', $s['expiry']['domain_date'] );
		$this->assertSame( 'Namecheap', $s['expiry']['domain_provider'] );
		$st = WPyar_Notify::status( $s );
		$this->assertSame( '2031-04-05', $st['hosting']['date'] );
		$this->assertSame( 'Hostinger', $st['hosting']['provider'] );
		$this->assertNotEmpty( WPyar_Notify::validate( array( 'expiry' => array( 'domain_date' => '03/02/2031' ) ) ) );
	}

	public function test_routes_require_authorisation() {
		$r = rest_do_request( new WP_REST_Request( 'GET', '/' . WPYAR_NS . '/scheduled' ) );
		$this->assertContains( $r->get_status(), array( 401, 403 ) );
	}
}
