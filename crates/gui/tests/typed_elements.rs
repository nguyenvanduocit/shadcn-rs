//! Typed containers on the element path (ADR-0027, L2): `row`, `column`
//! and `stack` mounted through the layout pass (`layout/patch.rs`), their
//! slots on the elements, and `Lay::each` / `show` / `dynamic_view` rows
//! in the run-once control nodes. Every frame is checked against a cold
//! build (`Scenario::check_cold`: layout, identity referee), and the
//! generator compares each state with the same state built statically (no
//! control node), an oracle that shares no row bookkeeping with the live
//! path.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test harness: small numbers, and a failure is a failed test"
)]

use std::cell::Cell;
use std::rc::Rc;

use gui::app::Scenario;
use gui::layout::Frame;
use gui::layout::engine::Align;
use gui::prelude::*;
use gui::{Element, IntoElement, Reverse, Signal, column, div, row, stack, text};

/// `view` under a root box (the root takes the window's size, as CSS's
/// root element does), every frame checked against a cold build.
fn scenario(view: impl Fn() -> Element + Clone + 'static, w: u32) -> Scenario {
    let mut s = Scenario::measuring(move || div().child(view()).into_element(), w, 200, 1.0).unwrap();
    s.check_cold(true);
    s.settle().unwrap();
    s
}

/// The named boxes of the frame, in document order: (name, x, y, w, h).
fn named(f: &Frame) -> Vec<(&'static str, [f32; 4])> {
    f.nodes
        .iter()
        .filter_map(|n| {
            let b = n.bounds(gui::inspect::OUTSIDE);
            n.name.map(|name| (name, [b.x, b.y, b.width, b.height]))
        })
        .collect()
}

fn at(f: &Frame, name: &str) -> [f32; 4] {
    named(f)
        .into_iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no box {name}: {:?}", named(f)))
        .1
}

fn bar(name: &'static str, w: f32) -> gui::Div {
    div().width(w).height(10.0).named(name)
}

#[test]
fn a_retained_layer_remeasures_its_hug_row_after_a_label_edit() {
    let label = Signal::new("a");
    let mut s = scenario(
        move || {
            gui::deferred(
                gui::Positioning::At { x: 0.0, y: 0.0 },
                column(|c| {
                    c.hug(
                        row(|r| {
                            r.hug(gui::text_bound(move || label.get().to_owned()));
                        })
                        .padding_y(move || if label.get() == "a" { 0.0 } else { 2.0 })
                        .named("label row"),
                    );
                })
                .padding_x(move || if label.get() == "a" { 0.0 } else { 3.0 }),
            )
            .into_element()
        },
        400,
    );
    let before = at(s.last(), "label row")[2];
    s.act("rename", || label.set("a much longer label"));
    s.frame("renamed").unwrap();
    assert!(at(s.last(), "label row")[2] > before);
}

#[test]
fn a_row_lays_its_slots_out_through_the_layout_pass() {
    let mut s = scenario(
        || {
            row(|r| {
                r.fixed(40.0, bar("fixed", 5.0));
                r.fill(1.0, div().height(10.0).named("fill"));
                r.hug(bar("hug", 30.0));
                r.spacer();
                let _ = r.fit(1.0, bar("fit", 50.0)).max(20.0);
            })
            .width(300.0)
            .named("row")
            .into_element()
        },
        400,
    );
    let f = s.last();
    assert_eq!(at(f, "fixed")[2], 40.0);
    assert_eq!(at(f, "hug")[2], 30.0);
    assert_eq!(at(f, "fit")[2], 20.0);
    assert_eq!(at(f, "fill")[2], 300.0 - 40.0 - 30.0 - 20.0);
    assert_eq!(at(f, "fit")[0], 280.0);
    s.act("again", || {});
    let _ = s.frame("again").unwrap();
}

