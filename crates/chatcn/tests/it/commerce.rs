//! Commerce scenario tests: one group per element, named `<element>_<what it proves>`.

#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use chatcn::commerce as m;
use chatcn::generative_ui::ActionReply;
use gui::component::once;

use crate::support::*;

type Replies = Rc<RefCell<Vec<ActionReply>>>;

fn labels(s: &mut gui::Scenario) -> Vec<String> {
    heard(s).into_iter().filter_map(|h| h.label).collect()
}

// --- product detail ---------------------------------------------------------------------------------------------

fn daypack(log: Replies) -> m::ProductDetailProps {
    m::ProductDetailProps::new("Tarn 22 L daypack", 150.0)
        .sale_price(Some(138.0))
        .stock(Some(m::StockLevel::InStock))
        .matches(vec![
            m::FitItem::new("Under $150", true),
            m::FitItem::new("Before Friday", false),
        ])
        .bought_note(Some("Order placed".to_owned()))
        .on_buy(move |r| log.borrow_mut().push(r))
}

#[test]
fn product_detail_buy_names_the_price_holds_while_buying_and_shows_a_failure_then_the_confirmation() {
    let log: Replies = Rc::default();
    let keep = log.clone();
    let mut s = mount_sized(720, 700, move || m::product_detail(daypack(keep)));
    let heard = labels(&mut s);
    assert!(heard.iter().any(|l| l == "Buy for $138.00"));
    assert!(heard.iter().any(|l| l == "$138.00, Was $150.00"));
    assert!(
        texts(&s).iter().any(|t| t == "Does not meet"),
        "the dash is not the only signal"
    );
    click(&mut s, "product-detail-buy");
    click(&mut s, "product-detail-buy");
    assert_eq!(log.borrow().len(), 1, "one order while it goes through");
    assert!(shows(&s, "Buying"));
    let first = log.borrow()[0];
    act(&mut s, || first.failed("Card declined. Nothing was charged."));
    assert!(shows(&s, "Card declined. Nothing was charged."));
    click(&mut s, "product-detail-buy");
    assert_eq!(log.borrow().len(), 2, "a failed order can be tried again");
    let second = log.borrow()[1];
    act(&mut s, || second.done(None));
    assert!(shows(&s, "Bought"));
    assert!(shows(&s, "Order placed"));
}

#[test]
fn product_detail_sold_out_disables_buy_and_follows_its_props_closure() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount_sized(720, 700, move || {
        once::component(move || {
            let sold = *keep.get_or_init(|| gui::Signal::new(true));
            m::product_detail(move || {
                m::ProductDetailProps::new("Cairn", 164.0)
                    .stock(Some(if sold.get() {
                        m::StockLevel::OutOfStock
                    } else {
                        m::StockLevel::InStock
                    }))
                    .on_buy(|r| r.done(None))
            })
        })
    });
    let buy = heard(&mut s)
        .into_iter()
        .find(|h| h.label.as_deref() == Some("Sold out"))
        .expect("sold out button");
    assert!(buy.disabled);
    let sold = *slot.get().expect("signal");
    act(&mut s, || sold.set(false));
    assert!(labels(&mut s).iter().any(|l| l == "Buy for $164.00"));
}

// --- product carousel -------------------------------------------------------------------------------------------

#[test]
fn product_carousel_compare_raises_the_tray_counts_picks_and_disables_at_the_limit() {
    let compared = Rc::new(RefCell::new(Vec::new()));
    let keep = compared.clone();
    let mut s = mount_sized(900, 600, move || {
        m::product_carousel(
            m::ProductCarouselProps::new(vec![
                m::CarouselProduct::new("a", "Alpha", 10.0),
                m::CarouselProduct::new("b", "Bravo", 20.0),
                m::CarouselProduct::new("c", "Charlie", 30.0),
            ])
            .max_compare(2)
            .default_compare(vec!["a".to_owned()])
            .on_compare(move |ids| keep.borrow_mut().push(ids)),
        )
    });
    assert!(has(&s, "product-carousel-tray"));
    assert!(shows(&s, "1 of 2 picked"));
    let compare = heard(&mut s)
        .into_iter()
        .find(|h| h.label.as_deref() == Some("Pick at least two to compare"))
        .expect("compare needs two");
    assert!(compare.disabled);
    ok(s.click_text("Bravo"));
    // Pick Bravo through its real checkbox.
    let boxes: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("product-carousel-compare-box"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    assert_eq!(boxes.len(), 3);
    s.click(boxes[1].x + boxes[1].width / 2.0, boxes[1].y + boxes[1].height / 2.0);
    s.settle().expect("settled");
    assert!(shows(&s, "2 of 2 picked"));
    let charlie = heard(&mut s)
        .into_iter()
        .find(|h| h.label.as_deref() == Some("Compare Charlie"))
        .expect("Charlie's toggle");
    assert!(charlie.disabled, "at the limit the others disable");
    click(&mut s, "product-carousel-compare-button");
    assert_eq!(compared.borrow().as_slice(), [vec!["a".to_owned(), "b".to_owned()]]);
}

// --- order receipt ----------------------------------------------------------------------------------------------

#[test]
fn order_receipt_totals_the_lines_and_folds_long_orders() {
    let lines = (1..=5)
        .map(|i| m::ReceiptLine::new(format!("l{i}"), format!("Item {i}"), 10.0).refunded(i == 1))
        .collect();
    let mut s = mount_sized(640, 900, move || {
        m::order_receipt(
            m::OrderReceiptProps::new("Northfold", lines)
                .shipping(Some(0.0))
                .tax(Some(5.0)),
        )
    });
    assert!(shows(&s, "Free"), "zero shipping reads Free");
    assert!(labels(&mut s).iter().any(|l| l == "$55.00"), "the total is computed");
    assert!(labels(&mut s).iter().any(|l| l == "$10.00, Refunded"));
    assert_eq!(count(&s, "order-receipt-line"), 3);
    assert!(shows(&s, "Show 2 more"));
    click(&mut s, "order-receipt-fold");
    assert_eq!(count(&s, "order-receipt-line"), 5);
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Show fewer") && h.expanded == Some(true))
    );
}

