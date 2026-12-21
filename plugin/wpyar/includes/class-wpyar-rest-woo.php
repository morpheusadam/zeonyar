<?php
/**
 * REST: WooCommerce products and orders (only when WooCommerce is active).
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * WooCommerce routes.
 */
class WPyar_Rest_Woo {

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
	}

	/**
	 * Is WooCommerce loaded.
	 *
	 * @return bool
	 */
	public static function active() {
		return class_exists( 'WooCommerce' ) && function_exists( 'wc_get_orders' );
	}

	/**
	 * Register a route.
	 *
	 * @param string $path Path.
	 * @param string $methods Methods.
	 * @param string $cb Callback.
	 * @param string $cap Capability.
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
		if ( ! self::active() ) {
			return;
		}
		self::route( '/products', 'GET', 'products_list', 'edit_products' );
		self::route( '/products', 'POST', 'product_create', 'publish_products' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/products/(?P<id>\d+)', 'GET', 'product_get', 'edit_products' );
		self::route( '/products/(?P<id>\d+)', 'PUT,PATCH', 'product_update', 'edit_products' );
		self::route( '/products/(?P<id>\d+)', 'DELETE', 'product_trash', 'delete_products' );
		self::route( '/orders', 'GET', 'orders_list', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/orders/(?P<id>\d+)', 'GET', 'order_get', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/orders/(?P<id>\d+)/status', 'POST', 'order_status', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/orders/(?P<id>\d+)/notes', 'GET', 'notes_list', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/orders/(?P<id>\d+)/notes', 'POST', 'note_add', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
	}

	/**
	 * Sales numbers and counts for the dashboard.
	 *
	 * @return array
	 */
	public static function summary() {
		$tz       = wp_timezone();
		$now      = new DateTimeImmutable( 'now', $tz );
		$today    = $now->setTime( 0, 0 );
		$week     = $today->modify( '-6 days' );
		$month    = $today->modify( 'first day of this month' );
		$prevm    = $month->modify( '-1 month' );
		$prevw    = $week->modify( '-7 days' );
		$earliest = min( $prevm, $prevw );
		$orders   = wc_get_orders(
			array(
				'status'       => array( 'completed', 'processing', 'on-hold' ),
				'date_created' => '>=' . $earliest->getTimestamp(),
				'type'         => 'shop_order',
				'limit'        => 3000,
				'return'       => 'objects',
			)
		);
		$sum      = array(
			'today'      => 0.0,
			'yesterday'  => 0.0,
			'week'       => 0.0,
			'prev_week'  => 0.0,
			'month'      => 0.0,
			'prev_month' => 0.0,
		);
		$daily    = array();
		for ( $i = 6; $i >= 0; $i-- ) {
			$daily[ $today->modify( "-$i days" )->format( 'Y-m-d' ) ] = 0.0;
		}
		$hourly = array_fill( 0, 24, 0.0 );
		$top    = array();
		$n_week = 0;
		foreach ( $orders as $o ) {
			if ( ! method_exists( $o, 'get_total_refunded' ) ) {
				continue;
			}
			$c = $o->get_date_created();
			if ( ! $c ) {
				continue;
			}
			$ts = $c->getTimestamp();
			$t  = (float) $o->get_total() - (float) $o->get_total_refunded();
			if ( $ts >= $week->getTimestamp() ) {
				++$n_week;
				foreach ( $o->get_items() as $it ) {
					$pid = (int) $it->get_product_id();
					if ( ! isset( $top[ $pid ] ) ) {
						$top[ $pid ] = array(
							'id'      => $pid,
							'name'    => $it->get_name(),
							'qty'     => 0,
							'revenue' => 0.0,
						);
					}
					$top[ $pid ]['qty']     += (int) $it->get_quantity();
					$top[ $pid ]['revenue'] += (float) $it->get_total();
				}
			}
			if ( $ts >= $today->getTimestamp() ) {
				$sum['today'] += $t;
				$hourly[ (int) $c->setTimezone( $tz )->format( 'G' ) ] += $t;
			} elseif ( $ts >= $today->modify( '-1 day' )->getTimestamp() ) {
				$sum['yesterday'] += $t;
			}
			if ( $ts >= $week->getTimestamp() ) {
				$sum['week'] += $t;
				$k            = $c->setTimezone( $tz )->format( 'Y-m-d' );
				if ( isset( $daily[ $k ] ) ) {
					$daily[ $k ] += $t;
				}
			} elseif ( $ts >= $prevw->getTimestamp() ) {
				$sum['prev_week'] += $t;
			}
			if ( $ts >= $month->getTimestamp() ) {
				$sum['month'] += $t;
			} elseif ( $ts >= $prevm->getTimestamp() ) {
				$sum['prev_month'] += $t;
			}
		}
		$counts = array();
		foreach ( wc_get_order_statuses() as $slug => $label ) {
			$key            = preg_replace( '/^wc-/', '', $slug );
			$counts[ $key ] = (int) wc_orders_count( $key );
		}
		global $wpdb;
		$thr = (int) get_option( 'woocommerce_notify_low_stock_amount', 2 );
		// phpcs:disable WordPress.DB.DirectDatabaseQuery
		$low = (int) $wpdb->get_var( $wpdb->prepare( "SELECT COUNT(*) FROM {$wpdb->prefix}wc_product_meta_lookup l INNER JOIN {$wpdb->posts} p ON p.ID = l.product_id AND p.post_type = 'product' AND p.post_status = 'publish' WHERE stock_quantity IS NOT NULL AND stock_quantity > 0 AND stock_quantity <= %d", $thr ) );
		$out = (int) $wpdb->get_var( "SELECT COUNT(*) FROM {$wpdb->prefix}wc_product_meta_lookup l INNER JOIN {$wpdb->posts} p ON p.ID = l.product_id AND p.post_type = 'product' AND p.post_status = 'publish' WHERE stock_status = 'outofstock'" );
		// phpcs:enable
		usort(
			$top,
			static function ( $a, $b ) {
				return $b['revenue'] <=> $a['revenue'];
			}
		);
		$top = array_map(
			static function ( $r ) {
				$r['revenue'] = round( $r['revenue'], 2 );
				return $r;
			},
			array_slice( $top, 0, 5 )
		);
		return array(
			'currency'     => get_woocommerce_currency(),
			'hourly'       => array_map(
				static function ( $v ) {
					return round( $v, 2 ); },
				$hourly
			),
			'top_products' => $top,
			'week_orders'  => $n_week,
			'sales'        => array_map(
				static function ( $v ) {
					return round( $v, 2 ); },
				$sum
			),
			'daily'        => $daily,
			'order_counts' => $counts,
			'low_stock'    => $low,
			'out_of_stock' => $out,
		);
	}

	/**
	 * Product to array.
	 *
	 * @param WC_Product $p Product.
	 * @return array
	 */
	public static function product_item( $p ) {
		return array(
			'id'            => $p->get_id(),
			'name'          => $p->get_name(),
			'type'          => $p->get_type(),
			'status'        => $p->get_status(),
			'sku'           => $p->get_sku(),
			'price'         => $p->get_price(),
			'regular_price' => $p->get_regular_price(),
			'sale_price'    => $p->get_sale_price(),
			'manage_stock'  => $p->get_manage_stock(),
			'stock'         => $p->get_stock_quantity(),
			'stock_status'  => $p->get_stock_status(),
			'image'         => (string) wp_get_attachment_image_url( $p->get_image_id(), 'medium' ),
			'description'   => $p->get_short_description(),
			'permalink'     => $p->get_permalink(),
		);
	}

	/**
	 * Ids of products at or under the shop's low-stock level (but not out).
	 *
	 * @return int[] Never empty: 0 matches nothing.
	 */
	private static function low_stock_ids() {
		global $wpdb;
		$thr = (int) get_option( 'woocommerce_notify_low_stock_amount', 2 );
		// phpcs:disable WordPress.DB.DirectDatabaseQuery
		$ids = $wpdb->get_col( $wpdb->prepare( "SELECT product_id FROM {$wpdb->prefix}wc_product_meta_lookup l INNER JOIN {$wpdb->posts} p ON p.ID = l.product_id AND p.post_type = 'product' AND p.post_status = 'publish' WHERE stock_quantity IS NOT NULL AND stock_quantity > 0 AND stock_quantity <= %d", $thr ) );
		// phpcs:enable
		return $ids ? array_map( 'intval', $ids ) : array( 0 );
	}

	/**
	 * Full product for the editor.
	 *
	 * @param WC_Product $p Product.
	 * @return array
	 */
	public static function product_full( $p ) {
		$cats = array();
		foreach ( $p->get_category_ids() as $cid ) {
			$t = get_term( $cid, 'product_cat' );
			if ( $t && ! is_wp_error( $t ) ) {
				$cats[] = array(
					'id'   => (int) $t->term_id,
					'name' => html_entity_decode( $t->name ),
				);
			}
		}
		return self::product_item( $p ) + array(
			'content'    => $p->get_description(),
			'image_id'   => (int) $p->get_image_id(),
			'categories' => $cats,
			'variations' => $p->is_type( 'variable' ) ? count( $p->get_children() ) : 0,
		);
	}

	/**
	 * List products.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function products_list( $r ) {
		list( $page, $per ) = WPyar_Rest_Content::paging( $r );
		$args               = array(
			'limit'    => $per,
			'page'     => $page,
			'paginate' => true,
			// Date, then ID: equal timestamps must keep a stable order across pages.
			'orderby'  => 'date ID',
			'order'    => 'DESC',
			'status'   => array( 'publish', 'draft', 'private', 'pending' ),
		);
		if ( $r['search'] ) {
			$args['s'] = (string) $r['search'];
		}
		if ( 'low' === $r['stock'] ) {
			$args['include'] = self::low_stock_ids();
		} elseif ( in_array( $r['stock'], array( 'outofstock', 'instock', 'onbackorder' ), true ) ) {
			$args['stock_status'] = (string) $r['stock'];
		}
		$res = wc_get_products( $args );
		return array(
			'items' => array_map( array( __CLASS__, 'product_item' ), $res->products ),
			'total' => (int) $res->total,
		);
	}

	/**
	 * Find product.
	 *
	 * @param int $id Id.
	 * @return WC_Product|WP_Error
	 */
	private static function find_product( $id ) {
		$p = wc_get_product( (int) $id );
		if ( ! $p ) {
			return WPyar_Rest_Content::err( 'not_found', __( 'Product not found.', 'wpyar' ), 404 );
		}
		if ( ! current_user_can( 'edit_post', $p->get_id() ) ) {
			return WPyar_Rest_Content::err( 'forbidden', __( 'You cannot edit this product.', 'wpyar' ), 403 );
		}
		return $p;
	}

	/**
	 * Get a product.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function product_get( $r ) {
		$p = self::find_product( $r['id'] );
		return is_wp_error( $p ) ? $p : self::product_full( $p );
	}

	/**
	 * Apply allowed fields to a product.
	 *
	 * @param WC_Product $p    Product.
	 * @param array      $body Body.
	 * @return WP_Error|null
	 */
	private static function apply( $p, $body ) {
		if ( isset( $body['name'] ) ) {
			$p->set_name( sanitize_text_field( (string) $body['name'] ) );
		}
		if ( isset( $body['description'] ) ) {
			$p->set_short_description( wp_kses_post( (string) $body['description'] ) );
		}
		if ( isset( $body['content'] ) ) {
			$p->set_description( wp_kses_post( (string) $body['content'] ) );
		}
		if ( isset( $body['categories'] ) && is_array( $body['categories'] ) ) {
			$ids = array();
			foreach ( $body['categories'] as $cid ) {
				if ( term_exists( (int) $cid, 'product_cat' ) ) {
					$ids[] = (int) $cid;
				}
			}
			$p->set_category_ids( $ids );
		}
		if ( isset( $body['image_id'] ) && wp_attachment_is_image( (int) $body['image_id'] ) ) {
			$p->set_image_id( (int) $body['image_id'] );
		}
		if ( isset( $body['sku'] ) ) {
			try {
				$p->set_sku( wc_clean( (string) $body['sku'] ) );
			} catch ( Exception $e ) {
				return WPyar_Rest_Content::err( 'bad_sku', $e->getMessage() );
			}
		}
		foreach ( array( 'regular_price', 'sale_price' ) as $k ) {
			if ( isset( $body[ $k ] ) ) {
				$v = '' === $body[ $k ] ? '' : wc_format_decimal( $body[ $k ] );
				'regular_price' === $k ? $p->set_regular_price( $v ) : $p->set_sale_price( $v );
			}
		}
		if ( isset( $body['manage_stock'] ) ) {
			$p->set_manage_stock( (bool) $body['manage_stock'] );
		}
		if ( isset( $body['stock'] ) ) {
			$p->set_manage_stock( true );
			$p->set_stock_quantity( (int) $body['stock'] );
		}
		if ( isset( $body['stock_status'] ) && in_array( $body['stock_status'], array( 'instock', 'outofstock', 'onbackorder' ), true ) ) {
			$p->set_stock_status( $body['stock_status'] );
		}
		if ( isset( $body['status'] ) && in_array( $body['status'], array( 'publish', 'draft', 'private', 'pending' ), true ) ) {
			$p->set_status( current_user_can( 'publish_products' ) ? $body['status'] : 'pending' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		}
		return null;
	}

	/**
	 * Quick update.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function product_update( $r ) {
		$p = self::find_product( $r['id'] );
		if ( is_wp_error( $p ) ) {
			return $p;
		}
		$e = self::apply( $p, (array) $r->get_json_params() );
		if ( is_wp_error( $e ) ) {
			return $e;
		}
		$p->save();
		WPyar_Audit::log( 'product_updated', 'Product ' . $p->get_id(), get_current_user_id(), WPyar_Rest_Content::dev() );
		return self::product_full( wc_get_product( $p->get_id() ) );
	}

	/**
	 * Create a simple product (draft by default).
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function product_create( $r ) {
		$body = (array) $r->get_json_params();
		if ( empty( $body['name'] ) ) {
			return WPyar_Rest_Content::err( 'bad_name', __( 'Name is required.', 'wpyar' ) );
		}
		$p = new WC_Product_Simple();
		$p->set_status( 'draft' );
		$e = self::apply( $p, $body );
		if ( is_wp_error( $e ) ) {
			return $e;
		}
		$p->save();
		WPyar_Audit::log( 'product_created', 'Product ' . $p->get_id(), get_current_user_id(), WPyar_Rest_Content::dev() );
		return self::product_full( $p );
	}

	/**
	 * Trash a product (never permanent).
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function product_trash( $r ) {
		$p = self::find_product( $r['id'] );
		if ( is_wp_error( $p ) ) {
			return $p;
		}
		wp_trash_post( $p->get_id() );
		WPyar_Audit::log( 'product_trashed', 'Product ' . $p->get_id(), get_current_user_id(), WPyar_Rest_Content::dev() );
		return array(
			'id'     => $p->get_id(),
			'status' => 'trash',
		);
	}

	/**
	 * Order to list array.
	 *
	 * @param WC_Order $o Order.
	 * @return array
	 */
	public static function order_item( $o ) {
		$c = $o->get_date_created();
		return array(
			'id'       => $o->get_id(),
			'number'   => $o->get_order_number(),
			'status'   => $o->get_status(),
			'total'    => $o->get_total(),
			'currency' => $o->get_currency(),
			'date'     => $c ? gmdate( 'c', $c->getTimestamp() ) : null,
			'customer' => trim( $o->get_billing_first_name() . ' ' . $o->get_billing_last_name() ),
			'items'    => (int) $o->get_item_count(),
		);
	}

	/**
	 * Order detail.
	 *
	 * @param WC_Order $o Order.
	 * @return array
	 */
	public static function order_full( $o ) {
		$lines = array();
		foreach ( $o->get_items() as $it ) {
			$lines[] = array(
				'name'       => $it->get_name(),
				'quantity'   => (int) $it->get_quantity(),
				'total'      => $it->get_total(),
				'product_id' => (int) $it->get_product_id(),
				'sku'        => $it instanceof WC_Order_Item_Product && $it->get_product() ? $it->get_product()->get_sku() : '',
			);
		}
		$ship = array();
		foreach ( $o->get_shipping_methods() as $sm ) {
			$ship[] = array(
				'name'  => $sm->get_name(),
				'total' => $sm->get_total(),
			);
		}
		return self::order_item( $o ) + array(
			'lines'          => $lines,
			'payment_method' => $o->get_payment_method_title(),
			'customer_note'  => $o->get_customer_note(),
			'billing'        => array(
				'name'    => trim( $o->get_billing_first_name() . ' ' . $o->get_billing_last_name() ),
				'email'   => $o->get_billing_email(),
				'phone'   => $o->get_billing_phone(),
				'address' => $o->get_formatted_billing_address(),
			),
			'shipping'       => array(
				'name'    => trim( $o->get_shipping_first_name() . ' ' . $o->get_shipping_last_name() ),
				'phone'   => $o->get_shipping_phone(),
				'address' => $o->get_formatted_shipping_address(),
				'total'   => $o->get_shipping_total(),
				'methods' => $ship,
			),
			'discount'       => $o->get_discount_total(),
			'tax'            => $o->get_total_tax(),
			'status_label'   => wc_get_order_status_name( $o->get_status() ),
			'statuses'       => array_map(
				static function ( $l ) {
					return $l;
				},
				array_combine(
					array_map(
						static function ( $k ) {
							return preg_replace( '/^wc-/', '', $k ); },
						array_keys( wc_get_order_statuses() )
					),
					array_values( wc_get_order_statuses() )
				)
			),
		);
	}

	/**
	 * List orders.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function orders_list( $r ) {
		list( $page, $per ) = WPyar_Rest_Content::paging( $r );
		$args               = array(
			'limit'    => $per,
			'page'     => $page,
			'paginate' => true,
			// Date, then ID: equal timestamps must keep a stable order across pages.
			'orderby'  => 'date ID',
			'order'    => 'DESC',
		);
		if ( $r['status'] ) {
			$st = sanitize_key( (string) $r['status'] );
			if ( ! array_key_exists( 'wc-' . $st, wc_get_order_statuses() ) ) {
				return WPyar_Rest_Content::err( 'bad_status', __( 'Unknown order status.', 'wpyar' ) );
			}
			$args['status'] = $st;
		}
		if ( $r['search'] ) {
			$args['s'] = (string) $r['search'];
		}
		$res = wc_get_orders( $args );
		return array(
			'items' => array_map( array( __CLASS__, 'order_item' ), $res->orders ),
			'total' => (int) $res->total,
		);
	}

	/**
	 * Find an order.
	 *
	 * @param int $id Id.
	 * @return WC_Order|WP_Error
	 */
	private static function find_order( $id ) {
		$o = wc_get_order( (int) $id );
		if ( ! $o || ! ( $o instanceof WC_Order ) ) {
			return WPyar_Rest_Content::err( 'not_found', __( 'Order not found.', 'wpyar' ), 404 );
		}
		return $o;
	}

	/**
	 * One order.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function order_get( $r ) {
		$o = self::find_order( $r['id'] );
		return is_wp_error( $o ) ? $o : self::order_full( $o );
	}

	/**
	 * Change order status. Cancelled is allowed; deleting is not.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function order_status( $r ) {
		$o = self::find_order( $r['id'] );
		if ( is_wp_error( $o ) ) {
			return $o;
		}
		$body = (array) $r->get_json_params();
		$st   = sanitize_key( (string) ( $body['status'] ?? '' ) );
		if ( ! array_key_exists( 'wc-' . $st, wc_get_order_statuses() ) || 'trash' === $st ) {
			return WPyar_Rest_Content::err( 'bad_status', __( 'Unknown order status.', 'wpyar' ) );
		}
		$o->update_status( $st, __( 'Changed from the ZeonYar app.', 'wpyar' ), true );
		WPyar_Audit::log( 'order_status', 'Order ' . $o->get_id() . ' to ' . $st, get_current_user_id(), WPyar_Rest_Content::dev() );
		return self::order_full( wc_get_order( $o->get_id() ) );
	}

	/**
	 * Order notes.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function notes_list( $r ) {
		$o = self::find_order( $r['id'] );
		if ( is_wp_error( $o ) ) {
			return $o;
		}
		$notes = wc_get_order_notes( array( 'order_id' => $o->get_id() ) );
		return array(
			'items' => array_map(
				static function ( $n ) {
					return array(
						'id'            => (int) $n->id,
						'note'          => $n->content,
						'customer_note' => (bool) $n->customer_note,
						'author'        => $n->added_by,
						'date'          => $n->date_created ? gmdate( 'c', $n->date_created->getTimestamp() ) : null,
					);
				},
				$notes
			),
		);
	}

	/**
	 * Add a note; optionally visible to (and emailed to) the customer.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function note_add( $r ) {
		$o = self::find_order( $r['id'] );
		if ( is_wp_error( $o ) ) {
			return $o;
		}
		$body = (array) $r->get_json_params();
		$text = trim( wp_kses_post( (string) ( $body['note'] ?? '' ) ) );
		if ( '' === $text ) {
			return WPyar_Rest_Content::err( 'empty', __( 'Write a note first.', 'wpyar' ) );
		}
		$id = $o->add_order_note( $text, ! empty( $body['customer_note'] ) ? 1 : 0, true );
		return array( 'id' => (int) $id );
	}
}
