//! FOCUS-SELECTOR (D230, issue 594): a highlight move in a menu re-runs
//! the bindings of the two items it leaves and reaches, not every item's.
//! Each row binds `Menu::is_highlighted` as a look would; the bindings of
//! one ArrowDown are the same at 10 and at 100 items, on both paths the
//! highlight takes: focus moving between the items, and the level's own
//! highlight moving while a filter keeps focus. Prints one
//! `FOCUS_SELECTOR-MEASURE` line per case for `tools/score.py --measure`:
//! `cargo test -q --release --locked -p primitives --test menu_highlight_measure -- --nocapture --test-threads=1`.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::print_stdout,
    reason = "a scenario that cannot run is a failed test (two sizes measured, indexed); score reads the measured work"
)]

use gui::app::Scenario;
use gui::events::{Modifiers, NamedKey};
use gui::prelude::*;
use gui::{Color, Dismiss, Element, FocusHandle, Positioning, Side, SideAlign, Signal, div, text};
use primitives::dropdown_menu::{DropdownMenu, DropdownMenuFilter};
use primitives::menu::{Menu, MenuOptions};
use primitives::{Availability, Item};

fn below() -> Positioning {
    Positioning::Anchored {
        side: Side::Bottom,
        align: SideAlign::Start,
        offset: 0.0,
        match_width: false,
        fit_height: false,
    }
}

/// Item `i` of `menu`, its background bound to its highlight.
fn row(menu: Menu, i: usize) -> Element {
    let focus = FocusHandle::new();
    let look = div()
        .width(140.0)
        .height(4.0)
        .background(move || {
            if menu.is_highlighted(focus) {
                Color::BLACK
            } else {
                Color::WHITE
            }
        })
        .child(text(format!("Item {i}")));
    menu.item(look, Item::new((), focus).label(format!("Item {i}")), |()| {
        Dismiss::Close
    })
    .into_element()
}

/// An open dropdown of `n` items, with a filter taking focus when `filter`.
fn page(n: usize, filter: bool) -> Scenario {
    let open = Signal::new(true);
    let field = gui::TextField::new("");
    let mut s = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                let dd = DropdownMenu::new(open, MenuOptions::DEFAULT);
                let menu = dd.menu();
                let rows = move || {
                    let mut kids = Vec::with_capacity(n.saturating_add(1));
                    if filter {
                        kids.push(
                            gui::component::once::component(move || {
                                let f = DropdownMenuFilter::new(menu, field, true, false);
                                f.field(gui::text_input(&field).width(140.0)).into_element()
                            })
                            .into_element(),
                        );
                    }
                    kids.extend((0..n).map(|i| row(menu, i)));
                    kids
                };
                div()
                    .child(dd.trigger(
                        div().width(80.0).height(30.0).child(text("Open")),
                        Availability::Enabled,
                    ))
                    .child(gui::component::show(
                        move || menu.is_open(),
                        move || {
                            gui::deferred_at(below, menu.content(div().width(160.0).children(rows())))
                                .placement(menu.placed())
                        },
                    ))
                    .into_element()
            })
            .into_element()
        },
        400,
        600,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("open");
    // The first item highlighted, then the move measured is the next.
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.settle().expect("first item");
    s
}

/// The work of one ArrowDown from item 0 to item 1: (setups, unmounts, bindings).
fn one_move(n: usize, filter: bool) -> (u64, u64, u64) {
    let mut s = page(n, filter);
    let before = gui::component::stats();
    s.press(NamedKey::ArrowDown, Modifiers::default());
    let frame = s.frame("move").expect("moved");
    let after = gui::component::stats();
    s.settle().expect("settled");
    (
        after.setups.saturating_sub(before.setups),
        after.unmounts.saturating_sub(before.unmounts),
        frame.bindings,
    )
}

/// One ArrowDown at 10 and at 100 items on `path`, printed; equal.
fn measured(path: &str, filter: bool) {
    let mut seen = Vec::new();
    for n in [10_usize, 100] {
        let (setups, unmounts, bindings) = one_move(n, filter);
        println!("FOCUS_SELECTOR-MEASURE {path} n={n}: setups {setups} unmounts {unmounts} bindings {bindings}");
        seen.push((setups, unmounts, bindings));
    }
    assert_eq!(seen[0], seen[1], "{path}: one ArrowDown at 10 and 100 items");
    assert!(seen[0].2 > 0, "{path}: the move re-ran the two items' bindings");
}

#[test]
fn an_item_focus_move_costs_the_same_at_10_and_100_items() {
    measured("item focus", false);
}

#[test]
fn a_move_under_a_filter_costs_the_same_at_10_and_100_items() {
    measured("filter", true);
}
