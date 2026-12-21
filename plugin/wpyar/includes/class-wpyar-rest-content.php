<?php
/**
 * REST: dashboard, posts, pages, terms, media, comments, form messages.
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Content routes. Nothing here deletes permanently.
 */
class WPyar_Rest_Content {

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
	}

	/**
	 * Register a route.
	 *
	 * @param string      $path Path.
	 * @param string      $methods Methods.
	 * @param string      $cb Callback method.
	 * @param string|null $cap Capability.
	 */
	private static function route( $path, $methods, $cb, $cap ) {
		register_rest_route(
			WPYAR_NS,
			$path,
			array(
				'methods'             => $methods,
				'callback'            => array( __CLASS__, $cb ),
				'permission_callback' => WPyar_Auth::guard( $cap ),
			)
		);
	}

	/**
	 * Routes.
	 */
	public static function routes() {
		self::route( '/dashboard', 'GET', 'dashboard', 'edit_posts' );
		self::route( '/posts', 'GET', 'posts_list', 'edit_posts' );
		self::route( '/posts', 'POST', 'post_save', 'edit_posts' );
		self::route( '/posts/(?P<id>\d+)', 'GET', 'post_get', 'edit_posts' );
		self::route( '/posts/(?P<id>\d+)', 'PUT,PATCH', 'post_save', 'edit_posts' );
		self::route( '/posts/(?P<id>\d+)', 'DELETE', 'post_trash', 'edit_posts' );
		self::route( '/posts/(?P<id>\d+)/restore', 'POST', 'post_restore', 'edit_posts' );
		self::route( '/pages', 'GET', 'pages_list', 'edit_pages' );
		self::route( '/pages/(?P<id>\d+)', 'GET', 'page_get', 'edit_pages' );
		self::route( '/categories', 'GET', 'terms_list', 'edit_posts' );
		self::route( '/categories', 'POST', 'term_create', 'manage_categories' );
		self::route( '/tags', 'GET', 'terms_list', 'edit_posts' );
		self::route( '/tags', 'POST', 'term_create', 'edit_posts' );
		self::route( '/media', 'GET', 'media_list', 'upload_files' );
		self::route( '/media', 'POST', 'media_upload', 'upload_files' );
		self::route( '/comments', 'GET', 'comments_list', 'moderate_comments' );
		self::route( '/comments/(?P<id>\d+)/status', 'POST', 'comment_status', 'moderate_comments' );
		self::route( '/comments/(?P<id>\d+)/reply', 'POST', 'comment_reply', 'moderate_comments' );
		self::route( '/forms/messages', 'GET', 'forms_list', 'edit_others_posts' );
		self::route( '/forms/messages/(?P<id>[a-z]+:\d+)', 'GET', 'forms_get', 'edit_others_posts' );
		self::route( '/forms/messages/(?P<id>[a-z]+:\d+)/read', 'POST', 'forms_read', 'edit_others_posts' );
	}

	/**
	 * Error helper.
	 *
	 * @param string $code   Code.
	 * @param string $msg    Message.
	 * @param int    $status HTTP status.
	 * @return WP_Error
	 */
	public static function err( $code, $msg, $status = 400 ) {
		return new WP_Error( 'wpyar_' . $code, $msg, array( 'status' => $status ) );
	}

	/**
	 * Current device id (0 outside token auth).
	 *
	 * @return int
	 */
	public static function dev() {
		$d = WPyar_Auth::current_device();
		return $d ? (int) $d['id'] : 0;
	}

	/**
	 * Pagination args.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array{0:int,1:int}
	 */
	public static function paging( $r ) {
		return array( max( 1, (int) $r['page'] ), min( 100, max( 1, (int) ( $r['per_page'] ? $r['per_page'] : 20 ) ) ) );
	}

	/**
	 * Dashboard summary.
	 *
	 * @return array
	 */
	public static function dashboard() {
		$counts = wp_count_posts( 'post' );
		$cc     = wp_count_comments();
		$out    = array(
			'posts'             => array(
				'published' => (int) $counts->publish,
				'drafts'    => (int) $counts->draft,
				'scheduled' => (int) $counts->future,
			),
			'pending_comments'  => (int) $cc->moderated,
			'new_form_messages' => WPyar_Forms::unread_count(),
			'woocommerce'       => null,
		);
		if ( class_exists( 'WooCommerce' ) && current_user_can( 'edit_shop_orders' ) ) { // phpcs:ignore WordPress.WP.Capabilities.Unknown
			$out['woocommerce'] = WPyar_Rest_Woo::summary();
		}
		return $out;
	}

	/**
	 * Post to list item.
	 *
	 * @param WP_Post $p Post.
	 * @return array
	 */
	public static function post_item( $p ) {
		return array(
			'id'            => $p->ID,
			'title'         => get_the_title( $p ),
			'status'        => $p->post_status,
			'date'          => get_gmt_from_date( $p->post_date ),
			'modified'      => get_gmt_from_date( $p->post_modified ),
			'excerpt'       => wp_trim_words( wp_strip_all_tags( $p->post_content ), 30 ),
			'thumbnail'     => (string) get_the_post_thumbnail_url( $p, 'medium' ),
			'author'        => get_the_author_meta( 'display_name', $p->post_author ),
			'link'          => get_permalink( $p ),
			'comment_count' => (int) $p->comment_count,
			'can_edit'      => current_user_can( 'edit_post', $p->ID ),
		);
	}

	/**
	 * List posts.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function posts_list( $r ) {
		list( $page, $per ) = self::paging( $r );
		$status             = (string) ( $r['status'] ? $r['status'] : 'any' );
		if ( ! in_array( $status, array( 'any', 'publish', 'draft', 'pending', 'future', 'private', 'trash' ), true ) ) {
			$status = 'any';
		}
		$args = array(
			'post_type'      => 'post',
			'post_status'    => $status,
			'posts_per_page' => $per,
			'paged'          => $page,
			's'              => (string) $r['search'],
			// Date, then ID: equal timestamps must not swap places between loads.
			'orderby'        => array(
				'date' => 'DESC',
				'ID'   => 'DESC',
			),
		);
		if ( $r['category'] ) {
			$args['cat'] = (int) $r['category'];
		}
		if ( ! current_user_can( 'edit_others_posts' ) ) {
			$args['author'] = get_current_user_id();
		}
		$q = new WP_Query( $args );
		return array(
			'items' => array_map( array( __CLASS__, 'post_item' ), $q->posts ),
			'total' => (int) $q->found_posts,
			'pages' => (int) $q->max_num_pages,
		);
	}

	/**
	 * Full post.
	 *
	 * @param WP_Post $p Post.
	 * @return array
	 */
	public static function post_full( $p ) {
		$item                   = self::post_item( $p );
		$item['blocks']         = WPyar_Blocks::from_content( $p->post_content );
		$item['excerpt_manual'] = $p->post_excerpt;
		$item['categories']     = wp_get_post_categories( $p->ID );
		$item['tags']           = wp_get_post_tags( $p->ID, array( 'fields' => 'names' ) );
		$item['featured_media'] = (int) get_post_thumbnail_id( $p );
		$item['scheduled_for']  = 'future' === $p->post_status ? get_gmt_from_date( $p->post_date ) : null;
		return $item;
	}

	/**
	 * Get one editable post.
	 *
	 * @param int $id Id.
	 * @return WP_Post|WP_Error
	 */
	private static function find_post( $id ) {
		$p = get_post( (int) $id );
		if ( ! $p || 'post' !== $p->post_type ) {
			return self::err( 'not_found', __( 'Post not found.', 'wpyar' ), 404 );
		}
		if ( ! current_user_can( 'edit_post', $p->ID ) ) {
			return self::err( 'forbidden', __( 'You cannot edit this post.', 'wpyar' ), 403 );
		}
		return $p;
	}

	/**
	 * Get a post.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function post_get( $r ) {
		$p = self::find_post( $r['id'] );
		return is_wp_error( $p ) ? $p : self::post_full( $p );
	}

	/**
	 * Create or update a post.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function post_save( $r ) {
		$body = (array) $r->get_json_params();
		$new  = empty( $r['id'] );
		$arg  = array( 'post_type' => 'post' );
		if ( ! $new ) {
			$p = self::find_post( $r['id'] );
			if ( is_wp_error( $p ) ) {
				return $p;
			}
			$arg['ID'] = $p->ID;
			if ( 'trash' === $p->post_status ) {
				return self::err( 'in_trash', __( 'Restore the post first.', 'wpyar' ), 409 );
			}
		}
		if ( isset( $body['title'] ) ) {
			$arg['post_title'] = sanitize_text_field( (string) $body['title'] );
		}
		if ( isset( $body['blocks'] ) && is_array( $body['blocks'] ) ) {
			$arg['post_content'] = WPyar_Blocks::to_content( $body['blocks'] );
		}
		if ( isset( $body['excerpt'] ) ) {
			$arg['post_excerpt'] = sanitize_textarea_field( (string) $body['excerpt'] );
		}
		if ( $new && ! isset( $body['status'] ) ) {
			$body['status'] = 'draft';
		}
		if ( isset( $body['status'] ) ) {
			$st = (string) $body['status'];
			if ( ! in_array( $st, array( 'draft', 'pending', 'publish', 'future', 'private' ), true ) ) {
				return self::err( 'bad_status', __( 'Unknown status.', 'wpyar' ) );
			}
			if ( in_array( $st, array( 'publish', 'future', 'private' ), true ) && ! current_user_can( 'publish_posts' ) ) {
				$st = 'pending';
			}
			$arg['post_status'] = $st;
		}
		if ( ! empty( $body['date'] ) ) {
			$ts = strtotime( (string) $body['date'] );
			if ( ! $ts ) {
				return self::err( 'bad_date', __( 'Bad date.', 'wpyar' ) );
			}
			$arg['post_date_gmt'] = gmdate( 'Y-m-d H:i:s', $ts );
			$arg['post_date']     = get_date_from_gmt( $arg['post_date_gmt'] );
			if ( $ts > time() && ( ! isset( $arg['post_status'] ) || 'publish' === $arg['post_status'] ) ) {
				$arg['post_status'] = 'future';
			} elseif ( $ts <= time() && isset( $arg['post_status'] ) && 'future' === $arg['post_status'] ) {
				$arg['post_status'] = 'publish';
			}
		}
		if ( isset( $arg['post_status'] ) && in_array( $arg['post_status'], array( 'publish', 'future', 'private' ), true ) && ! current_user_can( 'publish_posts' ) ) {
			$arg['post_status'] = 'pending';
		}
		$id = $new ? wp_insert_post( wp_slash( $arg ), true ) : wp_update_post( wp_slash( $arg ), true );
		if ( is_wp_error( $id ) ) {
			return $id;
		}
		if ( isset( $body['categories'] ) && is_array( $body['categories'] ) ) {
			wp_set_post_categories( $id, array_map( 'intval', $body['categories'] ) );
		}
		if ( isset( $body['tags'] ) && is_array( $body['tags'] ) ) {
			wp_set_post_tags( $id, array_map( 'sanitize_text_field', $body['tags'] ) );
		}
		if ( array_key_exists( 'featured_media', $body ) ) {
			$m = (int) $body['featured_media'];
			if ( $m && 'attachment' === get_post_type( $m ) && current_user_can( 'edit_post', $m ) ) {
				set_post_thumbnail( $id, $m );
			} elseif ( ! $m ) {
				delete_post_thumbnail( $id );
			}
		}
		WPyar_Audit::log( $new ? 'post_created' : 'post_updated', 'Post ' . $id, get_current_user_id(), self::dev() );
		return self::post_full( get_post( $id ) );
	}

	/**
	 * Move to trash (never permanent).
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function post_trash( $r ) {
		$p = self::find_post( $r['id'] );
		if ( is_wp_error( $p ) ) {
			return $p;
		}
		if ( ! current_user_can( 'delete_post', $p->ID ) ) {
			return self::err( 'forbidden', __( 'You cannot delete this post.', 'wpyar' ), 403 );
		}
		if ( 'trash' === $p->post_status ) {
			return self::err( 'in_trash', __( 'Already in the trash. Permanent delete is not available in the app.', 'wpyar' ), 409 );
		}
		wp_trash_post( $p->ID );
		WPyar_Audit::log( 'post_trashed', 'Post ' . $p->ID, get_current_user_id(), self::dev() );
		return array(
			'id'     => $p->ID,
			'status' => 'trash',
		);
	}

	/**
	 * Restore from trash.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function post_restore( $r ) {
		$p = self::find_post( $r['id'] );
		if ( is_wp_error( $p ) ) {
			return $p;
		}
		if ( 'trash' !== $p->post_status ) {
			return self::err( 'not_trashed', __( 'The post is not in the trash.', 'wpyar' ), 409 );
		}
		wp_untrash_post( $p->ID );
		return self::post_full( get_post( $p->ID ) );
	}

	/**
	 * Pages, read only.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function pages_list( $r ) {
		list( $page, $per ) = self::paging( $r );
		$q                  = new WP_Query(
			array(
				'post_type'      => 'page',
				'post_status'    => array( 'publish', 'draft', 'pending', 'private', 'future' ),
				'posts_per_page' => $per,
				'paged'          => $page,
				's'              => (string) $r['search'],
				'orderby'        => 'menu_order title',
				'order'          => 'ASC',
			)
		);
		return array(
			'items' => array_map(
				static function ( $p ) {
					return array(
						'id'     => $p->ID,
						'title'  => get_the_title( $p ),
						'status' => $p->post_status,
						'link'   => get_permalink( $p ),
					);
				},
				$q->posts
			),
			'total' => (int) $q->found_posts,
		);
	}

	/**
	 * One page, read only.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function page_get( $r ) {
		$p = get_post( (int) $r['id'] );
		if ( ! $p || 'page' !== $p->post_type || ! current_user_can( 'read_post', $p->ID ) ) {
			return self::err( 'not_found', __( 'Page not found.', 'wpyar' ), 404 );
		}
		return array(
			'id'           => $p->ID,
			'title'        => get_the_title( $p ),
			'status'       => $p->post_status,
			'link'         => get_permalink( $p ),
			'blocks'       => WPyar_Blocks::from_content( $p->post_content ),
			'content_html' => apply_filters( 'the_content', $p->post_content ),
		);
	}

	/**
	 * Categories or tags.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function terms_list( $r ) {
		$tax   = false !== strpos( $r->get_route(), '/tags' ) ? 'post_tag' : 'category';
		$terms = get_terms(
			array(
				'taxonomy'   => $tax,
				'hide_empty' => false,
				'number'     => 200,
				'search'     => (string) $r['search'],
			)
		);
		return array(
			'items' => array_map(
				static function ( $t ) {
					return array(
						'id'     => $t->term_id,
						'name'   => $t->name,
						'slug'   => $t->slug,
						'parent' => (int) $t->parent,
						'count'  => (int) $t->count,
					);
				},
				is_wp_error( $terms ) ? array() : $terms
			),
		);
	}

	/**
	 * Create a category or tag.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function term_create( $r ) {
		$tax  = false !== strpos( $r->get_route(), '/tags' ) ? 'post_tag' : 'category';
		$body = (array) $r->get_json_params();
		$name = sanitize_text_field( (string) ( $body['name'] ?? '' ) );
		if ( '' === $name ) {
			return self::err( 'bad_name', __( 'Name is required.', 'wpyar' ) );
		}
		$res = wp_insert_term( $name, $tax, array( 'parent' => (int) ( $body['parent'] ?? 0 ) ) );
		if ( is_wp_error( $res ) ) {
			return $res;
		}
		return array(
			'id'   => (int) $res['term_id'],
			'name' => $name,
		);
	}

	/**
	 * Media list.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function media_list( $r ) {
		list( $page, $per ) = self::paging( $r );
		$q                  = new WP_Query(
			array(
				'post_type'      => 'attachment',
				'post_status'    => 'inherit',
				'post_mime_type' => 'image',
				'posts_per_page' => $per,
				'paged'          => $page,
				's'              => (string) $r['search'],
			)
		);
		return array(
			'items' => array_map( array( __CLASS__, 'media_item' ), $q->posts ),
			'total' => (int) $q->found_posts,
		);
	}

	/**
	 * Attachment to array.
	 *
	 * @param WP_Post $a Attachment.
	 * @return array
	 */
	public static function media_item( $a ) {
		$meta = wp_get_attachment_metadata( $a->ID );
		return array(
			'id'     => $a->ID,
			'title'  => get_the_title( $a ),
			'url'    => (string) wp_get_attachment_url( $a->ID ),
			'thumb'  => (string) wp_get_attachment_image_url( $a->ID, 'medium' ),
			'mime'   => $a->post_mime_type,
			'width'  => (int) ( $meta['width'] ?? 0 ),
			'height' => (int) ( $meta['height'] ?? 0 ),
			'date'   => get_gmt_from_date( $a->post_date ),
		);
	}

	/**
	 * Upload one file (multipart field "file"), resize big images.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function media_upload( $r ) {
		$files = $r->get_file_params();
		if ( empty( $files['file'] ) || ! empty( $files['file']['error'] ) ) {
			return self::err( 'no_file', __( 'Send a multipart field named "file".', 'wpyar' ) );
		}
		$f = $files['file'];
		if ( (int) $f['size'] > wp_max_upload_size() ) {
			return self::err( 'too_big', __( 'The file is too large.', 'wpyar' ), 413 );
		}
		require_once ABSPATH . 'wp-admin/includes/file.php';
		require_once ABSPATH . 'wp-admin/includes/image.php';
		require_once ABSPATH . 'wp-admin/includes/media.php';
		// The temp file comes from PHP's own upload handling; sideload works for real and test uploads alike.
		$up = wp_handle_sideload(
			$f,
			array(
				'test_form' => false,
				'mimes'     => null,
			)
		);
		if ( ! empty( $up['error'] ) ) {
			return self::err( 'upload_failed', (string) $up['error'], 400 );
		}
		$max = (int) apply_filters( 'wpyar_max_image_edge', 2048 );
		if ( 0 === strpos( (string) $up['type'], 'image/' ) ) {
			$ed = wp_get_image_editor( $up['file'] );
			if ( ! is_wp_error( $ed ) ) {
				$sz = $ed->get_size();
				if ( max( $sz['width'], $sz['height'] ) > $max ) {
					$ed->resize( $max, $max, false );
					$ed->save( $up['file'] );
				}
			}
		}
		$title = sanitize_text_field( (string) ( $r['title'] ? $r['title'] : pathinfo( $f['name'], PATHINFO_FILENAME ) ) );
		$id    = wp_insert_attachment(
			array(
				'post_mime_type' => $up['type'],
				'post_title'     => $title,
				'post_status'    => 'inherit',
			),
			$up['file']
		);
		if ( is_wp_error( $id ) ) {
			return $id;
		}
		wp_update_attachment_metadata( $id, wp_generate_attachment_metadata( $id, $up['file'] ) );
		if ( $r['alt'] ) {
			update_post_meta( $id, '_wp_attachment_image_alt', sanitize_text_field( (string) $r['alt'] ) );
		}
		WPyar_Audit::log( 'media_uploaded', 'Attachment ' . $id, get_current_user_id(), self::dev() );
		return self::media_item( get_post( $id ) );
	}

	/**
	 * Comment to array.
	 *
	 * @param WP_Comment $c Comment.
	 * @return array
	 */
	private static function comment_item( $c ) {
		$map = array(
			'0'     => 'hold',
			'1'     => 'approved',
			'spam'  => 'spam',
			'trash' => 'trash',
		);
		return array(
			'id'         => (int) $c->comment_ID,
			'post_id'    => (int) $c->comment_post_ID,
			'post_title' => get_the_title( (int) $c->comment_post_ID ),
			'author'     => $c->comment_author,
			'email'      => $c->comment_author_email,
			'content'    => $c->comment_content,
			'date'       => get_gmt_from_date( $c->comment_date ),
			'status'     => $map[ (string) $c->comment_approved ] ?? (string) $c->comment_approved,
			'parent'     => (int) $c->comment_parent,
			'avatar'     => (string) get_avatar_url( $c->comment_author_email, array( 'size' => 64 ) ),
		);
	}

	/**
	 * List comments.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function comments_list( $r ) {
		list( $page, $per ) = self::paging( $r );
		$status             = (string) ( $r['status'] ? $r['status'] : 'hold' );
		if ( ! in_array( $status, array( 'hold', 'approve', 'spam', 'trash', 'all' ), true ) ) {
			$status = 'hold';
		}
		$base = array(
			'status' => $status,
			'type'   => 'comment',
			'search' => (string) $r['search'],
		);
		if ( $r['post'] ) {
			$base['post_id'] = (int) $r['post'];
		}
		$list  = get_comments(
			$base + array(
				'number'  => $per,
				'offset'  => ( $page - 1 ) * $per,
				'orderby' => array( 'comment_date_gmt', 'comment_ID' ),
				'order'   => 'DESC',
			)
		);
		$total = (int) get_comments( $base + array( 'count' => true ) );
		return array(
			'items' => array_map( array( __CLASS__, 'comment_item' ), $list ),
			'total' => $total,
		);
	}

	/**
	 * Moderate a comment. Trash only, never delete.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function comment_status( $r ) {
		$c = get_comment( (int) $r['id'] );
		if ( ! $c || ! current_user_can( 'edit_comment', (int) $c->comment_ID ) ) {
			return self::err( 'not_found', __( 'Comment not found.', 'wpyar' ), 404 );
		}
		$body = (array) $r->get_json_params();
		$st   = (string) ( $body['status'] ?? $r['status'] );
		switch ( $st ) {
			case 'approve':
				wp_set_comment_status( $c->comment_ID, 'approve' );
				break;
			case 'unapprove':
				wp_set_comment_status( $c->comment_ID, 'hold' );
				break;
			case 'spam':
				wp_spam_comment( $c->comment_ID );
				break;
			case 'trash':
				wp_trash_comment( $c->comment_ID );
				break;
			case 'restore':
				if ( 'trash' === $c->comment_approved ) {
					wp_untrash_comment( $c->comment_ID );
				} elseif ( 'spam' === $c->comment_approved ) {
					wp_unspam_comment( $c->comment_ID );
				}
				break;
			default:
				return self::err( 'bad_status', __( 'Use approve, unapprove, spam, trash or restore.', 'wpyar' ) );
		}
		WPyar_Audit::log( 'comment_' . $st, 'Comment ' . $c->comment_ID, get_current_user_id(), self::dev() );
		return self::comment_item( get_comment( $c->comment_ID ) );
	}

	/**
	 * Reply to a comment as the paired user.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function comment_reply( $r ) {
		$c = get_comment( (int) $r['id'] );
		if ( ! $c || ! current_user_can( 'edit_comment', (int) $c->comment_ID ) ) {
			return self::err( 'not_found', __( 'Comment not found.', 'wpyar' ), 404 );
		}
		$body = (array) $r->get_json_params();
		$text = trim( wp_kses_post( (string) ( $body['content'] ?? $r['content'] ) ) );
		if ( '' === $text ) {
			return self::err( 'empty', __( 'Write a reply first.', 'wpyar' ) );
		}
		$u  = wp_get_current_user();
		$id = wp_insert_comment(
			wp_slash(
				array(
					'comment_post_ID'      => $c->comment_post_ID,
					'comment_parent'       => $c->comment_ID,
					'comment_content'      => $text,
					'user_id'              => $u->ID,
					'comment_author'       => $u->display_name,
					'comment_author_email' => $u->user_email,
					'comment_author_url'   => $u->user_url,
					'comment_approved'     => 1,
				)
			)
		);
		if ( ! $id ) {
			return self::err( 'failed', __( 'Could not save the reply.', 'wpyar' ), 500 );
		}
		if ( '0' === (string) $c->comment_approved ) {
			wp_set_comment_status( $c->comment_ID, 'approve' );
		}
		return self::comment_item( get_comment( $id ) );
	}

	/**
	 * Form messages list.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function forms_list( $r ) {
		list( $page, $per ) = self::paging( $r );
		return WPyar_Forms::list_messages( $page, $per ) + array( 'sources' => WPyar_Forms::active_plugins() );
	}

	/**
	 * One form message.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function forms_get( $r ) {
		$m = WPyar_Forms::get( $r['id'] );
		return $m ? $m : self::err( 'not_found', __( 'Message not found.', 'wpyar' ), 404 );
	}

	/**
	 * Mark message read.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function forms_read( $r ) {
		if ( ! WPyar_Forms::get( $r['id'] ) ) {
			return self::err( 'not_found', __( 'Message not found.', 'wpyar' ), 404 );
		}
		WPyar_Forms::mark_read( $r['id'] );
		return array( 'read' => true );
	}
}
