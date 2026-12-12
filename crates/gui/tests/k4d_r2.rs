//! K4d review round 2: every reviewer repro, kept as a regression test
//! (ADR-0036, `docs/m10/k4d-review-r2-merged.md`).
//!
//! - Codex 1 (classes 2, 15): held work released at a thaw runs after its
//!   row froze again before the drain.
//! - Codex 2 (classes 7, 15): a new effect under a branch whose parent's
//!   commit is pending ran its first run at once.
//! - Codex 3 (classes 4, 16): one commit reviving two rows released their
//!   held posts in thaw order, not in the order they were posted.
//! - Opus: work registered by a leaving row stays frozen while its exit plays.
//!   A live sibling supplies changing scroll and list geometry.

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gui::app::Scenario;
use gui::component::{each, run_post, show};
use gui::prelude::*;
use gui::window::Input;
use gui::{Animation, Div, Element, ListState, Members, Root, Scope, ScrollHandle, Signal, div, key_of, text};

const EXIT_MS: f32 = 200.0;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn bump(c: &Cell<u32>) {
    c.set(c.get().saturating_add(1));
}

fn leaving(d: Div) -> Div {
    d.duration_ms(EXIT_MS).exit_animation(Animation::exit().fade(0.0))
}

fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 400, 300, 1.0).expect("a scenario");
    s.check_cold(true);
    s.play_motion();
    s.settle().expect("settled");
    s
}

fn shows(s: &Scenario, t: &str) -> bool {
    s.last()
        .walk()
        .find(|node| gui::inspect::find_text(std::slice::from_ref(*node), t).is_some())
        .is_some()
}

// ---------------------------------------------------------------- Codex

/// Codex r2 1: a held port post does not run after its row froze again
/// between its release and the drain.
#[test]
fn refrozen_before_delivery() {
    codex_1();
}

fn codex_1() {
    let open = Signal::new(true);
    let port = Rc::new(Cell::new(None));
    let calls = Rc::new(Cell::new(0_u32));
    let (p, c) = (Rc::clone(&port), Rc::clone(&calls));
    let scope = Scope::new();
    let root = scope.run(|| {
        Root::new(move || {
            let (p, c) = (Rc::clone(&p), Rc::clone(&c));
            div()
                .child(show(
                    move || open.get(),
                    move || {
                        let c = Rc::clone(&c);
                        p.set(Some(gui::port(move |()| bump(&c))));
                        div().duration_ms(1000.0).exit_animation(Animation::exit().fade(0.0))
                    },
                ))
                .into_element()
        })
    });
    let _ = root.resolve();
    open.set(false);
    let _ = root.resolve();
    let port = port.get().expect("made");
    assert!(port.is_open());
    port.post(());
    assert_eq!(calls.get(), 0);
    open.set(true);
    let _ = root.resolve();
    open.set(false);
    let _ = root.resolve();
    run_post();
    assert_eq!(calls.get(), 0, "delivered while frozen again");
    scope.dispose();
}

/// Codex r2 2: an effect made under a branch whose parent's commit is
/// pending makes its first run only once that commit is whole (and so
/// never, as the commit freezes the branch).
#[test]
fn first_effect_while_parent_commit_pending() {
    let open = Signal::new(true);
    let child = Rc::new(Cell::new(None));
    let handle = Rc::clone(&child);
    let scope = Scope::new();
    let root = scope.run(|| {
        Root::new(move || {
            let handle = Rc::clone(&handle);
            div()
                .child(show(
                    move || open.get(),
                    move || {
                        handle.set(Some(Scope::new()));
                        div().duration_ms(1000.0).exit_animation(Animation::exit().fade(0.0))
                    },
                ))
                .into_element()
        })
    });
    let _ = root.resolve();
    open.set(false);
    let called = Rc::new(Cell::new(false));
    let c = Rc::clone(&called);
    child
        .get()
        .expect("made")
        .run(|| gui::Effect::new(move || c.set(!open.get())));
    let _ = root.resolve();
    assert!(!called.get(), "the effect observed deselection");
    scope.dispose();
}

/// Codex r2 3: one commit that revives two rows delivers their held posts
/// in the order they were posted, across rows.
#[test]
fn revival_delivery_order() {
    codex_3();
}

