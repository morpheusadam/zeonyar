<?php

class AlertsTest extends WPyarTestCase {

	private $http = array();

	protected function setUp(): void {
		parent::setUp();
		delete_option( WPyar_Alerts::OPT );
		delete_option( WPyar_Notify::OPT );
		delete_option( WPyar_Alerts::MIRROR );
		delete_option( WPyar_Alerts::SENT );
		delete_option( WPyar_Alerts::BOT );
		delete_option( WPyar_Alerts::STATUS );
		wp_unschedule_hook( WPyar_Alerts::H_MIRROR );
		delete_option( 'wpyar_updates_sig' );
		delete_site_transient( 'update_plugins' );
		delete_site_transient( 'update_core' );
		$this->http = array();
		add_filter(
			'pre_http_request',
			function ( $pre, $args, $url ) {
				$this->http[] = array( $url, $args );
				return array(
					'response' => array( 'code' => 200 ),
					'body'     => '{"ok":true}',
					'headers'  => array(),
					'cookies'  => array(),
					'filename' => null,
				);
			},
			10,
			3
		);
	}

	protected function tearDown(): void {
		remove_all_filters( 'pre_http_request' );
		delete_option( WPyar_Alerts::OPT );
		delete_option( WPyar_Notify::OPT );
		delete_option( WPyar_Alerts::MIRROR );
		delete_option( WPyar_Alerts::SENT );
		delete_option( WPyar_Alerts::BOT );
		delete_option( WPyar_Alerts::STATUS );
		wp_unschedule_hook( WPyar_Alerts::H_MIRROR );
		delete_option( 'wpyar_updates_sig' );
		delete_site_transient( 'update_plugins' );
		delete_site_transient( 'update_core' );
		global $wpdb;
		$wpdb->query( "DELETE FROM {$wpdb->options} WHERE option_name LIKE '\_transient\_wpyar\_%' OR option_name LIKE '\_transient\_timeout\_wpyar\_%'" );
		parent::tearDown();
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

	public function test_settings_are_clamped() {
		$s = WPyar_Alerts::sanitize(
			array(
				'summary_hour' => 99,
			)
		);
		$this->assertSame( 23, $s['summary_hour'] );
		$this->assertTrue( $s['summary'] );
	}

	public function test_next_run_is_in_the_future_at_the_hour() {
		$now = time();
		$t   = WPyar_Alerts::next_run( 8, $now );
		$this->assertGreaterThan( $now, $t );
		$this->assertLessThanOrEqual( $now + DAY_IN_SECONDS, $t );
		$this->assertSame( '08:00', ( new DateTimeImmutable( '@' . $t ) )->setTimezone( wp_timezone() )->format( 'H:i' ) );
	}

	public function test_summary_text_quiet_and_busy() {
		$q = WPyar_Alerts::summary_text(
			array(
				'orders'   => 0,
				'total'    => '',
				'comments' => 0,
				'low'      => 0,
				'out'      => 0,
			)
		);
		$this->assertStringContainsString( 'quiet', $q[1] );
		$b = WPyar_Alerts::summary_text(
			array(
				'orders'   => 3,
				'total'    => '$30',
				'comments' => 2,
				'low'      => 1,
				'out'      => 1,
			)
		);
		$this->assertStringContainsString( '3 new orders', $b[1] );
		$this->assertStringContainsString( '2 comments waiting', $b[1] );
		$this->assertStringContainsString( '2 products low', $b[1] );
	}

	public function test_summary_runs_once_a_day_and_can_be_switched_off() {
		$n = $this->n_of( 'summary' );
		WPyar_Alerts::run_summary();
		WPyar_Alerts::run_summary();
		$this->assertSame( $n + 1, $this->n_of( 'summary' ) );
		$this->assertNotSame( '', $this->last( 'summary' )['title'] );
		delete_transient( 'wpyar_sum_' . gmdate( 'Ymd' ) );
		update_option( WPyar_Alerts::OPT, array( 'summary' => false ) );
		WPyar_Alerts::run_summary();
		$this->assertSame( $n + 1, $this->n_of( 'summary' ) );
	}

	public function test_summary_data_counts_recent_orders() {
		$o = wc_create_order();
		$o->set_total( 25 );
		$o->set_status( 'processing' );
		$o->save();
		$this->orders[] = $o->get_id();
		$d              = WPyar_Alerts::summary_data( time() + 5 );
		$this->assertGreaterThanOrEqual( 1, $d['orders'] );
		$this->assertNotSame( '', $d['total'] );
	}

	public function test_cron_events_follow_the_switches() {
		update_option( WPyar_Alerts::OPT, array( 'summary_hour' => 9 ) );
		WPyar_Alerts::reschedule();
		$t = wp_next_scheduled( WPyar_Alerts::H_SUMMARY );
		$this->assertNotFalse( $t );
		$this->assertSame( '09:00', ( new DateTimeImmutable( '@' . $t ) )->setTimezone( wp_timezone() )->format( 'H:i' ) );
		update_option(
			WPyar_Alerts::OPT,
			array(
				'summary'  => false,
				'security' => false,
			)
		);
		WPyar_Alerts::reschedule();
		$this->assertFalse( wp_next_scheduled( WPyar_Alerts::H_SUMMARY ) );
		$this->assertFalse( wp_next_scheduled( WPyar_Alerts::H_SCAN ) );
		delete_option( WPyar_Alerts::OPT );
		WPyar_Alerts::reschedule();
	}

	public function test_new_administrator_raises_a_security_event_but_an_editor_does_not() {
		$n = $this->n_of( 'security' );
		$this->user( 'editor' );
		$this->assertSame( $n, $this->n_of( 'security' ) );
		$this->user( 'administrator' );
		$this->assertSame( $n + 1, $this->n_of( 'security' ) );
		$this->assertStringContainsString( 'administrator', strtolower( $this->last( 'security' )['title'] ) );
	}

	public function test_promoting_a_user_to_administrator_is_reported() {
		$uid = $this->user( 'editor' );
		$n   = $this->n_of( 'security' );
		( new WP_User( $uid ) )->set_role( 'administrator' );
		$this->assertSame( $n + 1, $this->n_of( 'security' ) );
	}

	public function test_security_alerts_can_be_switched_off() {
		update_option( WPyar_Alerts::OPT, array( 'security' => false ) );
		$n = $this->n_of( 'security' );
		$this->user( 'administrator' );
		for ( $i = 0; $i < 10; $i++ ) {
			do_action( 'wp_login_failed', 'nobody' );
		}
		$this->assertSame( $n, $this->n_of( 'security' ) );
	}

	public function test_many_failed_logins_alert_once_per_hour() {
		update_option(
			WPyar_Notify::OPT,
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
		$this->assertSame( $n, $this->n_of( 'security' ) );
		do_action( 'wp_login_failed', 'x' );
		$this->assertSame( $n + 1, $this->n_of( 'security' ) );
		$last = $this->last( 'security' );
		$this->assertStringContainsString( '4 failed sign-in attempts in 15 minutes', $last['body'] );
		for ( $i = 0; $i < 5; $i++ ) {
			do_action( 'wp_login_failed', 'x' );
		}
		$this->assertSame( $n + 1, $this->n_of( 'security' ) );
	}

	public function test_pending_updates_alert_only_when_the_set_changes() {
		$n = $this->n_of( 'security' );
		WPyar_Alerts::scan_updates();
		$this->assertSame( $n, $this->n_of( 'security' ), 'nothing pending' );
		set_site_transient( 'update_plugins', (object) array( 'response' => array( 'a/a.php' => (object) array() ) ) );
		WPyar_Alerts::scan_updates();
		WPyar_Alerts::scan_updates();
		$this->assertSame( $n + 1, $this->n_of( 'security' ) );
		$this->assertStringContainsString( 'Plugins: 1', $this->last( 'security' )['body'] );
		set_site_transient(
			'update_plugins',
			(object) array(
				'response' => array(
					'a/a.php' => (object) array(),
					'b/b.php' => (object) array(),
				),
			)
		);
		WPyar_Alerts::scan_updates();
		$this->assertSame( $n + 2, $this->n_of( 'security' ) );
		delete_site_transient( 'update_plugins' );
		WPyar_Alerts::scan_updates();
		$this->assertFalse( get_option( 'wpyar_updates_sig' ) );
	}

	public function test_low_stock_event_once_per_product_per_day() {
		$p = new WC_Product_Simple();
		$p->set_name( 'Pipe' );
		$p->set_manage_stock( true );
		$p->set_stock_quantity( 1 );
		$p->save();
		$this->posts[] = $p->get_id();
		$n             = $this->n_of( 'low_stock' );
		WPyar_Events::on_low_stock( $p );
		WPyar_Events::on_low_stock( $p );
		$this->assertSame( $n + 1, $this->n_of( 'low_stock' ) );
	}

	public function test_security_and_summary_visibility_follow_capabilities() {
		$ed = $this->user( 'editor' );
		$ad = $this->user( 'administrator' );
		$sh = $this->user( 'shop_manager' );
		$this->assertFalse( WPyar_Events::user_may_see( array( 'user_id' => $ed ), 'security' ) );
		$this->assertFalse( WPyar_Events::user_may_see( array( 'user_id' => $sh ), 'security' ) );
		$this->assertTrue( WPyar_Events::user_may_see( array( 'user_id' => $ad ), 'security' ) );
		$this->assertTrue( WPyar_Events::user_may_see( array( 'user_id' => $sh ), 'summary' ) );
		$this->assertFalse( WPyar_Events::user_may_see( array( 'user_id' => $ed ), 'summary' ), 'editors do not get revenue' );
		$this->assertContains( 'security', WPyar_Events::TYPES );
		$this->assertTrue( WPyar_Events::default_prefs()['types']['summary'] );
	}

	/** Send what the shutdown hook would send after the response. */
	private function flush_mirror() {
		return WPyar_Alerts::flush();
	}

	private function cfg( $extra = array() ) {
		update_option(
			WPyar_Alerts::MIRROR,
			array_merge(
				array(
					'provider' => 'telegram',
					'service'  => 'telegram',
					'token'    => '123456:ABC-def_TOKEN',
					'chat'     => '-100123456',
					'v'        => 2,
				),
				$extra
			)
		);
	}

	/** Replace the Bot API with a canned JSON answer. */
	private function api_says( $code, $json ) {
		remove_all_filters( 'pre_http_request' );
		add_filter(
			'pre_http_request',
			function ( $pre, $args, $url ) use ( $code, $json ) {
				$this->http[] = array( $url, $args );
				return array(
					'response' => array( 'code' => $code ),
					'body'     => is_string( $json ) ? $json : wp_json_encode( $json ),
					'headers'  => array(),
					'cookies'  => array(),
					'filename' => null,
				);
			},
			10,
			3
		);
	}

	public function test_mirror_sends_to_telegram_and_filters_types() {
		update_option(
			WPyar_Alerts::MIRROR,
			array(
				'provider' => 'telegram',
				'token'    => '123456:ABC-def_TOKEN',
				'chat'     => '-100123456',
				'types'    => array( 'security' ),
			)
		);
		WPyar_Events::record( 'order', 1, 'New order #5', '$9' );
		$this->assertCount( 0, $this->http, 'order is not mirrored' );
		WPyar_Events::record( 'security', 0, 'Many failed sign-ins', '5 failed' );
		$this->assertCount( 0, $this->http, 'the chat call waits for the end of the request' );
		$this->flush_mirror();
		$this->assertCount( 1, $this->http );
		$this->assertTrue( WPyar_Alerts::status()['ok'] );
		$this->assertSame( 'https://api.telegram.org/bot123456:ABC-def_TOKEN/sendMessage', $this->http[0][0] );
		$this->assertSame( '-100123456', $this->http[0][1]['body']['chat_id'] );
		$this->assertStringContainsString( 'Many failed sign-ins', $this->http[0][1]['body']['text'] );
		$this->assertSame( 'HTML', $this->http[0][1]['body']['parse_mode'] );
		$this->assertSame( 5, $this->http[0][1]['timeout'] );
	}

	public function test_nothing_is_scheduled_on_cron() {
		$this->cfg();
		WPyar_Events::record( 'security', 0, 'Alert', 'x' );
		$this->assertFalse( wp_next_scheduled( WPyar_Alerts::H_MIRROR ) );
		$this->assertNotFalse( has_action( 'shutdown', array( 'WPyar_Alerts', 'on_shutdown' ) ) );
		WPyar_Alerts::flush();
	}

	public function test_message_is_escaped_html_with_site_name() {
		$this->cfg();
		WPyar_Events::record( 'security', 0, 'Fish & chips', 'a & b' );
		$this->flush_mirror();
		$t = $this->http[0][1]['body']['text'];
		$this->assertStringContainsString( '<b>Fish &amp; chips</b>', $t );
		$this->assertStringContainsString( 'a &amp; b', $t );
		$this->assertStringContainsString( '<i>', $t );
	}

	public function test_bale_gets_plain_text() {
		$this->cfg( array( 'provider' => 'bale' ) );
		WPyar_Events::record( 'security', 0, 'Plain & co', 'x' );
		$this->flush_mirror();
		$this->assertArrayNotHasKey( 'parse_mode', $this->http[0][1]['body'] );
		$this->assertStringContainsString( 'Plain & co', $this->http[0][1]['body']['text'] );
	}

	public function test_comment_has_an_open_button() {
		$this->cfg();
		WPyar_Events::record( 'comment', 9, 'New comment', 'Hi' );
		$this->flush_mirror();
		$kb = json_decode( $this->http[0][1]['body']['reply_markup'], true );
		$this->assertStringContainsString( 'comment.php', $kb['inline_keyboard'][0][0]['url'] );
	}

	public function test_api_description_is_shown_on_errors_without_the_token() {
		$this->cfg();
		$this->api_says(
			401,
			array(
				'ok'          => false,
				'error_code'  => 401,
				'description' => 'Unauthorized',
			)
		);
		$log = ini_set( 'error_log', '/dev/null' ); // phpcs:ignore WordPress.PHP.IniSet
		WPyar_Events::record( 'security', 0, 'Alert', 'x' );
		$this->flush_mirror();
		ini_set( 'error_log', (string) $log ); // phpcs:ignore WordPress.PHP.IniSet
		$st = WPyar_Alerts::status();
		$this->assertFalse( $st['ok'] );
		$this->assertStringContainsString( 'Unauthorized', $st['msg'] );
		$this->assertStringContainsString( '401', $st['msg'] );
		$this->api_says(
			400,
			array(
				'ok'          => false,
				'description' => 'Bad Request: chat not found',
			)
		);
		$r = WPyar_Alerts::run_test();
		$this->assertFalse( $r['ok'] );
		$this->assertStringContainsString( 'chat not found', $r['message'] );
	}

	public function test_success_stores_the_message_id() {
		$this->cfg();
		$this->api_says(
			200,
			array(
				'ok'     => true,
				'result' => array( 'message_id' => 77 ),
			)
		);
		WPyar_Events::record( 'security', 0, 'Alert', 'x' );
		$this->flush_mirror();
		$this->assertSame( 77, WPyar_Alerts::status()['mid'] );
	}

	public function test_same_event_is_sent_once() {
		$this->cfg();
		WPyar_Events::record( 'security', 0, 'Once', 'x' );
		$ev = $this->last( 'security' );
		WPyar_Alerts::mirror( $ev );
		WPyar_Alerts::mirror( $ev );
		$this->assertSame( 1, $this->flush_mirror() );
		WPyar_Alerts::mirror( $ev );
		$this->assertSame( 0, $this->flush_mirror(), 'already sent' );
		$this->assertCount( 1, $this->http );
	}

	public function test_kind_switches_cover_update_cards_and_checklists() {
		$this->cfg( array( 'types' => array( 'update_card' ) ) );
		global $wpdb;
		$ct = WPyar_DB::table( 'chat' );
		$wpdb->insert( $ct, array( 'type' => 'update', 'created_at' => current_time( 'mysql', true ) ) ); // phpcs:ignore
		$cid = (int) $wpdb->insert_id;
		if ( $cid ) {
			$this->assertSame(
				'update_card',
				WPyar_Alerts::kind_of(
					array(
						'type'      => 'chat_message',
						'object_id' => $cid,
					)
				)
			);
			$wpdb->delete( $ct, array( 'id' => $cid ) ); // phpcs:ignore
		}
		$this->assertSame(
			'chat_message',
			WPyar_Alerts::kind_of(
				array(
					'type'      => 'chat_message',
					'object_id' => 999999,
				)
			)
		);
		$this->assertSame(
			'checklist',
			WPyar_Alerts::kind_of(
				array(
					'type'   => 'work',
					'target' => 'work:checklist:1',
				)
			)
		);
		$this->assertSame(
			'work',
			WPyar_Alerts::kind_of(
				array(
					'type'   => 'work',
					'target' => 'work:invoice:1',
				)
			)
		);
		WPyar_Events::record( 'security', 0, 'Off', 'x' );
		$this->flush_mirror();
		$this->assertCount( 0, $this->http, 'security switch is off' );
	}

	public function test_getme_on_save_and_error_state() {
		$this->api_says(
			200,
			array(
				'ok'     => true,
				'result' => array(
					'username'   => 'my_test_bot',
					'first_name' => 'Mine',
				),
			)
		);
		$b = WPyar_Alerts::refresh_bot(
			array(
				'provider' => 'telegram',
				'token'    => '123456:ABC-def_TOKEN',
			)
		);
		$this->assertTrue( $b['ok'] );
		$this->assertSame( 'my_test_bot', $b['username'] );
		$this->assertStringEndsWith( '/getMe', $this->http[0][0] );
		$this->api_says(
			401,
			array(
				'ok'          => false,
				'description' => 'Unauthorized',
			)
		);
		$b = WPyar_Alerts::refresh_bot(
			array(
				'provider' => 'telegram',
				'token'    => '123456:ABC-def_TOKEN',
			)
		);
		$this->assertFalse( $b['ok'] );
		$this->assertStringContainsString( 'Unauthorized', $b['msg'] );
		WPyar_Alerts::refresh_bot(
			array(
				'provider' => 'telegram',
				'token'    => '',
			)
		);
		$this->assertSame( '', WPyar_Alerts::bot()['username'] );
	}

	public function test_api_base_is_filterable() {
		add_filter(
			'wpyar_mirror_api_base',
			function () {
				return 'https://proxy.example/bot';
			}
		);
		$this->assertSame( 'https://proxy.example/bot1:x/getMe', WPyar_Alerts::api_url( 'telegram', '1:x', 'getMe' ) );
		remove_all_filters( 'wpyar_mirror_api_base' );
	}

	public function test_text_follows_the_site_locale() {
		$this->cfg();
		WPyar_Events::record(
			'security',
			0,
			'English title',
			'body',
			array(
				'i18n' => array(
					'fa' => array(
						'title' => 'عنوان فارسی',
						'body'  => 'متن',
					),
					'en' => array(
						'title' => 'English title',
						'body'  => 'body',
					),
				),
			)
		);
		$ev = $this->last( 'security' );
		add_filter(
			'locale',
			function () {
				return 'fa_IR';
			}
		);
		list( $t ) = WPyar_Alerts::event_text( $ev );
		remove_all_filters( 'locale' );
		list( $e ) = WPyar_Alerts::event_text( $ev );
		$this->assertSame( 'English title', $e );
		$this->assertContains( $t, array( 'عنوان فارسی', 'English title' ) );
	}

	public function test_mirror_failure_is_logged_not_thrown() {
		remove_all_filters( 'pre_http_request' );
		add_filter(
			'pre_http_request',
			function () {
				return new WP_Error( 'http_request_failed', 'timed out' );
			}
		);
		update_option(
			WPyar_Alerts::MIRROR,
			array(
				'provider' => 'telegram',
				'token'    => '123456:ABC-def_TOKEN',
				'chat'     => '-100123456',
			)
		);
		$log = ini_set( 'error_log', '/dev/null' ); // phpcs:ignore WordPress.PHP.IniSet
		WPyar_Events::record( 'security', 0, 'Many failed sign-ins', '5 failed' );
		$this->flush_mirror();
		ini_set( 'error_log', (string) $log ); // phpcs:ignore WordPress.PHP.IniSet
		$st = WPyar_Alerts::status();
		$this->assertFalse( $st['ok'] );
		$this->assertStringContainsString( 'timed out', $st['msg'] );
		$this->assertStringNotContainsString( 'ABC-def', $st['msg'] );
		delete_option( WPyar_Alerts::STATUS );
	}

	public function test_summary_is_for_shop_staff_not_plain_editors() {
		$editor = array( 'user_id' => $this->user( 'editor' ) );
		$admin  = array( 'user_id' => $this->user( 'administrator' ) );
		$this->assertTrue( WPyar_Events::user_may_see( $admin, 'summary' ) );
		if ( class_exists( 'WooCommerce' ) ) {
			$this->assertFalse( WPyar_Events::user_may_see( $editor, 'summary' ), 'revenue stays with people who may see orders' );
			$shop = array( 'user_id' => $this->user( 'shop_manager' ) );
			$this->assertTrue( WPyar_Events::user_may_see( $shop, 'summary' ) );
		}
	}

	public function test_mirror_bale_url_and_off_means_no_http() {
		update_option(
			WPyar_Alerts::MIRROR,
			array(
				'provider' => 'bale',
				'token'    => '987654:XYZ-token_1',
				'chat'     => '55555',
				'types'    => array( 'summary' ),
			)
		);
		WPyar_Events::record( 'summary', 0, 'Good morning', 'x' );
		$this->flush_mirror();
		$this->assertStringStartsWith( 'https://tapi.bale.ai/bot987654:XYZ-token_1/', $this->http[0][0] );
		$this->http = array();
		update_option(
			WPyar_Alerts::MIRROR,
			array(
				'provider' => 'off',
				'token'    => '987654:XYZ-token_1',
				'chat'     => '55555',
			)
		);
		WPyar_Events::record( 'summary', 0, 'Good morning', 'x' );
		$this->flush_mirror();
		$this->assertCount( 0, $this->http );
	}

	public function test_mirror_settings_validation_keeps_old_token() {
		$old = WPyar_Alerts::sanitize_mirror(
			array(
				'provider' => 'telegram',
				'token'    => '123456:ABC-def_TOKEN',
				'chat'     => '12345',
				'types'    => array( 'order', 'evil' ),
			)
		);
		$this->assertSame( 'telegram', $old['provider'] );
		$this->assertSame( array( 'order' ), $old['types'] );
		$kept = WPyar_Alerts::sanitize_mirror(
			array(
				'provider' => 'telegram',
				'token'    => '',
				'chat'     => '12345',
			),
			$old
		);
		$this->assertSame( '123456:ABC-def_TOKEN', $kept['token'] );
		$bad = WPyar_Alerts::sanitize_mirror(
			array(
				'provider' => 'telegram',
				'token'    => 'bad token!',
				'chat'     => 'not a chat',
			),
			$old
		);
		$this->assertSame( 'off', $bad['provider'], 'bad chat id switches the mirror off' );
		$cleared = WPyar_Alerts::sanitize_mirror(
			array(
				'provider'    => 'telegram',
				'chat'        => '12345',
				'clear_token' => 1,
			),
			$old
		);
		$this->assertSame( '', $cleared['token'] );
		$this->assertSame( 'off', $cleared['provider'] );
		$evil = WPyar_Alerts::sanitize_mirror(
			array(
				'provider' => 'evil',
				'token'    => '123456:ABC-def_TOKEN',
				'chat'     => '12345',
			)
		);
		$this->assertSame( 'off', $evil['provider'] );
	}

	public function test_token_never_reaches_the_app_or_the_admin_page() {
		update_option(
			WPyar_Alerts::MIRROR,
			array(
				'provider' => 'telegram',
				'token'    => '123456:SECRET-tok_en',
				'chat'     => '12345',
			)
		);
		wp_set_current_user( $this->user( 'administrator' ) );
		ob_start();
		WPyar_Alerts::tab();
		$html = ob_get_clean();
		$this->assertStringNotContainsString( 'SECRET-tok_en', $html );
		$this->assertStringContainsString( 'type="password"', $html );
		wp_set_current_user( 0 );
		$tok = $this->token( 'administrator' );
		foreach ( array( '/wpyar/v1/events', '/wpyar/v1/site', '/wpyar/v1/prefs' ) as $route ) {
			$req = new WP_REST_Request( 'GET', $route );
			$req->set_header( 'Authorization', 'Bearer ' . $tok );
			$res = rest_do_request( $req );
			$this->assertStringNotContainsString( 'SECRET-tok_en', wp_json_encode( $res->get_data() ), $route );
		}
	}

	public function test_events_response_carries_the_site_icon_field() {
		$d = WPyar_Events::since(
			0,
			array(
				'user_id' => $this->user( 'administrator' ),
				'prefs'   => '',
			)
		);
		$this->assertArrayHasKey( 'icon', $d );
	}

	public function test_relay_payload_has_generic_labels_and_icon() {
		$r = new WPyar_Push_Relay_Http( 'https://relay.invalid', 's' );
		$d = json_decode(
			$r->payload(
				array(
					'id'        => 1,
					'type'      => 'security',
					'object_id' => 0,
					'title'     => 'Many failed sign-ins',
					'body'      => 'secret',
				),
				array()
			),
			true
		);
		$this->assertSame( 'Security alert', $d['event']['title'] );
		$this->assertSame( '', $d['event']['body'] );
		$this->assertArrayHasKey( 'icon', $d );
	}
	public function test_persian_site_pushes_and_mirror_are_persian() {
		$this->cfg();
		add_filter(
			'locale',
			function () {
				return 'fa_IR';
			}
		);
		$relay = new WPyar_Push_Relay_Http( 'https://relay.invalid', 's' );
		$dev   = array(
			array(
				'platform'   => 'android',
				'push_token' => 'tok1',
			),
		);
		$title = function ( $type ) use ( $relay, $dev ) {
			return json_decode(
				$relay->payload(
					array(
						'id'   => 1,
						'type' => $type,
					),
					$dev
				),
				true
			)['event']['title'];
		};
		foreach ( array( 'order', 'expiry', 'reminder', 'security', 'summary', 'low_stock' ) as $type ) {
			$this->assertMatchesRegularExpression( '/\p{Arabic}/u', $title( $type ), $type );
		}
		WPyar_Notify::emit(
			'expiry',
			0,
			WPyar_Notify::msg( '%s expires today', 'Hosting' ),
			WPyar_Notify::msg( '%1$s. Provider: %2$s', 'Expiry date: 2027-01-01', 'Acme' ),
			array( 'link' => 'https://example.com/renew' )
		);
		$msg = WPyar_Alerts::build_message( $this->last( 'expiry' ) );
		remove_all_filters( 'locale' );
		$this->assertStringContainsString( 'امروز منقضی می‌شود', $msg['text'] );
		$this->assertMatchesRegularExpression( '/\p{Arabic}/u', $msg['extra']['reply_markup']['inline_keyboard'][0][0]['text'] );
		$this->assertSame( 'https://example.com/renew', $msg['extra']['reply_markup']['inline_keyboard'][0][0]['url'] );
		$en = WPyar_Alerts::build_message( $this->last( 'expiry' ) );
		$this->assertStringContainsString( 'expires today', $en['text'] );
	}
}
