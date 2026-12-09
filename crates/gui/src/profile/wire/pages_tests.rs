//! D315 (ADR-0051 §3.6): the automatic page, claimed per window by the
//! scopes that hold an [`AutoPage`](super::super::AutoPage), the claim
//! nearest the root winning, the explicit page over all of them.

use std::rc::Rc;

use super::super::site::PageName;
use super::super::{AutoPage, auto_page, page, page_clear};
use super::*;
use crate::component::{dynamic_view, show};
use crate::prelude::*;
use crate::reactive::{Effect, Signal, on_cleanup};
use crate::{Element, div, once, text};

/// A component at `name` that claims its window's page in its setup,
/// labelled `label` while `cleared` is false, and releases it as it
/// unmounts; `inner` is its content.
fn claiming(name: &'static str, label: &'static str, cleared: Signal<bool>, inner: impl IntoElement) -> Element {
    let inner = inner.into_element();
    once::component(move || {
        let claim: Rc<AutoPage> = Rc::new(auto_page());
        let held = Rc::clone(&claim);
        Effect::new(move || {
            if cleared.get() {
                held.clear();
            } else {
                held.name(label);
            }
        });
        on_cleanup(move || drop(claim));
        div().child(inner)
    })
    .named(name)
    .into_element()
}

/// A claim labelled "Inner" three components down (`app>W>W>W>Inner`):
/// deeper than one under a `show` (`app>show>show>Outer`, a control node
/// and its row being scopes of the chain too, as owners are).
fn deep(keep: Signal<bool>) -> Element {
    once::component(move || {
        once::component(move || once::component(move || claiming("Inner", "Inner", keep, text("i"))).named("W3"))
            .named("W2")
    })
    .named("W1")
    .into_element()
}

fn named(name: &'static str) -> Option<PageName> {
    Some(PageName::Named(name))
}

fn window(s: &mut crate::Scenario) -> u64 {
    s.read(|| crate::focus::window_id().get())
}

fn scenario(view: impl Fn() -> Element + Clone + 'static) -> crate::Scenario {
    let mut s = crate::Scenario::measuring(view, 200, 200, 1.0).expect("a scenario");
    if crate::app::cold_check_asked() {
        s.check_cold(true);
    }
    s.settle().expect("settled");
    s
}

/// The page window `s` shows now, as its next record carries it.
fn shown(s: &mut crate::Scenario) -> Option<PageName> {
    let w = window(s);
    shown_page(w)
}

/// A claim made later but nearer the root wins over a nested one made first.
#[test]
fn the_outer_claim_wins_over_a_nested_one_whatever_their_order() {
    let late = Signal::labeled("outer shown", false);
    let keep = Signal::new(false);
    let mut s = scenario(move || {
        div()
            .child(show(
                move || late.get(),
                move || claiming("Outer", "Outer", keep, text("o")),
            ))
            .child(deep(keep))
            .into_element()
    });
    assert_eq!(shown(&mut s), named("Inner"), "the only claim");
    s.act("outer", || late.set(true));
    s.frame("outer").expect("a frame");
    assert_eq!(shown(&mut s), named("Outer"), "nearer the root, though later");
    let record = s.frame("steady").expect("a frame").record;
    assert_eq!(page_name(record.record.page), named("Outer"), "the record carries it");
}

/// The explicit page wins; cleared, the automatic one shows again.
#[test]
fn the_explicit_page_wins_and_clearing_it_falls_back_to_the_claim() {
    let keep = Signal::new(false);
    let mut s = scenario(move || claiming("Outer", "Outer", keep, text("o")));
    assert_eq!(shown(&mut s), named("Outer"));
    s.act("explicit", || page("Explicit"));
    assert_eq!(shown(&mut s), named("Explicit"));
    s.act("clear", page_clear);
    assert_eq!(shown(&mut s), named("Outer"));
}

