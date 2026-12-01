//! K4e r3, the peer shape (architect D043): failure-class tests written
//! before the code. Hidden subtrees stay retained offstage, layers are held
//! by the node that declares them, and a panicking pass leaves no retained
//! node homeless.

use std::cell::Cell;
use std::panic::AssertUnwindSafe;

use super::{display_if, lay, made_by, on_its_own_thread, tree3, x_id};
use crate::Element;
use crate::element::{IntoElement, Positioning, deferred, div, text};
use crate::geometry::NodeId;
use crate::layout::{Frame, LayoutTree, UiState};
use crate::motion::Motion;
use crate::reactive::Signal;
use crate::style::Display;
use crate::styled::Styled;
use crate::text::TextSystem;

const AT: Positioning = Positioning::At { x: 0.0, y: 0.0 };

fn bound_display(hide: Signal<bool>) -> impl Fn() -> Display + 'static {
    move || display_if(!hide.get())
}

/// A tree whose allocations a test counts: no identity referee, which
/// under `GUI_COLD_CHECK=1` allocates its account each pass (a check's
/// cost, as the cold check's own).
fn counting_tree3() -> (LayoutTree, Motion, TextSystem) {
    let (mut t, m, ts) = tree3();
    #[cfg(debug_assertions)]
    {
        t.referee = None;
    }
    (t, m, ts)
}

fn named(f: &Frame, name: &str) -> Option<NodeId> {
    f.nodes.iter().find(|n| n.name == Some(name)).map(|n| n.id)
}

fn ids_of<const N: usize>(f: &Frame, names: [&str; N]) -> [Option<NodeId>; N] {
    names.map(|n| named(f, n))
}

// ── Class 1: a panic part-way ───────────────────────────────────────────

crate::engine::engine_local! {
    /// Resolves of the bound widths below.
    [Shared("a test's counter; no cold frame runs in these tests")]
    static RESOLVES: Cell<u32> = const { Cell::new(0) };
    /// The resolve that panics (0: none).
    [Shared("a test's switch; no cold frame runs in these tests")]
    static BOOM: Cell<u32> = const { Cell::new(0) };
}

/// A width bound to the resolve counter: the `BOOM`-th resolve panics.
fn counted(name: &'static str) -> crate::element::Div {
    div().named(name).height(4.0).width(|| {
        let n = RESOLVES.with(|r| r.get()) + 1;
        RESOLVES.with(|r| r.set(n));
        if BOOM.with(Cell::get) == n {
            std::panic::panic_any("boom");
        }
        10.0
    })
}

/// Hidden children, a hidden layer root, a nested layer and a dormant
/// (hidden) subtree; `shown`: everything shown. `more`: each list of
/// children has one more at its end, so the pass reconciles them anew
/// (the slow path, its old nodes held by `Homes`).
fn class1_tree(shown: bool, more: bool) -> Element {
    let hide = |d: crate::element::Div| d.display(display_if(shown));
    let tail = |d: crate::element::Div| {
        if more { d.child(div().size(1.0)) } else { d }
    };
    tail(
        counted("root")
            .child(tail(
                counted("a").child(tail(hide(counted("h1")).child(counted("h1k")))),
            ))
            .child(deferred(
                AT,
                counted("l1").child(deferred(AT, counted("l2").child(counted("l2k")))),
            ))
            .child(deferred(AT, hide(counted("l3")).child(counted("l3k"))))
            .child(tail(
                hide(counted("d"))
                    .child(counted("d1").child(counted("d1k")))
                    .child(deferred(AT, counted("ld"))),
            )),
    )
    .into_element()
}

const CLASS1: [&str; 13] = [
    "root", "a", "h1", "h1k", "l1", "l2", "l2k", "l3", "l3k", "d", "d1", "d1k", "ld",
];

/// Class 1 (and H1): a panic at the k-th resolve, for every k, over a tree
/// with hidden children, a hidden layer root, a nested layer and a dormant
/// subtree, in a pass that patches children in place and in one that
/// reconciles them anew. The retry keeps every node's id, hidden ones
/// included, and the referee agrees.
#[cfg(debug_assertions)]
#[test]
fn a_panic_at_every_resolve_keeps_every_retained_node() {
    assert_eq!(panics_at_every_resolve(false), 0);
}

