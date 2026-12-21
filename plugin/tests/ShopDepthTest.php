<?php
class ShopDepthTest extends WPyarTestCase {

	private $terms = array();

	protected function tearDown(): void {
		foreach ( $this->terms as $id ) {
			wp_delete_term( $id, 'product_cat' );
		}
		parent::tearDown();
	}

	private function product( $stock = null ) {
		$p = new WC_Product_Simple();
		$p->set_name( 'wpyd product' );
		$p->set_regular_price( '10' );
		if ( null !== $stock ) {
			$p->set_manage_stock( true );
			$p->set_stock_quantity( $stock );
		}
		$p->save();
		$this->posts[] = $p->get_id();
		return $p->get_id();
	}

	public function test_shop_off_blocks_variations_and_reports() {
		$t = $this->token( 'administrator' );
		$this->assertSame( 200, $this->req( 'GET', '/reports/sales', array(), $t )->get_status() );
		WPyar_Menus::save_section( 'features', array( 'posts' => true ) );
		$this->assertSame( 403, $this->req( 'GET', '/reports/sales', array(), $t )->get_status() );
		$this->assertSame( 403, $this->req( 'GET', '/reports/top-products', array(), $t )->get_status() );
		$res = $this->req( 'PUT', '/variations/1', array( 'stock' => 3 ), $t );
		$this->assertSame( 403, $res->get_status() );
		$this->assertSame( 'wpyar_feature_off', $res->as_error()->get_error_code() );
		delete_option( WPyar_Menus::OPT );
	}

	public function test_product_full_edit_with_content_and_categories() {
		$t             = $this->token( 'administrator' );
		$term          = wp_insert_term( 'wpyd cat ' . wp_generate_password( 5, false ), 'product_cat' );
		$this->terms[] = $term['term_id'];
		$pid           = $this->product();
		$u             = $this->ok(
			$this->req(
				'PUT',
				'/products/' . $pid,
				array(
					'name'       => 'Renamed',
					'content'    => '<p>Long text</p><script>x</script>',
					'categories' => array( $term['term_id'], 999999 ),
					'sale_price' => '8',
					'status'     => 'publish',
				),
				$t
			)
		);
		$this->assertSame( 'Renamed', $u['name'] );
		$this->assertStringContainsString( 'Long text', $u['content'] );
		$this->assertStringNotContainsString( 'script', $u['content'] );
		$this->assertSame( array( $term['term_id'] ), wp_list_pluck( $u['categories'], 'id' ) );
		$this->assertSame( '8', $u['sale_price'] );
		$g = $this->ok( $this->req( 'GET', '/products/' . $pid, array(), $t ) );
		$this->assertArrayHasKey( 'content', $g );
		$c = $this->ok( $this->req( 'GET', '/products/categories', array(), $t ) );
		$this->assertContains( $term['term_id'], wp_list_pluck( $c['items'], 'id' ) );
	}

	public function test_categories_and_new_routes_need_shop_caps() {
		$t = $this->token( 'editor' );
		foreach ( array( '/products/categories', '/customers', '/coupons', '/reports/sales', '/reports/top-products' ) as $route ) {
			$this->assertSame( 403, $this->req( 'GET', $route, array(), $t )->get_status(), $route );
		}
		$this->assertSame(
			403,
			$this->req(
				'POST',
				'/coupons',
				array(
					'code'   => 'x',
					'amount' => '5',
				),
				$t
			)->get_status()
		);
	}

	public function test_low_stock_filter() {
		$t   = $this->token( 'administrator' );
		$low = $this->product( 1 );
		$ok  = $this->product( 500 );
		$out = $this->product( 0 );
		$l   = $this->ok(
			$this->req(
				'GET',
				'/products',
				array(
					'stock'    => 'low',
					'per_page' => 100,
				),
				$t
			)
		);
		$ids = wp_list_pluck( $l['items'], 'id' );
		$this->assertContains( $low, $ids );
		$this->assertNotContains( $ok, $ids );
		$this->assertNotContains( $out, $ids );
	}

	public function test_variations_list_and_update() {
		$t = $this->token( 'administrator' );
		$p = new WC_Product_Variable();
		$p->set_name( 'wpyd variable' );
		$p->save();
		$this->posts[] = $p->get_id();
		$v             = new WC_Product_Variation();
		$v->set_parent_id( $p->get_id() );
		$v->set_regular_price( '12' );
		$v->save();
		$simple = $this->product();
		$l      = $this->ok( $this->req( 'GET', '/products/' . $p->get_id() . '/variations', array(), $t ) );
		$this->assertContains( $v->get_id(), wp_list_pluck( $l['items'], 'id' ) );
		$u = $this->ok(
			$this->req(
				'PUT',
				'/variations/' . $v->get_id(),
				array(
					'regular_price' => '14.5',
					'stock'         => 3,
				),
				$t
			)
		);
		$this->assertSame( '14.5', $u['regular_price'] );
		$this->assertSame( 3, $u['stock'] );
		$this->assertSame( 404, $this->req( 'GET', '/products/' . $simple . '/variations', array(), $t )->get_status() );
		$this->assertSame( 404, $this->req( 'PUT', '/variations/' . $simple, array( 'stock' => 1 ), $t )->get_status() );
		$this->assertSame( 403, $this->req( 'GET', '/products/' . $p->get_id() . '/variations', array(), $this->token( 'editor' ) )->get_status() );
	}