/// Dropping the winning claim lets the next live one win.
#[test]
fn dropping_the_outer_claim_lets_the_next_live_claim_win() {
    let outer = Signal::labeled("outer shown", true);
    let keep = Signal::new(false);
    let mut s = scenario(move || {
        div()
            .child(show(
                move || outer.get(),
                move || claiming("Outer", "Outer", keep, text("o")),
            ))
            .child(deep(keep))
            .into_element()
    });
    assert_eq!(shown(&mut s), named("Outer"));
    s.act("hide", || outer.set(false));
    s.frame("hidden").expect("a frame");
    assert_eq!(shown(&mut s), named("Inner"));
}

/// A cleared winner means no page: an inner claim never shows through.
#[test]
fn a_cleared_outer_claim_gives_no_page() {
    let cleared = Signal::labeled("cleared", false);
    let keep = Signal::new(false);
    let mut s = scenario(move || claiming("Outer", "Outer", cleared, claiming("Inner", "Inner", keep, text("i"))));
    assert_eq!(shown(&mut s), named("Outer"));
    s.act("clear", || cleared.set(true));
    s.frame("cleared").expect("a frame");
    assert_eq!(shown(&mut s), None);
    s.act("name", || cleared.set(false));
    s.frame("named").expect("a frame");
    assert_eq!(shown(&mut s), named("Outer"));
}

/// Two windows on one thread keep their pages apart (issue 842).
#[test]
fn two_windows_have_independent_pages() {
    let keep = Signal::new(false);
    let mut a = scenario(move || claiming("A", "A", keep, text("a")));
    let mut b = scenario(move || claiming("B", "B", keep, text("b")));
    assert_eq!((shown(&mut a), shown(&mut b)), (named("A"), named("B")));
    a.act("explicit in A", || page("Explicit"));
    a.frame("A").expect("a frame");
    b.frame("B").expect("a frame");
    assert_eq!((shown(&mut a), shown(&mut b)), (named("Explicit"), named("B")));
    let rb = b.frame("B again").expect("a frame").record;
    let ra = a.frame("A again").expect("a frame").record;
    assert_eq!(
        (page_name(ra.record.page), page_name(rb.record.page)),
        (named("Explicit"), named("B"))
    );
    // Outside any window's turn, nothing happens, and it is counted.
    let before = pages_outside();
    page("Nowhere");
    assert_eq!(pages_outside(), before.saturating_add(1));
    assert_eq!((shown(&mut a), shown(&mut b)), (named("Explicit"), named("B")));
}

/// A remount (a new key) keeps the right winner and leaves no claim behind.
#[test]
fn a_remount_keeps_the_right_winner() {
    let key = Signal::labeled("route", 0_u32);
    let keep = Signal::new(false);
    let mut s = scenario(move || {
        dynamic_view(
            move || key.get(),
            move |k| {
                let label = if *k == 0 { "Home" } else { "Data" };
                claiming("Page", label, keep, claiming("Nested", "Nested", keep, text("n")))
            },
        )
        .into_element()
    });
    assert_eq!(shown(&mut s), named("Home"));
    s.act("route", || key.set(1));
    s.frame("remounted").expect("a frame");
    assert_eq!(shown(&mut s), named("Data"));
    let w = window(&mut s);
    assert_eq!(claims_of(w), 2, "one outer and one nested claim live, none left behind");
}

/// A steady frame reads one cell: with claims live, it allocates what it
/// allocates with the profile off.
#[test]
fn a_steady_frame_with_claims_allocates_nothing_more() {
    let keep = Signal::new(false);
    let view = move || claiming("Outer", "Outer", keep, claiming("Inner", "Inner", keep, text("i")));
    let steady = |on: bool| {
        super::super::enable(on);
        // A cold check makes a profile of its own each frame (a fresh
        // engine piece, class 12): that is the check's, not a frame's.
        let mut s = crate::Scenario::measuring(view, 200, 200, 1.0).expect("a scenario");
        s.check_cold(false);
        s.settle().expect("settled");
        for _ in 0..3 {
            s.frame("warm").expect("a frame");
        }
        let ((), n) = crate::heap::allocations(|| {
            s.frame("steady").expect("a frame");
        });
        drop(s);
        super::super::enable(true);
        n
    };
    let off = steady(false);
    let on = steady(true);
    assert_eq!(on, off, "a steady frame's page costs no allocation (D300)");
}