/// K4e r3, broken variant (e): with the homes of a children patch left
/// unrestored on a panic (a test's fault), some panic of the class-1 tree
/// loses retained nodes; the test above, run on it, fails.
#[cfg(debug_assertions)]
#[test]
fn a_panic_with_homes_unrestored_loses_retained_nodes() {
    assert!(panics_at_every_resolve(true) > 0, "the fault loses a retained node");
}

/// The class-1 run: a panic at the k-th resolve of the hidden pass, for
/// every k, then a retry hidden and a pass shown. With `homeless`, how
/// many runs lost a node or changed an id; without, it asserts none did.
#[cfg(debug_assertions)]
fn panics_at_every_resolve(homeless: bool) -> u32 {
    let run = std::thread::spawn(move || {
        let pass = |t: &mut LayoutTree, m: &mut Motion, ts: &mut TextSystem, shown: bool, more: bool| {
            let el = class1_tree(shown, more);
            t.layout(&el, 300.0, 200.0, &UiState::default(), m, ts);
            el
        };
        let mut caught = 0_u32;
        for more in [false, true] {
            // How many resolves the panicking pass makes.
            let total = {
                let (mut t, mut m, mut ts) = tree3();
                pass(&mut t, &mut m, &mut ts, true, false);
                pass(&mut t, &mut m, &mut ts, false, false);
                RESOLVES.with(|r| r.set(0));
                pass(&mut t, &mut m, &mut ts, false, more);
                RESOLVES.with(Cell::get)
            };
            assert!(total >= 4, "the hidden pass resolves: {total}");
            for k in 1..=total {
                let (mut t, mut m, mut ts) = tree3();
                t.faults.homeless_unwind = homeless;
                let mut r = super::super::referee::Referee::default();
                let el = pass(&mut t, &mut m, &mut ts, true, false);
                r.check(&el, t.frame()).expect("shown");
                let first = ids_of(t.frame(), CLASS1);
                assert!(first.iter().all(Option::is_some), "all shown: {first:?}");
                let el = pass(&mut t, &mut m, &mut ts, false, false);
                r.check(&el, t.frame()).expect("hidden");
                RESOLVES.with(|r| r.set(0));
                BOOM.with(|b| b.set(k));
                let unwound = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    pass(&mut t, &mut m, &mut ts, false, more);
                }));
                BOOM.with(|b| b.set(0));
                assert!(unwound.is_err(), "more {more}, k {k} of {total}: the pass panicked");
                let el = pass(&mut t, &mut m, &mut ts, false, more);
                let retry = r.check(&el, t.frame());
                let el = pass(&mut t, &mut m, &mut ts, true, more);
                let shown = r.check(&el, t.frame());
                let kept = ids_of(t.frame(), CLASS1) == first;
                if homeless {
                    caught += u32::from(t.lost > 0 || !kept || retry.is_err() || shown.is_err());
                    continue;
                }
                retry.unwrap_or_else(|e| panic!("more {more}, k {k}, retry: {e}"));
                shown.unwrap_or_else(|e| panic!("more {more}, k {k}, shown: {e}"));
                assert!(kept, "more {more}, k {k} of {total}: every node keeps its id");
                assert_eq!(t.lost, 0, "more {more}, k {k}: no retained node lost");
            }
        }
        caught
    });
    run.join().unwrap_or_else(|p| std::panic::resume_unwind(p))
}

// ── Class 7: nesting and wrappers ───────────────────────────────────────

/// Hidden in a layer: a node hidden by its bound display inside a layer's
/// content comes back with its id, the layer with its own.
#[test]
fn a_node_hidden_inside_a_layer_keeps_its_id() {
    let (mut t, mut m, mut ts) = tree3();
    let hide = Signal::new(false);
    let el = div()
        .child(deferred(
            AT,
            div()
                .named("l")
                .size(10.0)
                .child(div().named("x").size(4.0).display(bound_display(hide))),
        ))
        .into_element();
    let first = ids_of(lay(&mut t, &el, &mut m, &mut ts), ["l", "x"]);
    hide.set(true);
    assert_eq!(ids_of(lay(&mut t, &el, &mut m, &mut ts), ["l", "x"]), [first[0], None]);
    hide.set(false);
    assert_eq!(ids_of(lay(&mut t, &el, &mut m, &mut ts), ["l", "x"]), first);
}