	public function test_customers_list_and_detail() {
		$t   = $this->token( 'administrator' );
		$uid = $this->user( 'customer' );
		wp_update_user(
			array(
				'ID'           => $uid,
				'display_name' => 'Wpyd Customer',
			)
		);
		$l = $this->ok( $this->req( 'GET', '/customers', array( 'per_page' => 100 ), $t ) );
		$this->assertContains( $uid, wp_list_pluck( $l['items'], 'id' ) );
		$d = $this->ok( $this->req( 'GET', '/customers/' . $uid, array(), $t ) );
		$this->assertSame( $uid, $d['id'] );
		$this->assertArrayHasKey( 'recent', $d );
		$admin = $this->user( 'administrator' );
		$this->assertSame( 404, $this->req( 'GET', '/customers/' . $admin, array(), $t )->get_status() );
		$this->assertSame( 403, $this->req( 'GET', '/customers', array(), $this->token( 'editor' ) )->get_status() );
		$this->ok( $this->req( 'GET', '/customers', array(), $this->token( 'shop_manager' ) ) );
	}

	public function test_coupons_create_and_validate() {
		$t             = $this->token( 'administrator' );
		$code          = 'wpyd' . wp_rand( 1000, 9999 );
		$c             = $this->ok(
			$this->req(
				'POST',
				'/coupons',
				array(
					'code'          => strtoupper( $code ),
					'type'          => 'percent',
					'amount'        => '10',
					'expires'       => '2030-01-31',
					'free_shipping' => true,
				),
				$t
			)
		);
		$this->posts[] = $c['id'];
		$this->assertSame( $code, $c['code'] );
		$this->assertSame( '2030-01-31', $c['expires'] );
		$this->assertTrue( $c['free_shipping'] );
		$l = $this->ok( $this->req( 'GET', '/coupons', array(), $t ) );
		$this->assertContains( $code, wp_list_pluck( $l['items'], 'code' ) );
		$this->assertSame(
			409,
			$this->req(
				'POST',
				'/coupons',
				array(
					'code'   => $code,
					'amount' => '5',
				),
				$t
			)->get_status()
		);
		$this->assertSame(
			400,
			$this->req(
				'POST',
				'/coupons',
				array(
					'code'   => 'a' . $code,
					'amount' => '150',
					'type'   => 'percent',
				),
				$t
			)->get_status()
		);
		$this->assertSame(
			400,
			$this->req(
				'POST',
				'/coupons',
				array(
					'code'   => 'b' . $code,
					'amount' => '5',
					'type'   => 'weird',
				),
				$t
			)->get_status()
		);
		$this->assertSame( 400, $this->req( 'POST', '/coupons', array( 'amount' => '5' ), $t )->get_status() );
	}

	public function test_reports_sales_and_top() {
		$t = $this->token( 'administrator' );
		$p = new WC_Product_Simple();
		$p->set_name( 'wpyd top seller' );
		$p->set_regular_price( '30' );
		$p->save();
		$this->posts[] = $p->get_id();
		$o             = wc_create_order();
		$o->add_product( $p, 3 );
		$o->calculate_totals();
		$o->set_status( 'completed' );
		$o->save();
		$this->orders[] = $o->get_id();
		foreach ( array(
			'day'   => 30,
			'week'  => 12,
			'month' => 12,
		) as $period => $n ) {
			$r = $this->ok( $this->req( 'GET', '/reports/sales', array( 'period' => $period ), $t ) );
			$this->assertCount( $n, $r['items'], $period );
			$this->assertGreaterThanOrEqual( 90.0, $r['total'], $period );
			$this->assertGreaterThanOrEqual( 1, $r['orders'], $period );
		}
		$this->assertSame( 400, $this->req( 'GET', '/reports/sales', array( 'period' => 'year' ), $t )->get_status() );
		$top = $this->ok( $this->req( 'GET', '/reports/top-products', array( 'days' => 7 ), $t ) );
		$this->assertContains( $p->get_id(), wp_list_pluck( $top['items'], 'id' ) );
		$this->ok( $this->req( 'GET', '/reports/sales', array(), $this->token( 'shop_manager' ) ) );
	}

	public function test_order_detail_has_shipping_and_statuses() {
		$t = $this->token( 'administrator' );
		$o = wc_create_order();
		$o->set_shipping_first_name( 'Sam' );
		$o->save();
		$this->orders[] = $o->get_id();
		$d              = $this->ok( $this->req( 'GET', '/orders/' . $o->get_id(), array(), $t ) );
		$this->assertSame( 'Sam', $d['shipping']['name'] );
		$this->assertArrayHasKey( 'methods', $d['shipping'] );
		$this->assertArrayHasKey( 'completed', $d['statuses'] );
		$this->assertNotEmpty( $d['status_label'] );
	}
}
