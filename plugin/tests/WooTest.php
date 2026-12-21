<?php
class WooTest extends WPyarTestCase {

	private function order( $status = 'processing', $total = '25.00' ) {
		$p = new WC_Product_Simple();
		$p->set_name( 'wpyt product' );
		$p->set_regular_price( $total );
		$p->save();
		$this->posts[] = $p->get_id();
		$o             = wc_create_order();
		$o->add_product( $p, 1 );
		$o->set_billing_first_name( 'Ann' );
		$o->set_billing_email( 'ann@example.test' );
		$o->calculate_totals();
		$o->set_status( $status );
		$o->save();
		$this->orders[] = $o->get_id();
		return array( $o->get_id(), $p->get_id() );
	}

	public function test_dashboard_sales_include_new_order() {
		$t      = $this->token( 'administrator' );
		$before = $this->ok( $this->req( 'GET', '/dashboard', array(), $t ) )['woocommerce'];
		$this->order( 'processing', '40.00' );
		$after = $this->ok( $this->req( 'GET', '/dashboard', array(), $t ) )['woocommerce'];
		$this->assertEqualsWithDelta( $before['sales']['today'] + 40.0, $after['sales']['today'], 0.01 );
		$this->assertSame( $before['order_counts']['processing'] + 1, $after['order_counts']['processing'] );
	}

	public function test_dashboard_widget_data() {
		$t = $this->token( 'administrator' );
		$this->order( 'processing', '40.00' );
		$w = $this->ok( $this->req( 'GET', '/dashboard', array(), $t ) )['woocommerce'];
		$this->assertCount( 24, $w['hourly'] );
		$this->assertIsArray( $w['top_products'] );
		$this->assertLessThanOrEqual( 5, count( $w['top_products'] ) );
		$this->assertGreaterThanOrEqual( 1, $w['week_orders'] );
		foreach ( $w['top_products'] as $row ) {
			$this->assertArrayHasKey( 'name', $row );
			$this->assertArrayHasKey( 'qty', $row );
			$this->assertArrayHasKey( 'revenue', $row );
		}
	}
	public function test_orders_list_detail_status_notes() {
		$t           = $this->token( 'administrator' );
		list( $oid ) = $this->order();
		$l           = $this->ok( $this->req( 'GET', '/orders', array( 'status' => 'processing' ), $t ) );
		$this->assertContains( $oid, wp_list_pluck( $l['items'], 'id' ) );
		$d = $this->ok( $this->req( 'GET', '/orders/' . $oid, array(), $t ) );
		$this->assertSame( 'ann@example.test', $d['billing']['email'] );
		$this->assertNotEmpty( $d['lines'] );
		$s = $this->ok( $this->req( 'POST', '/orders/' . $oid . '/status', array( 'status' => 'completed' ), $t ) );
		$this->assertSame( 'completed', $s['status'] );
		$this->assertSame( 400, $this->req( 'POST', '/orders/' . $oid . '/status', array( 'status' => 'trash' ), $t )->get_status() );
		$this->assertSame( 400, $this->req( 'POST', '/orders/' . $oid . '/status', array( 'status' => 'bogus' ), $t )->get_status() );
		$this->ok( $this->req( 'POST', '/orders/' . $oid . '/notes', array( 'note' => 'Packed' ), $t ) );
		$n = $this->ok( $this->req( 'GET', '/orders/' . $oid . '/notes', array(), $t ) );
		$this->assertContains( 'Packed', wp_list_pluck( $n['items'], 'note' ) );
		$this->assertSame( 404, $this->req( 'DELETE', '/orders/' . $oid, array(), $t )->get_status() );
		$this->assertNotFalse( wc_get_order( $oid ) );
	}

	public function test_orders_and_products_sort_is_stable_on_equal_dates() {
		$t    = $this->token( 'administrator' );
		$when = new WC_DateTime( '-1 minute' );
		$oids = array();
		$pids = array();
		for ( $i = 0; $i < 3; $i++ ) {
			list( $oid, $pid ) = $this->order();
			$o                 = wc_get_order( $oid );
			$o->set_date_created( $when );
			$o->save();
			$p = wc_get_product( $pid );
			$p->set_date_created( $when );
			$p->save();
			$oids[] = $oid;
			$pids[] = $pid;
		}
		$ol  = $this->ok( $this->req( 'GET', '/orders', array( 'per_page' => 50 ), $t ) );
		$got = array_values( array_intersect( wp_list_pluck( $ol['items'], 'id' ), $oids ) );
		rsort( $oids );
		$this->assertSame( $oids, $got );
		$pl  = $this->ok( $this->req( 'GET', '/products', array( 'per_page' => 50 ), $t ) );
		$got = array_values( array_intersect( wp_list_pluck( $pl['items'], 'id' ), $pids ) );
		rsort( $pids );
		$this->assertSame( $pids, $got );
	}

	public function test_editor_cannot_see_orders() {
		$t = $this->token( 'editor' );
		$this->assertSame( 403, $this->req( 'GET', '/orders', array(), $t )->get_status() );
		$this->assertSame( 403, $this->req( 'GET', '/products', array(), $t )->get_status() );
	}

	public function test_shop_manager_scope() {
		$t = $this->token( 'shop_manager' );
		$this->ok( $this->req( 'GET', '/orders', array(), $t ) );
		$this->ok( $this->req( 'GET', '/products', array(), $t ) );
	}

	public function test_product_quick_update_create_trash() {
		$t             = $this->token( 'administrator' );
		list( , $pid ) = $this->order();
		$u             = $this->ok(
			$this->req(
				'PUT',
				'/products/' . $pid,
				array(
					'regular_price' => '19.50',
					'stock'         => 7,
				),
				$t
			)
		);
		$this->assertSame( '19.50', $u['regular_price'] );
		$this->assertSame( 7, $u['stock'] );
		$c             = $this->ok(
			$this->req(
				'POST',
				'/products',
				array(
					'name'          => 'wpyt new',
					'regular_price' => '5',
				),
				$t
			)
		);
		$this->posts[] = $c['id'];
		$this->assertSame( 'draft', $c['status'] );
		$s = $this->ok( $this->req( 'GET', '/products', array( 'search' => 'wpyt new' ), $t ) );
		$this->assertGreaterThanOrEqual( 1, $s['total'] );
		$tr = $this->ok( $this->req( 'DELETE', '/products/' . $c['id'], array(), $t ) );
		$this->assertSame( 'trash', $tr['status'] );
		$this->assertSame( 'trash', get_post_status( $c['id'] ) );
	}
}
