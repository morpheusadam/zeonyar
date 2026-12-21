<?php
/**
 * Relay helpers (pure functions, unit-testable without network).
 */

/** Constant-time check of the HMAC-SHA256 signature against any configured secret. */
function relay_verify( $body, $sig, array $secrets ) {
	if ( '' === $sig ) {
		return false;
	}
	foreach ( $secrets as $s ) {
		if ( hash_equals( hash_hmac( 'sha256', $body, $s ), $sig ) ) {
			return true;
		}
	}
	return false;
}

const RELAY_MAX_BODY    = 65536;
const RELAY_MAX_DEVICES = 100;

/** Replay guard: true the first time a nonce is seen within the window, false on repeat. */
function relay_seen_first( $nonce, $dir = null, $ttl = 600 ) {
	$dir = $dir ? $dir : sys_get_temp_dir() . '/wpyar-relay-seen';
	if ( ! is_dir( $dir ) ) {
		@mkdir( $dir, 0700, true );
	}
	$now = time();
	foreach ( (array) glob( $dir . '/*' ) as $f ) {
		if ( is_file( $f ) && filemtime( $f ) < $now - $ttl ) {
			@unlink( $f );
		}
	}
	$f = $dir . '/' . hash( 'sha256', (string) $nonce );
	$h = @fopen( $f, 'x' );
	if ( ! $h ) {
		return false;
	}
	fclose( $h );
	return true;
}

/**
 * Build an FCM HTTP v1 message with a deep-link target the app opens.
 * Android gets a data-only high-priority message: the app wakes, fetches /events and posts the
 * notification itself (no duplicate system notification). iOS keeps a visible notification block.
 */
function relay_message( array $event, array $device, $site ) {
	$title = (string) ( $event['title'] ?? '' );
	$body  = (string) ( $event['body'] ?? '' );
	$msg   = array(
		'message' => array(
			'token'   => (string) ( $device['token'] ?? '' ),
			'data'    => array(
				'type'      => (string) ( $event['type'] ?? '' ),
				'object_id' => (string) ( $event['object_id'] ?? 0 ),
				'event_id'  => (string) ( $event['id'] ?? 0 ),
				'site'      => $site,
				'title'     => $title,
				'body'      => $body,
				'link'      => 'wpyar://' . ( $event['type'] ?? '' ) . '/' . (int) ( $event['object_id'] ?? 0 ),
			),
			'android' => array( 'priority' => 'HIGH' ),
			'apns'    => array( 'headers' => array( 'apns-priority' => '10' ) ),
		),
	);
	if ( 'android' !== strtolower( (string) ( $device['platform'] ?? 'android' ) ) ) {
		$msg['message']['notification'] = array( 'title' => $title, 'body' => $body );
	}
	return $msg;
}

function relay_fcm_configured() {
	$f = getenv( 'FCM_SERVICE_ACCOUNT' );
	return $f && is_readable( $f );
}

/** Deliver one message. Dry-run (log only) without a service account. */
function relay_deliver( array $msg ) {
	if ( ! relay_fcm_configured() ) {
		error_log( 'DRY-RUN push ' . json_encode( $msg['message']['data'] ) );
		return true;
	}
	$sa    = json_decode( file_get_contents( getenv( 'FCM_SERVICE_ACCOUNT' ) ), true );
	$token = relay_cached_token( $sa );
	if ( ! $token ) {
		return false;
	}
	$ch = curl_init( 'https://fcm.googleapis.com/v1/projects/' . $sa['project_id'] . '/messages:send' );
	curl_setopt_array(
		$ch,
		array(
			CURLOPT_POST           => true,
			CURLOPT_RETURNTRANSFER => true,
			CURLOPT_TIMEOUT        => 10,
			CURLOPT_HTTPHEADER     => array( 'Authorization: Bearer ' . $token, 'Content-Type: application/json' ),
			CURLOPT_POSTFIELDS     => json_encode( $msg ),
		)
	);
	curl_exec( $ch );
	$code = curl_getinfo( $ch, CURLINFO_HTTP_CODE );
	curl_close( $ch );
	return 200 === $code;
}

/** Cached OAuth token (reused until 5 minutes before expiry). */
function relay_cached_token( array $sa, $file = null ) {
	$file = $file ? $file : sys_get_temp_dir() . '/wpyar-relay-token-' . md5( (string) ( $sa['client_email'] ?? '' ) );
	if ( is_readable( $file ) ) {
		$c = json_decode( (string) file_get_contents( $file ), true );
		if ( is_array( $c ) && ! empty( $c['t'] ) && (int) ( $c['exp'] ?? 0 ) > time() + 300 ) {
			return $c['t'];
		}
	}
	$t = relay_access_token( $sa );
	if ( $t ) {
		$old = umask( 0077 );
		file_put_contents( $file, json_encode( array( 't' => $t, 'exp' => time() + 3000 ) ), LOCK_EX );
		umask( $old );
	}
	return $t;
}

/** OAuth2 access token from a service account (JWT bearer). */
function relay_access_token( array $sa ) {
	$b64 = static function ( $s ) {
		return rtrim( strtr( base64_encode( $s ), '+/', '-_' ), '=' );
	};
	$now = time();
	$jwt = $b64( json_encode( array( 'alg' => 'RS256', 'typ' => 'JWT' ) ) ) . '.' . $b64(
		json_encode(
			array(
				'iss'   => $sa['client_email'],
				'scope' => 'https://www.googleapis.com/auth/firebase.messaging',
				'aud'   => 'https://oauth2.googleapis.com/token',
				'iat'   => $now,
				'exp'   => $now + 3000,
			)
		)
	);
	openssl_sign( $jwt, $signature, $sa['private_key'], 'sha256WithRSAEncryption' );
	$jwt .= '.' . $b64( $signature );
	$ch   = curl_init( 'https://oauth2.googleapis.com/token' );
	curl_setopt_array(
		$ch,
		array(
			CURLOPT_POST           => true,
			CURLOPT_RETURNTRANSFER => true,
			CURLOPT_TIMEOUT        => 10,
			CURLOPT_POSTFIELDS     => http_build_query( array( 'grant_type' => 'urn:ietf:params:oauth:grant-type:jwt-bearer', 'assertion' => $jwt ) ),
		)
	);
	$res = json_decode( (string) curl_exec( $ch ), true );
	curl_close( $ch );
	return $res['access_token'] ?? '';
}