#[test]
fn a_column_a_stack_and_reverse_mount_typed() {
    let s = scenario(
        || {
            column(|c| {
                c.hug(
                    row(|r| {
                        r.fixed(10.0, bar("a", 10.0));
                        r.fixed(20.0, bar("b", 20.0));
                    })
                    .reverse()
                    .width(100.0),
                );
                c.hug(stack(|st| {
                    st.child(
                        gui::layout::engine::Place {
                            x: Align::End,
                            y: Align::Start,
                        },
                        bar("corner", 8.0),
                    );
                    st.matching(div().named("under"));
                    st.child(
                        gui::layout::engine::Place {
                            x: Align::Start,
                            y: Align::Start,
                        },
                        bar("sizer", 60.0),
                    );
                }));
            })
            .into_element()
        },
        300,
    );
    let f = s.last();
    assert_eq!(at(f, "a")[0], 90.0);
    assert_eq!(at(f, "b")[0], 70.0);
    // The stack stretched across the column (300): the corner at its end.
    assert_eq!(at(f, "corner")[0], 292.0);
    assert_eq!(at(f, "under")[2], 300.0);
}

/// Rows keyed by `each`, each in the slot its view gave: a reorder moves
/// them with their slots, a duplicate key is shown twice, and every frame
/// equals a cold build.
#[test]
fn each_rows_take_their_own_slots_and_follow_a_reorder() {
    let items = Signal::new(vec![1_u32, 2, 3]);
    let ran = Rc::new(Cell::new(0_u32));
    let counted = Rc::clone(&ran);
    let mut s = scenario(
        move || {
            let counted = Rc::clone(&counted);
            row(move |r| {
                r.fixed(10.0, bar("head", 10.0));
                let counted = Rc::clone(&counted);
                r.each(
                    move || items.get(),
                    |i| *i,
                    move |r, row| {
                        counted.set(counted.get() + 1);
                        let k = row.key();
                        let name: &'static str = ["", "one", "two", "three", "four"][k as usize];
                        if k == 2 {
                            r.fill(1.0, div().height(10.0).named(name));
                        } else {
                            r.fixed(f32::from(k as u8) * 10.0, bar(name, 1.0));
                        }
                    },
                );
            })
            .width(200.0)
            .into_element()
        },
        300,
    );
    let f = s.last();
    assert_eq!(at(f, "one"), [10.0, 0.0, 10.0, 10.0]);
    assert_eq!(at(f, "two")[2], 200.0 - 10.0 - 10.0 - 30.0);
    assert_eq!(at(f, "three")[0], 170.0);
    let mounted = ran.get();
    s.act("reorder", || items.set(vec![3, 1, 2]));
    let f = s.frame("reorder").unwrap();
    let _ = f;
    let f = s.last();
    assert_eq!(at(f, "three")[0], 10.0);
    assert_eq!(at(f, "one")[0], 40.0);
    assert_eq!(at(f, "two")[0], 50.0);
    assert_eq!(ran.get(), mounted, "a kept key's view does not run again");
    // A duplicate key: both shown, each in its slot.
    s.act("duplicate", || items.set(vec![1, 1, 2]));
    let r = s.frame("duplicate").unwrap();
    assert_eq!(r.duplicate_keys.len(), 1);
    let ones: Vec<_> = named(s.last()).into_iter().filter(|(n, _)| *n == "one").collect();
    assert_eq!(ones.len(), 2, "{ones:?}");
    assert_eq!(ones[1].1[0], 20.0);
}

