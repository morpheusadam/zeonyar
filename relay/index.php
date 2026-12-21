<?php
/**
 * ZeonYar push relay. Holds the only FCM credential; plugins post signed events here.
 *
 * Env: WPYAR_RELAY_SECRETS = comma list of "site-secret" values (any matching secret accepts the request),
 *      FCM_SERVICE_ACCOUNT = path to a Google service-account JSON (absent => dry-run, logs to stdout).
 *      Shared hosting: both can come from a private config file outside the web root
 *      (WPYAR_RELAY_CONFIG, default ~/zeonyar-relay-private/config.php) returning
 *      array( 'secrets' => 'a,b', 'service_account' => '/abs/path.json' ).
 * Run: php -S 0.0.0.0:8080 index.php
 */

require __DIR__ . '/lib.php';

$cfg = getenv( 'WPYAR_RELAY_CONFIG' );
$cfg = $cfg ? $cfg : dirname( __DIR__, 4 ) . '/zeonyar-relay-private/config.php';
if ( is_readable( $cfg ) ) {
	$c = require $cfg;
	if ( is_array( $c ) ) {
		foreach ( array( 'WPYAR_RELAY_SECRETS' => 'secrets', 'FCM_SERVICE_ACCOUNT' => 'service_account' ) as $env => $key ) {
			if ( ! empty( $c[ $key ] ) && false === getenv( $env ) ) {
				putenv( $env . '=' . $c[ $key ] );
			}
		}
	}
}

$path = (string) parse_url( $_SERVER['REQUEST_URI'] ?? '/', PHP_URL_PATH );
// Served from a sub-folder (e.g. /zeoyar-relay/): drop the folder prefix.
$base = rtrim( str_replace( '\\', '/', dirname( $_SERVER['SCRIPT_NAME'] ?? '' ) ), '/' );
if ( '' !== $base && 0 === strpos( $path, $base . '/' ) ) {
	$path = substr( $path, strlen( $base ) );
}
header( 'Content-Type: application/json' );

if ( '/health' === $path ) {
	echo json_encode( array( 'ok' => true, 'fcm' => relay_fcm_configured() ? 'live' : 'dry-run' ) );
	return;
}

if ( '/v1/push' !== $path || 'POST' !== ( $_SERVER['REQUEST_METHOD'] ?? '' ) ) {
	http_response_code( 404 );
	echo json_encode( array( 'error' => 'not_found' ) );
	return;
}

if ( (int) ( $_SERVER['CONTENT_LENGTH'] ?? 0 ) > RELAY_MAX_BODY ) {
	http_response_code( 413 );
	echo json_encode( array( 'error' => 'too_large' ) );
	return;
}
$raw = file_get_contents( 'php://input', false, null, 0, RELAY_MAX_BODY + 1 );
if ( strlen( $raw ) > RELAY_MAX_BODY ) {
	http_response_code( 413 );
	echo json_encode( array( 'error' => 'too_large' ) );
	return;
}
$secrets = array_filter( array_map( 'trim', explode( ',', (string) getenv( 'WPYAR_RELAY_SECRETS' ) ) ) );
if ( ! relay_verify( $raw, $_SERVER['HTTP_X_WPYAR_SIGNATURE'] ?? '', $secrets ) ) {
	http_response_code( 401 );
	echo json_encode( array( 'error' => 'bad_signature' ) );
	return;
}

$data = json_decode( $raw, true );
if ( ! is_array( $data ) || empty( $data['event'] ) || empty( $data['devices'] ) || abs( time() - (int) ( $data['ts'] ?? 0 ) ) > 300 ) {
	http_response_code( 400 );
	echo json_encode( array( 'error' => 'bad_request' ) );
	return;
}

if ( count( (array) $data['devices'] ) > RELAY_MAX_DEVICES ) {
	http_response_code( 413 );
	echo json_encode( array( 'error' => 'too_many_devices' ) );
	return;
}
if ( ! empty( $data['nonce'] ) && ! relay_seen_first( (string) $data['nonce'] ) ) {
	http_response_code( 409 );
	echo json_encode( array( 'error' => 'replay' ) );
	return;
}

$sent = 0;
foreach ( $data['devices'] as $d ) {
	$msg = relay_message( $data['event'], $d, (string) ( $data['site'] ?? '' ) );
	if ( relay_deliver( $msg ) ) {
		++$sent;
	}
}
echo json_encode( array( 'sent' => $sent ) );
