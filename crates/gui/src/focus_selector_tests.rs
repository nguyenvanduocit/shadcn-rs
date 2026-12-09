//! FOCUS-SELECTOR (D230): focus is a selector inside the focus commit. A
//! move re-runs the readers of the two nodes it leaves and reaches; the
//! failure classes it meets (docs/failure-classes.md 1, 3, 12, 13, 16, 19);
//! and the dispatch generator's focus moves, judged against a cold
//! rebuild and against every node's `is_focused` equal to the focused
//! value, which a broken `set` (the old flag left on) fails.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::{FocusHandle, FocusRoot, focused_now, set_focus};
use crate::app::Scenario;
use crate::component::show;
use crate::events::{Modifiers, NamedKey};
use crate::prelude::*;
use crate::testing::{Rng, run_seeded};
use crate::{Color, FocusScope, Layer, Positioning, Signal, deferred, div, text};

/// Names of the generator's nodes, by index (a frame node's name is static).
const NAMES: [&str; 12] = ["n0", "n1", "n2", "n3", "n4", "n5", "n6", "n7", "n8", "n9", "n10", "n11"];

const ON: Color = Color::BLACK;
const OFF: Color = Color::WHITE;

/// Live runs of each reader, by node (a cold frame's runs not counted: a
/// check runs every binding once, and writes nothing live).
type Runs = Rc<RefCell<Vec<u32>>>;

fn count(runs: &Runs, i: usize) {
    if !crate::engine::forking()
        && let Some(n) = runs.borrow_mut().get_mut(i)
    {
        *n = n.saturating_add(1);
    }
}

/// Node `i`: focusable through `h`, its background bound to `is_focused`.
fn node(i: usize, h: FocusHandle, runs: &Runs) -> crate::Div {
    let runs = Rc::clone(runs);
    div()
        .named(NAMES[i])
        .width(30.0)
        .height(12.0)
        .track_focus(h)
        .background(move || {
            count(&runs, i);
            if h.is_focused() { ON } else { OFF }
        })
        .child(text(NAMES[i]))
}

/// The text of node `i`'s hint, shown while its ring shows.
const HINTS: [&str; 12] = ["h0", "h1", "h2", "h3", "h4", "h5", "h6", "h7", "h8", "h9", "h10", "h11"];

/// [`node`], roved: ArrowDown and ArrowUp move focus to the next and
/// previous handle, and a `show` reading the node's own
/// `Interaction::focus_visible()` holds its hint (issue 384: such a
/// source, read before the node was bound, never woke).
fn roved(i: usize, handles: &Rc<Vec<FocusHandle>>, look: crate::Interaction, runs: &Runs) -> crate::Div {
    let hs = Rc::clone(handles);
    node(i, handles[i], runs)
        .interaction(look)
        .on_key_down(move |k| {
            let next = match k.key {
                crate::events::Key::Named(NamedKey::ArrowDown) => i.checked_add(1),
                crate::events::Key::Named(NamedKey::ArrowUp) => i.checked_sub(1),
                _ => return false,
            };
            if let Some(h) = next.and_then(|n| hs.get(n)) {
                h.focus();
            }
            true
        })
        .child(show(move || look.focus_visible(), move || text(HINTS[i])))
}

/// Which nodes show their hint.
fn hinted(s: &Scenario, n: usize) -> Vec<bool> {
    (0..n)
        .map(|i| {
            s.last()
                .walk()
                .find(|node| crate::inspect::find_text(std::slice::from_ref(*node), HINTS[i]).is_some())
                .is_some()
        })
        .collect()
}

/// What each node's frame shows: `Some(on)` mounted, `None` not.
fn shown(s: &Scenario, n: usize) -> Vec<Option<bool>> {
    (0..n)
        .map(|i| {
            s.last()
                .walk()
                .find(|f| f.name == Some(NAMES[i]))
                .map(|f| f.look.background == Some(ON))
        })
        .collect()
}

/// The generator's page: `n` nodes, each shown while its flag is on.
struct Page {
    s: Scenario,
    handles: Vec<FocusHandle>,
    mounted: Vec<Signal<bool>>,
    runs: Runs,
}

