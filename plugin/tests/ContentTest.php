<?php
class ContentTest extends WPyarTestCase {

	public function test_dashboard() {
		$d = $this->ok( $this->req( 'GET', '/dashboard', array(), $this->token( 'administrator' ) ) );
		$this->assertArrayHasKey( 'pending_comments', $d );
		$this->assertArrayHasKey( 'new_form_messages', $d );
		$this->assertArrayHasKey( 'sales', $d['woocommerce'] );
		$this->assertArrayHasKey( 'today', $d['woocommerce']['sales'] );
		$this->assertArrayHasKey( 'order_counts', $d['woocommerce'] );
		$this->assertArrayHasKey( 'low_stock', $d['woocommerce'] );
	}

	public function test_post_crud_blocks_trash_restore_no_permanent_delete() {
		$t             = $this->token();
		$res           = $this->req(
			'POST',
			'/posts',
			array(
				'title'  => 'Hello <b>x</b>',
				'blocks' => array(
					array(
						'type'  => 'heading',
						'level' => 2,
						'text'  => 'Head',
					),
					array(
						'type' => 'paragraph',
						'text' => 'Body text',
					),
					array(
						'type'    => 'list',
						'ordered' => false,
						'items'   => array( 'a', 'b' ),
					),
				),
			),
			$t
		);
		$d             = $this->ok( $res );
		$this->posts[] = $d['id'];
		$this->assertSame( 'draft', $d['status'] );
		$types = wp_list_pluck( $d['blocks'], 'type' );
		$this->assertSame( array( 'heading', 'paragraph', 'list' ), $types );
		$this->assertStringContainsString( '<!-- wp:heading', get_post( $d['id'] )->post_content );
		$up = $this->ok( $this->req( 'PUT', '/posts/' . $d['id'], array( 'status' => 'publish' ), $t ) );
		$this->assertSame( 'publish', $up['status'] );
		$tr = $this->ok( $this->req( 'DELETE', '/posts/' . $d['id'], array(), $t ) );
		$this->assertSame( 'trash', $tr['status'] );
		$this->assertSame( 'trash', get_post_status( $d['id'] ) );
		$this->assertSame( 409, $this->req( 'DELETE', '/posts/' . $d['id'], array(), $t )->get_status(), 'second delete must not be permanent' );
		$this->assertNotNull( get_post( $d['id'] ) );
		$rs = $this->ok( $this->req( 'POST', '/posts/' . $d['id'] . '/restore', array(), $t ) );
		$this->assertContains( $rs['status'], array( 'publish', 'draft' ) );
	}

	public function test_schedule() {
		$t             = $this->token();
		$d             = $this->ok(
			$this->req(
				'POST',
				'/posts',
				array(
					'title'  => 'Later',
					'status' => 'publish',
					'date'   => gmdate( 'c', time() + 86400 ),
				),
				$t
			)
		);
		$this->posts[] = $d['id'];
		$this->assertSame( 'future', $d['status'] );
	}

	public function test_contributor_cannot_publish_or_edit_others() {
		$t             = $this->token( 'contributor' );
		$d             = $this->ok(
			$this->req(
				'POST',
				'/posts',
				array(
					'title'  => 'C',
					'status' => 'publish',
				),
				$t
			)
		);
		$this->posts[] = $d['id'];
		$this->assertSame( 'pending', $d['status'] );
		$other = $this->post( 'Other' );
		$this->assertSame( 403, $this->req( 'PUT', '/posts/' . $other, array( 'title' => 'X' ), $t )->get_status() );
		$this->assertSame( 403, $this->req( 'DELETE', '/posts/' . $other, array(), $t )->get_status() );
	}

	public function test_terms_and_pages_read_only() {
		$t = $this->token( 'administrator' );
		$c = $this->ok( $this->req( 'POST', '/categories', array( 'name' => 'wpyt-cat-' . wp_rand() ), $t ) );
		wp_delete_term( $c['id'], 'category' );
		$this->ok( $this->req( 'GET', '/tags', array(), $t ) );
		$this->ok( $this->req( 'GET', '/pages', array(), $t ) );
		$this->assertSame( 404, $this->req( 'POST', '/pages', array(), $t )->get_status() );
		$this->assertSame( 404, $this->req( 'DELETE', '/pages/1', array(), $t )->get_status() );
	}

	public function test_media_upload_resizes() {
		if ( ! function_exists( 'imagecreatetruecolor' ) && ! extension_loaded( 'imagick' ) ) {
			$this->markTestSkipped( 'No image library.' );
		}
		$tmp = tempnam( sys_get_temp_dir(), 'wpyt' ) . '.png';
		$im  = imagecreatetruecolor( 3200, 1600 );
		imagepng( $im, $tmp );
		$t             = $this->token();
		$d             = $this->ok(
			$this->req(
				'POST',
				'/media',
				array(),
				$t,
				array(
					'file' => array(
						'name'     => 'big.png',
						'type'     => 'image/png',
						'tmp_name' => $tmp,
						'error'    => 0,
						'size'     => filesize( $tmp ),
					),
				)
			)
		);
		$this->posts[] = $d['id'];
		$meta          = wp_get_attachment_metadata( $d['id'] );
		$this->assertLessThanOrEqual( 2048, max( $meta['width'], $meta['height'] ) );
		$this->assertSame( 'image/png', $d['mime'] );
	}

