Status: CODED

# CHATCN-B24 (Commerce) handoff, code-only (D252)

The coder ran no cargo on the ten elements below. They are unwired; the verifier builds, tests and reviews them.

## Already wired (built before D252)

product-detail, product-carousel, order-receipt, order-tracking, spec-compare, cart-inline, variant-picker and
spend-approval. They are in `commerce/mod.rs`, `gallery/commerce/mod.rs`, `gallery/mod.rs` and `tests/it/main.rs`.
Their 11 scenario tests are in `crates/chatcn/tests/it/commerce.rs`. The commerce test binary built (exit 0) before
the switch. The plain, cold and gallery runs are still to do. The coordinator's clippy fixes (12 errors) and the
dead-code move are in the tree.

## Wiring

### 1. Helpers back into the built files

`crates/chatcn/src/commerce/parts_later.rs` is not built. Move its items back into `parts.rs`, then delete the file:

- `pub(crate) use crate::generative_ui::parts::whole;`: add `whole` to the existing `generative_ui::parts` re-export
  list.
- `fnum` goes in as is.
- `Answer::start` goes inside the existing `impl<T: Clone + PartialEq + 'static> Answer<T>` block.
- `radio_dot`, `wall_minutes` and `count_of` go in as they are. `parts.rs` already imports what they need:
  `div`, `Properties`, `motion`, `ChatcnHandle`.

`crates/chatcn/src/commerce/glyphs_later.rs` is not built either. Move these entries into the `glyph!` list in
`glyphs.rs`: `shield_check`, `shield`, `lock`, `car`, `message_circle`, `phone`, `wallet` and `landmark`. Leave out
`bed`, `utensils` and `ticket`: no element uses them, and they would be dead code. Then delete the file.

### 2. `crates/chatcn/src/commerce/mod.rs` (add)

```rust
mod flight_options;
mod hotel_card;
mod merchant_badge;
mod payment_method_picker;
mod price_watch;
mod promo_applied;
mod refund_request;
mod ride_quote;
mod shopping_list;
mod table_booking;

pub use flight_options::{
    Connection, Fare, FlightOption, FlightOptionsLabels, FlightOptionsProps, FlightSelection, FlightSort,
    flight_options,
};
pub use hotel_card::{CancelPhase, HotelCardLabels, HotelCardProps, Refund, hotel_card};
pub use merchant_badge::{
    MerchantBadgeLabels, MerchantBadgeProps, MerchantFact, MerchantLayout, MerchantPolicy, Trust, merchant_badge,
    split_host,
};
pub use payment_method_picker::{
    Expiry, MethodKind, NewCard, PaymentMethod, PaymentMethodPickerLabels, PaymentMethodPickerProps, expiry_month,
    expiry_of, format_expiry, group_number, iso_month, luhn, payment_method_picker,
};
pub use price_watch::{PricePoint, PriceWatchLabels, PriceWatchProps, price_watch};
pub use promo_applied::{Promo, PromoAppliedLabels, PromoAppliedProps, promo_applied};
pub use refund_request::{
    RefundItem, RefundMethod, RefundReason, RefundRequestLabels, RefundRequestProps, RefundStatus, RefundStep,
    RefundSubmission, refund_request,
};
pub use ride_quote::{Place, RideDriver, RideOption, RideQuoteLabels, RideQuoteProps, ride_quote};
pub use shopping_list::{ShoppingItem, ShoppingListLabels, ShoppingListProps, left, sections, shopping_list};
pub use table_booking::{
    BookingDay, Restaurant, Slot, TableBookingLabels, TableBookingProps, TableRequest, TableSelection, table_booking,
};
```

`hotel_card.rs` imports `super::product_detail::ProductPhoto`, which is already public.

### 3. `crates/chatcn/src/gallery/commerce/mod.rs` (add)

```rust
pub mod flight_options;
pub mod hotel_card;
pub mod merchant_badge;
pub mod payment_method_picker;
pub mod price_watch;
pub mod promo_applied;
pub mod refund_request;
pub mod ride_quote;
pub mod shopping_list;
pub mod table_booking;
```

Add these `PAGES` entries after spend-approval, in the docs' order:

```rust
    Page::new("price-watch", price_watch::render, price_watch::script),
    Page::new("payment-method-picker", payment_method_picker::render, payment_method_picker::script),
    Page::new("promo-applied", promo_applied::render, promo_applied::script),
    Page::new("merchant-badge", merchant_badge::render, merchant_badge::script),
    Page::new("refund-request", refund_request::render, refund_request::script),
    Page::new("shopping-list", shopping_list::render, shopping_list::script),
    Page::new("hotel-card", hotel_card::render, hotel_card::script),
    Page::new("flight-options", flight_options::render, flight_options::script),
    Page::new("table-booking", table_booking::render, table_booking::script),
    Page::new("ride-quote", ride_quote::render, ride_quote::script),
```

