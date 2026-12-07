//! Commerce: the elements of chatcn's Commerce category, laid out as [`crate::composer`] is. Callers write
//! `chatcn::commerce::product_detail(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod glyphs;
pub(crate) mod parts;
pub use parts::{Answer, clock_minutes, format_price, hm, iso_minutes, short_day};
mod product_detail;
pub use product_detail::{
    FitItem, ProductDetailLabels, ProductDetailLayout, ProductDetailProps, ProductPhoto, StockLevel, product_detail,
};
mod product_carousel;
pub use product_carousel::{CarouselProduct, ProductCarouselLabels, ProductCarouselProps, product_carousel};
mod order_receipt;
pub use order_receipt::{
    OrderReceiptLabels, OrderReceiptProps, ReceiptLine, ReceiptStatus, ReturnWindow, order_receipt,
};
mod order_tracking;
pub use order_tracking::{
    OrderTrackingLabels, OrderTrackingProps, TrackingEvent, TrackingItem, TrackingStatus, order_tracking,
};
mod spec_compare;
pub use spec_compare::{Better, CompareProduct, Spec, SpecCompareLabels, SpecCompareProps, SpecValue, spec_compare};
mod cart_inline;
pub use cart_inline::{CartInlineLabels, CartInlineProps, CartLine, cart_inline, free_delivery_left};
mod variant_picker;
pub use variant_picker::{
    Variant, VariantGroup, VariantOption, VariantPickerLabels, VariantPickerProps, VariantSelection, variant_picker,
};
mod spend_approval;
pub use spend_approval::{
    SpendApprovalLabels, SpendApprovalProps, SpendDecision, SpendItem, SpendStatus, spend_approval,
};
mod flight_options;
pub use flight_options::{
    Connection, Fare, FlightOption, FlightOptionsLabels, FlightOptionsProps, FlightSelection, FlightSort,
    flight_options,
};
mod hotel_card;
pub use hotel_card::{CancelPhase, HotelCardLabels, HotelCardProps, Refund, hotel_card};
mod merchant_badge;
pub use merchant_badge::{
    MerchantBadgeLabels, MerchantBadgeProps, MerchantFact, MerchantLayout, MerchantPolicy, Trust, merchant_badge,
    split_host,
};
mod payment_method_picker;
pub use payment_method_picker::{
    Expiry, MethodKind, NewCard, PaymentMethod, PaymentMethodPickerLabels, PaymentMethodPickerProps, expiry_month,
    expiry_of, format_expiry, group_number, iso_month, luhn, payment_method_picker,
};
mod price_watch;
pub use price_watch::{PricePoint, PriceWatchLabels, PriceWatchProps, price_watch};
mod promo_applied;
pub use promo_applied::{Promo, PromoAppliedLabels, PromoAppliedProps, promo_applied};
mod refund_request;
pub use refund_request::{
    RefundItem, RefundMethod, RefundReason, RefundRequestLabels, RefundRequestProps, RefundStatus, RefundStep,
    RefundSubmission, refund_request,
};
mod ride_quote;
pub use ride_quote::{Place, RideDriver, RideOption, RideQuoteLabels, RideQuoteProps, ride_quote};
mod shopping_list;
pub use shopping_list::{ShoppingItem, ShoppingListLabels, ShoppingListProps, left, sections, shopping_list};
mod table_booking;
pub use table_booking::{
    BookingDay, Restaurant, Slot, TableBookingLabels, TableBookingProps, TableRequest, TableSelection, table_booking,
};