/// The page, every frame checked against a cold rebuild when `cold`.
fn page(n: usize, cold: bool) -> Page {
    let handles: Vec<FocusHandle> = (0..n).map(|_| FocusHandle::new()).collect();
    let mounted: Vec<Signal<bool>> = (0..n).map(|_| Signal::new(true)).collect();
    let runs: Runs = Rc::new(RefCell::new(vec![0; n]));
    let looks: Vec<crate::Interaction> = (0..n).map(|_| crate::Interaction::new()).collect();
    let (h, m, r) = (Rc::new(handles.clone()), mounted.clone(), Rc::clone(&runs));
    let mut s = Scenario::measuring(
        move || {
            let mut root = div();
            for i in 0..n {
                let (hs, mi, ri, look) = (Rc::clone(&h), m[i], Rc::clone(&r), looks[i]);
                root = root.child(show(move || mi.get(), move || roved(i, &hs, look, &ri)));
            }
            root.into_element()
        },
        240,
        400,
        1.0,
    )
    .unwrap_or_else(|e| panic!("scenario: {e}"));
    s.check_cold(cold);
    s.settle().unwrap_or_else(|e| panic!("settle: {e}"));
    Page {
        s,
        handles,
        mounted,
        runs,
    }
}

/// One generated focus move.
#[derive(Clone, Copy, Debug)]
enum Move {
    Focus(usize),
    Blur,
    Tab(bool),
    Click(usize),
    Toggle(usize),
    Clear,
    /// ArrowDown (`true`) or ArrowUp: the focused node roves (issue 384).
    Arrow(bool),
}

fn generate(rng: &mut Rng, n: usize) -> Move {
    match rng.below(7) {
        0 => Move::Focus(rng.index(n)),
        1 => Move::Blur,
        2 => Move::Tab(rng.chance(0.5)),
        3 => Move::Click(rng.index(n)),
        4 => Move::Toggle(rng.index(n)),
        5 => Move::Arrow(rng.chance(0.5)),
        _ => Move::Clear,
    }
}

fn apply(p: &mut Page, m: Move) {
    let s = &mut p.s;
    match m {
        Move::Focus(i) => {
            let h = p.handles[i];
            s.act("focus", move || h.focus());
        }
        Move::Blur => {
            let hs = p.handles.clone();
            s.act("blur", move || {
                for h in hs {
                    h.blur();
                }
            });
        }
        Move::Tab(back) => s.press(NamedKey::Tab, Modifiers::default().shift(back)),
        Move::Click(i) => {
            if let Ok((x, y)) = s.locate(NAMES[i]) {
                s.click(x, y);
            }
        }
        Move::Toggle(i) => {
            let m = p.mounted[i];
            s.act("toggle", move || m.update(|on| *on = !*on));
        }
        Move::Clear => s.act("clear", || set_focus(None, false)),
        Move::Arrow(down) => s.press(
            if down { NamedKey::ArrowDown } else { NamedKey::ArrowUp },
            Modifiers::default(),
        ),
    }
}

/// A seed's run: the first step whose frame disagrees with the referee,
/// with what it saw. The referee: every mounted node shows `is_focused`
/// equal to the focused value (read whole, not through a flag); the cold
/// rebuild every frame is checked against (`check_cold`) agrees; and only
/// a node whose answer flipped, or that mounted, re-ran its reader. The
/// cold rebuild is the first referee when `cold`; the model, read from
/// the value whole, is the second, judged with the cold check off too.
fn generated(seed: u64, cold: bool) -> Option<String> {
    let mut rng = Rng::new(seed);
    let n = rng.index(NAMES.len().saturating_sub(3)).saturating_add(3);
    let mut p = page(n, cold);
    let mut before = shown(&p.s, n);
    for step in 0..32 {
        let m = generate(&mut rng, n);
        let runs_before = p.runs.borrow().clone();
        apply(&mut p, m);
        if let Err(e) = p.s.settle() {
            return Some(format!("seed {seed} step {step} {m:?}: cold check: {e}"));
        }
        let focus = p.s.read(focused_now);
        let visible = p.s.read(super::focus_visible);
        let now = shown(&p.s, n);
        let hints = hinted(&p.s, n);
        let runs_now = p.runs.borrow().clone();
        for i in 0..n {
            let ring = now[i].is_some() && visible && focus == Some(p.handles[i].id());
            if hints[i] != ring {
                return Some(format!(
                    "seed {seed} step {step} {m:?}: node {i} hint shown {}, its ring {ring}",
                    hints[i]
                ));
            }
            let want = Some(focus == Some(p.handles[i].id()));
            if now[i].is_some() && now[i] != want {
                return Some(format!(
                    "seed {seed} step {step} {m:?}: node {i} shows {:?}, focus is {focus:?}",
                    now[i]
                ));
            }
            let ran = runs_now[i].saturating_sub(runs_before[i]);
            let stayed = before[i].is_some() && now[i].is_some();
            if stayed && before[i] == now[i] && ran > 0 {
                return Some(format!(
                    "seed {seed} step {step} {m:?}: node {i} re-ran {ran} times, its answer unchanged"
                ));
            }
        }
        before = now;
    }
    None
}

