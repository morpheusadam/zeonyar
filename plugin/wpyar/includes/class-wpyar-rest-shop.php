<?php
/**
 * REST: WooCommerce depth (categories, variations, customers, coupons, reports).
 *
 * @package ZeonYar
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

/**
 * Extra shop routes. Same guard as the products and orders routes.
 */
class WPyar_Rest_Shop {

	/**
	 * Hooks.
	 */
	public static function init() {
		add_action( 'rest_api_init', array( __CLASS__, 'routes' ) );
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
		if ( ! WPyar_Rest_Woo::active() ) {
			return;
		}
		self::route( '/products/categories', 'GET', 'categories', 'edit_products' );
		self::route( '/products/(?P<id>\d+)/variations', 'GET', 'variations', 'edit_products' );
		self::route( '/variations/(?P<id>\d+)', 'PUT,PATCH', 'variation_update', 'edit_products' );
		self::route( '/customers', 'GET', 'customers', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/customers/(?P<id>\d+)', 'GET', 'customer', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/coupons', 'GET', 'coupons', 'edit_shop_coupons' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/coupons', 'POST', 'coupon_create', 'publish_shop_coupons' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/reports/sales', 'GET', 'report_sales', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/reports/top-products', 'GET', 'report_top', 'edit_shop_orders' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
		self::route( '/fx', 'GET', 'fx_get', 'edit_products' );
		self::route( '/fx', 'POST', 'fx_set', 'manage_woocommerce' ); // phpcs:ignore WordPress.WP.Capabilities.Unknown
	}

	/**
	 * Product categories.
	 *
	 * @return array
	 */
	public static function categories() {
		$terms = get_terms(
			array(
				'taxonomy'   => 'product_cat',
				'hide_empty' => false,
				'number'     => 200,
			)
		);
		$items = array();
		if ( ! is_wp_error( $terms ) ) {
			foreach ( $terms as $t ) {
				$items[] = array(
					'id'     => (int) $t->term_id,
					'name'   => html_entity_decode( $t->name ),
					'parent' => (int) $t->parent,
					'count'  => (int) $t->count,
				);
			}
		}
		return array( 'items' => $items );
	}

	/**
	 * Variation to array.
	 *
	 * @param WC_Product_Variation $v Variation.
	 * @return array
	 */
	private static function variation_item( $v ) {
		return array(
			'id'            => $v->get_id(),
			'name'          => wc_get_formatted_variation( $v, true, false ),
			'sku'           => $v->get_sku(),
			'status'        => $v->get_status(),
			'price'         => $v->get_price(),
			'regular_price' => $v->get_regular_price(),
			'sale_price'    => $v->get_sale_price(),
			'manage_stock'  => $v->get_manage_stock(),
			'stock'         => $v->get_stock_quantity(),
			'stock_status'  => $v->get_stock_status(),
		);
	}

	/**
	 * A variable product the caller may edit.
	 *
	 * @param int $id Id.
	 * @return WC_Product_Variable|WP_Error
	 */
	private static function variable( $id ) {
		$p = wc_get_product( (int) $id );
		if ( ! $p || ! $p->is_type( 'variable' ) ) {
			return WPyar_Rest_Content::err( 'not_found', __( 'Product not found.', 'wpyar' ), 404 );
		}
		if ( ! current_user_can( 'edit_post', $p->get_id() ) ) {
			return WPyar_Rest_Content::err( 'forbidden', __( 'You cannot edit this product.', 'wpyar' ), 403 );
		}
		return $p;
	}

	/**
	 * Variations of a product.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function variations( $r ) {
		$p = self::variable( $r['id'] );
		if ( is_wp_error( $p ) ) {
			return $p;
		}
		$items = array();
		foreach ( array_slice( $p->get_children(), 0, 100 ) as $vid ) {
			$v = wc_get_product( $vid );
			if ( $v instanceof WC_Product_Variation ) {
				$items[] = self::variation_item( $v );
			}
		}
		return array( 'items' => $items );
	}

	/**
	 * Change price and stock of one variation.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function variation_update( $r ) {
		$v = wc_get_product( (int) $r['id'] );
		if ( ! ( $v instanceof WC_Product_Variation ) ) {
			return WPyar_Rest_Content::err( 'not_found', __( 'Variation not found.', 'wpyar' ), 404 );
		}
		$p = self::variable( $v->get_parent_id() );
		if ( is_wp_error( $p ) ) {
			return $p;
		}
		$b = (array) $r->get_json_params();
		foreach ( array( 'regular_price', 'sale_price' ) as $k ) {
			if ( isset( $b[ $k ] ) ) {
				$val = '' === $b[ $k ] ? '' : wc_format_decimal( $b[ $k ] );
				if ( '' !== $val && (float) $val < 0 ) {
					return WPyar_Rest_Content::err( 'bad_price', __( 'A price cannot be negative.', 'wpyar' ), 400 );
				}
				'regular_price' === $k ? $v->set_regular_price( $val ) : $v->set_sale_price( $val );
			}
		}
		if ( ( isset( $b['regular_price'] ) || isset( $b['sale_price'] ) ) && '' !== $v->get_sale_price() && '' !== $v->get_regular_price() && (float) $v->get_sale_price() > (float) $v->get_regular_price() ) {
			return WPyar_Rest_Content::err( 'bad_price', __( 'The sale price cannot be above the regular price.', 'wpyar' ), 400 );
		}
		if ( isset( $b['stock'] ) ) {
			$v->set_manage_stock( true );
			$v->set_stock_quantity( max( 0, (int) $b['stock'] ) );
		}
		if ( isset( $b['stock_status'] ) && in_array( $b['stock_status'], array( 'instock', 'outofstock', 'onbackorder' ), true ) ) {
			$v->set_stock_status( $b['stock_status'] );
		}
		$v->save();
		WPyar_Audit::log( 'variation_updated', 'Variation ' . $v->get_id(), get_current_user_id(), WPyar_Rest_Content::dev() );
		return self::variation_item( wc_get_product( $v->get_id() ) );
	}

	/**
	 * Customer summary row.
	 *
	 * @param WP_User $u User.
	 * @return array
	 */
	private static function customer_item( $u ) {
		$c = new WC_Customer( $u->ID );
		return array(
			'id'          => (int) $u->ID,
			'name'        => trim( $c->get_billing_first_name() . ' ' . $c->get_billing_last_name() ) ? trim( $c->get_billing_first_name() . ' ' . $c->get_billing_last_name() ) : $u->display_name,
			'email'       => $u->user_email,
			'phone'       => $c->get_billing_phone(),
			'orders'      => (int) wc_get_customer_order_count( $u->ID ),
			'total_spent' => wc_format_decimal( wc_get_customer_total_spent( $u->ID ), 2 ),
			'currency'    => get_woocommerce_currency(),
			'registered'  => gmdate( 'c', strtotime( $u->user_registered ) ),
		);
	}

	/**
	 * Customers list.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function customers( $r ) {
		list( $page, $per ) = WPyar_Rest_Content::paging( $r );
		$args               = array(
			'role'    => 'customer',
			'number'  => $per,
			'paged'   => $page,
			'orderby' => array(
				'registered' => 'DESC',
				'ID'         => 'DESC',
			),
		);
		if ( $r['search'] ) {
			$args['search']         = '*' . sanitize_text_field( (string) $r['search'] ) . '*';
			$args['search_columns'] = array( 'user_login', 'user_email', 'display_name' );
		}
		$q = new WP_User_Query( $args );
		return array(
			'items' => array_map( array( __CLASS__, 'customer_item' ), $q->get_results() ),
			'total' => (int) $q->get_total(),
		);
	}

	/**
	 * One customer with addresses and recent orders.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function customer( $r ) {
		$u = get_userdata( (int) $r['id'] );
		if ( ! $u || ! in_array( 'customer', (array) $u->roles, true ) ) {
			return WPyar_Rest_Content::err( 'not_found', __( 'Customer not found.', 'wpyar' ), 404 );
		}
		$c      = new WC_Customer( $u->ID );
		$orders = wc_get_orders(
			array(
				'customer_id' => $u->ID,
				'limit'       => 10,
				'orderby'     => 'date ID',
				'order'       => 'DESC',
			)
		);
		return self::customer_item( $u ) + array(
			'billing'  => array(
				'address' => WC()->countries->get_formatted_address( $c->get_billing() ),
			),
			'shipping' => array(
				'address' => WC()->countries->get_formatted_address( $c->get_shipping() ),
			),
			'recent'   => array_map( array( 'WPyar_Rest_Woo', 'order_item' ), $orders ),
		);
	}

	/**
	 * Coupon to array.
	 *
	 * @param WC_Coupon $c Coupon.
	 * @return array
	 */
	private static function coupon_item( $c ) {
		$e = $c->get_date_expires();
		return array(
			'id'            => $c->get_id(),
			'code'          => $c->get_code(),
			'type'          => $c->get_discount_type(),
			'amount'        => $c->get_amount(),
			'expires'       => $e ? $e->date( 'Y-m-d' ) : '',
			'usage_count'   => (int) $c->get_usage_count(),
			'usage_limit'   => (int) $c->get_usage_limit(),
			'free_shipping' => (bool) $c->get_free_shipping(),
			'min_amount'    => $c->get_minimum_amount(),
		);
	}

	/**
	 * Coupons list.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function coupons( $r ) {
		list( $page, $per ) = WPyar_Rest_Content::paging( $r );
		$q                  = new WP_Query(
			array(
				'post_type'      => 'shop_coupon',
				'post_status'    => array( 'publish', 'draft', 'pending', 'private' ),
				'posts_per_page' => $per,
				'paged'          => $page,
				'orderby'        => 'date ID',
				'order'          => 'DESC',
				'no_found_rows'  => false,
			)
		);
		$items              = array();
		foreach ( $q->posts as $post ) {
			$items[] = self::coupon_item( new WC_Coupon( $post->ID ) );
		}
		return array(
			'items' => $items,
			'total' => (int) $q->found_posts,
		);
	}

	/**
	 * Create a coupon.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function coupon_create( $r ) {
		$b    = (array) $r->get_json_params();
		$code = wc_format_coupon_code( sanitize_text_field( (string) ( $b['code'] ?? '' ) ) );
		if ( '' === $code ) {
			return WPyar_Rest_Content::err( 'bad_code', __( 'Write a coupon code.', 'wpyar' ) );
		}
		if ( wc_get_coupon_id_by_code( $code ) ) {
			return WPyar_Rest_Content::err( 'exists', __( 'This code already exists.', 'wpyar' ), 409 );
		}
		$type = (string) ( $b['type'] ?? 'percent' );
		if ( ! in_array( $type, array( 'percent', 'fixed_cart', 'fixed_product' ), true ) ) {
			return WPyar_Rest_Content::err( 'bad_type', __( 'Unknown coupon type.', 'wpyar' ) );
		}
		$amount = wc_format_decimal( $b['amount'] ?? '' );
		if ( '' === $amount || (float) $amount <= 0 || ( 'percent' === $type && (float) $amount > 100 ) ) {
			return WPyar_Rest_Content::err( 'bad_amount', __( 'The amount is not valid.', 'wpyar' ) );
		}
		$c = new WC_Coupon();
		$c->set_code( $code );
		$c->set_discount_type( $type );
		$c->set_amount( $amount );
		$c->set_status( 'publish' );
		if ( ! empty( $b['expires'] ) && preg_match( '/^(\d{4})-(\d{2})-(\d{2})$/', (string) $b['expires'], $dm ) && checkdate( (int) $dm[2], (int) $dm[3], (int) $dm[1] ) ) {
			$c->set_date_expires( (string) $b['expires'] );
		}
		if ( isset( $b['usage_limit'] ) ) {
			$c->set_usage_limit( max( 0, (int) $b['usage_limit'] ) );
		}
		if ( isset( $b['min_amount'] ) && '' !== $b['min_amount'] ) {
			$c->set_minimum_amount( wc_format_decimal( $b['min_amount'] ) );
		}
		$c->set_free_shipping( ! empty( $b['free_shipping'] ) );
		$c->save();
		WPyar_Audit::log( 'coupon_created', 'Coupon ' . $c->get_id(), get_current_user_id(), WPyar_Rest_Content::dev() );
		return self::coupon_item( new WC_Coupon( $c->get_id() ) );
	}

	/**
	 * Paid-ish orders since a time.
	 *
	 * @param int $from Unix time.
	 * @return array
	 */
	private static function orders_since( $from ) {
		$all             = wc_get_orders(
			array(
				'status'       => array( 'completed', 'processing', 'on-hold' ),
				'date_created' => '>=' . $from,
				'limit'        => 5001,
				'return'       => 'objects',
			)
		);
		self::$truncated = count( $all ) > 5000;
		return array_slice( $all, 0, 5000 );
	}

	/**
	 * True when the last report hit the 5000-order cap, so totals are partial.
	 *
	 * @var bool
	 */
	private static $truncated = false;

	/**
	 * Sales by day, week or month.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function report_sales( $r ) {
		$period = (string) ( $r['period'] ? $r['period'] : 'day' );
		if ( ! in_array( $period, array( 'day', 'week', 'month' ), true ) ) {
			return WPyar_Rest_Content::err( 'bad_period', __( 'Unknown period.', 'wpyar' ) );
		}
		$tz    = wp_timezone();
		$today = ( new DateTimeImmutable( 'now', $tz ) )->setTime( 0, 0 );
		$n     = array(
			'day'   => 30,
			'week'  => 12,
			'month' => 12,
		)[ $period ];
		$keys  = array();
		for ( $i = $n - 1; $i >= 0; $i-- ) {
			if ( 'day' === $period ) {
				$d = $today->modify( "-$i days" );
			} elseif ( 'week' === $period ) {
				$d = $today->modify( 'monday this week' )->modify( '-' . $i . ' weeks' );
			} else {
				$d = $today->modify( 'first day of this month' )->modify( "-$i months" );
			}
			$keys[ $d->format( 'Y-m-d' ) ] = array(
				'date'   => $d->format( 'Y-m-d' ),
				'total'  => 0.0,
				'orders' => 0,
			);
		}
		$first = array_key_first( $keys );
		$from  = ( new DateTimeImmutable( $first, $tz ) )->getTimestamp();
		foreach ( self::orders_since( $from ) as $o ) {
			$c = $o->get_date_created();
			if ( ! $c ) {
				continue;
			}
			$d = clone $c;
			$d->setTimezone( $tz );
			if ( 'week' === $period ) {
				$k = ( new DateTimeImmutable( '@' . $c->getTimestamp() ) )->setTimezone( $tz )->modify( 'monday this week' )->format( 'Y-m-d' );
			} elseif ( 'month' === $period ) {
				$k = $d->format( 'Y-m-01' );
			} else {
				$k = $d->format( 'Y-m-d' );
			}
			if ( isset( $keys[ $k ] ) ) {
				$keys[ $k ]['total'] += (float) $o->get_total() - (float) $o->get_total_refunded();
				++$keys[ $k ]['orders'];
			}
		}
		$items = array_values( $keys );
		$sum   = 0.0;
		$cnt   = 0;
		foreach ( $items as &$it ) {
			$it['total'] = round( $it['total'], 2 );
			$sum        += $it['total'];
			$cnt        += $it['orders'];
		}
		unset( $it );
		return array(
			'period'    => $period,
			'currency'  => get_woocommerce_currency(),
			'total'     => round( $sum, 2 ),
			'orders'    => $cnt,
			'items'     => $items,
			'truncated' => self::$truncated,
		);
	}

	/**
	 * Best sellers of the last N days.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array
	 */
	public static function report_top( $r ) {
		$days = min( 365, max( 1, (int) ( $r['days'] ? $r['days'] : 30 ) ) );
		$from = ( new DateTimeImmutable( 'now', wp_timezone() ) )->setTime( 0, 0 )->modify( "-$days days" )->getTimestamp();
		$agg  = array();
		foreach ( self::orders_since( $from ) as $o ) {
			foreach ( $o->get_items() as $it ) {
				$pid = (int) $it->get_product_id();
				if ( $pid <= 0 ) {
					continue; // Deleted product: one merged bucket is misleading.
				}
				if ( ! isset( $agg[ $pid ] ) ) {
					$agg[ $pid ] = array(
						'id'       => $pid,
						'name'     => $it->get_name(),
						'quantity' => 0,
						'revenue'  => 0.0,
					);
				}
				$agg[ $pid ]['quantity'] += (int) $it->get_quantity();
				$agg[ $pid ]['revenue']  += (float) $it->get_total();
			}
		}
		usort(
			$agg,
			static function ( $a, $b ) {
				return array( $b['quantity'], $b['revenue'], $a['id'] ) <=> array( $a['quantity'], $a['revenue'], $b['id'] );
			}
		);
		$agg = array_slice( $agg, 0, 10 );
		foreach ( $agg as &$a ) {
			$a['revenue'] = round( $a['revenue'], 2 );
		}
		unset( $a );
		return array(
			'days'      => $days,
			'currency'  => get_woocommerce_currency(),
			'items'     => $agg,
			'truncated' => self::$truncated,
		);
	}

	/**
	 * Manual USD rate: option key, log cap, base-price meta keys.
	 */
	const FX_OPT      = 'zeonyar_fx';
	const FX_LOG_CAP  = 500;
	const FX_BASE     = '_zeonyar_fx_base';
	const FX_BASE_SAL = '_zeonyar_fx_base_sale';

	/**
	 * Stored FX state.
	 *
	 * @return array
	 */
	private static function fx_state() {
		$s = get_option( self::FX_OPT, array() );
		return array(
			'rate'  => isset( $s['rate'] ) ? (float) $s['rate'] : 0.0,
			'round' => isset( $s['round'] ) ? (int) $s['round'] : 0,
			'log'   => isset( $s['log'] ) && is_array( $s['log'] ) ? $s['log'] : array(),
		);
	}

	/**
	 * Ids of every priced item: simple/external products and variations.
	 * shortcut: loads all ids in one request, fine for a few thousand items; batch it if shops grow past that.
	 *
	 * @return int[]
	 */
	private static function fx_ids() {
		return wc_get_products(
			array(
				'type'   => array( 'simple', 'external', 'variation' ),
				'status' => array( 'publish', 'draft', 'pending', 'private' ),
				'limit'  => -1,
				'return' => 'ids',
			)
		);
	}

	/**
	 * Round a price to the chosen step (0 = keep two decimals).
	 *
	 * @param float $v Price.
	 * @param int   $step Step.
	 * @return string
	 */
	private static function fx_round( $v, $step ) {
		return $step > 0 ? (string) ( round( $v / $step ) * $step ) : wc_format_decimal( $v, 2 );
	}

	/**
	 * GET /fx.
	 *
	 * @return array
	 */
	public static function fx_get() {
		$s      = self::fx_state();
		$linked = 0;
		foreach ( self::fx_ids() as $id ) {
			if ( '' !== (string) get_post_meta( $id, self::FX_BASE, true ) ) {
				++$linked;
			}
		}
		return array(
			'currency' => 'USD',
			'shop'     => get_woocommerce_currency(),
			'rate'     => $s['rate'],
			'round'    => $s['round'],
			'log'      => array_values( $s['log'] ),
			'linked'   => $linked,
		);
	}

	/**
	 * POST /fx: save the rate, optionally link prices to USD and reprice.
	 *
	 * @param WP_REST_Request $r Request.
	 * @return array|WP_Error
	 */
	public static function fx_set( $r ) {
		$b    = (array) $r->get_json_params();
		$rate = isset( $b['rate'] ) ? (float) $b['rate'] : 0.0;
		if ( $rate <= 0 || $rate > 1e12 ) {
			return WPyar_Rest_Content::err( 'bad_rate', __( 'The rate must be a positive number.', 'wpyar' ), 400 );
		}
		$s = self::fx_state();
		if ( isset( $b['round'] ) ) {
			$s['round'] = max( 0, (int) $b['round'] );
		}
		$linked  = 0;
		$updated = 0;
		$ids     = ( ! empty( $b['link_all'] ) || ! empty( $b['apply'] ) ) ? self::fx_ids() : array();
		if ( ! empty( $b['link_all'] ) ) {
			// Today's prices become the USD base at the rate the shop was priced with (the stored one, else this one).
			$at = $s['rate'] > 0 ? $s['rate'] : $rate;
			foreach ( $ids as $id ) {
				if ( '' !== (string) get_post_meta( $id, self::FX_BASE, true ) ) {
					continue;
				}
				$p = wc_get_product( $id );
				if ( ! $p || '' === $p->get_regular_price() ) {
					continue;
				}
				update_post_meta( $id, self::FX_BASE, wc_format_decimal( (float) $p->get_regular_price() / $at, 6 ) );
				$sale = $p->get_sale_price();
				'' === $sale ? delete_post_meta( $id, self::FX_BASE_SAL ) : update_post_meta( $id, self::FX_BASE_SAL, wc_format_decimal( (float) $sale / $at, 6 ) );
				++$linked;
			}
		}
		if ( ! empty( $b['apply'] ) ) {
			foreach ( $ids as $id ) {
				$base = (string) get_post_meta( $id, self::FX_BASE, true );
				if ( '' === $base ) {
					continue;
				}
				$p = wc_get_product( $id );
				if ( ! $p ) {
					continue;
				}
				$p->set_regular_price( self::fx_round( (float) $base * $rate, $s['round'] ) );
				$bs = (string) get_post_meta( $id, self::FX_BASE_SAL, true );
				$p->set_sale_price( '' === $bs ? '' : self::fx_round( (float) $bs * $rate, $s['round'] ) );
				$p->save();
				++$updated;
			}
		}
		$s['rate']  = $rate;
		$s['log'][] = array(
			't'       => gmdate( 'c' ),
			'rate'    => $rate,
			'updated' => $updated,
		);
		$s['log'] = array_slice( $s['log'], -self::FX_LOG_CAP );
		update_option( self::FX_OPT, $s, false );
		WPyar_Audit::log( 'fx_rate_set', 'USD ' . $rate . ' (' . $updated . ' repriced)', get_current_user_id(), WPyar_Rest_Content::dev() );
		$out            = self::fx_get();
		$out['updated'] = $updated;
		$out['newly']   = $linked;
		return $out;
	}
}
