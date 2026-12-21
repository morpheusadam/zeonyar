<?php
class MenusTest extends WPyarTestCase {

	protected function tearDown(): void {
		delete_option( WPyar_Menus::OPT );
		delete_option( WPyar_Menus::SNAP );
		parent::tearDown();
	}

	private function tree() {
		$posts = 'm_' . WPyar_Menus::id( 'edit.php' );
		$plug  = 'm_' . WPyar_Menus::id( 'my-plugin' );
		update_option(
			WPyar_Menus::SNAP,
			array(
				array(
					'id'       => $posts,
					'title'    => 'Posts',
					'cap'      => 'edit_posts',
					'url'      => 'edit.php',
					'area'     => 'posts',
					'core'     => true,
					'children' => array(),
				),
				array(
					'id'       => $plug,
					'title'    => 'My Plugin',
					'cap'      => 'edit_posts',
					'url'      => 'admin.php?page=my-plugin',
					'area'     => '',
					'core'     => false,
					'children' => array(
						array(
							'id'    => $plug . '_' . WPyar_Menus::id( 'my-sub', 6 ),
							'title' => 'Sub',
							'cap'   => 'edit_posts',
							'url'   => 'admin.php?page=my-sub',
						),
					),
				),
			),
			false
		);
		return array( $posts, $plug );
	}

	public function test_clean_defaults_and_bounds() {
		$c = WPyar_Menus::clean( array() );
		$this->assertTrue( $c['features']['posts'] );
		$this->assertTrue( $c['features']['push'] );
		$this->assertSame( 0, $c['security']['session_days'] );
		$c = WPyar_Menus::clean(
			array(
				'features' => array( 'posts' => 1 ),
				'menus'    => array(
					'bad id'       => array( 'show' => 1 ),
					'm_0123456789' => array(
						'show'   => 1,
						'access' => 'root',
					),
				),
				'security' => array(
					'roles'        => array( 'editor', 'nope' ),
					'session_days' => 9999,
				),
			)
		);
		$this->assertFalse( $c['features']['pages'] );
		$this->assertSame( array( 'm_0123456789' ), array_keys( $c['menus'] ) );
		$this->assertSame( 'write', $c['menus']['m_0123456789']['access'] );
		$this->assertSame( array( 'editor' ), $c['security']['roles'] );
		$this->assertSame( 180, $c['security']['session_days'] );
	}

	public function test_app_config_needs_a_device_and_lists_only_shown_entries() {
		$this->assertSame( 401, $this->req( 'GET', '/app-config' )->get_status() );
		list( $posts, $plug ) = $this->tree();
		$d                    = $this->ok( $this->req( 'GET', '/app-config', array(), $this->token() ) );
		$this->assertSame( 1, $d['version'] );
		$this->assertSame( array( $posts ), wp_list_pluck( $d['menus'], 'id' ), 'plugin menus are hidden until switched on' );
		WPyar_Menus::save_section(
			'menus',
			array(
				$plug => array(
					'show'   => true,
					'access' => 'read',
				),
			)
		);
		$d   = $this->ok( $this->req( 'GET', '/app-config', array(), $this->token() ) );
		$ids = wp_list_pluck( $d['menus'], 'id' );
		$this->assertContains( $plug, $ids );
		$row = $d['menus'][ array_search( $plug, $ids, true ) ];
		$this->assertSame( 'read', $row['access'] );
		$this->assertCount( 1, $row['children'], 'a submenu inherits its parent' );
	}

	public function test_order_follows_display_setting() {
		list( $posts, $plug ) = $this->tree();
		WPyar_Menus::save_section(
			'menus',
			array(
				$plug => array(
					'show'   => true,
					'access' => 'write',
				),
			)
		);
		WPyar_Menus::save_section( 'display', array( 'order' => array( $plug, $posts ) ) );
		$d = $this->ok( $this->req( 'GET', '/app-config', array(), $this->token() ) );
		$this->assertSame( array( $plug, $posts ), wp_list_pluck( $d['menus'], 'id' ) );
	}

	public function test_feature_off_blocks_routes() {
		$token = $this->token();
		$this->assertSame( 200, $this->req( 'GET', '/posts', array(), $token )->get_status() );
		WPyar_Menus::save_section( 'features', array( 'pages' => true ) );
		$this->assertSame( 403, $this->req( 'GET', '/posts', array(), $token )->get_status() );
		$this->assertSame( 200, $this->req( 'GET', '/pages', array(), $token )->get_status() );
		$d = $this->ok( $this->req( 'GET', '/app-config', array(), $token ) );
		$this->assertSame( 'off', $d['areas']['posts'] );
		$this->assertSame( 'write', $d['areas']['pages'] );
	}

