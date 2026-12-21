<?php
class PagesTest extends WPyarTestCase {
	private $plug;
	private $sub;
	private $core;
	protected function tearDown(): void {
		delete_option( WPyar_Menus::OPT );
		delete_option( WPyar_Menus::SNAP );
		WPyar_Pages::reset();
		parent::tearDown();
	}
	private function tree( $url = 'admin.php?page=my-plugin' ) {
		$this->core = 'm_' . WPyar_Menus::id( 'edit.php' );
		$this->plug = 'm_' . WPyar_Menus::id( 'my-plugin' );
		$this->sub  = $this->plug . '_' . WPyar_Menus::id( 'my-sub', 6 );
		update_option(
			WPyar_Menus::SNAP,
			array(
				array(
					'id'       => $this->core,
					'title'    => 'Posts',
					'cap'      => 'edit_posts',
					'url'      => 'edit.php',
					'area'     => 'posts',
					'core'     => true,
					'children' => array(),
				),
				array(
					'id'       => $this->plug,
					'title'    => 'My Plugin',
					'cap'      => 'edit_posts',
					'url'      => $url,
					'area'     => '',
					'core'     => false,
					'children' => array(
						array(
							'id'    => $this->sub,
							'title' => 'Sub',
							'cap'   => 'edit_posts',
							'url'   => 'admin.php?page=my-sub',
						),
					),
				),
			),
			false
		);
	}
	private function allow( $access ) {
		WPyar_Menus::save_section(
			'menus',
			array(
				$this->plug => array(
					'show'   => true,
					'access' => $access,
				),
			)
		);
	}
	private function open( $token, $id ) {
		return $this->req( 'POST', '/plugin-pages/open', array( 'id' => $id ), $token );
	}
	public function test_needs_token() {
		$this->tree();
		$this->assertSame( 401, $this->open( null, $this->plug )->get_status() );
	}
	public function test_off_entry_is_403_and_unknown_is_404() {
		$this->tree();
		$t = $this->token();
		$this->assertSame( 403, $this->open( $t, $this->plug )->get_status(), 'hidden by default' );
		$this->allow( 'off' );
		$this->assertSame( 403, $this->open( $t, $this->plug )->get_status() );
		$this->assertSame( 404, $this->open( $t, 'm_aaaaaaaaaa' )->get_status() );
		$this->assertSame( 400, $this->open( $t, '../wp-login.php' )->get_status(), 'ids only, never urls' );
	}
	public function test_native_area_and_core_rows_are_not_openable() {
		$this->tree();
		$this->assertSame( 403, $this->open( $this->token(), $this->core )->get_status() );
	}
	public function test_bad_or_sensitive_urls_are_refused() {
		foreach ( array( 'users.php', 'plugins.php', 'options.php', 'admin.php?page=x&y=<script>', '//evil.test/a.php', 'https://evil.test/a.php', '../wp-login.php' ) as $u ) {
			$this->assertFalse( WPyar_Pages::url_ok( $u ), $u );
		}
		$this->assertTrue( WPyar_Pages::url_ok( 'admin.php?page=my-plugin' ) );
		$this->tree( 'users.php' );
		$this->allow( 'write' );
		$this->assertSame( 403, $this->open( $this->token(), $this->plug )->get_status() );
	}
	public function test_cap_is_checked_per_user() {
		$this->tree();
		$this->allow( 'write' );
		$opt           = get_option( WPyar_Menus::SNAP );
		$opt[1]['cap'] = 'manage_options';
		update_option( WPyar_Menus::SNAP, $opt, false );
		$this->assertSame( 403, $this->open( $this->token( 'editor' ), $this->plug )->get_status() );
		$this->assertSame( 200, $this->open( $this->token( 'administrator' ), $this->plug )->get_status() );
	}
	public function test_open_returns_site_link_and_sub_inherits_access() {
		$this->tree();
		$this->allow( 'read' );
		$d = $this->ok( $this->open( $this->token(), $this->sub ) );
		$this->assertSame( 'read', $d['access'] );
		$this->assertSame( 60, $d['expires_in'] );
		$this->assertStringStartsWith( home_url( '/' ), $d['url'] );
		$this->assertMatchesRegularExpression( '/wpyar_open=[a-f0-9]{40}$/', $d['url'] );
	}
	public function test_app_config_marks_openable() {
		$this->tree();
		$this->allow( 'read' );
		$c   = $this->ok( $this->req( 'GET', '/app-config', array(), $this->token() ) );
		$ids = wp_list_pluck( $c['menus'], 'id' );
		$this->assertTrue( $c['menus'][ array_search( $this->plug, $ids, true ) ]['openable'] );
		$this->assertFalse( $c['menus'][ array_search( $this->core, $ids, true ) ]['openable'] );
	}
	private function link( $uid ) {
		$p = $this->pair( $uid );
		$d = $this->ok( $this->open( $p['token'], $this->plug ) );
		return array( $p, substr( $d['url'], -40 ) );
	}
	public function test_link_is_single_use_and_session_is_scoped() {
		$this->tree();
		$this->allow( 'read' );
		$uid           = $this->user();
		list( , $tok ) = $this->link( $uid );
		$r             = WPyar_Pages::consume( $tok );
		$this->assertIsArray( $r );
		$this->assertSame( $uid, $r['uid'] );
		$this->assertSame( 'read', $r['scope']['access'] );
		$this->assertInstanceOf( WP_Error::class, WPyar_Pages::consume( $tok ), 'second use fails' );
		$sess = WPyar_Pages::create_session( $uid, $r['scope'] );
		$this->assertSame( $r['scope'], WPyar_Pages::session_scope( $uid, $sess ) );
		$this->assertNull( WPyar_Pages::session_scope( $uid, WP_Session_Tokens::get_instance( $uid )->create( time() + 60 ) ), 'normal sessions carry no scope' );
	}
	public function test_link_expires_and_bad_tokens_fail() {
		$this->tree();
		$this->allow( 'read' );
		list( , $tok ) = $this->link( $this->user() );
		delete_transient( 'wpyar_op_' . hash( 'sha256', $tok ) );
		$this->assertInstanceOf( WP_Error::class, WPyar_Pages::consume( $tok ), 'expired' );
		foreach ( array( '', 'abc', str_repeat( 'g', 40 ), str_repeat( 'a', 40 ) ) as $bad ) {
			$this->assertInstanceOf( WP_Error::class, WPyar_Pages::consume( $bad ) );
		}
	}
	public function test_revoked_device_or_changed_config_kills_link() {
		$this->tree();
		$this->allow( 'read' );
		$uid             = $this->user();
		list( $p, $tok ) = $this->link( $uid );
		WPyar_Auth::revoke( $p['device_id'], $uid );
		$this->assertInstanceOf( WP_Error::class, WPyar_Pages::consume( $tok ), 'revoked device' );
		list( , $tok ) = $this->link( $this->user() );
		$this->allow( 'off' );
		$this->assertInstanceOf( WP_Error::class, WPyar_Pages::consume( $tok ), 'switched off after the link was made' );
	}
	public function test_check_read_only_blocks_writes_and_other_pages() {
		$s    = array(
			'id'     => 'm_x',
			'url'    => 'admin.php?page=my-plugin',
			'access' => 'read',
		);
		$page = array( 'page' => 'my-plugin' );
		$this->assertNull( WPyar_Pages::check( $s, 'GET', '/wp-admin/admin.php', $page, '' ) );
		$this->assertNull( WPyar_Pages::check( $s, 'GET', '/wp-admin/load-styles.php', array(), '' ) );
		$this->assertNotNull( WPyar_Pages::check( $s, 'POST', '/wp-admin/admin.php', $page, '' ), 'POST blocked' );
		$this->assertNotNull( WPyar_Pages::check( $s, 'POST', '/wp-admin/admin-ajax.php', array(), home_url( '/wp-admin/admin.php?page=my-plugin' ) ) );
		$this->assertNotNull( WPyar_Pages::check( $s, 'GET', '/wp-admin/admin.php', array( 'page' => 'other' ), '' ) );
		$this->assertNotNull( WPyar_Pages::check( $s, 'GET', '/wp-admin/users.php', array(), '' ) );
		$this->assertNotNull( WPyar_Pages::check( $s, 'GET', '/wp-admin/admin.php', array(), '' ), 'no page arg' );
		$this->assertNotNull( WPyar_Pages::check( $s, 'GET', '/index.php', array(), '' ) );
		$this->assertNotNull( WPyar_Pages::check( $s, 'GET', '/wp-json/wp/v2/users', array(), '' ) );
	}
	public function test_check_write_allows_own_page_posts_and_ajax_with_referer() {
		$s    = array(
			'id'     => 'm_x',
			'url'    => 'admin.php?page=my-plugin',
			'access' => 'write',
		);
		$page = array( 'page' => 'my-plugin' );
		$ref  = home_url( '/wp-admin/admin.php?page=my-plugin' );
		$this->assertNull( WPyar_Pages::check( $s, 'POST', '/wp-admin/admin.php', $page, '' ) );
		$this->assertNull( WPyar_Pages::check( $s, 'POST', '/wp-admin/admin-ajax.php', array(), $ref ) );
		$this->assertNotNull( WPyar_Pages::check( $s, 'POST', '/wp-admin/admin-ajax.php', array(), '' ), 'no referer' );
		$this->assertNotNull( WPyar_Pages::check( $s, 'POST', '/wp-admin/admin-ajax.php', array(), 'https://evil.test/wp-admin/admin.php?page=my-plugin' ) );
		$this->assertNotNull( WPyar_Pages::check( $s, 'POST', '/wp-admin/admin-post.php', array(), home_url( '/wp-admin/admin.php?page=other' ) ) );
		$this->assertNotNull( WPyar_Pages::check( $s, 'POST', '/wp-admin/options.php', array(), $ref ), 'options.php is never allowed' );
	}
}