#[test]
fn seeded_focus_moves_match_a_cold_rebuild_and_rerun_only_the_two_nodes() {
    run_seeded(12, &[], |seed| {
        if let Some(failed) = generated(seed, true) {
            panic!("{failed}");
        }
    });
}

/// Each referee catches the broken variant on its own: a `set` that
/// leaves the old key's flag on keeps the node focus left showing
/// focused. The cold check (it panics, naming the frame that differs from
/// its cold rebuild) and, with it off, the model.
#[test]
fn the_focus_referees_catch_a_set_that_leaves_the_old_flag_on() {
    let cold = crate::reactive::broken_set(|| {
        (0..12).any(|seed| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| generated(seed, true)))
                .map_or(true, |failed| failed.is_some())
        })
    });
    assert!(cold, "the cold rebuild passed a broken set on every seed");
    let model = crate::reactive::broken_set(|| (0..12).any(|seed| generated(seed, false).is_some()));
    assert!(model, "the model passed a broken set on every seed");
}

/// Class 13: the flags a window's focus holds follow the readers
/// mounted, within twice the most read at once plus 16, over many
/// mounts of nodes each reading its own key.
#[test]
fn focus_flags_follow_the_readers_mounted() {
    let mut p = page(NAMES.len(), true);
    let root_flags = |s: &mut Scenario| s.read(|| super::cx::current().focused.flags_held());
    for round in 0..40 {
        let i = round % NAMES.len();
        let m = p.mounted[i];
        p.s.act("remount", move || m.update(|on| *on = !*on));
        p.s.settle().unwrap_or_else(|e| panic!("{e}"));
        let h = p.handles[(round * 5) % NAMES.len()];
        p.s.act("focus", move || h.focus());
        p.s.settle().unwrap_or_else(|e| panic!("{e}"));
    }
    let held = root_flags(&mut p.s);
    assert!(held <= 2 * NAMES.len() + 16, "flags held {held}");
}