fn codex_3() {
    let open = Signal::new(true);
    let ports = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (p, c) = (Rc::clone(&ports), Rc::clone(&seen));
    let mut s = Scenario::measuring(
        move || {
            let (p, c) = (Rc::clone(&p), Rc::clone(&c));
            div()
                .child(each(
                    move || if open.get() { vec![1_u32, 2] } else { vec![] },
                    |x| *x,
                    move |row| {
                        let c = Rc::clone(&c);
                        let k = row.key();
                        p.borrow_mut().push(gui::port(move |()| c.borrow_mut().push(k)));
                        div().duration_ms(1000.0).exit_animation(Animation::exit().fade(0.0))
                    },
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(false);
    s.play_motion();
    s.settle().expect("settled");
    s.act("close", || open.set(false));
    s.settle().expect("settled");
    let port = |i: usize| ports.borrow().get(i).copied().expect("made");
    port(1).post(());
    port(0).post(());
    assert!(seen.borrow().is_empty());
    s.act("revive both", || open.set(true));
    s.settle().expect("settled");
    assert_eq!(*seen.borrow(), [2, 1], "posted order, across rows");
}

/// Opus r2, minor (class 16): held work of different kinds is released in
/// the order it fell due, not kind by kind: a port's post held before a
/// hook after layout runs before it.
#[test]
fn held_post_then_hook_run_in_due_order() {
    let open = Signal::new(true);
    let port = Rc::new(Cell::new(None));
    let stash: Rc<Cell<Option<Scope>>> = Rc::default();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (p, st, c) = (Rc::clone(&port), Rc::clone(&stash), Rc::clone(&seen));
    let mut s = Scenario::measuring(
        move || {
            let (p, st, c) = (Rc::clone(&p), Rc::clone(&st), Rc::clone(&c));
            div()
                .child(show(
                    move || open.get(),
                    move || {
                        let c = Rc::clone(&c);
                        st.set(Some(Scope::new()));
                        p.set(Some(gui::port(move |()| c.borrow_mut().push("post"))));
                        div().duration_ms(1000.0).exit_animation(Animation::exit().fade(0.0))
                    },
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("a scenario");
    s.play_motion();
    s.settle().expect("settled");
    s.act("close", || open.set(false));
    s.settle().expect("settled");
    port.get().expect("made").post(());
    let c = Rc::clone(&seen);
    stash
        .get()
        .expect("the branch's scope")
        .run(|| gui::component::after_layout(move || c.borrow_mut().push("hook")));
    s.settle().expect("settled");
    assert!(seen.borrow().is_empty(), "held while it leaves");
    s.act("reopen", || open.set(true));
    s.settle().expect("settled");
    assert_eq!(*seen.borrow(), ["post", "hook"], "in the order they fell due");
}

/// The broken switches (ADR-0036). With held work released at the thaw,
/// in that thaw's order and forgetting its owner (K4d r1's rule), Codex 3
/// fails. Codex 1 does not: what decides is the check as the work would
/// run, which still asks the port's own owner (its deliver is kept with
/// it), so a release that forgets cannot run it; with that check off
/// (the gate broken), Codex 1 fails.
#[cfg(debug_assertions)]
#[test]
fn broken_switches_fail_codex_1_and_3() {
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            gui::engine::inject(None);
        }
    }
    let fails = |fault, f: fn()| {
        gui::engine::inject(Some(fault));
        let _off = Off;
        std::panic::catch_unwind(f).is_err()
    };
    use gui::engine::GateFault::{Gate, ReleaseAtThaw};
    assert!(fails(ReleaseAtThaw, codex_3), "Codex 3 passes with release at thaw");
    assert!(fails(Gate, codex_1), "Codex 1 passes with the gate off");
    assert!(!fails(ReleaseAtThaw, codex_1), "Codex 1 rests on the check as it runs");
    // The switch off, both pass on the same thread.
    codex_1();
    codex_3();
}

// ---------------------------------------------------------------- Opus

/// Rows `[1, 2]`, each built by `row(key)`; row 2's hook counts into
/// `calls`. Row 2 is removed and its exit plays: five frames 20 ms apart,
/// then a resize (a layout of everything). What row 2's hook was called
/// meanwhile.
fn calls_while_leaving(row: impl Fn(u32, Rc<Cell<u32>>) -> Div + 'static) -> u32 {
    let rows = Signal::new(vec![1_u32, 2]);
    let calls = Rc::new(Cell::new(0_u32));
    let c = Rc::clone(&calls);
    let row = Rc::new(row);
    let mut s = scenario(move || {
        let (c, row) = (Rc::clone(&c), Rc::clone(&row));
        div()
            .child(each(
                move || rows.get(),
                |r| *r,
                move |r| {
                    let k = r.key();
                    row(k, Rc::clone(&c)).child(text(format!("r{k}"))).into_element()
                },
            ))
            .into_element()
    });
    s.act("remove row 2", || rows.set(vec![1]));
    s.settle().expect("settled");
    assert!(shows(&s, "r2"), "row 2 is leaving");
    calls.set(0);
    for _ in 0..5 {
        s.wait(ms(20));
        s.settle().expect("settled");
    }
    s.resize(380, 280).expect("resized");
    s.settle().expect("settled");
    assert!(shows(&s, "r2"), "still leaving");
    calls.get()
}

/// Opus r2: a scroll layout watcher registered in a leaving
/// row runs nothing while its exit plays.
#[test]
fn scroll_layout_watcher_in_a_leaving_row() {
    let live = ScrollHandle::new();
    let widths = Rc::new(Cell::new(None));
    let seen = Rc::clone(&widths);
    let n = calls_while_leaving(move |k, calls| {
        let h = if k == 1 { live } else { ScrollHandle::new() };
        if k == 2 {
            gui::watch(move || live.layout(), move |_, _| bump(&calls));
        } else {
            let seen = Rc::clone(&seen);
            gui::watch(
                move || live.layout().map(|l| l.bounds.width),
                move |w, old| seen.set(old.zip(*w)),
            );
        }
        leaving(div())
            .width(pct(100.0))
            .height(40.0)
            .overflow_y(Overflow::Scroll)
            .track_scroll(&h)
            .child(div().height(100.0))
    });
    assert_eq!(widths.get(), Some((400.0, 380.0)));
    assert_eq!(n, 0, "the leaving row observed the live scroll resize");
}

/// Opus r2: a members list's watcher registered in a leaving row runs
/// nothing while its exit plays.
#[test]
fn members_on_laid_out_in_a_leaving_row() {
    let n = calls_while_leaving(|k, calls| {
        let m: Members<u32> = Members::new();
        if k == 2 {
            m.on_laid_out(move |_| bump(&calls));
        }
        leaving(div()).width(100.0).height(20.0).member(&m, k)
    });
    assert_eq!(n, 0, "a leaving row's members watcher ran");
}

/// By reading (Opus r2): a list view watcher registered in a
/// leaving row runs nothing while its exit plays.
#[test]
fn list_view_watcher_in_a_leaving_row() {
    let live = ListState::new(20.0);
    let widths = Rc::new(Cell::new(None));
    let seen = Rc::clone(&widths);
    let n = calls_while_leaving(move |k, calls| {
        let list = if k == 1 { live } else { ListState::new(20.0) };
        if k == 2 {
            gui::watch(move || live.view(), move |_, _| bump(&calls));
        } else {
            let seen = Rc::clone(&seen);
            gui::watch(move || live.view().width, move |w, old| seen.set(Some((*old, *w))));
        }
        leaving(div()).width(pct(100.0)).height(60.0).child(
            gui::virtual_each(
                &list,
                || 10,
                |i| key_of(&format!("v{i}")),
                |row| {
                    let i = row.index_untracked();
                    div().height(20.0).child(text(format!("v{i}"))).into_element()
                },
            )
            .height(60.0),
        )
    });
    assert_eq!(widths.get(), Some((400.0, 380.0)));
    assert_eq!(n, 0, "the leaving row observed the live list resize");
}

/// By reading (Opus r2): a scroll container's `on_reveal` hook registered
/// by a leaving row answers nothing while its exit plays, though its
/// container is live (shown outside the row: what saves it is its
/// owner's state, not the row's inertness). After the exit, its owner
/// gone, it never runs.
#[test]
fn on_reveal_in_a_leaving_row() {
    let rows = Signal::new(vec![1_u32, 2]);
    let shown = Signal::new(false);
    let stash: Rc<Cell<Option<Scope>>> = Rc::default();
    let handle: Rc<Cell<Option<ScrollHandle>>> = Rc::default();
    let (st, h) = (Rc::clone(&stash), Rc::clone(&handle));
    let mut s = scenario(move || {
        let (st, h) = (Rc::clone(&st), Rc::clone(&h));
        div()
            .child(each(
                move || rows.get(),
                |r| *r,
                move |r| {
                    if r.key() == 2 {
                        st.set(Some(Scope::new()));
                    }
                    leaving(div()).width(100.0).height(20.0).into_element()
                },
            ))
            .child(show(
                move || shown.get(),
                move || {
                    let h = h.get().expect("made");
                    div()
                        .track_scroll(&h)
                        .overflow_y(Overflow::Scroll)
                        .width(100.0)
                        .height(50.0)
                        .child(div().height(300.0))
                        .child(div().key(key_of("far")).aria_label("far").focusable().height(40.0))
                },
            ))
            .into_element()
    });
    let calls = Rc::new(Cell::new(0_u32));
    let c = Rc::clone(&calls);
    stash.get().expect("row 2's scope").run(|| {
        let h = ScrollHandle::new();
        h.on_reveal(move |_| {
            bump(&c);
            false
        });
        handle.set(Some(h));
    });
    s.act("show the container", || shown.set(true));
    s.settle().expect("settled");
    let reveal = |s: &mut Scenario| {
        let mut ts = gui::text::TextSystem::new();
        let tree = gui::access::tree(s.last(), gui::focus::focused(), 1.0, "t", &mut ts);
        let target_node = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("far"))
            .map(|(id, _)| *id)
            .expect("the far child");
        drop(s.send(Input::Act(accesskit::ActionRequest {
            action: accesskit::Action::ScrollIntoView,
            target_tree: accesskit::TreeId::ROOT,
            target_node,
            data: None,
        })));
        s.settle().expect("settled");
    };
    reveal(&mut s);
    assert_eq!(calls.get(), 1, "a live owner's reveal runs");
    s.act("remove row 2", || rows.set(vec![1]));
    s.settle().expect("settled");
    calls.set(0);
    for _ in 0..3 {
        reveal(&mut s);
        s.wait(ms(20));
        s.settle().expect("settled");
    }
    assert_eq!(calls.get(), 0, "a leaving row's reveal hook ran");
    s.wait(ms(400));
    s.settle().expect("settled");
    reveal(&mut s);
    assert_eq!(calls.get(), 0, "a torn-down row's reveal hook ran");
}