/// A layer in hidden: the declaring node's ancestor hidden by its bound
/// display (the element unchanged), the layer closes and opens again with
/// its id and its place in the opening order.
#[test]
fn a_layer_below_a_node_hidden_by_its_binding_keeps_its_id_and_order() {
    let (mut t, mut m, mut ts) = tree3();
    let hide = Signal::new(false);
    let el = div()
        .child(deferred(AT, div().named("first").size(4.0)))
        .child(
            div()
                .display(bound_display(hide))
                .child(div().child(deferred(AT, div().named("x").size(4.0)))),
        )
        .into_element();
    let f = lay(&mut t, &el, &mut m, &mut ts);
    let first = ids_of(f, ["first", "x"]);
    let order: Vec<NodeId> = f
        .layers
        .iter()
        .filter_map(|l| f.nodes.get(l.root))
        .map(|n| n.id)
        .collect();
    hide.set(true);
    assert_eq!(
        ids_of(lay(&mut t, &el, &mut m, &mut ts), ["first", "x"]),
        [first[0], None]
    );
    hide.set(false);
    let f = lay(&mut t, &el, &mut m, &mut ts);
    assert_eq!(ids_of(f, ["first", "x"]), first);
    let now: Vec<NodeId> = f
        .layers
        .iter()
        .filter_map(|l| f.nodes.get(l.root))
        .map(|n| n.id)
        .collect();
    assert_eq!(now, order, "opened in the order it first did");
}

/// Hidden in hidden: two nested nodes hidden by their bindings, shown
/// again in either order, keep their ids.
#[test]
fn a_node_hidden_inside_a_hidden_node_keeps_its_id_either_order() {
    for outer_first in [true, false] {
        let (mut t, mut m, mut ts) = tree3();
        let (outer, inner) = (Signal::new(false), Signal::new(false));
        let el = div()
            .child(
                div().named("o").size(10.0).display(bound_display(outer)).child(
                    div()
                        .named("x")
                        .size(4.0)
                        .display(bound_display(inner))
                        .child(text("y").named("y")),
                ),
            )
            .into_element();
        let first = ids_of(lay(&mut t, &el, &mut m, &mut ts), ["o", "x", "y"]);
        outer.set(true);
        inner.set(true);
        assert_eq!(ids_of(lay(&mut t, &el, &mut m, &mut ts), ["o", "x", "y"]), [None; 3]);
        if outer_first {
            outer.set(false);
        } else {
            inner.set(false);
        }
        lay(&mut t, &el, &mut m, &mut ts);
        outer.set(false);
        inner.set(false);
        assert_eq!(
            ids_of(lay(&mut t, &el, &mut m, &mut ts), ["o", "x", "y"]),
            first,
            "outer first: {outer_first}"
        );
    }
}

// ── Class 8: identity across change ─────────────────────────────────────

/// Keyed hidden siblings reordered while hidden: each keeps its own id.
#[test]
fn keyed_hidden_siblings_reordered_keep_their_ids() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |order: [u64; 3], hidden: bool| {
        div()
            .children(order.map(|k| {
                div()
                    .key(k)
                    .named(["a", "b", "c"][usize::try_from(k).unwrap_or(0)])
                    .size(4.0)
                    .display(display_if(!hidden || k == 2))
            }))
            .into_element()
    };
    let first = ids_of(lay(&mut t, &el([0, 1, 2], false), &mut m, &mut ts), ["a", "b", "c"]);
    lay(&mut t, &el([0, 1, 2], true), &mut m, &mut ts);
    lay(&mut t, &el([2, 1, 0], true), &mut m, &mut ts);
    assert_eq!(
        ids_of(lay(&mut t, &el([1, 2, 0], false), &mut m, &mut ts), ["a", "b", "c"]),
        first
    );
}

