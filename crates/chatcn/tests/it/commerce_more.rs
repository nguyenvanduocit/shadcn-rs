//! Commerce scenario tests, second half of B24: price-watch, promo-applied, payment-method-picker, merchant-badge,
//! refund-request, shopping-list, hotel-card, flight-options, table-booking, ride-quote. Named
//! `<element>_<what it proves>`.

#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use std::cell::RefCell;
use std::rc::Rc;

use chatcn::commerce as m;
use chatcn::generative_ui::ActionReply;

use crate::support::*;

type Replies = Rc<RefCell<Vec<ActionReply>>>;

fn replies() -> Replies {
    Rc::new(RefCell::new(Vec::new()))
}

// --- price watch ------------------------------------------------------------------------------------------------

fn history() -> Vec<m::PricePoint> {
    [
        ("2026-10-01", 249.0),
        ("2026-10-03", 199.0),
        ("2026-10-05", 229.0),
        ("2026-10-07", 239.0),
    ]
    .into_iter()
    .map(|(d, p)| m::PricePoint::new(d, p))
    .collect()
}

#[test]
fn price_watch_says_how_often_the_alert_would_fire_and_warns_when_never() {
    let mut s = mount(|| m::price_watch(m::PriceWatchProps::new("Halcyon H2", history()).default_target(Some(200.0))));
    assert_eq!(
        text_in(&s, "price-watch-hits").as_deref(),
        Some("This alert would have fired on 1 days, last on Sat 3 Oct")
    );
    click(&mut s, "price-watch-lower");
    click(&mut s, "price-watch-lower");
    click(&mut s, "price-watch-lower");
    click(&mut s, "price-watch-lower");
    click(&mut s, "price-watch-lower");
    click(&mut s, "price-watch-lower");
    click(&mut s, "price-watch-lower");
    click(&mut s, "price-watch-lower");
    click(&mut s, "price-watch-lower");
    assert!(shows(
        &s,
        "This price has not been seen in the history. The alert may never fire."
    ));
}

#[test]
fn price_watch_watches_once_then_offers_stop() {
    let log = replies();
    let keep = log.clone();
    let mut s = mount(move || {
        m::price_watch(
            m::PriceWatchProps::new("Halcyon H2", history())
                .default_target(Some(200.0))
                .on_watch(move |_, r| keep.borrow_mut().push(r)),
        )
    });
    click(&mut s, "price-watch-action");
    click(&mut s, "price-watch-action");
    assert_eq!(log.borrow().len(), 1);
    let reply = log.borrow()[0];
    act(&mut s, || reply.done(None));
    assert!(shows(&s, "Stop watching"));
    assert!(shows(&s, "Watching. We'll tell you when it drops to $200.00"));
}

// --- promo applied ----------------------------------------------------------------------------------------------

#[test]
fn promo_applied_found_code_becomes_a_ticket_and_the_total_drops() {
    let mut s = mount(|| {
        m::promo_applied(m::PromoAppliedProps::new(138.0).suggestions(vec![m::Promo::new(
            "TRAIL15",
            "15% off outdoor gear",
            20.7,
        )]))
    });
    assert!(!has(&s, "promo-applied-ticket"));
    click(&mut s, "promo-applied-use");
    assert!(has(&s, "promo-applied-ticket"));
    assert_eq!(text_in(&s, "promo-applied-state").as_deref(), Some("Applied"));
    let heard = heard(&mut s);
    assert!(
        heard
            .iter()
            .any(|h| h.label.as_deref() == Some("You pay $117.30, Was $138.00"))
    );
}

#[test]
fn promo_applied_short_order_stays_pending_and_says_how_much_more() {
    let s = mount(|| {
        m::promo_applied(m::PromoAppliedProps::new(138.0).default_promo(Some(
            m::Promo::new("BIG25", "$25 off over $150", 25.0).min_spend(Some(150.0)),
        )))
    });
    assert_eq!(text_in(&s, "promo-applied-state").as_deref(), Some("Pending"));
    assert!(shows(&s, "Add $12.00 more to use this code"));
}

// --- payment method picker --------------------------------------------------------------------------------------

fn wallet() -> Vec<m::PaymentMethod> {
    vec![
        m::PaymentMethod::new("old", m::MethodKind::Card, "Mastercard")
            .last4(Some("4444".to_owned()))
            .expiry(Some("09/26".to_owned())),
        m::PaymentMethod::new("visa", m::MethodKind::Card, "Visa")
            .last4(Some("4242".to_owned()))
            .expiry(Some("12/26".to_owned())),
    ]
}

