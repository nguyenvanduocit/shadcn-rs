//! K4d: exit and presence under control nodes (ADR-0026, "Leaving").
//!
//! A branch of `show` or `dynamic_view`, or a row of `each`, that leaves
//! with an exit to play stays painted, frozen and inert, at its place, until
//! its exit ends; then it is torn down, its cleanups run once. Its identity
//! back before then is the same instance, revived with its state. Each test
//! runs with the cold check on: every step matches a cold rebuild.

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gui::app::Scenario;
use gui::component::{dynamic_view, each, keyed, show};
use gui::events::{Modifiers, NamedKey};
use gui::prelude::*;
use gui::{
    Animation, AutoFocus, Display, Div, Element, FocusHandle, FocusScope, InputType, Layer, Positioning, Signal,
    TextField, deferred, div, on_cleanup, text, text_bound, text_input,
};

const EXIT_MS: f32 = 200.0;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A scenario with motion on its clock and the cold check on.
fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 600, 400, 1.0).expect("a scenario");
    s.check_cold(true);
    s.play_motion();
    s.settle().expect("settled");
    s
}

/// `d` fading out over [`EXIT_MS`] as it leaves.
fn leaving(d: Div) -> Div {
    d.duration_ms(EXIT_MS).exit_animation(Animation::exit().fade(0.0))
}

fn shows(s: &Scenario, text: &str) -> bool {
    s.last()
        .walk()
        .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), text).is_some())
        .is_some()
}

/// Let `time` pass and draw the frame of then (a wait alone draws none).
fn wait(s: &mut Scenario, time: Duration) {
    s.wait(time);
    s.settle().expect("settled");
}

fn act(s: &mut Scenario, what: &str, f: impl FnOnce()) {
    s.act(what.to_owned(), f);
    s.settle().expect("settled");
}

fn focused(s: &mut Scenario, h: FocusHandle) -> bool {
    s.read(gui::focus::focused) == Some(h.id())
}

/// The plan's first scenario: an overlay closed, then opened again while
/// its exit plays, is the same instance, its state kept, one layer entry.
#[test]
fn close_then_reopen_an_overlay_mid_exit_revives_the_same_instance() {
    let open = Signal::new(true);
    let views = Rc::new(Cell::new(0_u32));
    let cleanups = Rc::new(Cell::new(0_u32));
    let state: Rc<Cell<Option<Signal<u32>>>> = Rc::default();
    let (v, c, st) = (Rc::clone(&views), Rc::clone(&cleanups), Rc::clone(&state));
    let mut s = scenario(move || {
        let (v, c, st) = (Rc::clone(&v), Rc::clone(&c), Rc::clone(&st));
        div()
            .child(show(
                move || open.get(),
                move || {
                    v.set(v.get() + 1);
                    let count = Signal::new(0_u32);
                    st.set(Some(count));
                    let c = Rc::clone(&c);
                    on_cleanup(move || c.set(c.get() + 1));
                    deferred(
                        Positioning::At { x: 100.0, y: 100.0 },
                        leaving(div().layer(Layer::new().focus_scope(FocusScope::new())))
                            .width(200.0)
                            .height(60.0)
                            .child(text_bound(move || format!("count {}", count.get()))),
                    )
                },
            ))
            .into_element()
    });
    let count = state.get().expect("mounted");
    act(&mut s, "count", || count.set(5));
    assert!(shows(&s, "count 5"));
    assert_eq!(s.open_layers().len(), 1);

    act(&mut s, "close", || open.set(false));
    wait(&mut s, ms(50));
    assert!(shows(&s, "count 5"), "still painted while its exit plays");
    assert!(s.open_layers().is_empty(), "its layer left as the exit began");
    assert_eq!(cleanups.get(), 0, "its scope lives while it leaves");

    act(&mut s, "reopen", || open.set(true));
    assert_eq!(views.get(), 1, "revived, not mounted again");
    assert_eq!(state.get(), Some(count), "the same state");
    assert!(shows(&s, "count 5"));
    assert_eq!(s.open_layers().len(), 1, "one layer entry");
    wait(&mut s, ms(400));
    assert!(shows(&s, "count 5"), "the interrupted exit never ends it");
    assert_eq!(cleanups.get(), 0);

    act(&mut s, "close for good", || open.set(false));
    wait(&mut s, ms(400));
    assert!(!shows(&s, "count 5"), "gone once its exit ended");
    assert_eq!(cleanups.get(), 1, "its cleanup ran once");
    wait(&mut s, ms(400));
    assert_eq!(cleanups.get(), 1, "and never again");
}