/// `show` under a fill: the branch's fill takes what is left while it
/// shows, the other branch's spacer while it does not.
#[test]
fn a_show_toggle_under_a_fill_lays_the_row_out_again() {
    let open = Signal::new(true);
    let mut s = scenario(
        move || {
            row(move |r| {
                r.hug(bar("left", 30.0));
                r.show(
                    move || open.get(),
                    |r| {
                        r.fill(1.0, div().height(10.0).named("rest"));
                    },
                )
                .or_else(|r| r.spacer());
                r.hug(bar("right", 30.0));
            })
            .width(200.0)
            .into_element()
        },
        300,
    );
    assert_eq!(at(s.last(), "rest")[2], 140.0);
    assert_eq!(at(s.last(), "right")[0], 170.0);
    s.act("close", || open.set(false));
    let _ = s.frame("close").unwrap();
    assert!(named(s.last()).iter().all(|(n, _)| *n != "rest"));
    assert_eq!(at(s.last(), "right")[0], 170.0);
    s.act("open", || open.set(true));
    let _ = s.frame("open").unwrap();
    assert_eq!(at(s.last(), "rest")[2], 140.0);
}

/// `dynamic_view` changes the slot kind with its key, and a row's view may
/// emit several slots, or none.
#[test]
fn dynamic_view_and_several_slots_per_row() {
    let which = Signal::new(0_u32);
    let mut s = scenario(
        move || {
            row(move |r| {
                r.dynamic_view(
                    move || which.get(),
                    |r, k| match k {
                        0 => {
                            r.fixed(50.0, bar("pane", 1.0));
                        }
                        1 => {
                            r.fill(1.0, div().height(10.0).named("pane"));
                            r.fixed(20.0, bar("extra", 1.0));
                        }
                        _ => {}
                    },
                );
                r.hug(bar("tail", 10.0));
            })
            .width(100.0)
            .into_element()
        },
        300,
    );
    assert_eq!(at(s.last(), "pane")[2], 50.0);
    assert_eq!(at(s.last(), "tail")[0], 50.0);
    s.act("fill", || which.set(1));
    let _ = s.frame("fill").unwrap();
    assert_eq!(at(s.last(), "pane")[2], 70.0);
    assert_eq!(at(s.last(), "extra")[0], 70.0);
    assert_eq!(at(s.last(), "tail")[0], 90.0);
    s.act("none", || which.set(2));
    let _ = s.frame("none").unwrap();
    assert_eq!(at(s.last(), "tail")[0], 0.0);
}

/// A view that panics as its row mounts: the frame's turn panics (the turn
/// rule: the failing part goes, ADR-0015), and the next frame lays the
/// rows out in their slots, equal to a cold build.
#[test]
fn a_panic_inside_a_row_view_leaves_the_other_rows_laid_out() {
    let items = Signal::new(vec![1_u32, 2]);
    let mut s = scenario(
        move || {
            row(move |r| {
                r.each(
                    move || items.get(),
                    |i| *i,
                    |r, row| {
                        let k = row.key();
                        assert!(k != 9, "a view panicked");
                        let name: &'static str = ["", "one", "two", "three"][k as usize];
                        r.fixed(10.0 * k as f32, bar(name, 1.0));
                    },
                );
            })
            .into_element()
        },
        300,
    );
    s.act("panicking row", || items.set(vec![1, 9, 3]));
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(s.frame("panicking row"))));
    assert!(panicked.is_err(), "the view panicked");
    s.act("gone", || items.set(vec![1, 3]));
    let _ = s.frame("gone").unwrap();
    assert_eq!(at(s.last(), "three")[0], 10.0);
}

/// A render that gives a kept child another slot: the parent lays out
/// again (the slot is what the parent reads of the child beside its
/// style), and the cold build agrees.
#[test]
fn a_kept_child_given_another_slot_lays_its_parent_out_again() {
    let wide = Signal::new(false);
    let mut s = scenario(
        move || {
            row(move |r| {
                r.dynamic_view(
                    move || wide.get(),
                    |r, &wide| {
                        if wide {
                            r.fill(1.0, bar("x", 1.0));
                        } else {
                            r.fixed(20.0, bar("x", 1.0));
                        }
                    },
                );
                r.hug(bar("y", 10.0));
            })
            .width(100.0)
            .into_element()
        },
        200,
    );
    assert_eq!(at(s.last(), "x")[2], 20.0);
    s.act("wide", || wide.set(true));
    let _ = s.frame("wide").unwrap();
    assert_eq!(at(s.last(), "x")[2], 90.0);
    assert_eq!(at(s.last(), "y")[0], 90.0);
}

