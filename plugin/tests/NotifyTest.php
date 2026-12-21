<?php

class NotifyTest extends WPyarTestCase {

	private $dispatched = array();

	protected function setUp(): void {
		parent::setUp();
		$this->reset_state();
		$this->dispatched = array();
		add_filter(
			'pre_http_request',
			static function () {
				return new WP_Error( 'blocked', 'No network in tests.' );
			}
		);
	}

	protected function tearDown(): void {
		remove_all_filters( 'pre_http_request' );
		remove_all_filters( 'wpyar_push_dispatch' );
		remove_all_filters( 'wpyar_ssl_expiry' );
		$this->reset_state();
		parent::tearDown();
	}

	private function reset_state() {
		delete_option( WPyar_Notify::OPT );
		delete_option( WPyar_Notify::SENT );
		delete_option( WPyar_Alerts::OPT );
		delete_transient( WPyar_Notify::SSLC );
		global $wpdb;
		$wpdb->query( "DELETE FROM {$wpdb->options} WHERE option_name LIKE '\_transient\_wpyar\_%' OR option_name LIKE '\_transient\_timeout\_wpyar\_%'" );
	}

	private function conf( $over = array() ) {
		$base = array(
			'expiry' => array(
				'enabled'  => true,
				'ssl_auto' => false,
				'offsets'  => array( 30, 7, 1, 0 ),
			),
		);
		update_option( WPyar_Notify::OPT, array_replace_recursive( $base, $over ) );
	}

	private function n_of( $type ) {
		global $wpdb;
		$t = WPyar_DB::table( 'events' );
		return (int) $wpdb->get_var( $wpdb->prepare( "SELECT COUNT(*) FROM {$t} WHERE type = %s", $type ) ); // phpcs:ignore
	}

	private function last( $type ) {
		global $wpdb;
		$t = WPyar_DB::table( 'events' );
		return $wpdb->get_row( $wpdb->prepare( "SELECT * FROM {$t} WHERE type = %s ORDER BY id DESC LIMIT 1", $type ), ARRAY_A ); // phpcs:ignore
	}

	/* ------------------------------------------------------------ helpers */

	public function test_days_left_due_offset_and_next_occurrence() {
		$this->assertSame( 30, WPyar_Notify::days_left( '2027-03-31', '2027-03-01' ) );
		$this->assertSame( -1, WPyar_Notify::days_left( '2027-03-31', '2027-04-01' ) );
		$o = array( 30, 7, 1, 0 );
		$this->assertNull( WPyar_Notify::due_offset( 45, $o, array() ) );
		$this->assertSame( 30, WPyar_Notify::due_offset( 30, $o, array() ) );
		$this->assertNull( WPyar_Notify::due_offset( 29, $o, array( 30 ) ) );
		$this->assertSame( 7, WPyar_Notify::due_offset( 5, $o, array( 30 ) ), 'late set-up fires the nearest offset' );
		$this->assertSame( -1, WPyar_Notify::due_offset( -3, $o, array( 0 ) ) );
		$this->assertNull( WPyar_Notify::due_offset( -3, $o, array( -1 ) ) );

		$yearly = array(
			'date'   => '2020-03-15',
			'repeat' => 'yearly',
		);
		$this->assertSame( '2027-03-15', WPyar_Notify::next_occurrence( $yearly, '2027-03-14' ) );
		$this->assertSame( '2028-03-15', WPyar_Notify::next_occurrence( $yearly, '2027-03-16' ) );
		$monthly = array(
			'date'   => '2026-01-31',
			'repeat' => 'monthly',
		);
		$this->assertSame( '2027-02-28', WPyar_Notify::next_occurrence( $monthly, '2027-02-10' ) );
		$once = array(
			'date'   => '2026-01-01',
			'repeat' => 'none',
		);
		$this->assertNull( WPyar_Notify::next_occurrence( $once, '2026-06-01' ) );
		$this->assertSame( '2026-01-01', WPyar_Notify::next_occurrence( $once, '2025-12-31' ) );
	}