/// A component replaced at its key while hidden is another node when
/// shown: it and its child take new ids.
#[test]
fn a_component_replaced_while_hidden_is_new_when_shown() {
    let (mut t, mut m, mut ts) = tree3();
    let (a, b) = (crate::reactive::Scope::new(), crate::reactive::Scope::new());
    let el = |scope: crate::reactive::Scope, hidden: bool| {
        div()
            .child(made_by(
                scope,
                div()
                    .key(5)
                    .named("x")
                    .size(4.0)
                    .display(display_if(!hidden))
                    .child(text("y").named("y"))
                    .into_element(),
            ))
            .into_element()
    };
    let first = ids_of(lay(&mut t, &el(a, false), &mut m, &mut ts), ["x", "y"]);
    lay(&mut t, &el(a, true), &mut m, &mut ts);
    lay(&mut t, &el(b, true), &mut m, &mut ts);
    let now = ids_of(lay(&mut t, &el(b, false), &mut m, &mut ts), ["x", "y"]);
    assert!(now.iter().all(Option::is_some), "shown: {now:?}");
    assert_ne!(now[0], first[0], "the new instance's root");
    assert_ne!(now[1], first[1], "its child");
}

/// A kid removed and declared again while its parent is hidden is a new
/// node when the parent is shown.
#[test]
fn a_kid_removed_and_declared_again_under_a_hidden_parent_is_new() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |hidden: bool, kid: bool| {
        div()
            .child(
                div()
                    .key(1)
                    .size(10.0)
                    .display(display_if(!hidden))
                    .children(kid.then(|| div().key(2).named("x").size(4.0))),
            )
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(false, true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(true, true));
    x_id(&mut t, &mut m, &mut ts, el(true, false));
    assert!(!t.holds_id(first), "removed while hidden: its id goes");
    x_id(&mut t, &mut m, &mut ts, el(true, true));
    let now = x_id(&mut t, &mut m, &mut ts, el(false, true)).expect("shown again");
    assert_ne!(now, first, "declared again, it is new");
}

/// A hidden text field beside a shown one showing the same handle: the
/// shown one holds the claim, and nothing trips the "two fields" check.
#[test]
fn a_hidden_text_field_yields_its_handle_to_a_shown_one() {
    let (mut t, mut m, mut ts) = tree3();
    let field = crate::edit::TextField::new("");
    let el = |first_hidden: bool, second: bool| {
        div()
            .child(
                crate::element::text_input(&field)
                    .named("a")
                    .width(50.0)
                    .height(20.0)
                    .display(display_if(!first_hidden)),
            )
            .children(second.then(|| crate::element::text_input(&field).named("b").width(50.0).height(20.0)))
            .into_element()
    };
    lay(&mut t, &el(false, false), &mut m, &mut ts);
    lay(&mut t, &el(true, false), &mut m, &mut ts);
    let f = lay(&mut t, &el(true, true), &mut m, &mut ts);
    let b = named(f, "b").expect("b shown");
    assert_eq!(t.field_claims(), 1, "one claim");
    let holder = t
        .by_focus
        .get(&field.focus.id())
        .and_then(|&u| t.extra(u))
        .map(|e| e.id);
    assert_eq!(holder, Some(b), "the shown field holds the handle");
}

// ── Class 10: state that switches off its own way back ──────────────────

/// A node hidden by its own bound display comes back.
#[test]
fn a_node_hidden_by_its_own_binding_comes_back() {
    let (mut t, mut m, mut ts) = tree3();
    let hide = Signal::new(false);
    let el = div()
        .child(div().named("x").size(4.0).display(bound_display(hide)))
        .into_element();
    let first = named(lay(&mut t, &el, &mut m, &mut ts), "x").expect("shown");
    hide.set(true);
    assert_eq!(named(lay(&mut t, &el, &mut m, &mut ts), "x"), None);
    hide.set(false);
    assert_eq!(named(lay(&mut t, &el, &mut m, &mut ts), "x"), Some(first));
}

/// One inside a hidden subtree, its binding written while the subtree is
/// hidden: shown as the binding says once its ancestor is shown.
#[test]
fn a_node_hidden_by_its_binding_inside_a_hidden_subtree_comes_back() {
    let (mut t, mut m, mut ts) = tree3();
    let (outer, inner) = (Signal::new(false), Signal::new(false));
    let el = div()
        .child(
            div()
                .size(10.0)
                .display(bound_display(outer))
                .child(div().named("x").size(4.0).display(bound_display(inner))),
        )
        .into_element();
    let first = named(lay(&mut t, &el, &mut m, &mut ts), "x").expect("shown");
    outer.set(true);
    lay(&mut t, &el, &mut m, &mut ts);
    inner.set(true);
    lay(&mut t, &el, &mut m, &mut ts);
    outer.set(false);
    assert_eq!(
        named(lay(&mut t, &el, &mut m, &mut ts), "x"),
        None,
        "its own binding hides it"
    );
    inner.set(false);
    assert_eq!(
        named(lay(&mut t, &el, &mut m, &mut ts), "x"),
        Some(first),
        "and shows it"
    );
}