#[test]
fn payment_method_picker_skips_the_expired_card_and_pay_names_amount_and_method() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let keep = log.clone();
    let mut s = mount_sized(640, 600, move || {
        m::payment_method_picker(
            m::PaymentMethodPickerProps::new(wallet(), 164.5)
                .today(Some("2026-11-19".to_owned()))
                .on_pay(move |id, r| keep.borrow_mut().push((id, r))),
        )
    });
    assert!(shows(&s, "Expired 09/26. Update it in your wallet to use it again."));
    assert!(shows(&s, "Expires 12/26"));
    assert!(shows(&s, "Pay $164.50 with Visa ending 4242"));
    click(&mut s, "payment-method-picker-pay");
    assert_eq!(log.borrow().len(), 1);
    let (id, reply) = log.borrow()[0].clone();
    assert_eq!(id, "visa");
    act(&mut s, || reply.failed("Your bank declined the payment."));
    assert!(shows(&s, "Your bank declined the payment. Nothing was charged."));
}

// --- merchant badge ---------------------------------------------------------------------------------------------

#[test]
fn merchant_badge_names_its_trust_and_opens_the_card_with_the_split_site() {
    let mut s = mount(|| {
        m::merchant_badge(
            m::MerchantBadgeProps::new("Northfold Supply")
                .domain(Some("shop.northfold.co".to_owned()))
                .trust(m::Trust::Verified),
        )
    });
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("About Northfold Supply, Verified"))
    );
    click(&mut s, "merchant-badge");
    assert!(has(&s, "merchant-badge-site"));
    assert!(shows(&s, "shop."));
    assert!(shows(&s, "northfold.co"));
}

#[test]
fn merchant_badge_warning_says_check_this_store() {
    let s = mount(|| {
        m::merchant_badge(
            m::MerchantBadgeProps::new("Northfold Outlet")
                .trust(m::Trust::Warning)
                .warning(Some("Registered 9 days ago.".to_owned()))
                .layout(m::MerchantLayout::Card),
        )
    });
    assert!(shows(&s, "Check this store"));
    assert!(has(&s, "merchant-badge-warning"));
    assert!(shows(&s, "Registered 9 days ago."));
}

// --- refund request ---------------------------------------------------------------------------------------------

#[test]
fn refund_request_takes_postage_off_for_buyer_reasons_and_names_the_amount() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let keep = log.clone();
    let mut s = mount_sized(640, 800, move || {
        m::refund_request(
            m::RefundRequestProps::new("NF-20418", vec![m::RefundItem::new("tarn", "Tarn 22 L", 138.0, 1)])
                .return_postage(6.95)
                .default_quantities([("tarn".to_owned(), 1)].into_iter().collect())
                .default_reason(Some("too-small".to_owned()))
                .on_submit(move |req, r| keep.borrow_mut().push((req, r))),
        )
    });
    assert!(has(&s, "refund-request-postage"));
    assert!(shows(&s, "Request refund of $131.05"));
    click(&mut s, "refund-request-submit");
    assert_eq!(log.borrow().len(), 1);
    let (req, reply) = log.borrow()[0].clone();
    assert_eq!(req.items, vec![("tarn".to_owned(), 1)]);
    assert!((req.amount - 131.05).abs() < 1e-9);
    act(&mut s, || reply.done(None));
    assert!(shows(&s, "Requested. We'll email a label."));
}

#[test]
fn refund_request_tracker_marks_the_last_step_current() {
    let s = mount(|| {
        m::refund_request(m::RefundRequestProps::new("NF-1", Vec::new()).steps(vec![
            m::RefundStep::new(m::RefundStatus::Requested),
            m::RefundStep::new(m::RefundStatus::Approved),
        ]))
    });
    assert_eq!(count(&s, "refund-request-step"), 2);
    assert!(shows(&s, "Approved"));
}

// --- shopping list ----------------------------------------------------------------------------------------------

#[test]
fn shopping_list_ticking_counts_done_and_buy_sends_what_is_left() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let keep = log.clone();
    let mut s = mount_sized(640, 600, move || {
        m::shopping_list(
            m::ShoppingListProps::new(vec![
                m::ShoppingItem::new("a", "Leeks").price(Some(1.8)),
                m::ShoppingItem::new("b", "Feta").price(Some(2.5)),
            ])
            .on_buy(move |items, r| keep.borrow_mut().push((items, r))),
        )
    });
    assert_eq!(text_in(&s, "shopping-list-count").as_deref(), Some("0 of 2 done"));
    click(&mut s, "shopping-list-item-box");
    assert_eq!(text_in(&s, "shopping-list-count").as_deref(), Some("1 of 2 done"));
    click(&mut s, "shopping-list-buy");
    assert_eq!(log.borrow().len(), 1);
    assert_eq!(
        log.borrow()[0].0.iter().map(|i| i.id.clone()).collect::<Vec<_>>(),
        vec!["b".to_owned()]
    );
}