/// The plan's second scenario: `dynamic_view` going A→B→C while A and B
/// still leave keeps both, each torn down once as its exit ends.
#[test]
fn dynamic_view_a_to_b_to_c_while_a_and_b_leave() {
    let which = Signal::new("A");
    let views: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let ended: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let (v, e) = (Rc::clone(&views), Rc::clone(&ended));
    let mut s = scenario(move || {
        let (v, e) = (Rc::clone(&v), Rc::clone(&e));
        div()
            .child(dynamic_view(
                move || which.get(),
                move |k: &&'static str| {
                    let k = *k;
                    v.borrow_mut().push(k);
                    let e = Rc::clone(&e);
                    on_cleanup(move || e.borrow_mut().push(k));
                    leaving(div()).width(100.0).height(20.0).child(text(k))
                },
            ))
            .into_element()
    });
    act(&mut s, "B", || which.set("B"));
    wait(&mut s, ms(50));
    act(&mut s, "C", || which.set("C"));
    wait(&mut s, ms(50));
    assert!(shows(&s, "A") && shows(&s, "B") && shows(&s, "C"), "A and B both leave");
    assert!(ended.borrow().is_empty(), "nothing torn down yet");
    wait(&mut s, ms(120));
    assert!(!shows(&s, "A") && shows(&s, "B"), "A's exit ended first");
    assert_eq!(*ended.borrow(), ["A"]);
    wait(&mut s, ms(400));
    assert!(!shows(&s, "B") && shows(&s, "C"));
    assert_eq!(*ended.borrow(), ["A", "B"], "each once, as its exit ended");
    assert_eq!(*views.borrow(), ["A", "B", "C"], "each view ran once");
}

/// `dynamic_view` back to a value whose branch still leaves revives it.
#[test]
fn dynamic_view_back_to_a_leaving_value_revives_it() {
    let which = Signal::new(1_u32);
    let views = Rc::new(Cell::new(0_u32));
    let ended = Rc::new(Cell::new(0_u32));
    let (v, e) = (Rc::clone(&views), Rc::clone(&ended));
    let mut s = scenario(move || {
        let (v, e) = (Rc::clone(&v), Rc::clone(&e));
        div()
            .child(dynamic_view(
                move || which.get(),
                move |k: &u32| {
                    v.set(v.get() + 1);
                    let e = Rc::clone(&e);
                    on_cleanup(move || e.set(e.get() + 1));
                    leaving(div()).width(100.0).height(20.0).child(text(format!("v{k}")))
                },
            ))
            .into_element()
    });
    act(&mut s, "2", || which.set(2));
    wait(&mut s, ms(50));
    act(&mut s, "back to 1", || which.set(1));
    assert_eq!(views.get(), 2, "1 revived: only 2 mounted");
    wait(&mut s, ms(400));
    assert!(shows(&s, "v1") && !shows(&s, "v2"));
    assert_eq!(ended.get(), 1, "2 torn down once; 1 never");
}

