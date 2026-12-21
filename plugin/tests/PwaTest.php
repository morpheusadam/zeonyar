<?php
class PwaTest extends WPyarTestCase {

	private $dir = '';

	protected function setUp(): void {
		parent::setUp();
		$this->dir = sys_get_temp_dir() . '/wpyar-pwa-' . wp_generate_password( 8, false );
		mkdir( $this->dir . '/sub', 0777, true );
		file_put_contents( $this->dir . '/index.html', '<!doctype html>' );
		file_put_contents( $this->dir . '/sw.js', '//sw' );
		file_put_contents( $this->dir . '/app_bg.wasm', "\0asm" );
		file_put_contents( $this->dir . '/manifest.webmanifest', '{}' );
		file_put_contents( $this->dir . '/hashed-abc.js', '//x' );
		file_put_contents( $this->dir . '/secret.php', '<?php echo 1;' );
		file_put_contents( $this->dir . '/sub/a.css', 'a{}' );
	}

	protected function tearDown(): void {
		foreach ( array( 'index.html', 'sw.js', 'app_bg.wasm', 'manifest.webmanifest', 'hashed-abc.js', 'secret.php', 'sub/a.css' ) as $f ) {
			@unlink( $this->dir . '/' . $f ); // phpcs:ignore WordPress.PHP.NoSilencedErrors
		}
		@rmdir( $this->dir . '/sub' ); // phpcs:ignore WordPress.PHP.NoSilencedErrors
		@rmdir( $this->dir ); // phpcs:ignore WordPress.PHP.NoSilencedErrors
		parent::tearDown();
	}

	public function test_empty_path_serves_index_without_cache() {
		$r = WPyar_Pwa::resolve( '', $this->dir );
		$this->assertSame( 200, $r['status'] );
		$this->assertSame( 'text/html; charset=utf-8', $r['headers']['Content-Type'] );
		$this->assertStringContainsString( 'no-store', $r['headers']['Cache-Control'] );
	}

	public function test_wasm_mime_and_csp() {
		$r = WPyar_Pwa::resolve( 'app_bg.wasm', $this->dir );
		$this->assertSame( 'application/wasm', $r['headers']['Content-Type'] );
		$csp = $r['headers']['Content-Security-Policy'];
		$this->assertStringContainsString( "script-src 'self' 'wasm-unsafe-eval'", $csp );
		$this->assertStringContainsString( "connect-src 'self'", $csp );
		$this->assertSame( 'nosniff', $r['headers']['X-Content-Type-Options'] );
		$this->assertStringContainsString( 'max-age=86400', $r['headers']['Cache-Control'] );
	}

	public function test_sw_and_manifest_are_never_cached() {
		foreach ( array( 'sw.js', 'manifest.webmanifest' ) as $f ) {
			$r = WPyar_Pwa::resolve( $f, $this->dir );
			$this->assertSame( 200, $r['status'] );
			$this->assertStringContainsString( 'no-store', $r['headers']['Cache-Control'] );
		}
		$this->assertSame( 'application/manifest+json', WPyar_Pwa::resolve( 'manifest.webmanifest', $this->dir )['headers']['Content-Type'] );
		$this->assertSame( 'text/javascript; charset=utf-8', WPyar_Pwa::resolve( 'sw.js', $this->dir )['headers']['Content-Type'] );
	}

	public function test_traversal_unknown_types_and_missing_files_are_404() {
		foreach ( array( '../wpyar.php', 'sub/../../x', 'secret.php', 'nope.js', "a\0.js", 'a\\b.js', 'sub/' ) as $bad ) {
			$this->assertSame( 404, WPyar_Pwa::resolve( $bad, $this->dir )['status'], $bad );
		}
		$this->assertSame( 404, WPyar_Pwa::resolve( 'index.html', $this->dir . '/missing' )['status'] );
	}

	public function test_nested_file_is_served() {
		$this->assertSame( 'text/css; charset=utf-8', WPyar_Pwa::resolve( 'sub/a.css', $this->dir )['headers']['Content-Type'] );
	}

	public function test_urls() {
		$this->assertStringEndsWith( '/wpyar-app/', WPyar_Pwa::url() );
		$u = WPyar_Pwa::pair_url( 'AB12cd34' );
		$this->assertStringStartsWith( WPyar_Pwa::url(), $u );
		$this->assertStringContainsString( 'pair=AB12cd34', $u );
	}

	public function test_dir_filter() {
		add_filter( 'wpyar_pwa_dir', array( $this, 'dir_cb' ) );
		$this->assertSame( $this->dir, WPyar_Pwa::dir() );
		remove_filter( 'wpyar_pwa_dir', array( $this, 'dir_cb' ) );
	}

	public function dir_cb() {
		return $this->dir;
	}

	public function test_admin_shows_web_app_link_and_iphone_qr() {
		$uid = $this->user( 'administrator' );
		wp_set_current_user( $uid );
		$c = WPyar_Auth::create_code( $uid );
		set_transient( 'wpyar_show_' . $uid, $c, 600 );
		ob_start();
		WPyar_Admin::page();
		$html = ob_get_clean();
		$this->assertStringContainsString( 'Web app (iPhone):', $html );
		$this->assertStringContainsString( esc_url( WPyar_Pwa::url() ), $html );
		$this->assertStringContainsString( 'id="wpyar-qr-ios"', $html );
		$this->assertStringContainsString( 'pair=' . $c['code'], $html );
		// The Android JSON QR stays.
		$this->assertStringContainsString( 'id="wpyar-qr"', $html );
	}

	public function test_admin_without_live_code_has_no_pair_url() {
		$uid = $this->user( 'administrator' );
		wp_set_current_user( $uid );
		delete_transient( 'wpyar_show_' . $uid );
		ob_start();
		WPyar_Admin::page();
		$html = ob_get_clean();
		$this->assertStringNotContainsString( 'data-url=', $html );
		$this->assertStringContainsString( 'Web app (iPhone):', $html );
	}
}