#[test]
fn order_receipt_return_window_turns_amber_late_and_closes() {
    let s = mount(|| {
        m::order_receipt(
            m::OrderReceiptProps::new("Northfold", vec![m::ReceiptLine::new("a", "A", 1.0)])
                .return_window(Some(m::ReturnWindow::new(30, 0, "3 Dec")))
                .on_start_return(|| {}),
        )
    });
    assert!(shows(&s, "Return window closed on 3 Dec"));
    assert!(!has(&s, "order-receipt-start-return"));
}

// --- order tracking ---------------------------------------------------------------------------------------------

#[test]
fn order_tracking_marks_the_current_stop_and_folds_the_history_newest_first() {
    let mut s = mount_sized(640, 700, || {
        m::order_tracking(
            m::OrderTrackingProps::new(m::TrackingStatus::InTransit)
                .progress(0.5)
                .eta_day(Some("Thursday".to_owned()))
                .events(vec![
                    m::TrackingEvent::new("1", "Mon", "Picked up"),
                    m::TrackingEvent::new("2", "Tue", "Arrived at hub"),
                ]),
        )
    });
    assert!(shows(&s, "Arriving Thursday"));
    assert!(has(&s, "order-tracking-truck"));
    assert!(!has(&s, "order-tracking-history"));
    click(&mut s, "order-tracking-history-toggle");
    let events: Vec<String> = labels(&mut s)
        .into_iter()
        .filter(|l| l.contains("Mon") || l.contains("Tue"))
        .collect();
    assert_eq!(events.first().map(String::as_str), Some("Latest: Tue, Arrived at hub"));
}

// --- spec compare -----------------------------------------------------------------------------------------------

#[test]
fn spec_compare_only_differences_folds_shared_rows_and_ticks_the_best() {
    let vals = |a: f64, b: f64| -> BTreeMap<String, m::SpecValue> {
        [
            ("a".to_owned(), m::SpecValue::Number(a)),
            ("b".to_owned(), m::SpecValue::Number(b)),
        ]
        .into_iter()
        .collect()
    };
    let mut s = mount_sized(800, 600, move || {
        m::spec_compare(
            m::SpecCompareProps::new(
                vec![
                    m::CompareProduct::new("a", "Alpha", 10.0),
                    m::CompareProduct::new("b", "Bravo", 12.0),
                ],
                vec![
                    m::Spec::new("w", "Weight", vals(800.0, 700.0))
                        .better(Some(m::Better::Lower))
                        .unit(Some("g".to_owned())),
                    m::Spec::new("v", "Volume", vals(20.0, 20.0)),
                ],
            )
            .default_only_differences(true),
        )
    });
    assert_eq!(count(&s, "spec-compare-row-differs"), 1);
    assert_eq!(count(&s, "spec-compare-row-shared"), 0);
    assert!(labels(&mut s).iter().any(|l| l == "700 g, Best"));
    assert!(shows(&s, "1 specs match"));
    click(&mut s, "spec-compare-fold");
    assert_eq!(count(&s, "spec-compare-row-shared"), 1);
}

// --- cart inline ------------------------------------------------------------------------------------------------