/// The plan's third scenario: clearing every toast lets each leave at its
/// place, inert, and tears each down once.
#[test]
fn clearing_all_toasts_lets_every_toast_leave() {
    let toasts = Signal::new(vec![1_u32, 2, 3, 4, 5]);
    let ended: Rc<RefCell<Vec<u32>>> = Rc::default();
    let clicks = Rc::new(Cell::new(0_u32));
    let (e, c) = (Rc::clone(&ended), Rc::clone(&clicks));
    let mut s = scenario(move || {
        let (e, c) = (Rc::clone(&e), Rc::clone(&c));
        div()
            .child(each(
                move || toasts.get(),
                |t| *t,
                move |row| {
                    let k = row.key();
                    let (e, c) = (Rc::clone(&e), Rc::clone(&c));
                    on_cleanup(move || e.borrow_mut().push(k));
                    leaving(div())
                        .width(200.0)
                        .height(30.0)
                        .on_click(move |_| c.set(c.get() + 1))
                        .child(text(format!("toast {k}")))
                },
            ))
            .into_element()
    });
    let at = s.locate("toast 3").expect("toast 3 on screen");
    act(&mut s, "clear", || toasts.set(Vec::new()));
    wait(&mut s, ms(50));
    for k in 1..=5 {
        assert!(shows(&s, &format!("toast {k}")), "toast {k} leaves where it was");
    }
    assert_eq!(s.locate("toast 3").ok(), Some(at), "at its place");
    s.click(at.0, at.1);
    s.settle().expect("settled");
    assert_eq!(clicks.get(), 0, "a leaving toast takes no input");
    assert!(ended.borrow().is_empty());
    wait(&mut s, ms(400));
    for k in 1..=5 {
        assert!(!shows(&s, &format!("toast {k}")));
    }
    let mut got = ended.borrow().clone();
    got.sort_unstable();
    assert_eq!(got, [1, 2, 3, 4, 5], "each torn down exactly once");
    wait(&mut s, ms(400));
    assert_eq!(ended.borrow().len(), 5);
}

/// A leaving row keeps its place and is not counted by `index()`.
#[test]
fn a_leaving_row_keeps_its_place_and_is_not_counted() {
    let rows = Signal::new(vec![1_u32, 2, 3]);
    let mut s = scenario(move || {
        div()
            .child(each(
                move || rows.get(),
                |r| *r,
                |row| {
                    let k = row.key();
                    leaving(div())
                        .width(200.0)
                        .height(20.0)
                        .child(text_bound(move || format!("row {k} at {}", row.index())))
                },
            ))
            .into_element()
    });
    let first = s.locate("row 1 at 0").expect("row 1");
    act(&mut s, "drop 1", || rows.set(vec![2, 3]));
    wait(&mut s, ms(50));
    assert_eq!(s.locate("row 1 at 0").ok(), Some(first), "frozen, at its place");
    assert!(shows(&s, "row 2 at 0"), "present rows count present rows only");
    wait(&mut s, ms(400));
    assert!(!shows(&s, "row 1 at 0"));
}

/// A leaving branch is frozen: what it reads is not read again, so a
/// branch shown while a value is there cannot fail as the value goes.
#[test]
fn a_leaving_branch_is_frozen_and_reads_nothing() {
    let sel: Signal<Option<String>> = Signal::new(Some("Ada".to_owned()));
    let label = Signal::new("x".to_owned());
    let mut s = scenario(move || {
        div()
            .child(show(
                move || sel.with(Option::is_some),
                move || {
                    leaving(div()).width(200.0).height(20.0).child(text_bound(move || {
                        let name = sel.with(|s| s.clone().expect("never read without a selection"));
                        format!("{name} {}", label.get())
                    }))
                },
            ))
            .into_element()
    });
    assert!(shows(&s, "Ada x"));
    act(&mut s, "deselect", || sel.set(None));
    wait(&mut s, ms(50));
    assert!(shows(&s, "Ada x"), "its last values, frozen");
    act(&mut s, "relabel while it leaves", || label.set("y".to_owned()));
    assert!(shows(&s, "Ada x"), "a frozen binding does not run");
    act(&mut s, "select again", || sel.set(Some("Bo".to_owned())));
    assert!(
        shows(&s, "Bo y"),
        "revived: its bindings run once against current state"
    );
}

