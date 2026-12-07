//! Commerce pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod cart_inline;
pub mod flight_options;
pub mod hotel_card;
pub mod merchant_badge;
pub mod order_receipt;
pub mod order_tracking;
pub mod payment_method_picker;
pub mod price_watch;
pub mod product_carousel;
pub mod product_detail;
pub mod promo_applied;
pub mod refund_request;
pub mod ride_quote;
pub mod shopping_list;
pub mod spec_compare;
pub mod spend_approval;
pub mod table_booking;
pub mod variant_picker;

/// The Commerce pages, in the docs' order.
pub const PAGES: &[Page] = &[
    Page::new("product-detail", product_detail::render, product_detail::script),
    Page::new("product-carousel", product_carousel::render, product_carousel::script),
    Page::new("order-receipt", order_receipt::render, order_receipt::script),
    Page::new("order-tracking", order_tracking::render, order_tracking::script),
    Page::new("spec-compare", spec_compare::render, spec_compare::script),
    Page::new("cart-inline", cart_inline::render, cart_inline::script),
    Page::new("variant-picker", variant_picker::render, variant_picker::script),
    Page::new("spend-approval", spend_approval::render, spend_approval::script),
    Page::new("price-watch", price_watch::render, price_watch::script),
    Page::new(
        "payment-method-picker",
        payment_method_picker::render,
        payment_method_picker::script,
    ),
    Page::new("promo-applied", promo_applied::render, promo_applied::script),
    Page::new("merchant-badge", merchant_badge::render, merchant_badge::script),
    Page::new("refund-request", refund_request::render, refund_request::script),
    Page::new("shopping-list", shopping_list::render, shopping_list::script),
    Page::new("hotel-card", hotel_card::render, hotel_card::script),
    Page::new("flight-options", flight_options::render, flight_options::script),
    Page::new("table-booking", table_booking::render, table_booking::script),
    Page::new("ride-quote", ride_quote::render, ride_quote::script),
];