/// Hidden is retained, but what moves stops (CSS Animations 1 §3: display
/// none terminates an element's animations and showing it again starts
/// them from the beginning): a finite animation that ran out, hidden and
/// shown again, plays afresh; hidden, it draws nothing. Through a window,
/// the cold check on.
#[test]
fn an_animation_hidden_and_shown_again_starts_afresh() {
    let run = std::thread::spawn(|| {
        let hide = Signal::new(false);
        let mut s = crate::Scenario::measuring(
            move || {
                div()
                    .child(
                        div()
                            .size(10.0)
                            .display(bound_display(hide))
                            .child(div().size(4.0).animation(crate::Animation::caret_blink())),
                    )
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.check_cold(true);
        s.play_motion();
        s.settle().expect("settled");
        let blinking = |s: &mut crate::Scenario| {
            let now = crate::clock::frame_time();
            s.compositor().animating(now)
        };
        assert!(blinking(&mut s), "shown: it blinks");
        s.at(30.0);
        s.settle().expect("settled");
        assert!(!blinking(&mut s), "it ran out");
        hide.set(true);
        s.settle().expect("settled");
        assert!(!blinking(&mut s), "hidden: nothing drawn for it");
        hide.set(false);
        s.settle().expect("settled");
        assert!(blinking(&mut s), "shown again: it blinks afresh");
    });
    if let Err(p) = run.join() {
        std::panic::resume_unwind(p);
    }
}

/// Offstage children are not laid out (D043 §1, the debug test): a tree
/// whose hidden children were shown, laid out, then hidden lays its shown
/// nodes out where a tree that never had them does, flex, block and grid.
#[test]
fn offstage_children_take_no_part_in_layout() {
    let tree = |with: bool, hide: bool| {
        let hidden = |name: &'static str| {
            with.then(|| {
                div()
                    .named(name)
                    .size(37.0)
                    .padding(5.0)
                    .display(display_if(!hide))
                    .child(div().size(11.0))
            })
        };
        let row = |d: crate::element::Div, tag: &'static str| {
            d.gap(3.0)
                .padding(2.0)
                .children(hidden(tag))
                .child(div().named(tag).size(20.0))
                .children(hidden("h2"))
                .child(text("words that wrap").named("t"))
        };
        div()
            .width(300.0)
            .child(row(div().display(Display::Flex), "flex"))
            .child(row(div(), "block"))
            .child(row(div().display(Display::Grid), "grid"))
            .into_element()
    };
    let (mut t, mut m, mut ts) = tree3();
    lay(&mut t, &tree(true, false), &mut m, &mut ts);
    let warm = lay(&mut t, &tree(true, true), &mut m, &mut ts).clone();
    let (mut c, mut cm, mut cts) = tree3();
    let cold = lay(&mut c, &tree(false, false), &mut cm, &mut cts).clone();
    let boxes = |f: &Frame| {
        f.nodes
            .iter()
            .filter(|n| n.name.is_some_and(|s| s != "h2"))
            .map(|n| (n.name, n.bounds))
            .collect::<Vec<_>>()
    };
    assert_eq!(boxes(&warm), boxes(&cold));
    assert_eq!(warm.nodes.len(), cold.nodes.len(), "no hidden node is placed");
}

// ── Class 13: growth per frame and quadratic scans ──────────────────────