	public function test_shop_area_covers_variations_and_reports() {
		foreach ( array( '/variations/5', '/reports/sales', '/reports/top-products', '/products/3/variations', '/orders', '/customers/2', '/coupons' ) as $route ) {
			$this->assertSame( 'shop', WPyar_Menus::area_for_route( '/' . WPYAR_NS . $route ), $route );
		}
		$this->assertSame( '', WPyar_Menus::area_for_route( '/' . WPYAR_NS . '/app-config' ) );
	}

	public function test_read_only_blocks_writes_not_reads() {
		list( $posts ) = $this->tree();
		$token         = $this->token();
		WPyar_Menus::save_section(
			'menus',
			array(
				$posts => array(
					'show'   => true,
					'access' => 'read',
				),
			)
		);
		$this->assertSame( 200, $this->req( 'GET', '/posts', array(), $token )->get_status() );
		$res = $this->req( 'POST', '/posts', array( 'title' => 'x' ), $token );
		$this->assertSame( 403, $res->get_status() );
		$this->assertSame( 'wpyar_read_only', $res->as_error()->get_error_code() );
	}

	public function test_role_limit_locks_out_other_roles_but_not_admins() {
		$editor = $this->token( 'editor' );
		$admin  = $this->token( 'administrator' );
		WPyar_Menus::save_section( 'security', array( 'roles' => array( 'shop_manager' ) ) );
		$this->assertSame( 403, $this->req( 'GET', '/posts', array(), $editor )->get_status() );
		$this->assertSame( 200, $this->req( 'GET', '/posts', array(), $admin )->get_status() );
	}

	public function test_session_days_sets_token_ttl() {
		$this->assertSame( 180 * DAY_IN_SECONDS, apply_filters( 'wpyar_token_ttl', WPyar_Auth::TOKEN_TTL ) );
		WPyar_Menus::save_section( 'security', array( 'session_days' => 7 ) );
		$this->assertSame( 7 * DAY_IN_SECONDS, apply_filters( 'wpyar_token_ttl', WPyar_Auth::TOKEN_TTL ) );
	}

	public function test_form_post_maps_to_sections() {
		$s = WPyar_Admin::section_from_post( 'features', array( 'features' => array( 'posts' => '1' ) ) );
		$this->assertSame( 'features', $s[0] );
		$this->assertTrue( $s[1]['posts'] );
		$this->assertFalse( $s[1]['media'] );
		$s = WPyar_Admin::section_from_post(
			'menus',
			array(
				'ids'    => array( 'm_0123456789', 'x' ),
				'show'   => array( 'm_0123456789' => '1' ),
				'access' => array( 'm_0123456789' => 'read' ),
			)
		);
		$this->assertSame( array( 'm_0123456789' ), array_keys( $s[1] ) );
		$this->assertNull( WPyar_Admin::section_from_post( 'bogus', array() ) );
	}

	public function test_snapshot_builds_tree_without_wpyar_and_bubbles() {
		global $menu, $submenu;
		$old_menu    = $menu;
		$old_submenu = $submenu;
		// phpcs:disable WordPress.WP.GlobalVariablesOverride
		$menu    = array(
			array( 'Posts <span class="update-plugins">3</span>', 'edit_posts', 'edit.php' ),
			array( '', 'read', 'separator1' ),
			array( 'ZeonYar', 'edit_posts', 'wpyar' ),
			array( 'Acme', 'edit_posts', 'acme' ),
		);
		$submenu = array(
			'acme' => array(
				array( 'Acme', 'edit_posts', 'acme' ),
				array( 'Settings', 'manage_options', 'acme-settings' ),
			),
		);
		$t       = WPyar_Menus::build_snapshot();
		$menu    = $old_menu;
		$submenu = $old_submenu;
		// phpcs:enable
		$this->assertCount( 2, $t );
		$this->assertSame( 'Posts', $t[0]['title'] );
		$this->assertSame( 'posts', $t[0]['area'] );
		$this->assertFalse( $t[1]['core'] );
		$this->assertCount( 1, $t[1]['children'] );
		$this->assertSame( 'admin.php?page=acme-settings', $t[1]['children'][0]['url'] );
	}
}