// --- hotel card -------------------------------------------------------------------------------------------------

#[test]
fn hotel_card_says_where_you_stand_on_cancelling_and_opens_the_sums() {
    let mut s = mount_sized(640, 700, || {
        m::hotel_card(
            m::HotelCardProps::new("Casa do Miradouro", "2026-11-19", "2026-11-22", 186.0)
                .taxes(54.6)
                .now(Some("2026-11-16T10:00".to_owned()))
                .cancellation(vec![
                    m::CancelPhase::new("2026-11-15T23:59", m::Refund::Full),
                    m::CancelPhase::new("2026-11-18T12:00", m::Refund::Partial),
                ]),
        )
    });
    assert_eq!(
        text_in(&s, "hotel-card-standing").as_deref(),
        Some("Half refund until Wed 18 Nov, 12:00")
    );
    assert!(!has(&s, "hotel-card-sums"));
    click(&mut s, "hotel-card-total");
    assert!(has(&s, "hotel-card-sums"));
    assert!(shows(&s, "$612.60"));
}

// --- flight options ---------------------------------------------------------------------------------------------

#[test]
fn flight_options_picking_a_flight_opens_its_fares_and_book_names_the_total() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let keep = log.clone();
    let mut s = mount_sized(720, 800, move || {
        m::flight_options(
            m::FlightOptionsProps::new(
                "Lisbon to San Francisco",
                vec![
                    m::FlightOption::new("tap", "TAP", ("LIS", "10:05"), ("SFO", "13:40"), 935)
                        .fares(vec![m::Fare::new("tap-light", "Light", 612.0)]),
                ],
            )
            .travellers(2)
            .on_book(move |sel, r| keep.borrow_mut().push((sel, r))),
        )
    });
    assert!(!has(&s, "flight-options-fares"));
    click(&mut s, "flight-options-option");
    assert!(has(&s, "flight-options-fares"));
    assert!(shows(&s, "Book · $1,224.00"));
    click(&mut s, "flight-options-book");
    assert_eq!(log.borrow()[0].0, m::FlightSelection::new("tap", "tap-light"));
}

// --- table booking ----------------------------------------------------------------------------------------------

#[test]
fn table_booking_a_bigger_party_strikes_times_and_book_names_day_time_party() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let keep = log.clone();
    let mut s = mount_sized(640, 700, move || {
        m::table_booking(
            m::TableBookingProps::new(
                m::Restaurant::new("Casa Loureiro"),
                vec![m::BookingDay::new(
                    "2026-11-19",
                    vec![m::Slot::new("19:00", 6), m::Slot::new("20:00", 2)],
                )],
            )
            .default_party(2)
            .default_selection(Some(m::TableSelection::new("2026-11-19", "20:00")))
            .on_book(move |req, a| keep.borrow_mut().push((req, a))),
        )
    });
    assert!(shows(&s, "Book Thu 19 Nov, 20:00 for 2"));
    click(&mut s, "commerce-stepper-plus");
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("20:00, too small for 3"))
    );
    assert!(shows(&s, "Book"));
    click(&mut s, "table-booking-time");
    click(&mut s, "table-booking-book");
    assert_eq!(log.borrow().len(), 1);
    let (req, answer) = log.borrow()[0].clone();
    assert_eq!((req.time.as_str(), req.party), ("19:00", 3));
    act(&mut s, || answer.done(Some("CL-7Q2M".to_owned())));
    assert!(shows(&s, "Booked. Reference CL-7Q2M"));
}

// --- ride quote -------------------------------------------------------------------------------------------------

#[test]
fn ride_quote_book_turns_the_card_into_the_driver() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let keep = log.clone();
    let mut s = mount_sized(640, 700, move || {
        m::ride_quote(
            m::RideQuoteProps::new(
                m::Place::new("Rua da Prata 112"),
                m::Place::new("Lisbon Airport"),
                vec![m::RideOption::new("x", "Comfort", 3, 19, 17.9)],
            )
            .now(Some("09:40".to_owned()))
            .on_request(move |o, a| keep.borrow_mut().push((o, a)))
            .on_cancel(|| {}),
        )
    });
    assert!(shows(&s, "3 min away · arrive 10:02"));
    click(&mut s, "ride-quote-book");
    let (option, answer) = log.borrow()[0].clone();
    assert_eq!(option.id, "x");
    act(&mut s, || {
        answer.done(Some(m::RideDriver::new("Marta", "Silver Corolla", "AX-21-PL")))
    });
    assert!(has(&s, "ride-quote-driver"));
    assert!(shows(&s, "AX-21-PL"));
    click(&mut s, "ride-quote-cancel");
    assert!(!has(&s, "ride-quote-driver"));
}