/// 100 hidden subtrees of 10 nodes, a signal they bind written every
/// frame: nothing is resolved, walked or placed, nothing allocated, and
/// motion asks for no wake.
#[test]
fn a_hidden_subtree_marked_every_frame_costs_no_visit() {
    on_its_own_thread(|| {
        let (mut t, mut m, mut ts) = counting_tree3();
        let w = Signal::new(1.0_f32);
        let hide = Signal::new(false);
        let el = div()
            .children((0..100_u64).map(|k| {
                div()
                    .key(k)
                    .display(bound_display(hide))
                    .children((0..9).map(|_| div().height(2.0).width(move || w.get())))
            }))
            .child(div().named("shown").size(4.0))
            .into_element();
        // Shown first, so every binding below has run and is subscribed.
        lay(&mut t, &el, &mut m, &mut ts);
        hide.set(true);
        for _ in 0..3 {
            lay(&mut t, &el, &mut m, &mut ts);
        }
        assert!(named(t.frame(), "shown").is_some());
        for step in 0..10 {
            w.set(2.0 + step as f32);
            let ((), allocated) = crate::heap::allocations(|| {
                lay(&mut t, &el, &mut m, &mut ts);
            });
            let v = t.visits();
            assert_eq!((v.resolved, v.walked, v.placed), (0, 0, 0), "step {step}: {v}");
            assert_eq!(allocated, 0, "step {step}: nothing allocated");
            assert_eq!(m.wake_at(), None);
        }
    });
}

/// Hiding a 1,000-node subtree and showing it again allocates nothing for
/// the move once the tree has done it before (§5: the node moves between
/// two lists its parent keeps, and nothing is built): no more than
/// resolving its root again while shown does (its bindings' own cost),
/// whatever the size of the subtree.
#[test]
fn hiding_and_revealing_allocate_no_more_than_a_resolve() {
    on_its_own_thread(|| {
        let (mut t, mut m, mut ts) = counting_tree3();
        let hide = Signal::new(false);
        let w = Signal::new(10.0_f32);
        let el = div()
            .child(div().named("before").size(3.0))
            .child(
                div()
                    .named("x")
                    .width(move || w.get())
                    .display(bound_display(hide))
                    .children((0..999).map(|_| div().height(1.0))),
            )
            .child(div().named("after").size(3.0))
            .into_element();
        lay(&mut t, &el, &mut m, &mut ts);
        // What resolving `x` again costs, shown both times: the baseline.
        let mut resolve = 0;
        for k in 0..4_u8 {
            w.set(11.0 + f32::from(k));
            let ((), allocated) = crate::heap::allocations(|| {
                lay(&mut t, &el, &mut m, &mut ts);
            });
            resolve = resolve.max(allocated);
        }
        for warm in [true, false] {
            for h in [true, false] {
                hide.set(h);
                let ((), allocated) = crate::heap::allocations(|| {
                    lay(&mut t, &el, &mut m, &mut ts);
                });
                if !warm {
                    assert!(
                        allocated <= resolve,
                        "hidden {h}: {allocated} allocations, more than resolving it shown ({resolve})"
                    );
                }
            }
        }
    });
}

/// What hiding and then showing an `n`-node subtree allocates, once the
/// tree has done it before: (hide, reveal, a plain resolve of the same
/// node, its width changed while shown).
fn hide_reveal_allocations(n: usize) -> (u64, u64, u64) {
    let run = std::thread::spawn(move || {
        let (mut t, mut m, mut ts) = counting_tree3();
        let hide = Signal::new(false);
        let w = Signal::new(100.0_f32);
        let el = div()
            .child(div().size(3.0))
            .child(
                div()
                    .display(bound_display(hide))
                    .width(move || w.get())
                    .children((1..n).map(|_| div().height(1.0))),
            )
            .child(div().size(3.0))
            .into_element();
        lay(&mut t, &el, &mut m, &mut ts);
        let mut got = (0, 0, 0);
        for i in 0..2_u8 {
            hide.set(true);
            got.0 = crate::heap::allocations(|| {
                lay(&mut t, &el, &mut m, &mut ts);
            })
            .1;
            hide.set(false);
            got.1 = crate::heap::allocations(|| {
                lay(&mut t, &el, &mut m, &mut ts);
            })
            .1;
            w.set(101.0 + f32::from(i));
            got.2 = crate::heap::allocations(|| {
                lay(&mut t, &el, &mut m, &mut ts);
            })
            .1;
        }
        got
    });
    run.join().unwrap_or_else(|p| std::panic::resume_unwind(p))
}