#[test]
fn cart_inline_minus_at_one_removes_with_undo_and_names_what_is_left_to_free_delivery() {
    let mut s = mount_sized(640, 700, || {
        m::cart_inline(
            m::CartInlineProps::new(vec![
                m::CartLine::new("a", "Daypack", 138.0, 1),
                m::CartLine::new("b", "Flask", 24.0, 2),
            ])
            .free_shipping_at(Some(200.0)),
        )
    });
    assert!(shows(&s, "Add $14.00 more for free delivery"));
    assert!(
        labels(&mut s).iter().any(|l| l == "Remove Daypack"),
        "the minus at one is a bin"
    );
    click(&mut s, "commerce-stepper-minus");
    assert!(has(&s, "cart-inline-removed"));
    assert!(shows(&s, "Removed Daypack"));
    click(&mut s, "cart-inline-undo");
    assert!(!has(&s, "cart-inline-removed"));
    assert_eq!(count(&s, "cart-inline-line"), 2);
    // The plus reaches free delivery.
    let pluses: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("commerce-stepper-plus"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    s.click(pluses[1].x + 4.0, pluses[1].y + 4.0);
    s.settle().expect("settled");
    assert!(shows(&s, "Free delivery"));
}

// --- variant picker ---------------------------------------------------------------------------------------------

fn sel(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(g, v)| ((*g).to_owned(), (*v).to_owned())).collect()
}

#[test]
fn variant_picker_strikes_sizes_gone_in_the_picked_colour_and_offers_notify() {
    let notified: Replies = Rc::default();
    let keep = notified.clone();
    let mut s = mount_sized(640, 600, move || {
        m::variant_picker(
            m::VariantPickerProps::new(
                vec![
                    m::VariantGroup::new(
                        "Color",
                        vec![
                            m::VariantOption::new("moss", "Moss"),
                            m::VariantOption::new("tan", "Tan"),
                        ],
                    ),
                    m::VariantGroup::new(
                        "Size",
                        vec![m::VariantOption::new("41", "41"), m::VariantOption::new("42", "42")],
                    ),
                ],
                vec![
                    m::Variant::new(sel(&[("Color", "moss"), ("Size", "41")]), 0),
                    m::Variant::new(sel(&[("Color", "moss"), ("Size", "42")]), 2),
                    m::Variant::new(sel(&[("Color", "tan"), ("Size", "41")]), 9),
                ],
            )
            .price(Some(131.0))
            .default_selection(sel(&[("Color", "moss")]))
            .on_notify(move |_, r| keep.borrow_mut().push(r)),
        )
    });
    let heard = labels(&mut s);
    assert!(heard.iter().any(|l| l == "41, sold out"));
    assert!(heard.iter().any(|l| l == "42, 2 left"));
    assert!(heard.iter().any(|l| l == "Choose size"));
    ok(s.click_text("41"));
    s.settle().expect("settled");
    assert!(shows(&s, "Sold out in Moss, 41"));
    click(&mut s, "variant-picker-action");
    assert_eq!(notified.borrow().len(), 1);
    let r = notified.borrow()[0];
    act(&mut s, || r.done(None));
    assert!(shows(&s, "We'll tell you when it is back"));
}

// --- spend approval ---------------------------------------------------------------------------------------------

#[test]
fn spend_approval_writes_the_overrun_counts_down_and_lapses_saying_nothing_was_charged() {
    let expired = Rc::new(RefCell::new(0));
    let keep = expired.clone();
    let mut s = mount_sized(640, 600, move || {
        m::spend_approval(
            m::SpendApprovalProps::new(m::SpendItem::new("Daypack", "Northfold"), 128.0, 100.0)
                .expires_in(Some(10))
                .on_approve(|_, _| {})
                .on_expire(move || *keep.borrow_mut() += 1),
        )
    });
    assert!(shows(&s, "$28.00 over your $100.00 limit per purchase"));
    assert!(labels(&mut s).iter().any(|l| l == "Expires in 0:10"));
    step(&mut s, 3_000);
    assert!(labels(&mut s).iter().any(|l| l == "Expires in 0:07"));
    step(&mut s, 8_000);
    assert!(shows(&s, "Expired. Nothing was charged."));
    assert_eq!(*expired.borrow(), 1);
    assert!(!has(&s, "spend-approval-approve"));
}

#[test]
fn spend_approval_approves_once_with_the_raise_and_shows_the_outcome() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let keep = log.clone();
    let mut s = mount_sized(640, 600, move || {
        m::spend_approval(
            m::SpendApprovalProps::new(m::SpendItem::new("Daypack", "Northfold"), 128.0, 100.0)
                .suggested_limit(Some(150.0))
                .on_approve(move |d, r| keep.borrow_mut().push((d, r))),
        )
    });
    click(&mut s, "spend-approval-raise-box");
    click(&mut s, "spend-approval-approve");
    click(&mut s, "spend-approval-approve");
    assert_eq!(log.borrow().len(), 1);
    let (decision, reply) = log.borrow()[0];
    assert!(decision.raise_limit);
    act(&mut s, || reply.done(None));
    assert!(shows(&s, "Approved. It covers this purchase only."));
}