	public function test_registrable_rdap_and_mask_ip() {
		$this->assertSame( 'example.com', WPyar_Notify::registrable( 'www.example.com' ) );
		$this->assertSame( 'example.co.uk', WPyar_Notify::registrable( 'shop.example.co.uk' ) );
		$body = wp_json_encode(
			array(
				'events' => array(
					array(
						'eventAction' => 'registration',
						'eventDate'   => '2015-01-01T00:00:00Z',
					),
					array(
						'eventAction' => 'expiration',
						'eventDate'   => '2027-08-09T12:00:00Z',
					),
				),
			)
		);
		$this->assertSame( '2027-08-09', WPyar_Notify::parse_rdap( $body ) );
		$this->assertSame( '', WPyar_Notify::parse_rdap( '{"events":[]}' ) );
		$this->assertSame( '', WPyar_Notify::parse_rdap( 'not json' ) );
		$this->assertSame( '203.0.113.0/24', WPyar_Watch::mask_ip( '203.0.113.77' ) );
		$this->assertSame( '2001:0db8:0000::/48', WPyar_Watch::mask_ip( '2001:db8:0:1::5' ) );
		$this->assertSame( '', WPyar_Watch::mask_ip( 'nonsense' ) );
	}

	public function test_detect_fails_gracefully_without_network() {
		$r = WPyar_Notify::detect( 'domain', 'example.com' );
		$this->assertFalse( $r['ok'] );
		$this->assertSame( '', $r['date'] );
		$this->assertNotSame( '', $r['message'] );
		$this->assertFalse( WPyar_Notify::detect( 'domain', 'not a domain!' )['ok'] );
	}

	/* ------------------------------------------------------------ expiry scheduling */