/// Focus inside a leaving overlay returns as its exit begins (ADR-0026,
/// Teardown step 2), and nothing in it can be focused while it leaves.
#[test]
fn focus_returns_as_the_exit_begins() {
    let open = Signal::new(false);
    let trigger = FocusHandle::new();
    let inner: Rc<Cell<Option<FocusHandle>>> = Rc::default();
    let i = Rc::clone(&inner);
    let mut s = scenario(move || {
        let i = Rc::clone(&i);
        div()
            .child(div().width(100.0).height(30.0).track_focus(trigger).child(text("open")))
            .child(show(
                move || open.get(),
                move || {
                    let f = FocusHandle::new();
                    i.set(Some(f));
                    deferred(
                        Positioning::At { x: 100.0, y: 100.0 },
                        leaving(
                            div().layer(
                                Layer::new()
                                    .modal(true)
                                    .focus_scope(FocusScope::new().trapped(true).auto_focus(AutoFocus::Node(f))),
                            ),
                        )
                        .width(200.0)
                        .height(60.0)
                        .child(div().width(100.0).height(30.0).track_focus(f).child(text("inside"))),
                    )
                },
            ))
            .into_element()
    });
    act(&mut s, "focus trigger", || trigger.focus());
    act(&mut s, "open", || open.set(true));
    let f = inner.get().expect("mounted");
    assert!(focused(&mut s, f), "auto focus");
    act(&mut s, "close", || open.set(false));
    assert!(focused(&mut s, trigger), "focus back to the trigger as the exit begins");
    assert!(shows(&s, "inside"), "still painted");
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle().expect("settled");
    assert!(!focused(&mut s, f), "Tab never reaches a leaving node");
    act(&mut s, "steal", || f.focus());
    assert!(!focused(&mut s, f), "nor does code");
    act(&mut s, "reopen", || open.set(true));
    assert_eq!(inner.get(), Some(f), "revived, not mounted again");
    assert_eq!(s.open_layers().len(), 1, "its layer open again, once");
}

/// A branch with no exit is torn down in the commit that removed it, and
/// mounted anew when it comes back: there is nothing to revive.
#[test]
fn a_branch_with_no_exit_is_torn_down_at_once() {
    let open = Signal::new(true);
    let views = Rc::new(Cell::new(0_u32));
    let cleanups = Rc::new(Cell::new(0_u32));
    let (v, c) = (Rc::clone(&views), Rc::clone(&cleanups));
    let mut s = scenario(move || {
        let (v, c) = (Rc::clone(&v), Rc::clone(&c));
        div()
            .child(show(
                move || open.get(),
                move || {
                    v.set(v.get() + 1);
                    let c = Rc::clone(&c);
                    on_cleanup(move || c.set(c.get() + 1));
                    div().width(100.0).height(20.0).child(text("plain"))
                },
            ))
            .into_element()
    });
    act(&mut s, "close", || open.set(false));
    assert!(!shows(&s, "plain"));
    assert_eq!(cleanups.get(), 1, "torn down in the same frame");
    act(&mut s, "open", || open.set(true));
    assert_eq!(views.get(), 2, "a new mount");
    assert_eq!(cleanups.get(), 1);
}

/// A control node unmounted while its rows leave tears each down once,
/// then; their exits end nothing more.
#[test]
fn a_node_unmounted_while_its_rows_leave_tears_each_down_once() {
    let outer = Signal::new(true);
    let rows = Signal::new(vec![1_u32, 2, 3]);
    let ended: Rc<RefCell<Vec<u32>>> = Rc::default();
    let e = Rc::clone(&ended);
    let mut s = scenario(move || {
        let e = Rc::clone(&e);
        div()
            .child(show(
                move || outer.get(),
                move || {
                    let e = Rc::clone(&e);
                    div().child(each(
                        move || rows.get(),
                        |r| *r,
                        move |row| {
                            let k = row.key();
                            let e = Rc::clone(&e);
                            on_cleanup(move || e.borrow_mut().push(k));
                            leaving(div()).width(100.0).height(20.0).child(text(format!("r{k}")))
                        },
                    ))
                },
            ))
            .into_element()
    });
    act(&mut s, "clear", || rows.set(Vec::new()));
    wait(&mut s, ms(50));
    assert!(ended.borrow().is_empty(), "leaving");
    act(&mut s, "unmount the list", || outer.set(false));
    assert_eq!(
        *ended.borrow(),
        [3, 2, 1],
        "torn down with their node, the last placed first"
    );
    wait(&mut s, ms(400));
    assert_eq!(ended.borrow().len(), 3, "exactly once");
}