	public function test_media_needs_file() {
		$this->assertSame( 400, $this->req( 'POST', '/media', array(), $this->token() )->get_status() );
	}

	public function test_comments_moderation_reply_no_delete() {
		$t                = $this->token();
		$pid              = $this->post();
		$cid              = wp_insert_comment(
			array(
				'comment_post_ID'  => $pid,
				'comment_content'  => 'Nice',
				'comment_author'   => 'Bob',
				'comment_approved' => 0,
			)
		);
		$this->comments[] = $cid;
		$l                = $this->ok( $this->req( 'GET', '/comments', array( 'status' => 'hold' ), $t ) );
		$this->assertContains( $cid, wp_list_pluck( $l['items'], 'id' ) );
		$a = $this->ok( $this->req( 'POST', '/comments/' . $cid . '/status', array( 'status' => 'approve' ), $t ) );
		$this->assertSame( 'approved', $a['status'] );
		$r                = $this->ok( $this->req( 'POST', '/comments/' . $cid . '/reply', array( 'content' => 'Thanks!' ), $t ) );
		$this->comments[] = $r['id'];
		$this->assertSame( $cid, $r['parent'] );
		$s = $this->ok( $this->req( 'POST', '/comments/' . $cid . '/status', array( 'status' => 'spam' ), $t ) );
		$this->assertSame( 'spam', $s['status'] );
		$tr = $this->ok( $this->req( 'POST', '/comments/' . $cid . '/status', array( 'status' => 'trash' ), $t ) );
		$this->assertSame( 'trash', $tr['status'] );
		$this->assertNotNull( get_comment( $cid ) );
		$this->assertSame( 400, $this->req( 'POST', '/comments/' . $cid . '/status', array( 'status' => 'delete' ), $t )->get_status() );
	}

	public function test_comments_need_capability() {
		$t = $this->token( 'contributor' );
		$this->assertSame( 403, $this->req( 'GET', '/comments', array(), $t )->get_status() );
	}

	public function test_flamingo_form_messages() {
		if ( ! post_type_exists( 'flamingo_inbound' ) ) {
			$this->markTestSkipped( 'Flamingo not active.' );
		}
		$id            = wp_insert_post(
			array(
				'post_type'    => 'flamingo_inbound',
				'post_status'  => 'publish',
				'post_title'   => 'Hello from test',
				'post_content' => 'Message body',
			)
		);
		$this->posts[] = $id;
		update_post_meta( $id, '_from_name', 'Jane' );
		update_post_meta( $id, '_from_email', 'jane@example.test' );
		update_post_meta( $id, '_fields', array( 'your-message' => 'Message body' ) );
		$t = $this->token( 'administrator' );
		$l = $this->ok( $this->req( 'GET', '/forms/messages', array(), $t ) );
		$this->assertContains( 'flamingo:' . $id, wp_list_pluck( $l['items'], 'id' ) );
		$g = $this->ok( $this->req( 'GET', '/forms/messages/flamingo:' . $id, array(), $t ) );
		$this->assertSame( 'flamingo:' . $id, $g['id'] );
		$this->ok( $this->req( 'POST', '/forms/messages/flamingo:' . $id . '/read', array(), $t ) );
		$this->assertSame( 404, $this->req( 'GET', '/forms/messages/flamingo:99999999', array(), $t )->get_status() );
		$this->assertSame( 403, $this->req( 'GET', '/forms/messages', array(), $this->token( 'contributor' ) )->get_status() );
	}

	public function test_post_order_is_stable_for_equal_dates() {
		$t    = $this->token();
		$when = '2026-01-01 10:00:00';
		$ids  = array();
		for ( $i = 0; $i < 5; $i++ ) {
			$id            = wp_insert_post(
				array(
					'post_title'    => 'Same time ' . $i,
					'post_status'   => 'publish',
					'post_content'  => 'x',
					'post_date'     => $when,
					'post_date_gmt' => $when,
				)
			);
			$this->posts[] = $id;
			$ids[]         = $id;
		}
		$got = array();
		foreach ( array( 1, 2, 3 ) as $page ) {
			$d = $this->ok(
				$this->req(
					'GET',
					'/posts',
					array(
						'search'   => 'Same time',
						'per_page' => 2,
						'page'     => $page,
					),
					$t
				)
			);
			foreach ( $d['items'] as $it ) {
				$got[] = (int) $it['id'];
			}
		}
		rsort( $ids );
		$this->assertSame( $ids, $got );
	}
}
