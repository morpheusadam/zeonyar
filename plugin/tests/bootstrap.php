<?php
// Runs against the real dev WordPress (podman stack), not the WP core test suite.
$_SERVER['HTTP_HOST']      = 'localhost';
$_SERVER['REMOTE_ADDR']    = '127.0.0.1';
$_SERVER['REQUEST_METHOD'] = 'GET';
define( 'WP_USE_THEMES', false );
require '/var/www/html/wp-load.php';
require_once ABSPATH . 'wp-admin/includes/plugin.php';
if ( ! class_exists( 'WPyar_DB' ) ) {
	fwrite( STDERR, "wpyar is not loaded in this WordPress\n" );
	exit( 1 );
}
WPyar_DB::install();
require __DIR__ . '/WPyarTestCase.php';