	public function test_expiry_reminders_fire_once_per_offset() {
		$this->conf( array( 'expiry' => array( 'domain_date' => '2027-03-31' ) ) );
		$n = $this->n_of( 'expiry' );
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-02-15' ), '45 days out' );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-01' ), '30 days' );
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-03-01' ), 'same day again is idempotent' );
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-03-23' ), '8 days: the 30 reminder is already sent' );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-24' ), '7 days' );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-30' ), '1 day' );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-31' ), 'the day itself' );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-04-01' ), 'expired, once' );
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-04-02' ) );
		$this->assertSame( $n + 5, $this->n_of( 'expiry' ) );
		$e = $this->last( 'expiry' );
		$this->assertSame( 'critical', $e['severity'] );
		$this->assertSame( 'expiry:domain', $e['target'] );
		$this->assertStringContainsString( 'expired', $e['title'] );
	}

	public function test_support_contract_reminds_and_carries_provider_and_link() {
		$this->conf(
			array(
				'expiry' => array(
					'support_date'     => '2027-03-31',
					'support_provider' => 'Acme Care',
					'support_link'     => 'https://example.com/renew',
				),
			)
		);
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-01' ), '30 days' );
		$e = $this->last( 'expiry' );
		$this->assertSame( 'expiry:support', $e['target'] );
		$this->assertStringContainsString( 'Acme Care', $e['body'] );
		$this->assertStringContainsString( 'https://example.com/renew', $e['body'] );
		$st = WPyar_Notify::status( WPyar_Notify::settings() );
		$this->assertArrayHasKey( 'support', $st );
		$this->assertSame( 'Acme Care', $st['support']['provider'] );
	}

	public function test_late_setup_fires_one_reminder_not_a_burst() {
		$this->conf( array( 'expiry' => array( 'hosting_date' => '2027-03-31' ) ) );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-26' ), '5 days left' );
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-03-26' ) );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-30' ), 'then the 1 day reminder' );
	}

	public function test_renewing_resets_the_reminders() {
		$this->conf( array( 'expiry' => array( 'domain_date' => '2027-03-31' ) ) );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-31' ) );
		$this->conf( array( 'expiry' => array( 'domain_date' => '2028-03-31' ) ) );
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-04-02' ), 'renewed: nothing is due' );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2028-03-01' ), 'the new date reminds again' );
	}

	public function test_expiry_can_be_switched_off_and_ssl_manual_fallback_works() {
		$this->conf(
			array(
				'expiry' => array(
					'enabled'     => false,
					'domain_date' => '2027-03-31',
				),
			)
		);
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-03-31' ) );
		$this->conf(
			array(
				'expiry' => array(
					'ssl_date' => '2027-03-31',
				),
			)
		);
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-31' ) );
		$this->assertSame( 'expiry:ssl', $this->last( 'expiry' )['target'] );
		add_filter(
			'wpyar_ssl_expiry',
			static function () {
				return '2030-01-01';
			}
		);
		$this->conf( array( 'expiry' => array( 'ssl_auto' => true ) ) );
		$this->assertSame( 'auto', WPyar_Notify::ssl_info( WPyar_Notify::settings() )['source'] );
	}

	public function test_custom_rules_yearly_monthly_and_one_off() {
		$this->conf(
			array(
				'rules' => array(
					array(
						'id'     => 'abcd1234',
						'title'  => 'Van insurance',
						'date'   => '2020-03-15',
						'repeat' => 'yearly',
					),
				),
			)
		);
		$n = $this->n_of( 'reminder' );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-14' ), 'one day before the yearly date' );
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-03-14' ) );
		$r = $this->last( 'reminder' );
		$this->assertSame( 'reminder:abcd1234', $r['target'] );
		$this->assertStringContainsString( 'Van insurance', $r['title'] );
		$this->assertSame( 1, WPyar_Notify::run_daily( '2027-03-15' ), 'the day itself' );
		$this->assertSame( $n + 2, $this->n_of( 'reminder' ) );
		$this->assertSame( 0, WPyar_Notify::run_daily( '2027-03-16' ), 'next one is a year away' );

		$this->conf(
			array(
				'rules' => array(
					array(
						'id'     => 'zzzz9999',
						'title'  => 'Old one-off',
						'date'   => '2026-01-01',
						'repeat' => 'none',
					),
				),
			)
		);
		$this->assertSame( 0, WPyar_Notify::run_daily( '2026-06-01' ), 'a one-off in the past never fires' );
	}

	/* ------------------------------------------------------------ security (Watch) */

	public function test_failed_login_threshold_alerts_once_per_window() {
		$this->conf(
			array(
				'security' => array(
					'failed_n'       => 4,
					'failed_minutes' => 15,
				),
			)
		);
		$n = $this->n_of( 'security' );
		for ( $i = 0; $i < 3; $i++ ) {
			do_action( 'wp_login_failed', 'x' );
		}
		$this->assertSame( $n, $this->n_of( 'security' ), 'below the threshold' );
		do_action( 'wp_login_failed', 'x' );
		$this->assertSame( $n + 1, $this->n_of( 'security' ) );
		$e = $this->last( 'security' );
		$this->assertSame( 'warning', $e['severity'] );
		$this->assertSame( 'security', $e['target'] );
		$this->assertStringContainsString( '4 failed sign-in attempts in 15 minutes', $e['body'] );
		for ( $i = 0; $i < 6; $i++ ) {
			do_action( 'wp_login_failed', 'x' );
		}
		$this->assertSame( $n + 1, $this->n_of( 'security' ), 'no repeat inside the window' );
	}

	public function test_failed_login_rule_can_be_switched_off_and_never_stores_names() {
		$this->conf(
			array(
				'security' => array(
					'failed'   => false,
					'failed_n' => 3,
				),
			)
		);
		$n = $this->n_of( 'security' );
		for ( $i = 0; $i < 5; $i++ ) {
			do_action( 'wp_login_failed', 'secret-user-name' );
		}
		$this->assertSame( $n, $this->n_of( 'security' ) );
		$this->conf( array( 'security' => array( 'failed_n' => 3 ) ) );
		for ( $i = 0; $i < 3; $i++ ) {
			do_action( 'wp_login_failed', 'secret-user-name' );
		}
		$e = $this->last( 'security' );
		$this->assertStringNotContainsString( 'secret-user-name', $e['title'] . $e['body'] . $e['data'] );
	}

	public function test_new_admin_alert_for_admins_only() {
		$n = $this->n_of( 'security' );
		$this->user( 'editor' );
		$this->assertSame( $n, $this->n_of( 'security' ) );
		$this->user( 'administrator' );
		$this->assertSame( $n + 1, $this->n_of( 'security' ) );
		$e = $this->last( 'security' );
		$this->assertSame( 'critical', $e['severity'] );
		$this->assertStringContainsString( 'administrator', strtolower( $e['title'] ) );
	}

	public function test_new_admin_rule_can_be_switched_off() {
		$this->conf(
			array(
				'security' => array(
					'new_admin'   => false,
					'role_change' => false,
				),
			)
		);
		$n = $this->n_of( 'security' );
		$this->user( 'administrator' );
		$this->assertSame( $n, $this->n_of( 'security' ) );
	}

	public function test_plugin_and_url_change_alerts() {
		$n = $this->n_of( 'security' );
		do_action( 'activated_plugin', 'hello/hello.php', false );
		$this->assertSame( $n + 1, $this->n_of( 'security' ) );
		do_action( 'update_option_siteurl', 'https://old.example', 'https://new.example' );
		$this->assertSame( $n + 2, $this->n_of( 'security' ) );
		$this->assertSame( 'critical', $this->last( 'security' )['severity'] );
		$this->conf( array( 'security' => array( 'plugins' => false ) ) );
		do_action( 'activated_plugin', 'hello/hello.php', false );
		$this->assertSame( $n + 2, $this->n_of( 'security' ) );
	}

	/* ------------------------------------------------------------ events feed */

	public function test_every_event_goes_through_the_push_dispatch_filter() {
		$seen = array();
		add_filter(
			'wpyar_push_dispatch',
			function ( $use, $event, $devices ) use ( &$seen ) {
				$seen[] = array( $event, $devices );
				return $use;
			},
			10,
			3
		);
		$id = WPyar_Notify::emit( 'security', 0, WPyar_Notify::msg( 'Many failed sign-ins' ), 'b', array( 'severity' => 'critical' ) );
		WPyar_Events::record( 'summary', 0, 'Daily', 'x' );
		$this->assertCount( 2, $seen );
		$ev = $seen[0][0];
		$this->assertSame( $id, $ev['id'] );
		$this->assertSame( 'critical', $ev['severity'] );
		$this->assertSame( 'security', $ev['target'] );
		$this->assertArrayHasKey( 'fa', $ev['i18n'] );
		$this->assertArrayHasKey( 'en', $ev['i18n'] );
		$this->assertIsArray( $seen[0][1] );
		$this->assertSame( 'info', $seen[1][0]['severity'] );
	}

	public function test_events_feed_shape_and_recipients() {
		$admin = $this->user( 'administrator' );
		$other = $this->user( 'administrator' );
		$this->conf( array( 'recipients' => array( 'security' => array( $admin ) ) ) );
		$before = (int) $GLOBALS['wpdb']->get_var( 'SELECT MAX(id) FROM ' . WPyar_DB::table( 'events' ) );
		WPyar_Notify::emit( 'security', 0, WPyar_Notify::msg( 'Many failed sign-ins' ), 'b' );
		$mine   = WPyar_Events::since(
			$before,
			array(
				'user_id' => $admin,
				'prefs'   => '',
			)
		);
		$theirs = WPyar_Events::since(
			$before,
			array(
				'user_id' => $other,
				'prefs'   => '',
			)
		);
		$this->assertCount( 1, $mine['events'] );
		$this->assertCount( 0, $theirs['events'], 'addressed to the first admin only' );
		$e = $mine['events'][0];
		foreach ( array( 'id', 'type', 'severity', 'title', 'body', 'target', 'i18n', 'created_at' ) as $k ) {
			$this->assertArrayHasKey( $k, $e );
		}
		$this->assertContains( $e['severity'], array( 'info', 'warning', 'critical' ) );
	}

	/* ------------------------------------------------------------ gates */

	public function test_form_and_comment_gates() {
		$n = $this->n_of( 'form' );
		$this->assertTrue( WPyar_Notify::form_event( 'cf7', 'Contact', 5 ) );
		$this->assertSame( $n + 1, $this->n_of( 'form' ) );
		$this->assertSame( 'form:cf7:5', $this->last( 'form' )['target'] );
		$this->conf( array( 'forms' => array( 'sources' => array( 'cf7' => false ) ) ) );
		$this->assertFalse( WPyar_Notify::form_event( 'cf7', 'Contact', 6 ) );
		$this->assertFalse( WPyar_Notify::form_event( 'unknown', 'x', 7 ) );
		do_action( 'wpyar_form_submitted', 'generic', 'My form', 9 );

		$held     = (object) array(
			'comment_type'     => 'comment',
			'comment_approved' => '0',
			'comment_author'   => 'Ann',
			'comment_content'  => 'Hello there',
		);
		$approved = (object) array(
			'comment_type'     => 'comment',
			'comment_approved' => '1',
			'comment_author'   => 'Bob',
			'comment_content'  => 'Hi',
		);
		$this->assertTrue( WPyar_Notify::comment_event( 11, $held ) );
		$this->assertFalse( WPyar_Notify::comment_event( 12, $approved ), 'held-only by default' );
		$this->conf( array( 'comments' => array( 'held_only' => false ) ) );
		$this->assertTrue( WPyar_Notify::comment_event( 12, $approved ) );
		$this->conf( array( 'comments' => array( 'enabled' => false ) ) );
		$this->assertFalse( WPyar_Notify::comment_event( 13, $held ) );
	}

	/* ------------------------------------------------------------ REST */

	public function test_settings_endpoint_requires_an_administrator_device() {
		$res = $this->req( 'GET', '/notifications/settings' );
		$this->assertSame( 401, $res->get_status() );
		$res = $this->req( 'PUT', '/notifications/settings', array(), null );
		$this->assertSame( 401, $res->get_status() );
		$editor = $this->token( 'editor' );
		$this->assertSame( 403, $this->req( 'GET', '/notifications/settings', array(), $editor )->get_status() );
		$this->assertSame( 403, $this->req( 'PUT', '/notifications/settings', array( 'rules' => array() ), $editor )->get_status() );
		$this->assertSame( 403, $this->req( 'POST', '/notifications/detect', array( 'what' => 'ssl' ), $editor )->get_status() );
	}

	public function test_settings_get_and_partial_put_round_trip() {
		$tok = $this->token( 'administrator' );
		$d   = $this->ok( $this->req( 'GET', '/notifications/settings', array(), $tok ) );
		$this->assertSame( array( 30, 7, 1, 0 ), $d['settings']['expiry']['offsets'] );
		$this->assertArrayHasKey( 'status', $d );
		$this->assertArrayHasKey( 'options', $d );

		$d = $this->ok(
			$this->req(
				'PUT',
				'/notifications/settings',
				array(
					'expiry'   => array(
						'domain_date' => '2031-05-06',
						'offsets'     => array( 14, 3 ),
					),
					'security' => array( 'failed_n' => 5 ),
					'rules'    => array(
						array(
							'title'  => 'Licence',
							'date'   => '2031-01-02',
							'repeat' => 'yearly',
						),
					),
				),
				$tok
			)
		);
		$this->assertSame( '2031-05-06', $d['settings']['expiry']['domain_date'] );
		$this->assertSame( array( 14, 3 ), $d['settings']['expiry']['offsets'] );
		$this->assertSame( 5, $d['settings']['security']['failed_n'] );
		$this->assertSame( 15, $d['settings']['security']['failed_minutes'], 'untouched fields keep their value' );
		$this->assertCount( 1, $d['settings']['rules'] );
		$this->assertMatchesRegularExpression( '/^[a-z0-9]{4,16}$/', $d['settings']['rules'][0]['id'] );
		$this->assertSame( 5, WPyar_Notify::settings()['security']['failed_n'] );

		$d = $this->ok( $this->req( 'PUT', '/notifications/settings', array( 'comments' => array( 'held_only' => false ) ), $tok ) );
		$this->assertCount( 1, $d['settings']['rules'], 'a partial body leaves the list alone' );
		$this->assertFalse( $d['settings']['comments']['held_only'] );
	}

	public function test_settings_put_rejects_bad_values_with_field_errors() {
		$tok = $this->token( 'administrator' );
		$bad = array(
			array( 'expiry' => array( 'domain_date' => '31/12/2027' ) ),
			array( 'expiry' => array( 'offsets' => array( 'a', 5 ) ) ),
			array( 'expiry' => array( 'offsets' => array( 400 ) ) ),
			array( 'security' => array( 'failed_n' => 2 ) ),
			array( 'security' => array( 'failed_minutes' => 5000 ) ),
			array(
				'rules' => array(
					array(
						'title' => '',
						'date'  => '2027-01-01',
					),
				),
			),
			array( 'recipients' => array( 'nonsense' => array( 1 ) ) ),
			array( 'recipients' => array( 'order' => array( 'x' ) ) ),
			array( 'forms' => array( 'sources' => array( 'evil' => true ) ) ),
			array( 'expiry' => 'nope' ),
		);
		foreach ( $bad as $i => $body ) {
			$res = $this->req( 'PUT', '/notifications/settings', $body, $tok );
			$this->assertSame( 400, $res->get_status(), 'case ' . $i );
			$data = $res->get_data();
			$this->assertSame( 'wpyar_invalid', $data['code'], 'case ' . $i );
			$this->assertNotEmpty( $data['data']['errors'], 'case ' . $i );
		}
		$this->assertFalse( get_option( WPyar_Notify::OPT ), 'nothing was saved' );
	}

	public function test_detect_endpoint_never_fails_hard() {
		$tok = $this->token( 'administrator' );
		$d   = $this->ok(
			$this->req(
				'POST',
				'/notifications/detect',
				array(
					'what'   => 'domain',
					'domain' => 'example.com',
				),
				$tok
			)
		);
		$this->assertFalse( $d['ok'] );
		$this->assertArrayHasKey( 'message', $d );
	}

	/* ------------------------------------------------------------ housekeeping */

	public function test_daily_cron_is_scheduled() {
		WPyar_Notify::schedule();
		$this->assertNotFalse( wp_next_scheduled( WPyar_Notify::HOOK ) );
		$this->assertTrue( has_action( WPyar_Notify::HOOK ) !== false );
	}
}
