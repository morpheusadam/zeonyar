<?php
/**
 * Serves the bundled ZeonYar web app (PWA) same-origin at SITE/wpyar-app/.
 *
 * Static files only, straight from plugin/wpyar/pwa/ (built by dev/tools/build-pwa.sh); no theme, no WP template.
 *
 * @package ZeonYar
 */

defined( 'ABSPATH' ) || exit;

/**
 * Static PWA host.
 */
class WPyar_Pwa {

	const SLUG = 'wpyar-app';

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'template_redirect', array( __CLASS__, 'serve' ), 0 );
	}

	/**
	 * Public URL of the web app (with trailing slash).
	 *
	 * @return string
	 */
	public static function url() {
		return home_url( '/' . self::SLUG . '/' );
	}

	/**
	 * URL the iPhone camera QR opens: the web app plus a pairing code (the code is only a hint, it still expires).
	 *
	 * @param string $code Pairing code.
	 * @return string
	 */
	public static function pair_url( $code ) {
		return add_query_arg( 'pair', rawurlencode( (string) $code ), self::url() );
	}

	/**
	 * Directory holding the built web app.
	 *
	 * @return string
	 */
	public static function dir() {
		return (string) apply_filters( 'wpyar_pwa_dir', WPYAR_DIR . 'pwa/' );
	}

	/**
	 * Content security policy for the web app.
	 *
	 * @return string
	 */
	public static function csp() {
		return "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; manifest-src 'self'; worker-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
	}

	/**
	 * Map a request path (relative to /wpyar-app/) to a file and headers. Pure: no output.
	 *
	 * @param string $rel Relative path, already URL-decoded.
	 * @param string $dir Build directory.
	 * @return array{status:int,file:string,headers:array<string,string>}
	 */
	public static function resolve( $rel, $dir ) {
		$none = array(
			'status'  => 404,
			'file'    => '',
			'headers' => array(),
		);
		if ( '' === $rel || '/' === substr( $rel, -1 ) ) {
			$rel .= 'index.html';
		}
		if ( false !== strpos( $rel, "\0" ) || false !== strpos( $rel, '..' ) || false !== strpos( $rel, '\\' ) || ! preg_match( '#^[A-Za-z0-9._\-/@]+$#', $rel ) ) {
			return $none;
		}
		$root = realpath( $dir );
		if ( false === $root ) {
			return $none;
		}
		$file = realpath( $root . '/' . $rel );
		if ( false === $file || 0 !== strpos( $file, $root . DIRECTORY_SEPARATOR ) || ! is_file( $file ) ) {
			return $none;
		}
		$types = array(
			'html'        => 'text/html; charset=utf-8',
			'js'          => 'text/javascript; charset=utf-8',
			'css'         => 'text/css; charset=utf-8',
			'wasm'        => 'application/wasm',
			'json'        => 'application/json',
			'webmanifest' => 'application/manifest+json',
			'svg'         => 'image/svg+xml',
			'png'         => 'image/png',
			'jpg'         => 'image/jpeg',
			'ico'         => 'image/x-icon',
			'woff2'       => 'font/woff2',
			'txt'         => 'text/plain; charset=utf-8',
		);
		$ext   = strtolower( pathinfo( $file, PATHINFO_EXTENSION ) );
		if ( ! isset( $types[ $ext ] ) ) {
			return $none;
		}
		$base    = basename( $file );
		$nostore = in_array( $base, array( 'sw.js', 'index.html', 'manifest.webmanifest' ), true );
		return array(
			'status'  => 200,
			'file'    => $file,
			'headers' => array(
				'Content-Type'            => $types[ $ext ],
				'Content-Security-Policy' => self::csp(),
				'X-Content-Type-Options'  => 'nosniff',
				'Referrer-Policy'         => 'same-origin',
				'Cache-Control'           => $nostore ? 'no-store, max-age=0' : 'public, max-age=86400',
			),
		);
	}

	/**
	 * Request handler.
	 */
	public static function serve() {
		// phpcs:ignore WordPress.Security.ValidatedSanitizedInput -- parsed and validated below.
		$uri    = isset( $_SERVER['REQUEST_URI'] ) ? (string) wp_unslash( $_SERVER['REQUEST_URI'] ) : '';
		$method = isset( $_SERVER['REQUEST_METHOD'] ) ? strtoupper( (string) $_SERVER['REQUEST_METHOD'] ) : 'GET'; // phpcs:ignore WordPress.Security
		$path   = (string) wp_parse_url( $uri, PHP_URL_PATH );
		$base   = rtrim( (string) wp_parse_url( home_url( '/' ), PHP_URL_PATH ), '/' ) . '/' . self::SLUG;
		if ( $path !== $base && 0 !== strpos( $path, $base . '/' ) ) {
			return;
		}
		if ( 'GET' !== $method && 'HEAD' !== $method ) {
			return;
		}
		if ( $path === $base ) {
			$q = (string) wp_parse_url( $uri, PHP_URL_QUERY );
			wp_safe_redirect( $base . '/' . ( '' === $q ? '' : '?' . $q ), 301 );
			exit;
		}
		$r = self::resolve( rawurldecode( substr( $path, strlen( $base ) + 1 ) ), self::dir() );
		if ( 200 !== $r['status'] ) {
			return; // Not built or unknown file: let WordPress answer normally.
		}
		status_header( 200 );
		foreach ( $r['headers'] as $k => $v ) {
			header( $k . ': ' . $v );
		}
		header( 'Content-Length: ' . filesize( $r['file'] ) );
		if ( 'HEAD' !== $method ) {
			readfile( $r['file'] ); // phpcs:ignore WordPress.WP.AlternativeFunctions
		}
		exit;
	}
}