/// Rows `[1, 2, 3]` with exits, in a box hidden while `outer` is false;
/// row 3 hidden by its own root while `own` is false. Each row's
/// teardown pushes its key into the list returned.
fn hideable_rows(outer: Signal<bool>, own: Signal<bool>, rows: Signal<Vec<u32>>) -> (Scenario, Rc<RefCell<Vec<u32>>>) {
    let ended: Rc<RefCell<Vec<u32>>> = Rc::default();
    let e = Rc::clone(&ended);
    let shown = |on: bool| if on { Display::Block } else { Display::None };
    let s = scenario(move || {
        let e = Rc::clone(&e);
        div()
            .child(div().display(move || shown(outer.get())).child(each(
                move || rows.get(),
                |r| *r,
                move |row| {
                    let k = row.key();
                    let e = Rc::clone(&e);
                    on_cleanup(move || e.borrow_mut().push(k));
                    let d = leaving(div()).width(100.0).height(20.0).child(text(format!("row {k}")));
                    if k == 3 { d.display(move || shown(own.get())) } else { d }
                },
            )))
            .into_element()
    });
    (s, ended)
}

/// D046 §4: a row removed while its node is offstage (an ancestor
/// hidden, or its own root) has no exit to show: it is torn down in the
/// frame it is removed in. Shown again, a removed row plays its exit.
#[test]
fn a_row_removed_while_hidden_is_torn_down_at_once() {
    let (outer, own, rows) = (Signal::new(true), Signal::new(true), Signal::new(vec![1_u32, 2, 3]));
    let (mut s, ended) = hideable_rows(outer, own, rows);
    act(&mut s, "hide row 3 itself", || own.set(false));
    act(&mut s, "remove row 3", || rows.set(vec![1, 2]));
    assert_eq!(*ended.borrow(), [3], "its own root hidden: torn down at once");
    act(&mut s, "hide the box", || outer.set(false));
    act(&mut s, "remove row 2", || rows.set(vec![1]));
    assert_eq!(*ended.borrow(), [3, 2], "an ancestor hidden: torn down at once");
    act(&mut s, "show the box", || outer.set(true));
    act(&mut s, "remove row 1", || rows.set(vec![]));
    assert_eq!(*ended.borrow(), [3, 2], "shown: it leaves, its exit playing");
    assert!(shows(&s, "row 1"));
    wait(&mut s, ms(400));
    assert_eq!(*ended.borrow(), [3, 2, 1]);
}

/// D046 §4: a leaving row whose ancestor becomes hidden ends its exit
/// then, torn down in that frame.
#[test]
fn a_leaving_row_hidden_by_an_ancestor_ends_its_exit() {
    let (outer, own, rows) = (Signal::new(true), Signal::new(true), Signal::new(vec![1_u32, 2, 3]));
    let (mut s, ended) = hideable_rows(outer, own, rows);
    act(&mut s, "remove row 2", || rows.set(vec![1, 3]));
    wait(&mut s, ms(50));
    assert!(ended.borrow().is_empty(), "leaving, its exit playing");
    assert!(shows(&s, "row 2"));
    act(&mut s, "hide the box", || outer.set(false));
    assert_eq!(*ended.borrow(), [2], "its exit ended as it went offstage");
    act(&mut s, "show the box", || outer.set(true));
    assert!(!shows(&s, "row 2"), "not back");
    wait(&mut s, ms(400));
    assert_eq!(*ended.borrow(), [2], "once");
}