/// D046 §3: hiding and showing cost no allocation per node moved. Hiding
/// a 10-node and a 1,000-node subtree allocates the same; showing it
/// again allocates what resolving that node shown allocates, plus the
/// same few at either size. (A resolve of a node with many children
/// itself allocates a count that grows with log n: the layout engine's,
/// filed apart, not identity's.)
#[test]
fn hide_and_reveal_allocate_alike_at_ten_and_a_thousand_nodes() {
    let (ten, thousand) = (hide_reveal_allocations(10), hide_reveal_allocations(1000));
    let over = |(hide, reveal, resolve): (u64, u64, u64)| (hide, reveal.saturating_sub(resolve));
    assert_eq!(
        over(ten),
        over(thousand),
        "(hide, reveal beyond a resolve) at 10 and 1,000 nodes: {ten:?} {thousand:?}"
    );
}

/// A 1,000-node subtree hidden by its bound display and shown again:
/// nothing is built (the arena and the ids are as they were), and only
/// the node marked resolves.
#[test]
fn revealing_a_retained_subtree_builds_nothing() {
    on_its_own_thread(|| {
        let (mut t, mut m, mut ts) = tree3();
        let hide = Signal::new(false);
        let el = div()
            .child(
                div()
                    .named("x")
                    .display(bound_display(hide))
                    .children((0..999).map(|_| div().height(1.0))),
            )
            .into_element();
        lay(&mut t, &el, &mut m, &mut ts);
        let (arena, held, x) = (t.extras.len(), t.ids_held(), named(t.frame(), "x"));
        hide.set(true);
        lay(&mut t, &el, &mut m, &mut ts);
        assert_eq!((t.extras.len(), t.ids_held()), (arena, held), "hidden, every node kept");
        hide.set(false);
        lay(&mut t, &el, &mut m, &mut ts);
        assert_eq!((t.extras.len(), t.ids_held()), (arena, held), "shown, nothing built");
        assert_eq!(named(t.frame(), "x"), x);
        assert!(t.visits().resolved <= 1, "only the node marked: {}", t.visits());
    });
}

/// Toggling N hidden siblings costs O(N) per pass: twice the siblings,
/// at most about twice the visits.
#[test]
fn toggling_hidden_siblings_is_linear() {
    let cost = |n: u64| {
        let (mut t, mut m, mut ts) = tree3();
        let hide = Signal::new(true);
        let el = div()
            .children((0..n).map(|k| div().key(k).size(1.0).display(bound_display(hide))))
            .into_element();
        lay(&mut t, &el, &mut m, &mut ts);
        let mut total = 0;
        for on in [false, true, false, true] {
            hide.set(on);
            lay(&mut t, &el, &mut m, &mut ts);
            let v = t.visits();
            total += v.resolved + v.walked;
        }
        total
    };
    let (one, two) = (cost(1000), cost(2000));
    assert!(two <= one * 2 + 16, "linear: {one}, {two}");
}

/// 1,000 toggles of a 10-node subtree: the arena, the ids and the id map
/// stay as they were.
#[test]
fn memory_does_not_grow_over_toggles() {
    let (mut t, mut m, mut ts) = tree3();
    let hide = Signal::new(false);
    let el = div()
        .child(
            div()
                .display(bound_display(hide))
                .children((0..9).map(|_| div().height(1.0))),
        )
        .into_element();
    lay(&mut t, &el, &mut m, &mut ts);
    let at_start = (t.extras.len(), t.by_id.len(), t.ids_held());
    for i in 0..1000 {
        hide.set(i % 2 == 0);
        lay(&mut t, &el, &mut m, &mut ts);
        assert_eq!((t.extras.len(), t.by_id.len(), t.ids_held()), at_start, "toggle {i}");
    }
}

/// The repro of the D039 revisit, at the tree's level: a child hidden in
/// flow and then wrapped in a layer is a new node, as it is when wrapped
/// while shown; the in-flow node goes.
#[test]
fn a_hidden_child_wrapped_in_a_layer_lets_the_in_flow_one_go() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |layer: bool, hide: bool| {
        let x = text("x").named("x").display(display_if(!hide));
        let kid = if layer {
            deferred(AT, x).into_element()
        } else {
            x.into_element()
        };
        div().child(div().child(kid)).into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(false, false)).expect("in flow");
    x_id(&mut t, &mut m, &mut ts, el(false, true));
    x_id(&mut t, &mut m, &mut ts, el(true, true));
    assert!(!t.holds_id(first), "wrapped: the in-flow node went");
    let now = x_id(&mut t, &mut m, &mut ts, el(true, false)).expect("shown");
    assert_ne!(now, first);
}