// ── Round 1 review: components and nothing in a slot ────────────────────────

/// A component of one box named `name`, `w` wide (unsized when 0).
fn comp(name: &'static str, w: f32) -> gui::ComponentElement {
    gui::component::once::component(move || {
        let d = div().named(name);
        if w > 0.0 { d.width(w) } else { d }
    })
}

/// Round 1 review (D): a component in a slot was put in a wrapper box,
/// whose own height was its content's; the fill's height went to the
/// wrapper and the component's root kept none. The slot is now its root's.
#[test]
fn a_component_in_a_fill_takes_the_fills_size() {
    let s = scenario(
        || {
            column(|c| {
                c.fixed(20.0, div().named("top"));
                c.fill(1.0, comp("comp", 0.0));
                c.fill(1.0, div().named("plain"));
            })
            .width(100.0)
            .height(100.0)
            .into_element()
        },
        200,
    );
    assert_eq!(at(s.last(), "comp"), [0.0, 20.0, 100.0, 40.0]);
    assert_eq!(at(s.last(), "plain"), [0.0, 60.0, 100.0, 40.0]);
}

/// The same under a row: a hugging component stretches to the line's
/// height, as a plain box beside it does.
#[test]
fn a_hugging_component_stretches_to_its_line() {
    let s = scenario(
        || {
            row(|r| {
                r.hug(comp("comp", 10.0));
                r.hug(div().width(10.0).named("plain"));
                r.hug(div().width(10.0).height(50.0).named("tall"));
            })
            .width(100.0)
            .into_element()
        },
        200,
    );
    assert_eq!(at(s.last(), "comp")[3], 50.0);
    assert_eq!(at(s.last(), "plain")[3], 50.0);
}

/// A component whose root is another component (a wrapper) takes the
/// slot too, and a changed slot reaches the inner one's root.
#[test]
fn a_wrapper_components_slot_reaches_the_inner_root() {
    let wide = Signal::new(false);
    let mut s = scenario(
        move || {
            row(move |r| {
                r.dynamic_view(
                    move || wide.get(),
                    |r, &wide| {
                        let wrapper = gui::component::once::component(|| comp("inner", 5.0));
                        if wide {
                            r.fill(1.0, wrapper);
                        } else {
                            r.fixed(30.0, wrapper);
                        }
                    },
                );
                r.hug(bar("after", 10.0));
            })
            .width(100.0)
            .into_element()
        },
        200,
    );
    assert_eq!(at(s.last(), "inner")[2], 30.0);
    assert_eq!(at(s.last(), "after")[0], 30.0);
    s.act("wide", || wide.set(true));
    let _ = s.frame("wide").unwrap();
    assert_eq!(at(s.last(), "inner")[2], 90.0);
    assert_eq!(at(s.last(), "after")[0], 90.0);
    s.act("narrow", || wide.set(false));
    let _ = s.frame("narrow").unwrap();
    assert_eq!(at(s.last(), "inner")[2], 30.0);
}

/// A component in a slot adds no node of its own: the frame (what the
/// accessibility tree and the hit test read) has as many nodes as the
/// same tree with its root in place of it.
#[test]
fn a_component_in_a_slot_adds_no_node() {
    let count = |c: bool| {
        let s = scenario(
            move || {
                row(move |r| {
                    if c {
                        r.fill(1.0, comp("x", 0.0));
                    } else {
                        r.fill(1.0, div().named("x"));
                    }
                    r.hug(bar("y", 10.0));
                })
                .width(100.0)
                .into_element()
            },
            200,
        );
        s.last().nodes.len()
    };
    assert_eq!(count(true), count(false));
}