#[test]
fn a_hidden_descendant_does_not_end_its_rows_visible_exit() {
    let open = Signal::new(true);
    let ended = Rc::new(Cell::new(false));
    let cleaned = Rc::clone(&ended);
    let mut s = scenario(move || {
        let cleaned = Rc::clone(&cleaned);
        div()
            .child(show(
                move || open.get(),
                move || {
                    let cleaned = Rc::clone(&cleaned);
                    on_cleanup(move || cleaned.set(true));
                    leaving(div())
                        .width(100.0)
                        .height(20.0)
                        .child(text("leaving row"))
                        .child(div().display(Display::None))
                        .into_element()
                },
            ))
            .into_element()
    });
    assert!(shows(&s, "leaving row"));
    act(&mut s, "remove the row", || open.set(false));
    assert!(shows(&s, "leaving row"));
    assert!(!ended.get());
    wait(&mut s, ms(400));
    assert!(ended.get());
    assert!(!shows(&s, "leaving row"));
}

/// A row whose output splices two roots, independently visible at removal.
fn spliced_roots(layer: Option<bool>) {
    let open = Signal::new(true);
    let ancestor = Signal::new(true);
    let ended = Rc::new(Cell::new(0_u32));
    let cleaned = Rc::clone(&ended);
    let mut s = scenario(move || {
        let cleaned = Rc::clone(&cleaned);
        div()
            .child(
                div()
                    .display(move || if ancestor.get() { Display::Block } else { Display::None })
                    .child(show(
                        move || open.get(),
                        move || {
                            let cleaned = Rc::clone(&cleaned);
                            on_cleanup(move || cleaned.set(cleaned.get().saturating_add(1)));
                            each(
                                || vec![0_u32, 1],
                                |k| *k,
                                move |row| {
                                    let first = row.key() == 0;
                                    let shown = first != layer.unwrap_or(false);
                                    let root = leaving(div())
                                        .display(if shown { Display::Block } else { Display::None })
                                        .width(100.0)
                                        .height(20.0)
                                        .child(text(if first { "first root" } else { "second root" }));
                                    if layer.is_some() && !first {
                                        deferred(Positioning::Fill, root).into_element()
                                    } else {
                                        root.into_element()
                                    }
                                },
                            )
                        },
                    )),
            )
            .into_element()
    });
    let visible = if layer == Some(true) {
        "second root"
    } else {
        "first root"
    };
    assert!(shows(&s, visible), "visible before removal");
    act(&mut s, "remove both roots", || open.set(false));
    assert!(shows(&s, visible), "the placed root keeps the row alive");
    assert_eq!(ended.get(), 0);
    wait(&mut s, ms(30));
    assert!(shows(&s, visible), "a quiet pass keeps the placed root");
    act(&mut s, "hide the common declarer", || ancestor.set(false));
    assert!(!shows(&s, visible));
    assert_eq!(ended.get(), 1, "the last placed root is now offstage");
    wait(&mut s, ms(400));
    assert_eq!(ended.get(), 1);
}

#[test]
fn a_spliced_row_keeps_exiting_with_only_one_root_placed() {
    spliced_roots(None);
}

#[test]
fn a_hidden_deferred_sibling_does_not_end_the_in_flow_exit() {
    spliced_roots(Some(false));
}

#[test]
fn a_placed_deferred_sibling_keeps_the_row_alive() {
    spliced_roots(Some(true));
}

#[test]
fn an_unbuilt_deferred_exit_ends_under_a_hidden_declarer() {
    let open = Signal::new(true);
    let ended = Rc::new(Cell::new(0));
    let cleaned = Rc::clone(&ended);
    let mut s = scenario(move || {
        let cleaned = Rc::clone(&cleaned);
        div()
            .child(div().display(Display::None).child(show(
                move || open.get(),
                move || {
                    let cleaned = Rc::clone(&cleaned);
                    on_cleanup(move || cleaned.set(cleaned.get() + 1));
                    deferred(Positioning::Fill, leaving(div()).child(text("unbuilt")))
                },
            )))
            .into_element()
    });
    assert!(!shows(&s, "unbuilt"));
    act(&mut s, "remove the unbuilt deferred output", || open.set(false));
    assert_eq!(ended.get(), 1, "nothing was placed, so the exit ends this frame");
    wait(&mut s, ms(400));
    assert_eq!(ended.get(), 1);
}