/// Class 3: a reader disposed mid-run. Focus moving from `b` to `a`
/// flips both flags in one commit; `a`'s flip unmounts the part that
/// reads `b`, which its own flip had queued to run. The disposed reader
/// runs no more, and the frame is the cold one.
#[test]
fn a_reader_disposed_by_the_same_move_runs_no_more() {
    let (a, b) = (FocusHandle::new(), FocusHandle::new());
    let runs: Runs = Rc::new(RefCell::new(vec![0; 2]));
    let r = Rc::clone(&runs);
    let mut s = Scenario::measuring(
        move || {
            let r = Rc::clone(&r);
            div()
                .child(node(0, a, &r))
                .child(show(move || !a.is_focused(), move || node(1, b, &r)))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .unwrap_or_else(|e| panic!("scenario: {e}"));
    s.check_cold(true);
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    s.act("focus b", || b.focus());
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(shown(&s, 2), [Some(false), Some(true)]);
    let b_runs = runs.borrow()[1];
    s.act("focus a", || a.focus());
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(shown(&s, 2), [Some(true), None]);
    assert_eq!(runs.borrow()[1], b_runs, "the unmounted reader did not run");
    s.act("blur", || a.blur());
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(shown(&s, 2), [Some(false), Some(false)], "it mounts afresh, unfocused");
}

/// Class 1: a reader that panics as its node takes focus, inside the
/// focus commit's flush. The other node's reader still turns off in the
/// same move, the ring's value moved with focus, and the next move is
/// whole: the reader that panicked follows focus again.
#[test]
fn a_reader_that_panics_in_the_focus_commit_leaves_the_move_whole() {
    let (a, b) = (FocusHandle::new(), FocusHandle::new());
    let blow = Rc::new(Cell::new(false));
    let (seen_a, seen_b) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let root = FocusRoot::new();
    let made = crate::engine::turn(&root, |_| {
        let (bl, sa, sb) = (Rc::clone(&blow), Rc::clone(&seen_a), Rc::clone(&seen_b));
        let ea = crate::reactive::Effect::new(move || {
            let on = a.is_focused();
            if on && bl.replace(false) {
                panic!("a reader panics as its node takes focus");
            }
            sa.set(on);
        });
        let eb = crate::reactive::Effect::new(move || sb.set(b.is_focused()));
        b.focus();
        (ea, eb)
    });
    assert!(made.is_some());
    assert!(seen_b.get() && !seen_a.get());
    blow.set(true);
    let moved = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::engine::turn(&root, |_| set_focus(Some(a.id()), true))
    }));
    let after = crate::engine::turn(&root, |_| (focused_now(), super::focus_visible()));
    assert_eq!(after, Some((Some(a.id()), true)), "focus and its ring moved together");
    assert!(!seen_b.get(), "the other node's reader turned off in the same move");
    assert!(
        !matches!(moved, Ok(Some(()))),
        "the reader's panic is not swallowed: it unwinds or its turn reports it"
    );
    crate::engine::turn(&root, |_| b.focus());
    crate::engine::turn(&root, |_| a.focus());
    assert!(
        seen_a.get() && !seen_b.get(),
        "the reader that panicked follows focus again"
    );
    drop(root);
}

/// Class 12: a check reading `is_focused`, tracked (a computed: a cold
/// rebuild's binding) and not, answers as live does and makes no live
/// flag; a focus move asked inside it leaves live focus, and live
/// readers, as they were.
#[cfg(debug_assertions)]
#[test]
fn a_check_reading_and_moving_focus_leaves_live_focus_as_it_was() {
    let (a, b) = (FocusHandle::new(), FocusHandle::new());
    let root = FocusRoot::new();
    let seen = Rc::new(Cell::new(0_u32));
    let out = crate::engine::turn(&root, |_| {
        let s = Rc::clone(&seen);
        let _e = crate::reactive::Effect::new(move || {
            let _on = a.is_focused();
            s.set(s.get().saturating_add(1));
        });
        a.focus();
        let (runs, flags) = (seen.get(), flags_of(&root));
        let in_check = crate::engine::in_cold_frame(|| {
            let tracked = crate::reactive::Computed::new(move || (a.is_focused(), b.is_focused()));
            let answer = (tracked.get(), a.is_focused(), b.is_focused());
            b.focus();
            answer
        });
        let live = (seen.get(), flags_of(&root), a.is_focused(), b.is_focused());
        (in_check, runs, flags, live)
    });
    let Some((in_check, runs, flags, (runs_after, flags_after, a_on, b_on))) = out else {
        panic!("the turn ran");
    };
    assert_eq!(in_check, ((true, false), true, false), "the check reads live focus");
    assert_eq!(runs_after, runs, "no live reader ran for the check");
    assert_eq!(flags_after, flags, "the check made no live flag");
    assert!(a_on && !b_on, "live focus as it was");
    drop(root);
}

/// Class 12 (a check touching live work), found by the motion referee: a
/// check that is the first to read focus on its thread makes the thread's
/// own window there, as a stand-in the check drops as it ends. Its focus
/// selector's signals are already gone by then, so ending it must not read
/// them: the check ends whole, and later checks on the thread still open.
#[cfg(debug_assertions)]
#[test]
fn a_check_that_first_reads_focus_on_its_thread_ends_whole() {
    let out = std::thread::spawn(|| {
        let first = crate::engine::in_cold_frame(|| (focused_now(), FocusHandle::new().is_focused()));
        let second = crate::engine::in_cold_frame(focused_now);
        (first, second, focused_now())
    })
    .join();
    let Ok((first, second, live)) = out else {
        panic!("a check that first reads focus on its thread faulted");
    };
    assert_eq!(first, (None, false), "the stand-in window has nothing focused");
    assert_eq!(second, None, "checks on the thread still open");
    assert_eq!(live, None, "the thread's own window, made live, has nothing focused");
}

