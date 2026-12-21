<?php
use PHPUnit\Framework\TestCase;

abstract class WPyarTestCase extends TestCase {

	protected $users    = array();
	protected $posts    = array();
	protected $orders   = array();
	protected $comments = array();

	protected function tearDown(): void {
		global $wpdb;
		foreach ( $this->posts as $id ) {
			wp_delete_post( $id, true );
		}
		foreach ( $this->comments as $id ) {
			wp_delete_comment( $id, true );
		}
		foreach ( $this->orders as $id ) {
			$o = wc_get_order( $id );
			if ( $o ) {
				$o->delete( true );
			}
		}
		require_once ABSPATH . 'wp-admin/includes/user.php';
		foreach ( $this->users as $id ) {
			$wpdb->delete( WPyar_DB::table( 'devices' ), array( 'user_id' => $id ) );
			wp_delete_user( $id );
		}
		$wpdb->query( "DELETE FROM {$wpdb->options} WHERE option_name LIKE '\_transient\_wpyar\_%' OR option_name LIKE '\_transient\_timeout\_wpyar\_%'" );
		wp_cache_flush();
		wp_set_current_user( 0 );
		WPyar_Auth::reset();
	}

	protected function user( $role = 'editor' ) {
		$name = 'wpyt_' . wp_generate_password( 8, false );
		$id   = wp_insert_user(
			array(
				'user_login' => $name,
				'user_pass'  => wp_generate_password(),
				'user_email' => $name . '@example.test',
				'role'       => $role,
			)
		);
		$this->assertIsInt( $id );
		$this->users[] = $id;
		return $id;
	}

	/** Pair a fresh device for a user; returns token. */
	protected function pair( $uid, $name = 'Test phone' ) {
		$c = WPyar_Auth::create_code( $uid );
		$r = WPyar_Auth::exchange( $c['code'], $name, 'android' );
		$this->assertIsArray( $r );
		return $r;
	}

	protected function token( $role = 'editor' ) {
		return $this->pair( $this->user( $role ) )['token'];
	}

	protected function req( $method, $route, $params = array(), $token = null, $files = null ) {
		WPyar_Auth::reset();
		wp_set_current_user( 0 );
		$r = new WP_REST_Request( $method, '/' . WPYAR_NS . $route );
		if ( $token ) {
			$r->set_header( 'Authorization', 'Bearer ' . $token );
		}
		if ( 'GET' === $method ) {
			$r->set_query_params( $params );
		} else {
			$r->set_header( 'content-type', 'application/json' );
			$r->set_body( wp_json_encode( $params ) );
		}
		if ( $files ) {
			$r->set_file_params( $files );
		}
		return rest_do_request( $r );
	}

	protected function ok( $res ) {
		$this->assertSame( 200, $res->get_status(), wp_json_encode( $res->get_data() ) );
		return $res->get_data();
	}

	protected function post( $title = 'T', $status = 'publish' ) {
		$id            = wp_insert_post(
			array(
				'post_title'   => $title,
				'post_status'  => $status,
				'post_content' => 'x',
			)
		);
		$this->posts[] = $id;
		return $id;
	}
}
