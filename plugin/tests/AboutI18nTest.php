<?php
/**
 * About tab, chat tab shell, dashboard-language helpers and device-removal cleanup.
 */
class AboutI18nTest extends WPyarTestCase {

	protected function setUp(): void {
		parent::setUp();
		WPyar_DB::install();
	}

	public function test_about_tab_renders_with_one_external_link_and_versions() {
		wp_set_current_user( $this->user( 'administrator' ) );
		ob_start();
		WPyar_About::tab();
		$html = ob_get_clean();
		$this->assertStringContainsString( 'What ZeonYar is', $html );
		$this->assertStringContainsString( 'https://github.com/morpheusadam/zeonyar', $html );
		$this->assertSame( 1, preg_match_all( '#href="https?://#', $html ), 'exactly one external link' );
		$this->assertStringNotContainsString( 'mailto:', $html );
		$this->assertStringContainsString( WPYAR_VERSION, $html );
		$this->assertStringContainsString( PHP_VERSION, $html );
		$v = WPyar_About::versions();
		foreach ( array( 'ZeonYar plugin', 'ZeonYar app', 'PHP', 'WordPress', 'Database' ) as $k ) {
			$this->assertArrayHasKey( $k, $v );
		}
	}

	public function test_chat_tab_renders_shell() {
		wp_set_current_user( $this->user( 'administrator' ) );
		ob_start();
		WPyar_Chat::tab();
		$html = ob_get_clean();
		$this->assertStringContainsString( 'data-wpyar-chat', $html );
		$this->assertStringContainsString( 'wpyar-chat', $html );
	}

	public function test_i18n_labels_rtl_and_details() {
		$this->assertSame( 'Chat message', WPyar_I18n::event_label( 'chat_message' ) );
		$this->assertSame( 'Device paired', WPyar_I18n::audit_label( 'paired' ) );
		$this->assertSame( 'Some new thing', WPyar_I18n::event_label( 'some_new_thing' ) );
		$this->assertTrue( WPyar_I18n::is_rtl( 'fa_IR' ) );
		$this->assertFalse( WPyar_I18n::is_rtl( 'en_US' ) );
		$this->assertSame( 'Office tablet', WPyar_I18n::audit_detail( 'paired', 'Device paired: Office tablet' ) );
		$this->assertSame( '', WPyar_I18n::audit_detail( 'code_created', 'Pairing code created' ) );
		$this->assertSame( 'Product 12', WPyar_I18n::audit_detail( 'product_updated', 'Product 12' ) );
		$this->assertSame( 'Order 7 → completed', WPyar_I18n::audit_detail( 'order_status', 'Order 7 to completed' ) );
		$this->assertSame( 'free text', WPyar_I18n::audit_detail( 'x', 'free text' ) );
		$this->assertStringContainsString( '5', WPyar_I18n::span( time() - 300 ) );
	}

	public function test_removing_a_device_deletes_its_conversation() {
		global $wpdb;
		$admin = $this->user( 'administrator' );
		$p     = $this->pair( $admin, 'Gone phone' );
		WPyar_Auth::reset();
		wp_set_current_user( $admin );
		$r = new WP_REST_Request( 'POST', '/' . WPyar_Chat::ADMIN_NS . '/chat/messages' );
		$r->set_header( 'content-type', 'application/json' );
		$r->set_body(
			wp_json_encode(
				array(
					'device_id' => $p['device_id'],
					'body'      => 'bye',
				)
			)
		);
		$this->assertSame( 201, rest_do_request( $r )->get_status() );
		$t = WPyar_DB::table( 'chat' );
		$this->assertSame( 1, (int) $wpdb->get_var( $wpdb->prepare( "SELECT COUNT(*) FROM {$t} WHERE device_id = %d", $p['device_id'] ) ) ); // phpcs:ignore
		$this->assertTrue( WPyar_Auth::revoke( $p['device_id'], $admin ) );
		$this->assertSame( 0, (int) $wpdb->get_var( $wpdb->prepare( "SELECT COUNT(*) FROM {$t} WHERE device_id = %d", $p['device_id'] ) ) ); // phpcs:ignore
	}
}