/// Round 1 review (E): nothing in a slot was put in a box, which took a
/// gap. It now emits nothing: no item, no gap.
#[test]
fn nothing_in_a_slot_takes_no_gap() {
    let s = scenario(
        || {
            row(|r| {
                r.hug(bar("a", 10.0));
                r.hug(Element::Empty);
                r.hug(bar("b", 10.0));
            })
            .gap(5.0)
            .width(100.0)
            .into_element()
        },
        200,
    );
    assert_eq!(at(s.last(), "b")[0], 15.0);
    let nodes = s.last().nodes.len();
    let s = scenario(
        || {
            row(|r| {
                r.hug(bar("a", 10.0));
                r.hug(bar("b", 10.0));
            })
            .gap(5.0)
            .width(100.0)
            .into_element()
        },
        200,
    );
    assert_eq!(s.last().nodes.len(), nodes);
}

// ── The generator ────────────────────────────────────────────────────────────

/// A row's key: its slot kind is part of it (ADR-0027: a change of kind is
/// a new row).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    id: u8,
    kind: u8,
}

const NAMES: [&str; 8] = ["k0", "k1", "k2", "k3", "k4", "k5", "k6", "k7"];

/// Kinds of row a key has.
const KINDS: u64 = 8;

/// Key `k`'s slots. A component (kinds 5 and 6) is written out as its
/// root's box in the oracle (`plain`), and nothing in a slot (kind 7) is
/// left out of it: the oracle shares no slot bookkeeping with components
/// or with what `Lay` drops.
fn put<C: gui::layout::engine::LineKind + 'static>(r: &mut gui::Lay<C>, k: Key, plain: bool) {
    let name = NAMES[k.id as usize];
    match k.kind {
        5 if plain => {
            r.fill(1.0, div().named(name));
        }
        5 => {
            r.fill(1.0, comp(name, 0.0));
        }
        6 if plain => {
            r.fixed(12.0, bar(name, 1.0));
        }
        6 => {
            // A wrapper component: the slot is its inner root's.
            r.fixed(
                12.0,
                gui::component::once::component(move || gui::component::once::component(move || bar(name, 1.0))),
            );
        }
        7 => {
            if !plain {
                r.hug(Element::Empty);
            }
            r.hug(bar(name, 6.0));
        }
        0 => {
            r.hug(bar(name, 8.0 + f32::from(k.id) * 3.0));
        }
        1 => {
            r.fixed(12.0, bar(name, 1.0));
        }
        2 => {
            r.fill(1.0 + f32::from(k.id % 2), div().height(10.0).named(name));
        }
        3 => {
            r.fit(1.0, text("w ".repeat(1 + k.id as usize)).named(name));
        }
        _ => {
            r.hug(bar(name, 4.0));
            r.spacer();
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct State {
    keys: Vec<Key>,
    open: bool,
    width: f32,
    gap: f32,
    vertical: bool,
}

fn live(state: Signal<State>) -> Element {
    let build = move |vertical: bool| {
        if vertical {
            column(move |c| {
                c.each(move || state.get().keys, |k| *k, |c, row| put(c, row.key(), false));
                c.show(move || state.get().open, |c| put(c, Key { id: 7, kind: 2 }, false))
                    .or_else(|c| {
                        let _ = c.fixed(5.0, bar("closed", 5.0)).align(Align::End);
                    });
            })
        } else {
            row(move |r| {
                r.each(move || state.get().keys, |k| *k, |r, row| put(r, row.key(), false));
                r.show(move || state.get().open, |r| put(r, Key { id: 7, kind: 2 }, false))
                    .or_else(|r| {
                        let _ = r.fixed(5.0, bar("closed", 5.0)).align(Align::End);
                    });
            })
        }
    };
    gui::component::dynamic_view(
        move || state.get().vertical,
        move |v| {
            build(*v)
                .width(move || state.get().width)
                .gap(move || state.get().gap)
                .height(150.0)
                .into_element()
        },
    )
    .into_element()
}

/// The same state with no control node: every slot written out.
fn statically(st: &State) -> Element {
    let (keys, open) = (st.keys.clone(), st.open);
    let d = if st.vertical {
        column(|c| {
            for &k in &keys {
                put(c, k, true);
            }
            if open {
                put(c, Key { id: 7, kind: 2 }, true);
            } else {
                let _ = c.fixed(5.0, bar("closed", 5.0)).align(Align::End);
            }
        })
    } else {
        row(|r| {
            for &k in &keys {
                put(r, k, true);
            }
            if open {
                put(r, Key { id: 7, kind: 2 }, true);
            } else {
                let _ = r.fixed(5.0, bar("closed", 5.0)).align(Align::End);
            }
        })
    };
    d.width(st.width).gap(st.gap).height(150.0).into_element()
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn keys(r: &mut Rng) -> Vec<Key> {
    let mut ids: Vec<u8> = (0..7).collect();
    let n = r.below(6) as usize;
    let mut out = Vec::new();
    for _ in 0..n {
        let i = r.below(ids.len() as u64) as usize;
        let id = ids.swap_remove(i);
        out.push(Key {
            id,
            kind: r.below(KINDS) as u8,
        });
    }
    out
}

fn run(seed: u64, steps: usize) -> Option<String> {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let first = State {
        keys: keys(&mut r),
        open: r.below(2) == 0,
        width: 200.0,
        gap: 5.0,
        vertical: false,
    };
    let state = Signal::new(first);
    let mut s = scenario(move || live(state), 400);
    for step in 0..steps {
        let mut next = state.get_untracked();
        match r.below(7) {
            6 => next.gap = if next.gap > 0.0 { 0.0 } else { 5.0 },
            0 => next.keys = keys(&mut r),
            1 if next.keys.len() > 1 => {
                // A reorder of the same keys.
                let i = r.below(next.keys.len() as u64) as usize;
                let k = next.keys.remove(i);
                next.keys.push(k);
            }
            2 if !next.keys.is_empty() => {
                // A key's kind changed: a new row.
                let i = r.below(next.keys.len() as u64) as usize;
                next.keys[i].kind = (next.keys[i].kind + 1) % KINDS as u8;
            }
            3 => next.open = !next.open,
            4 => next.width = [60.0, 150.0, 200.0, 333.3][r.below(4) as usize],
            _ => next.vertical = !next.vertical,
        }
        let want = next.clone();
        s.act(format!("step {step}"), move || state.set(next));
        if let Err(e) = s.frame(&format!("step {step}")) {
            return Some(format!("seed {seed} step {step}: {e:?}"));
        }
        // Typed, not CSS: a `fixed(12.0)` slot is 12 along the line,
        // whatever the box's own size (1 wide, 10 high).
        for k in want.keys.iter().filter(|k| k.kind == 1 || k.kind == 6) {
            let b = named(s.last()).into_iter().find(|(n, _)| *n == NAMES[k.id as usize]);
            let main = b.map(|(_, b)| if want.vertical { b[3] } else { b[2] });
            if main != Some(12.0) {
                return Some(format!(
                    "seed {seed} step {step}: {k:?} is {main:?} along its line, not 12"
                ));
            }
        }
        let oracle = scenario(move || statically(&want), 400);
        let (a, b) = (named(s.last()), named(oracle.last()));
        if a.len() != b.len()
            || a.iter()
                .zip(&b)
                .any(|(x, y)| x.0 != y.0 || x.1.iter().zip(&y.1).any(|(u, v)| (u - v).abs() > 0.01))
        {
            return Some(format!(
                "seed {seed} step {step}: live {a:?}\nstatic {b:?}\nstate {:?}",
                state.get_untracked()
            ));
        }
    }
    None
}

#[test]
fn typed_rows_under_control_nodes_match_the_static_tree_and_a_cold_build() {
    let seeds = std::env::var("TYPED_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(if cfg!(debug_assertions) { 12 } else { 60 });
    for seed in 0..seeds {
        if let Some(fault) = run(seed, 12) {
            panic!("{fault}");
        }
    }
}