/// How many flags `root`'s focus holds.
fn flags_of(root: &FocusRoot) -> usize {
    root.focused.flags_held()
}

/// A window with two live `is_focused` readers, effects made in its turn
/// with no scope (the window's: its close disposes them; dropped unclosed,
/// they outlive it). Returns the window, one reader, and the flags made.
fn window_with_readers() -> (Rc<FocusRoot>, crate::reactive::Effect, Vec<Signal<bool>>) {
    let root = FocusRoot::new();
    let (a, b) = (FocusHandle::new(), FocusHandle::new());
    let made = crate::engine::turn(&root, |_| {
        let _owned = crate::reactive::Effect::new(move || {
            let _on = a.is_focused();
        });
        let outlives = crate::reactive::detached(|| {
            crate::reactive::Effect::new(move || {
                let _on = b.is_focused();
            })
        });
        a.focus();
        outlives
    });
    let Some(outlives) = made else {
        panic!("the turn ran");
    };
    let flags = root.focused.flag_signals();
    assert_eq!(flags.len(), 2, "one flag per key read");
    (root, outlives, flags)
}

/// Class 3 and 19, a window closed by its owner with live readers: its
/// selector, every flag and its value end with it, its readers with them,
/// a focus move after writes no dead flag, and nothing is left pending.
#[test]
fn a_window_closed_with_live_readers_leaves_no_flag_and_no_signal() {
    let (root, outlives, flags) = window_with_readers();
    let focused = root.focused;
    assert!(root.begin_close());
    let settled = crate::engine::turn(&root, |_| root.settle_close());
    root.finish_close(settled == Some(Ok(())));
    assert!(!focused.is_alive(), "the selector ended with its window");
    assert!(flags.iter().all(|f| !f.is_alive()), "no flag left");
    // The window's close took both readers too (an effect made in its turn
    // with no scope is the window's): none is left to read a dead flag.
    assert!(!outlives.is_alive(), "the close disposed its readers");
    drop(root);
    set_focus(None, false);
    assert_eq!(crate::engine::releases_pending(), 0, "nothing left pending");
}

/// The other end path: a window whose last `Rc` goes unclosed
/// ([`super::WindowEnd`]) ends its selector, flags and value too.
#[test]
fn a_window_dropped_with_live_readers_leaves_no_flag_and_no_signal() {
    let (root, outlives, flags) = window_with_readers();
    let focused = root.focused;
    drop(root);
    crate::engine::run_releases();
    assert!(!focused.is_alive(), "the selector ended with its window");
    assert!(flags.iter().all(|f| !f.is_alive()), "no flag left");
    // The reader that outlives it: a focus move elsewhere is no fault.
    set_focus(None, false);
    if outlives.is_alive() {
        outlives.dispose();
    }
}