/// D046 §4: a node with an exit removed while its parent is hidden has no
/// pixels to play it with: it leaves at once, no frame is due for it and
/// no ghost comes back when the parent shows; the same node hidden, shown
/// again and then removed plays its exit (its exit taken up again as it
/// is sampled on reveal). Through a window, cold check on.
fn exit_removed(hidden_when_removed: bool) -> (Option<u64>, bool) {
    let run = std::thread::spawn(move || {
        let (hide, on) = (Signal::new(false), Signal::new(true));
        let mut s = crate::Scenario::measuring(
            move || {
                div()
                    .child(
                        div()
                            .key(1)
                            .size(40.0)
                            .display(bound_display(hide))
                            .child(crate::component::show(
                                move || on.get(),
                                || {
                                    div()
                                        .key(2)
                                        .named("leaving")
                                        .size(20.0)
                                        .duration_ms(200.0)
                                        .exit_animation(crate::Animation::exit().fade(0.0))
                                },
                            )),
                    )
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.check_cold(true);
        s.play_motion();
        s.settle().expect("settled");
        // Hidden either way: removed while hidden, or shown again first.
        hide.set(true);
        s.settle().expect("hidden");
        if !hidden_when_removed {
            hide.set(false);
            s.settle().expect("shown again");
        }
        on.set(false);
        s.settle().expect("removed");
        let due = s.pipeline_mut().motion().settles_at();
        hide.set(false);
        s.settle().expect("shown");
        let ghost = named(s.pipeline().frame(), "leaving").is_some();
        (due, ghost)
    });
    run.join().unwrap_or_else(|p| std::panic::resume_unwind(p))
}

#[test]
fn an_exit_removed_while_hidden_leaves_at_once() {
    let (due, ghost) = exit_removed(true);
    assert_eq!(due, None, "no frame is due for an exit nothing shows");
    assert!(!ghost, "no ghost comes back when its parent shows");
}

#[test]
fn an_exit_hidden_shown_again_and_removed_plays() {
    let (due, ghost) = exit_removed(false);
    assert!(due.is_some(), "its exit runs");
    assert!(ghost, "its ghost shows while it plays");
}

// ── K4e r4: the two holes Codex found in r3 (architect D046) ────────────

/// Hole 2 (Codex r3): the window root's key changed is another root, and
/// everything below it new nodes, as the referee's chain says.
#[test]
fn changed_window_root_key() {
    let (mut t, mut m, mut ts) = tree3();
    let mut pass = |key: u64| {
        let root = div().key(key).child(div().named("item")).into_element();
        lay(&mut t, &root, &mut m, &mut ts);
        t.frame().nodes.iter().map(|n| n.id).collect::<Vec<_>>()
    };
    let before = pass(1);
    let after = pass(2);
    assert!(after.iter().all(|id| !before.contains(id)), "{before:?} -> {after:?}");
    // And back to a key it had: new again (removed, then declared again).
    let again = pass(1);
    assert!(again.iter().all(|id| !before.contains(id) && !after.contains(id)));
}

/// Hole 1 (Codex r3): a keyed child of a layer whose declarer is hidden,
/// removed and declared again while hidden, is a new node when shown.
#[test]
fn replaced_child_of_unplaced_layer() {
    let (mut t, mut m, mut ts) = tree3();
    let mut pass = |hidden: bool, present: bool| {
        let mut layer = div();
        if present {
            layer = layer.child(div().key(42).named("item"));
        }
        let root = div()
            .display(if hidden { Display::None } else { Display::Flex })
            .child(deferred(Positioning::Fill, layer))
            .into_element();
        lay(&mut t, &root, &mut m, &mut ts);
        named(t.frame(), "item")
    };
    let original = pass(false, true).expect("shown");
    assert_eq!(pass(true, false), None);
    assert_eq!(pass(true, true), None);
    assert_ne!(pass(false, true).expect("shown again"), original);
}