`gallery/mod.rs` already has the `commerce` module and the Category entry; nothing to add there.

### 4. `crates/chatcn/tests/it/main.rs` (add)

```rust
mod commerce_more;
```

## Per element

| Element | Files (src/commerce, src/gallery/commerce) | Unit test | Scenario tests (tests/it/commerce_more.rs) |
|---|---|---|---|
| price-watch | price_watch.rs ×2 | hits_median_and_step_follow_the_history | price_watch_says_how_often_the_alert_would_fire_and_warns_when_never, price_watch_watches_once_then_offers_stop |
| promo-applied | promo_applied.rs ×2 | a_short_order_pays_full_until_the_minimum | promo_applied_found_code_becomes_a_ticket_and_the_total_drops, promo_applied_short_order_stays_pending_and_says_how_much_more |
| payment-method-picker | payment_method_picker.rs ×2 | numbers_group_check_and_expiries_judge_the_month | payment_method_picker_skips_the_expired_card_and_pay_names_amount_and_method |
| merchant-badge | merchant_badge.rs ×2 | hosts_split_at_the_registered_name | merchant_badge_names_its_trust_and_opens_the_card_with_the_split_site, merchant_badge_warning_says_check_this_store |
| refund-request | refund_request.rs ×2 | the_refund_takes_postage_for_buyer_reasons_and_adds_the_credit_bonus | refund_request_takes_postage_off_for_buyer_reasons_and_names_the_amount, refund_request_tracker_marks_the_last_step_current |
| shopping-list | shopping_list.rs ×2 | sections_keep_first_appearance_and_left_sums_the_unticked | shopping_list_ticking_counts_done_and_buy_sends_what_is_left |
| hotel-card | hotel_card.rs ×2 | the_timeline_splits_now_to_check_in_by_refund | hotel_card_says_where_you_stand_on_cancelling_and_opens_the_sums |
| flight-options | flight_options.rs ×2 | sorts_mark_the_cheapest_and_fastest_and_flag_short_waits | flight_options_picking_a_flight_opens_its_fares_and_book_names_the_total |
| table-booking | table_booking.rs ×2 | ticks_count_the_times_that_seat_the_party | table_booking_a_bigger_party_strikes_times_and_book_names_day_time_party |
| ride-quote | ride_quote.rs ×2 | options_say_arrival_and_label_the_cheapest_and_fastest | ride_quote_book_turns_the_card_into_the_driver |

Every gallery page has `render` with a demo and a States example, and a `script` that clicks named nodes.

## Uncertain (APIs I could not confirm without a build)

- I checked each method name and signature with rg: `ValueRange` builder, `text_input` setters, `each` with
  `Row<T, K>`, `Overflow`, `inline(true)`, the popover `.open(Signal)`, `checkbox().disabled`, `padding_*`,
  `border_left`, `line_through`, `aria_role_description`, and `Icon` names (Phone and Lock do not exist, so they
  became glyphs). I did not confirm the following:
  - that `flex_grow` and `flex_shrink` are setters on `Text` and `TextInput`, and not only on `Div`;
  - that `IconElement` takes `text_color` and `animation`;
  - that `Image` takes `size` and `radius`.
- Some move closures are passed where `Clone` is required. I believe each captures only `Copy` or `Clone` values,
  but only the compiler can check that.
- Scenario expectations use exact strings: "Book · $1,224.00", "3 min away · arrive 10:02", and
  "This alert would have fired on 1 days, last on Sat 3 Oct". Adjust them if `format_price` or the rows' text
  split differs.
- payment-method-picker: the number field groups itself with `set_text` from a `watch`. The caret may jump to the
  end. If it does, file a gui gap: there is no "replace text and keep the caret" call.
- merchant-badge: the inline badge is a `Display::Flex` + `inline(true)` div. Check that it sits on the text line.

## Engine gaps (for the verifier to file)

- No pointer-kind or touch signal, so product-carousel's compare toggle cannot show itself for touch (it uses
  hover or focus_within).
- No sticky table column (spec-compare: the spec names should stay put while the table scrolls sideways).
- No blur filter for a label swap (product-detail Buy).
- No repeating background for a hatch. Sketch marks stand in (spend-approval's overrun).
- No text-field call that rewrites the text and keeps the caret (payment-method-picker's grouping, the expiry slash).
- chatcn dedupe: commerce `windowed` and `Answer` copy `safety::parts` (B23). `stars` copies product_card's private
  one. Share them once B23 lands.