/// FOCUS-CHAIN (D135) through closing scopes: two nested layers close in
/// one settle and focus returns to the trigger; of the readers of every
/// focusable node, only the one that held focus and the trigger re-run.
#[test]
fn a_return_through_closing_scopes_reruns_two_readers() {
    let open = Signal::new(false);
    let [trigger, button, item] = [(); 3].map(|()| FocusHandle::new());
    let others: Vec<FocusHandle> = (0..8).map(|_| FocusHandle::new()).collect();
    let runs: Runs = Rc::new(RefCell::new(vec![0; others.len().saturating_add(3)]));
    let (r, o) = (Rc::clone(&runs), others);
    let mut s = Scenario::measuring(
        move || {
            let r2 = Rc::clone(&r);
            let mut page = div().child(node(0, trigger, &r));
            for (k, h) in o.iter().enumerate() {
                page = page.child(node(3 + k, *h, &r));
            }
            page.child(show(
                move || open.get(),
                move || {
                    let r3 = Rc::clone(&r2);
                    deferred(
                        Positioning::Fill,
                        div()
                            .layer(Layer::new().focus_scope(FocusScope::new()))
                            .child(node(1, button, &r2))
                            .child(show(
                                move || open.get(),
                                move || {
                                    deferred(
                                        Positioning::Fill,
                                        div()
                                            .layer(Layer::new().focus_scope(FocusScope::new()))
                                            .child(node(2, item, &r3)),
                                    )
                                },
                            )),
                    )
                },
            ))
            .into_element()
        },
        240,
        240,
        1.0,
    )
    .unwrap_or_else(|e| panic!("scenario: {e}"));
    s.check_cold(true);
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    s.act("focus trigger", || trigger.focus());
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    s.act("open both", || open.set(true));
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.read(focused_now), Some(item.id()));
    let before = runs.borrow().clone();
    s.act("close both", || open.set(false));
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.read(focused_now), Some(trigger.id()));
    let after = runs.borrow().clone();
    let ran: Vec<u32> = after.iter().zip(&before).map(|(a, b)| a.saturating_sub(*b)).collect();
    assert_eq!(ran[0], 1, "the trigger's reader ran once: {ran:?}");
    assert!(ran[3..].iter().all(|&n| n == 0), "no other node's reader ran: {ran:?}");
}

/// Issue 384 (class 1, a read invalidates its phase; class 9, the cold
/// rebuild): a `show` whose condition reads its row's
/// `Interaction::focus_visible()`, in a list roved by ArrowDown after a
/// click. The click focuses row 0 without its ring; ArrowDown moves focus
/// to row 1 by keyboard, which shows the hint under row 1 only. Every
/// frame matches its cold rebuild (the referee's "key true is in the
/// source and not mounted" was the report).
#[test]
fn a_show_reading_focus_visible_follows_a_click_then_arrow_down() {
    const ROWS: usize = 3;
    let handles: Vec<FocusHandle> = (0..ROWS).map(|_| FocusHandle::new()).collect();
    let looks: Vec<crate::Interaction> = (0..ROWS).map(|_| crate::Interaction::new()).collect();
    let h = handles.clone();
    let mut s = Scenario::measuring(
        move || {
            let mut list = div();
            for i in 0..ROWS {
                let (hs, look) = (h.clone(), looks[i]);
                list = list.child(
                    div()
                        .named(NAMES[i])
                        .width(60.0)
                        .height(20.0)
                        .track_focus(h[i])
                        .interaction(look)
                        .on_key_down(move |k| {
                            if k.key != crate::events::Key::Named(NamedKey::ArrowDown) {
                                return false;
                            }
                            if let Some(next) = hs.get(i.saturating_add(1)) {
                                next.focus();
                            }
                            true
                        })
                        .child(text(NAMES[i]))
                        .child(show(
                            move || look.focus_visible(),
                            move || text(NAMES[i.saturating_add(6)]),
                        )),
                );
            }
            list.into_element()
        },
        240,
        240,
        1.0,
    )
    .unwrap_or_else(|e| panic!("scenario: {e}"));
    s.check_cold(true);
    s.settle().unwrap_or_else(|e| panic!("{e}"));
    let (x, y) = s.locate(NAMES[0]).unwrap_or_else(|e| panic!("{e}"));
    s.click(x, y);
    s.settle().unwrap_or_else(|e| panic!("after the click: {e}"));
    assert_eq!(s.read(focused_now), Some(handles[0].id()));
    let hints = |s: &Scenario| -> Vec<bool> {
        (0..ROWS)
            .map(|i| {
                s.last()
                    .walk()
                    .find(|node| crate::inspect::find_text(std::slice::from_ref(*node), NAMES[i + 6]).is_some())
                    .is_some()
            })
            .collect()
    };
    assert_eq!(hints(&s), [false; ROWS], "a click shows no ring");
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.settle().unwrap_or_else(|e| panic!("after ArrowDown: {e}"));
    assert_eq!(s.read(focused_now), Some(handles[1].id()));
    assert_eq!(
        hints(&s),
        [false, true, false],
        "the keyboard's focus shows row 1's hint"
    );
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.settle().unwrap_or_else(|e| panic!("after the second ArrowDown: {e}"));
    assert_eq!(hints(&s), [false, false, true]);
}