#[test]
fn an_offstage_row_does_not_end_another_rows_exit() {
    let rows = Signal::new(vec![1_u32, 2, 3]);
    let (mut s, ended) = hideable_rows(Signal::new(true), Signal::new(false), rows);
    act(&mut s, "remove the second and third rows", || rows.set(vec![1]));
    assert_eq!(*ended.borrow(), [3]);
    assert!(shows(&s, "row 2"));
    wait(&mut s, ms(400));
    assert_eq!(*ended.borrow(), [3, 2]);
}

#[test]
fn a_row_inside_a_never_placed_layer_ends_in_the_removal_frame() {
    let open = Signal::new(true);
    let mounts = Rc::new(Cell::new(0_u32));
    let cleanups = Rc::new(Cell::new(0_u32));
    let (mounted, cleaned) = (Rc::clone(&mounts), Rc::clone(&cleanups));
    let mut s = scenario(move || {
        let (mounted, cleaned) = (Rc::clone(&mounted), Rc::clone(&cleaned));
        div()
            .child(div().display(Display::None).child(deferred(
                Positioning::Fill,
                div().child(show(
                    move || open.get(),
                    move || {
                        mounted.set(mounted.get().saturating_add(1));
                        let cleaned = Rc::clone(&cleaned);
                        on_cleanup(move || cleaned.set(cleaned.get().saturating_add(1)));
                        leaving(div()).child(text("inside"))
                    },
                )),
            )))
            .into_element()
    });
    assert_eq!(mounts.get(), 1);
    assert!(!shows(&s, "inside"));
    act(&mut s, "remove the row inside the unbuilt layer", || open.set(false));
    assert_eq!(cleanups.get(), 1, "cleanup in the removal frame");
    wait(&mut s, ms(400));
    assert_eq!(cleanups.get(), 1, "cleanup runs once");
}

/// Where the property that makes the field's branch wait a pass is bound.
#[derive(Clone, Copy, Debug)]
enum BoundOn {
    Field,
    Around,
    /// A `keyed` branch inside the field's own branch.
    Nested,
}

/// Two branches that show one text field, the first 500 wide and the
/// second 50, with an exit to play or none.
fn one_field_in_two_branches(which: Signal<u32>, field: TextField, on: BoundOn, exit: bool) -> Scenario {
    let lit = Signal::new(true);
    let fade = move || if lit.get() { 1.0 } else { 0.5 };
    scenario(move || {
        div()
            .child(dynamic_view(
                move || which.get(),
                move |k: &u32| {
                    let width = if *k == 1 { 500.0 } else { 50.0 };
                    let input = move || text_input(&field).width(width).height(20.0);
                    let branch = if exit { leaving(div()) } else { div() };
                    match on {
                        BoundOn::Field => branch.child(input().opacity(fade)),
                        BoundOn::Around => branch.child(div().opacity(fade).child(input())),
                        BoundOn::Nested => branch.child(keyed(
                            move || Some(lit.get()),
                            |_| 0_u32,
                            move |_| div().opacity(fade).child(input()),
                        )),
                    }
                },
            ))
            .into_element()
    })
}

/// The width of each text field on screen and how far it is scrolled.
fn fields(s: &Scenario) -> Vec<(f32, f32)> {
    let outside = gui::inspect::OUTSIDE;
    s.last()
        .walk()
        .filter(|n| matches!(n.content, gui::layout::Content::Input { .. }))
        .map(|n| (n.bounds(outside).width, n.scroll(outside).map_or(0.0, |s| s.offset.0)))
        .collect()
}

