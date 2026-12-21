<?php
/**
 * Simple block model <-> Gutenberg markup.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Supports paragraph, heading, list, image, gallery. Anything else round-trips as raw `html`.
 */
class WPyar_Blocks {

	/**
	 * Serialise app blocks to post_content.
	 *
	 * @param array $blocks List of blocks.
	 * @return string
	 */
	public static function to_content( $blocks ) {
		$out = array();
		foreach ( (array) $blocks as $b ) {
			if ( ! is_array( $b ) || empty( $b['type'] ) ) {
				continue;
			}
			$s = self::one( $b );
			if ( '' !== $s ) {
				$out[] = $s;
			}
		}
		return implode( "\n\n", $out );
	}

	/**
	 * Serialise one block.
	 *
	 * @param array $b Block.
	 * @return string
	 */
	private static function one( $b ) {
		switch ( $b['type'] ) {
			case 'paragraph':
				$t = wp_kses_post( (string) ( $b['text'] ?? '' ) );
				return '' === trim( $t ) ? '' : "<!-- wp:paragraph -->\n<p>{$t}</p>\n<!-- /wp:paragraph -->";
			case 'heading':
				$lvl = min( 4, max( 2, (int) ( $b['level'] ?? 2 ) ) );
				$t   = wp_kses_post( (string) ( $b['text'] ?? '' ) );
				$at  = 2 === $lvl ? '' : ' ' . wp_json_encode( array( 'level' => $lvl ) );
				return "<!-- wp:heading{$at} -->\n<h{$lvl} class=\"wp-block-heading\">{$t}</h{$lvl}>\n<!-- /wp:heading -->";
			case 'list':
				$ord   = ! empty( $b['ordered'] );
				$tag   = $ord ? 'ol' : 'ul';
				$items = '';
				foreach ( (array) ( $b['items'] ?? array() ) as $it ) {
					$items .= "<!-- wp:list-item -->\n<li>" . wp_kses_post( (string) $it ) . "</li>\n<!-- /wp:list-item -->";
				}
				$at = $ord ? ' ' . wp_json_encode( array( 'ordered' => true ) ) : '';
				return "<!-- wp:list{$at} -->\n<{$tag} class=\"wp-block-list\">{$items}</{$tag}>\n<!-- /wp:list -->";
			case 'image':
				return self::image( (int) ( $b['id'] ?? 0 ), (string) ( $b['caption'] ?? '' ) );
			case 'gallery':
				$inner = '';
				foreach ( (array) ( $b['ids'] ?? array() ) as $id ) {
					$inner .= self::image( (int) $id, '' ) . "\n";
				}
				return "<!-- wp:gallery {\"linkTo\":\"none\"} -->\n<figure class=\"wp-block-gallery has-nested-images columns-default is-cropped\">\n{$inner}</figure>\n<!-- /wp:gallery -->";
			case 'html':
				return current_user_can( 'unfiltered_html' ) ? (string) ( $b['html'] ?? '' ) : wp_kses_post( (string) ( $b['html'] ?? '' ) );
		}
		return '';
	}

	/**
	 * Image block markup.
	 *
	 * @param int    $id      Attachment id.
	 * @param string $caption Caption.
	 * @return string
	 */
	private static function image( $id, $caption ) {
		$url = $id ? wp_get_attachment_image_url( $id, 'large' ) : '';
		if ( ! $url ) {
			return '';
		}
		$alt = esc_attr( (string) get_post_meta( $id, '_wp_attachment_image_alt', true ) );
		$cap = '' === $caption ? '' : '<figcaption class="wp-element-caption">' . wp_kses_post( $caption ) . '</figcaption>';
		$at  = wp_json_encode(
			array(
				'id'              => $id,
				'sizeSlug'        => 'large',
				'linkDestination' => 'none',
			)
		);
		return "<!-- wp:image {$at} -->\n<figure class=\"wp-block-image size-large\"><img src=\"" . esc_url( $url ) . "\" alt=\"{$alt}\" class=\"wp-image-{$id}\"/>{$cap}</figure>\n<!-- /wp:image -->";
	}

	/**
	 * Parse post_content into app blocks.
	 *
	 * @param string $content post_content.
	 * @return array
	 */
	public static function from_content( $content ) {
		$out = array();
		foreach ( parse_blocks( (string) $content ) as $blk ) {
			$b = self::parse_one( $blk );
			if ( $b ) {
				$out[] = $b;
			}
		}
		return $out;
	}

	/**
	 * Map one parsed block.
	 *
	 * @param array $blk Parsed block.
	 * @return array|null
	 */
	private static function parse_one( $blk ) {
		$name = $blk['blockName'];
		$html = $blk['innerHTML'];
		if ( null === $name ) {
			return '' === trim( $html ) ? null : array(
				'type' => 'paragraph',
				'text' => trim( $html ),
			);
		}
		switch ( $name ) {
			case 'core/paragraph':
				return array(
					'type' => 'paragraph',
					'text' => trim( preg_replace( '#^<p[^>]*>|</p>$#i', '', trim( $html ) ) ),
				);
			case 'core/heading':
				return array(
					'type'  => 'heading',
					'level' => (int) ( $blk['attrs']['level'] ?? 2 ),
					'text'  => trim( preg_replace( '#^<h\d[^>]*>|</h\d>$#i', '', trim( $html ) ) ),
				);
			case 'core/list':
				$items = array();
				foreach ( $blk['innerBlocks'] as $li ) {
					$items[] = trim( preg_replace( '#^<li[^>]*>|</li>$#i', '', trim( $li['innerHTML'] ) ) );
				}
				return array(
					'type'    => 'list',
					'ordered' => ! empty( $blk['attrs']['ordered'] ),
					'items'   => $items,
				);
			case 'core/image':
				return array(
					'type'    => 'image',
					'id'      => (int) ( $blk['attrs']['id'] ?? 0 ),
					'url'     => preg_match( '/src="([^"]+)"/', $html, $m ) ? $m[1] : '',
					'caption' => preg_match( '#<figcaption[^>]*>(.*?)</figcaption>#s', $html, $c ) ? $c[1] : '',
				);
			case 'core/gallery':
				$ids = array();
				foreach ( $blk['innerBlocks'] as $im ) {
					$ids[] = (int) ( $im['attrs']['id'] ?? 0 );
				}
				return array(
					'type' => 'gallery',
					'ids'  => array_values( array_filter( $ids ) ),
				);
		}
		// Raw markup (block comment + attrs + inner content) so dynamic blocks survive a save unchanged.
		return array(
			'type' => 'html',
			'name' => (string) $name,
			'html' => serialize_block( $blk ),
		);
	}
}
