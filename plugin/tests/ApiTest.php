<?php
class ApiTest extends WPyarTestCase {

	public function test_api_yaml_lists_every_registered_route() {
		$yaml = file_get_contents( '/docs/api.yaml' );
		preg_match_all( '/^  "(\/[^"]*)":/m', $yaml, $m );
		$doc = $m[1];
		$reg = array();
		foreach ( array_keys( rest_get_server()->get_routes( 'wpyar/v1' ) ) as $r ) {
			$p = preg_replace( '/\(\?P<id>[^)]*\)\+?\)?/', '{id}', substr( $r, strlen( '/wpyar/v1' ) ) );
			if ( '' !== $p ) {
				$reg[] = $p;
			}
		}
		$reg = array_unique( $reg );
		sort( $reg );
		$doc = array_unique( $doc );
		sort( $doc );
		$this->assertSame( array(), array_values( array_diff( $reg, $doc ) ), 'routes missing in docs/api.yaml' );
		$this->assertSame( array(), array_values( array_diff( $doc, $reg ) ), 'api.yaml paths not registered' );
	}
}