/// A branch that leaves gives up its text field in the pass it starts to
/// leave: the branch that comes shows the same one, has its focus and takes
/// what is typed.
#[test]
fn a_leaving_branch_gives_its_text_field_to_the_one_that_comes() {
    for on in [BoundOn::Field, BoundOn::Around, BoundOn::Nested] {
        let which = Signal::new(1_u32);
        let field = TextField::new("");
        let mut s = one_field_in_two_branches(which, field, on, false);
        act(&mut s, "focus", || field.focus.focus());
        s.type_text("a");
        act(&mut s, "swap", || which.set(2));
        s.type_text("b");
        s.settle().expect("typed");
        assert_eq!(fields(&s).len(), 1, "{on:?}: the old field is gone");
        assert_eq!(field.text(), "ab", "{on:?}: typing goes on in the new field");
        act(&mut s, "focus again", || field.focus.focus());
        s.type_text("c");
        assert_eq!(field.text(), "abc", "{on:?}: and once focused again");
    }
}

/// The same while the old branch plays its exit, and back: the branch that
/// is revived claims its field again.
#[test]
fn a_revived_branch_claims_its_text_field_again() {
    for on in [BoundOn::Field, BoundOn::Around, BoundOn::Nested] {
        let which = Signal::new(1_u32);
        let field = TextField::new("");
        let mut s = one_field_in_two_branches(which, field, on, true);
        act(&mut s, "focus", || field.focus.focus());
        for (to, typed, text) in [(2, "b", "b"), (1, "c", "bc"), (2, "d", "bcd")] {
            act(&mut s, "swap", || which.set(to));
            wait(&mut s, ms(50));
            assert_eq!(fields(&s).len(), 2, "{on:?} to {to}: the other still leaves");
            s.type_text(typed);
            s.settle().expect("typed");
            assert_eq!(field.text(), text, "{on:?} to {to}");
        }
        wait(&mut s, ms(400));
        s.type_text("e");
        assert_eq!(field.text(), "bcde", "{on:?}: the exit's end takes nothing away");
    }
}

/// The plain field of a password leaves as the hidden one comes: what is
/// typed since shows in dots alone, and a revived plain field shows it.
#[test]
fn a_leaving_text_field_keeps_the_text_it_had() {
    let hidden = Signal::new(false);
    let field = TextField::new("");
    let mut s = scenario(move || {
        div()
            .child(dynamic_view(
                move || hidden.get(),
                move |hidden: &bool| {
                    let kind = if *hidden { InputType::Password } else { InputType::Text };
                    leaving(div()).child(text_input(&field).input_type(kind).width(200.0).height(20.0))
                },
            ))
            .into_element()
    });
    let shown = |s: &Scenario| {
        let mut all: Vec<String> = s
            .last()
            .walk()
            .filter_map(|n| match &n.content {
                gui::layout::Content::Input { edit, .. } => Some(edit.text.to_string()),
                _ => None,
            })
            .collect();
        all.sort();
        all
    };
    act(&mut s, "focus", || field.focus.focus());
    s.type_text("a");
    s.settle().expect("typed");
    act(&mut s, "hide", || hidden.set(true));
    s.type_text("b");
    s.settle().expect("typed");
    assert_eq!(shown(&s), ["a", "••"], "the copy keeps the text it had");
    act(&mut s, "show again", || hidden.set(false));
    assert_eq!(shown(&s), ["ab", "••"], "the revived field shows the text now");
}

/// A leaving copy wider than its text has nowhere to scroll: it does not
/// take the field the other branch shows back to its start.
#[test]
fn a_leaving_branch_does_not_scroll_the_text_field_it_gave_up() {
    let which = Signal::new(1_u32);
    let field = TextField::new("");
    let mut s = one_field_in_two_branches(which, field, BoundOn::Field, true);
    act(&mut s, "focus", || field.focus.focus());
    act(&mut s, "swap", || which.set(2));
    s.type_text("a text wider than fifty");
    s.settle().expect("typed");
    let scrolled = |s: &Scenario| fields(s).into_iter().find(|f| f.0 < 100.0).map(|f| f.1);
    let while_leaving = scrolled(&s);
    assert_eq!(fields(&s).len(), 2, "the old field still leaves");
    assert!(
        while_leaving.is_some_and(|x| x > 20.0),
        "the caret is in view: {while_leaving:?}"
    );
    wait(&mut s, ms(400));
    assert_eq!(fields(&s).len(), 1);
    assert_eq!(scrolled(&s), while_leaving);
}
