//! GUI-MONO failure classes (D269, handoff "Revision D269"): the engine-local
//! access chain (`EngineKey::with`, the reactive runtime's one gate) stays
//! generic over the caller's closure, its cold and debug-only steps moved out
//! of line, and every closure handed to it from a closure-generic fn moved
//! into a non-generic helper. These pin what that move must keep: a closure
//! that panics leaves every borrow released and its panic intact (class 1), a
//! closure that reaches the engine again works or gets today's misuse fault
//! (class 2), an owner disposed while its code runs leaves the engine correct
//! (class 3), and a cleanup refused for want of an owner is dropped outside
//! the runtime's borrow, so its captures' destructors may use signals.
//!
//! Batch 1b (bound setters kept as one `Pair` per closure and setter, with
//! everything stateful generic over the value type alone) and 1c (the gate
//! behind one erased core) are pinned below them: a bound closure or a
//! handler that panics, reaches the engine again or disposes what owns it,
//! and a node rebuilt with mixed setters, whose cells are reused only for
//! the same closure and setter (handoff invariant 3).

use gui::layout::{Frame, LayoutTree, UiState};
use gui::prelude::*;
use gui::reactive::{Computed, Effect, Scope, Signal, on_cleanup};
use gui::{Color, Element, Scenario, ScenarioError, div};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

gui::engine_local! {
    [Fresh] static FIRST: RefCell<u32> = RefCell::new(0);
    [Fresh] static SECOND: Cell<u32> = Cell::new(0);
}

/// The text of a panic's payload.
fn text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default()
}

// ── Class 1: a panic part-way ─────────────────────────────────────────────

/// A closure given to an engine-local piece panics: its own panic comes out
/// (no fault of the engine's in its place), what it wrote stays, and the
/// piece is free for the next access, shared and exclusive.
#[test]
fn class_1_a_panicking_engine_local_closure_leaves_the_piece_free() {
    let out = catch_unwind(AssertUnwindSafe(|| {
        FIRST.with(|c| {
            *c.borrow_mut() = 5;
            panic!("app code panicked inside the piece");
        });
    }));
    let Err(payload) = out else {
        panic!("the closure's panic came out");
    };
    assert_eq!(text(&*payload), "app code panicked inside the piece");
    assert_eq!(
        FIRST.with(|c| *c.borrow()),
        5,
        "what the closure wrote before its panic stays"
    );
    FIRST.with_borrow_mut(|v| *v += 1);
    assert_eq!(FIRST.with(|c| *c.borrow()), 6, "the piece is free again");
    assert!(FIRST.with(|c| c.try_borrow_mut().is_ok()), "no borrow is left behind");
}

/// A closure given to `Signal::with` panics: its panic comes out, and the
/// runtime and the signal are free: a write runs what read it, a computed
/// over it recomputes.
#[test]
fn class_1_a_panicking_read_leaves_the_runtime_free() {
    let scope = Scope::new();
    let (s, runs) = (Signal::new(1_i32), Rc::new(Cell::new(0_u32)));
    let r = Rc::clone(&runs);
    let double = scope.run(|| {
        Effect::new(move || {
            s.get();
            r.set(r.get() + 1);
        });
        Computed::new(move || s.get() * 2)
    });
    assert_eq!(double.get(), 2);
    let out = catch_unwind(AssertUnwindSafe(|| s.with(|_| -> i32 { panic!("a reader panicked") })));
    let Err(payload) = out else {
        panic!("the reader's panic came out");
    };
    assert_eq!(text(&*payload), "a reader panicked");
    s.set(4);
    assert_eq!(runs.get(), 2, "the effect ran for the write after the panic");
    assert_eq!(double.get(), 8, "the computed follows the write");
    assert_eq!(s.with(|v| *v), 4);
    scope.dispose();
}

/// A closure given to `Signal::update` panics before it writes: the signal
/// keeps its value, nothing runs, and the next update works.
#[test]
fn class_1_a_panicking_update_leaves_the_signal_as_it_was() {
    let scope = Scope::new();
    let (s, runs) = (Signal::new(1_i32), Rc::new(Cell::new(0_u32)));
    let r = Rc::clone(&runs);
    scope.run(|| {
        Effect::new(move || {
            s.get();
            r.set(r.get() + 1);
        });
    });
    let out = catch_unwind(AssertUnwindSafe(|| s.update(|_| panic!("an update panicked"))));
    assert!(out.is_err());
    assert_eq!(s.get_untracked(), 1);
    assert_eq!(runs.get(), 1, "a panicked update wakes nothing");
    s.update(|v| *v = 3);
    assert_eq!((s.get_untracked(), runs.get()), (3, 2), "the next update works");
    scope.dispose();
}

/// A computed's getter panics: reading it panics with the getter's panic,
/// and once its input changes it computes again.
#[test]
fn class_1_a_panicking_getter_computes_again_later() {
    let scope = Scope::new();
    let s = Signal::new(0_i32);
    let c = scope.run(|| {
        Computed::new(move || {
            let v = s.get();
            assert!(v != 1, "the getter panicked on 1");
            v * 10
        })
    });
    assert_eq!(c.get(), 0);
    s.set(1);
    let out = catch_unwind(AssertUnwindSafe(|| c.get()));
    let Err(payload) = out else {
        panic!("the getter's panic came out");
    };
    assert!(
        text(&*payload).contains("the getter panicked on 1"),
        "{}",
        text(&*payload)
    );
    s.set(2);
    assert_eq!(c.get(), 20);
    assert_eq!(c.with(|v| *v), 20);
    scope.dispose();
}

// ── Class 2: re-entry ─────────────────────────────────────────────────────

/// A closure given to one piece reaches another piece, and the same piece
/// again, shared: each access answers.
#[test]
fn class_2_an_engine_local_closure_reaches_another_piece_and_itself() {
    FIRST.with(|c| *c.borrow_mut() = 7);
    let got = FIRST.with(|a| {
        let a = *a.borrow();
        SECOND.set(a + 1);
        let again = FIRST.with(|b| *b.borrow());
        let other = SECOND.with(Cell::get);
        (a, again, other)
    });
    assert_eq!(got, (7, 7, 8));
}

/// Reads nested in reads (a signal's `with` inside another's, a computed's
/// inside a signal's), and a write inside a read that runs its effect once
/// the read has let go.
#[test]
fn class_2_reads_nested_in_reads_and_a_write_inside_a_read() {
    let scope = Scope::new();
    let (a, b, seen) = (Signal::new(2_i32), Signal::new(3_i32), Rc::new(Cell::new(0_i32)));
    let s = Rc::clone(&seen);
    let sum = scope.run(|| {
        Effect::new(move || s.set(b.get()));
        Computed::new(move || a.get() + b.get())
    });
    let got = a.with(|x| b.with(|y| sum.with(|z| x + y + z)));
    assert_eq!(got, 10);
    a.with(|x| {
        b.set(*x * 10);
        assert_eq!(seen.get(), 3, "the effect waits until the read lets go");
    });
    assert_eq!(seen.get(), 20, "then it ran");
    assert_eq!(sum.get(), 22);
    scope.dispose();
}

/// `Signal::update`'s closure reads the signal it changes: today's misuse
/// fault, with today's text, and the signal is usable after it.
#[test]
fn class_2_a_read_inside_its_own_update_is_the_misuse_fault() {
    let s = Signal::new(1_i32);
    let out = catch_unwind(AssertUnwindSafe(|| {
        s.update(|v| {
            let read = s.get_untracked();
            *v = read + 1;
        });
    }));
    let Err(payload) = out else {
        panic!("a read inside its own update is refused");
    };
    let message = text(&*payload);
    assert!(
        message.contains("was read while its own `update` changes it"),
        "the misuse text: {message}"
    );
    assert_eq!(s.get_untracked(), 1);
    s.set(5);
    assert_eq!(s.get_untracked(), 5);
    s.dispose();
}

/// `Signal::with`'s closure writes the signal it reads: today's misuse
/// fault, with today's text.
#[test]
fn class_2_a_write_inside_its_own_read_is_the_misuse_fault() {
    let s = Signal::new(1_i32);
    let out = catch_unwind(AssertUnwindSafe(|| s.with(|_| s.set(2))));
    let Err(payload) = out else {
        panic!("a write inside its own read is refused");
    };
    let message = text(&*payload);
    assert!(
        message.contains("was written while it is being read"),
        "the misuse text: {message}"
    );
    assert_eq!(s.get_untracked(), 1);
    s.dispose();
}

// ── Class 3: disposal mid-flight ──────────────────────────────────────────

/// An effect disposes its own scope while it runs: the run ends normally,
/// the effect never runs again, and the runtime stays usable.
#[test]
fn class_3_an_effect_disposes_its_own_scope_while_it_runs() {
    let s = Signal::new(0_i32);
    let runs = Rc::new(Cell::new(0_u32));
    let scope = Scope::new();
    let (r, held) = (Rc::clone(&runs), Rc::new(Cell::new(Some(scope))));
    let h = Rc::clone(&held);
    scope.run(|| {
        Effect::new(move || {
            r.set(r.get() + 1);
            if s.get() == 1
                && let Some(own) = h.take()
            {
                own.dispose();
            }
        });
    });
    s.set(1);
    assert_eq!(runs.get(), 2);
    assert!(!scope.is_alive(), "the scope is gone");
    s.set(2);
    assert_eq!(runs.get(), 2, "a disposed effect never runs");
    assert_eq!(s.with(|v| *v), 2, "the runtime is usable");
    drop(held);
}

/// A computed disposes the scope that owns it during its own recompute:
/// the read that ran it gets the disposed-handle fault naming where the
/// computed was made, and the runtime stays usable.
#[test]
fn class_3_a_computed_disposed_during_its_recompute() {
    let s = Signal::new(0_i32);
    let scope = Scope::new();
    let held = Rc::new(Cell::new(Some(scope)));
    let h = Rc::clone(&held);
    let c = scope.run(|| {
        Computed::new(move || {
            let v = s.get();
            if v == 1
                && let Some(own) = h.take()
            {
                own.dispose();
            }
            v * 3
        })
    });
    assert_eq!(c.get(), 0);
    s.set(1);
    let got = catch_unwind(AssertUnwindSafe(|| c.get()));
    assert!(!scope.is_alive());
    assert!(!c.is_alive(), "the computed went with its scope");
    // Pinned: the read that disposed it is told the computed is gone.
    let Err(payload) = got else {
        panic!("a read of a computed its own recompute disposed is refused");
    };
    let message = text(&*payload);
    assert!(
        message.contains("this computed was disposed") && message.contains("mono_erasure.rs"),
        "the disposed fault names the computed: {message}"
    );
    s.set(2);
    assert_eq!(s.with(|v| *v), 2, "the runtime is usable");
    drop(held);
}

// ── Claim 9: a refused cleanup is dropped outside the runtime's borrow ────

/// Writes its signal as it drops: app code in a capture's destructor.
struct WriteOnDrop(Signal<u32>);

impl Drop for WriteOnDrop {
    fn drop(&mut self) {
        self.0.set(7);
    }
}

/// Reads its signal as it drops.
struct ReadOnDrop(Signal<u32>, Rc<Cell<u32>>);

impl Drop for ReadOnDrop {
    fn drop(&mut self) {
        self.1.set(self.0.get_untracked());
    }
}

/// `on_cleanup` with no owner running is refused, and the closure is dropped
/// once the runtime is let go: a capture whose destructor writes a signal
/// writes it, with no panic.
#[test]
fn claim_9_a_refused_cleanup_whose_capture_writes_on_drop() {
    let s = Signal::new(0_u32);
    let capture = WriteOnDrop(s);
    let out = catch_unwind(AssertUnwindSafe(|| {
        on_cleanup(move || drop(capture));
    }));
    assert!(out.is_ok(), "dropping a refused cleanup panicked");
    assert_eq!(s.get_untracked(), 7, "the capture's destructor wrote the signal");
    s.dispose();
}

/// The same, a capture whose destructor reads a signal.
#[test]
fn claim_9_a_refused_cleanup_whose_capture_reads_on_drop() {
    let s = Signal::new(7_u32);
    let seen = Rc::new(Cell::new(0_u32));
    let capture = ReadOnDrop(s, Rc::clone(&seen));
    let out = catch_unwind(AssertUnwindSafe(|| {
        on_cleanup(move || drop(capture));
    }));
    assert!(out.is_ok(), "dropping a refused cleanup panicked");
    assert_eq!(seen.get(), 7, "the capture's destructor read the signal");
    s.dispose();
}

// ── Batch 1b: bound setters ───────────────────────────────────────────────

/// A retained layout, laid out again with each root it is given (a node
/// built again keeps its cells), and the cold layout of the same root, a
/// tree of its own, that each step must equal.
struct Retained {
    tree: LayoutTree,
    text: gui::text::TextSystem,
}

impl Retained {
    fn new() -> Self {
        Self {
            tree: LayoutTree::new(),
            text: gui::text::TextSystem::new(),
        }
    }

    fn lay_out(&mut self, root: &Element) {
        self.tree.layout(
            root,
            200.0,
            100.0,
            &UiState::default(),
            &mut gui::Motion::default(),
            &mut self.text,
        );
    }

    /// Lay `root` out, and check it against a cold layout of it.
    fn step(&mut self, root: &Element) -> Look {
        self.lay_out(root);
        let live = look(self.tree.frame());
        let cold = look(&gui::layout::layout(
            root,
            200.0,
            100.0,
            &UiState::default(),
            &mut gui::Motion::default(),
            &mut gui::text::TextSystem::new(),
        ));
        assert_eq!(live, cold, "the retained layout equals a cold one");
        live
    }

    /// The allocations of laying `root` out.
    fn allocations(&mut self, root: &Element) -> u64 {
        let ((), heap) = gui::heap::measure(|| self.lay_out(root));
        heap.map_or(u64::MAX, |h| h.allocations)
    }
}

/// What a bound setter wrote on the node named `n`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    background: Option<Color>,
    border: Option<Color>,
    opacity: f32,
    width: f32,
}

#[expect(clippy::panic, reason = "a node missing from the frame fails the test")]
fn look(frame: &Frame) -> Look {
    let Some(n) = frame.walk().find(|n| n.name == Some("n")) else {
        panic!("the node is laid out");
    };
    Look {
        background: n.look.background,
        border: n.look.border_color,
        opacity: n.look.opacity,
        width: n.bounds(gui::inspect::OUTSIDE).width,
    }
}

const RED: Color = Color::BLACK;
const BLUE: Color = Color::WHITE;

/// One closure type, `A`, of a colour that follows `on`.
fn shade_a(on: Signal<bool>) -> impl Fn() -> Option<Color> + 'static {
    move || Some(if on.get() { RED } else { BLUE })
}

/// Another closure type, `B`, of the same value type.
fn shade_b(on: Signal<bool>) -> impl Fn() -> Option<Color> + 'static {
    move || Some(if on.get() { BLUE } else { RED })
}

fn node() -> gui::Div {
    div().named("n").height(10.0).width(10.0)
}

fn root(n: gui::Div) -> Element {
    div().child(n).into_element()
}

/// Class 6: a node built again and again with the same setter given a
/// closure, then a value, then a closure of another type, then the first
/// type again: each step writes what the setter was given last, follows its
/// signal, and equals a cold layout.
#[test]
fn class_6_one_setter_given_closure_value_closure_and_the_first_again() {
    let on = Signal::new(true);
    let mut r = Retained::new();
    let a = r.step(&root(node().background(shade_a(on))));
    assert_eq!(a.background, Some(RED));
    let v = r.step(&root(node().background(Color::TRANSPARENT)));
    assert_eq!(v.background, Some(Color::TRANSPARENT), "a value after a closure");
    let b = r.step(&root(node().background(shade_b(on))));
    assert_eq!(b.background, Some(BLUE), "another closure type");
    on.set(false);
    let b = r.step(&root(node().background(shade_b(on))));
    assert_eq!(b.background, Some(RED), "it follows its signal");
    let a = r.step(&root(node().background(shade_a(on))));
    assert_eq!(a.background, Some(BLUE), "the first closure type again");
    on.set(true);
    let a = r.step(&root(node().background(shade_a(on))));
    assert_eq!(a.background, Some(RED));
    on.dispose();
}

/// Class 6, invariant 3: a node's cell is reused only for the same closure
/// on the same setter. The same closure type moved to another setter of the
/// same value type (`background` to `border_color`) mounts anew, as another
/// closure type on the same setter does; a new closure of the same type on
/// the same setter reuses the cell (one allocation fewer).
#[test]
fn class_6_a_cell_is_reused_only_for_the_same_closure_and_setter() {
    assert!(gui::heap::thread().is_some(), "the counting allocator is installed");
    let on = Signal::new(true);
    let first = || root(node().background(shade_a(on)));
    let cost = |next: &dyn Fn() -> Element| {
        // The least of three: an arena's growth falls on one now and then.
        (0..3)
            .map(|_| {
                let mut r = Retained::new();
                r.lay_out(&first());
                r.lay_out(&first());
                let next = next();
                r.allocations(&next)
            })
            .min()
            .unwrap_or(u64::MAX)
    };
    let same = cost(&|| root(node().background(shade_a(on))));
    let other_closure = cost(&|| root(node().background(shade_b(on))));
    let other_setter = cost(&|| root(node().border_color(shade_a(on))));
    assert!(
        other_closure > same,
        "another closure type mounts anew: {other_closure} against {same}"
    );
    assert_eq!(
        other_setter, other_closure,
        "the same closure type on another setter mounts anew, as another closure does"
    );
    let mut r = Retained::new();
    r.step(&first());
    let moved = r.step(&root(node().border_color(shade_a(on))));
    assert_eq!((moved.background, moved.border), (None, Some(RED)));
    on.dispose();
}

/// Class 6 with sources: a signal, a signal's map and a closure on the same
/// setter in turn, and two setters swapped: every step equals a cold layout
/// and follows its signal.
#[test]
fn class_6_sources_and_closures_mixed_and_swapped() {
    let (on, alpha) = (Signal::new(true), Signal::new(0.5_f32));
    let mut r = Retained::new();
    let s = r.step(&root(node().opacity(alpha).background(on.map(|o| o.then_some(RED)))));
    assert_eq!((s.opacity, s.background), (0.5, Some(RED)));
    let s = r.step(&root(node().opacity(move || alpha.get()).background(shade_a(on))));
    assert_eq!((s.opacity, s.background), (0.5, Some(RED)));
    alpha.set(0.25);
    on.set(false);
    let s = r.step(&root(node().background(shade_a(on)).opacity(alpha)));
    assert_eq!((s.opacity, s.background), (0.25, Some(BLUE)), "swapped");
    let s = r.step(&root(
        node()
            .background(on.map(|o| o.then_some(RED)))
            .opacity(move || alpha.get()),
    ));
    assert_eq!((s.opacity, s.background), (0.25, None));
    on.set(true);
    let s = r.step(&root(
        node()
            .background(on.map(|o| o.then_some(RED)))
            .opacity(move || alpha.get()),
    ));
    assert_eq!(s.background, Some(RED));
    on.dispose();
    alpha.dispose();
}

/// A scenario of the one node `n`.
fn scene(build: impl FnOnce() -> gui::Div + Clone + 'static, cold: bool) -> Result<Scenario, ScenarioError> {
    let mut s = Scenario::measuring(move || div().child(build()).into_element(), 100, 100, 1.0)?;
    s.check_cold(cold);
    s.settle()?;
    Ok(s)
}

fn width(s: &Scenario) -> f32 {
    look(s.last()).width
}

/// Class 1: a bound closure panics part-way through a frame: its panic
/// reaches the caller, the node keeps what the closure last gave, and once
/// its signal changes again it gives again. Plain and cold.
#[test]
fn class_1_a_bound_closure_that_panics_keeps_its_last_write() -> Result<(), ScenarioError> {
    for cold in [false, true] {
        let w = Signal::new(20.0_f32);
        let mut s = scene(
            move || {
                node().width(move || {
                    let v = w.get();
                    assert!(v >= 0.0, "a bound width panicked");
                    v
                })
            },
            cold,
        )?;
        assert_eq!(width(&s), 20.0);
        s.act("bad width", || w.set(-1.0));
        let out = catch_unwind(AssertUnwindSafe(|| s.settle()));
        let Err(payload) = out else {
            panic!("the bound closure's panic reaches the caller");
        };
        assert!(
            text(&*payload).contains("a bound width panicked"),
            "{}",
            text(&*payload)
        );
        s.settle()?;
        assert_eq!(width(&s), 20.0, "the node keeps the last width it was given");
        s.act("good width", || w.set(30.0));
        s.settle()?;
        assert_eq!(width(&s), 30.0, "it gives again");
        w.dispose();
    }
    Ok(())
}

/// Class 2: a bound closure writes a signal it does not read while it runs
/// (re-entry from a setter's read into the engine). Pinned as today: a
/// binding's tracker is not a render, so the write lands, once, with no
/// fault; the cold check names it ("a cold frame wrote live state"). The
/// node goes on following its own signal after either. Plain and cold.
#[test]
fn class_2_a_bound_closure_that_writes_a_signal() -> Result<(), ScenarioError> {
    for cold in [false, true] {
        let (w, other, write) = (Signal::new(20.0_f32), Signal::new(0_u32), Signal::new(false));
        let mut s = scene(
            move || {
                node().width(move || {
                    if write.get() {
                        other.set(other.get_untracked() + 1);
                    }
                    w.get()
                })
            },
            cold,
        )?;
        s.act("write in a bound read", || write.set(true));
        if cold {
            // The cold check names the misuse.
            let out = catch_unwind(AssertUnwindSafe(|| s.settle()));
            let Err(payload) = out else {
                panic!("the cold check names a write inside a bound read");
            };
            assert!(
                text(&*payload).contains("a cold frame wrote live state"),
                "{}",
                text(&*payload)
            );
        } else {
            s.settle()?;
            assert_eq!(other.get_untracked(), 1, "the write landed, once");
            assert_eq!(width(&s), 20.0);
        }
        s.act("stop writing", || write.set(false));
        s.act("new width", || w.set(40.0));
        s.settle()?;
        assert_eq!(width(&s), 40.0);
        w.dispose();
        other.dispose();
        write.dispose();
    }
    Ok(())
}

/// Class 3: what owns the signal a bound closure reads is disposed between
/// two layouts, before the node is laid out again with its closure rebound
/// to a new one of the same type that reads it: the read gets the
/// disposed-handle fault, and the engine lays the node out again once it is
/// given a live signal.
#[test]
fn class_3_a_bound_closure_whose_signal_was_disposed_before_the_relayout() {
    let mut r = Retained::new();
    let owner = Scope::new();
    let gone = owner.run(|| Signal::new(true));
    r.step(&root(node().background(shade_a(gone))));
    let next = root(node().background(shade_a(gone)));
    owner.dispose();
    let out = catch_unwind(AssertUnwindSafe(|| r.lay_out(&next)));
    let Err(payload) = out else {
        panic!("a read of a disposed signal is refused");
    };
    assert!(text(&*payload).contains("disposed"), "{}", text(&*payload));
    let live = Signal::new(false);
    let s = r.step(&root(node().background(shade_a(live))));
    assert_eq!(s.background, Some(BLUE), "the engine lays it out again");
    live.dispose();
}

/// Class 3: a bound closure, while it runs (its eval), disposes what owns a
/// signal it has just read and tracked: the value it gives lands, the engine
/// goes on with that dependency gone, and the node goes on following the
/// signal it still reads. Plain and cold.
#[test]
fn class_3_a_bound_closure_disposes_its_signal_while_it_runs() -> Result<(), ScenarioError> {
    for cold in [false, true] {
        let (kill, w) = (Signal::new(false), Signal::new(20.0_f32));
        let owner = Scope::new();
        let gone = owner.run(|| Signal::new(5.0_f32));
        let mut s = scene(
            move || {
                node().width(move || {
                    // What it gives does not hang on whether the owner
                    // lives, so a cold frame (which never disposes) agrees.
                    if owner.is_alive() && gone.get() > 0.0 && kill.get() {
                        owner.dispose();
                    }
                    w.get()
                })
            },
            cold,
        )?;
        assert_eq!(width(&s), 20.0);
        s.act("dispose while it runs", || kill.set(true));
        s.settle()?;
        assert!(!owner.is_alive() && !gone.is_alive(), "disposed inside the eval");
        assert_eq!(width(&s), 20.0, "the value it gave as it disposed lands");
        s.act("new width", || w.set(40.0));
        s.settle()?;
        assert_eq!(width(&s), 40.0, "it follows the signal it still reads");
        kill.dispose();
        w.dispose();
    }
    Ok(())
}

// ── Batch 1c: the gate ────────────────────────────────────────────────────

/// A scenario of one clickable node built by `node` under `owner`.
fn clicked(owner: Scope, node: impl Fn() -> gui::Div + Clone + 'static, cold: bool) -> Result<Scenario, ScenarioError> {
    let mut s = Scenario::measuring(
        move || owner.run(|| div().child(node().named("n").width(40.0).height(40.0)).into_element()),
        100,
        100,
        1.0,
    )?;
    s.check_cold(cold);
    s.settle()?;
    Ok(s)
}

/// Class 1: of three handlers of one click the middle one panics: the first
/// and the third run, the panic reaches the caller, and the next click
/// reaches all three again. Plain and cold.
#[test]
fn class_1_a_handler_that_panics_leaves_the_others_and_the_next_click() -> Result<(), ScenarioError> {
    for cold in [false, true] {
        let (heard, fail) = (Rc::new(RefCell::new(Vec::new())), Rc::new(Cell::new(true)));
        let (h1, h2, h3, f) = (
            Rc::clone(&heard),
            Rc::clone(&heard),
            Rc::clone(&heard),
            Rc::clone(&fail),
        );
        let owner = Scope::new();
        let mut s = clicked(
            owner,
            move || {
                let (h1, h2, h3, f) = (Rc::clone(&h1), Rc::clone(&h2), Rc::clone(&h3), Rc::clone(&f));
                div()
                    .on_click(move |_| h1.borrow_mut().push(1))
                    .on_click(move |_| {
                        h2.borrow_mut().push(2);
                        assert!(!f.get(), "a handler panicked");
                    })
                    .on_click(move |_| h3.borrow_mut().push(3))
            },
            cold,
        )?;
        let out = catch_unwind(AssertUnwindSafe(|| s.click(20.0, 20.0)));
        let Err(payload) = out else {
            panic!("the handler's panic reaches the caller");
        };
        assert!(text(&*payload).contains("a handler panicked"), "{}", text(&*payload));
        assert_eq!(*heard.borrow(), vec![1, 2, 3], "the handlers after it ran");
        fail.set(false);
        heard.borrow_mut().clear();
        s.click(20.0, 20.0);
        assert_eq!(*heard.borrow(), vec![1, 2, 3], "the next click reaches all three");
        owner.dispose();
    }
    Ok(())
}

/// Class 2: a handler writes a signal an effect reads, and calls back into
/// the gate (`call_out`) inside its own run. The order is pinned by one log
/// the effect and the handler both write: a handler's write is not batched
/// (the gate opens no batch around it), so the effect runs at the write,
/// inside the handler and before the nested call; the nested call then
/// answers inside the handler, which runs on to its end. Plain and cold.
#[test]
fn class_2_a_handler_writes_and_reaches_the_gate_again() -> Result<(), ScenarioError> {
    for cold in [false, true] {
        let (count, order) = (Signal::new(0_u32), Rc::new(RefCell::new(Vec::new())));
        let owner = Scope::new();
        let o = Rc::clone(&order);
        owner.run(|| {
            Effect::new(move || o.borrow_mut().push(format!("effect {}", count.get())));
        });
        let o = Rc::clone(&order);
        let mut s = clicked(
            owner,
            move || {
                let o = Rc::clone(&o);
                div().on_click(move |_| {
                    o.borrow_mut().push("write".to_owned());
                    count.set(count.get_untracked() + 1);
                    let answer = gui::engine::call_out(gui::engine::Site::Click, || count.get_untracked() * 10);
                    o.borrow_mut().push(format!("nested {answer:?}"));
                    o.borrow_mut().push("end".to_owned());
                })
            },
            cold,
        )?;
        order.borrow_mut().clear();
        s.click(20.0, 20.0);
        s.settle()?;
        assert_eq!(
            *order.borrow(),
            ["write", "effect 1", "nested Some(10)", "end"],
            "the effect ran at the write, inside the handler; the nested call answered after it"
        );
        order.borrow_mut().clear();
        s.click(20.0, 20.0);
        assert_eq!(*order.borrow(), ["write", "effect 2", "nested Some(20)", "end"]);
        owner.dispose();
    }
    Ok(())
}

/// Classes 3 and 19: a handler, while it runs, disposes the scope that owns
/// a signal it read and hides its own node (the `show` that mounts it
/// unmounts it, and that instance's scope with it): the rest of its run goes
/// on, the node is gone at the next frame, and a later click there (a stray
/// call into what was disposed) runs nothing. The gate's hold of a disposed
/// handler owner itself is 1d's (`element.rs`), held by `dispatch_kinds`.
/// Plain and cold.
#[test]
fn class_3_19_a_handler_disposes_what_it_reads_and_its_own_node() -> Result<(), ScenarioError> {
    for cold in [false, true] {
        let (runs, after) = (Rc::new(Cell::new(0_u32)), Rc::new(Cell::new(0_u32)));
        let (owner, shown) = (Scope::new(), Signal::new(true));
        let read = owner.run(|| Signal::new(5_u32));
        let (r, a) = (Rc::clone(&runs), Rc::clone(&after));
        let mut s = clicked(
            Scope::new(),
            move || {
                let (r, a) = (Rc::clone(&r), Rc::clone(&a));
                div().child(gui::component::show(
                    move || shown.get(),
                    move || {
                        let (r, a) = (Rc::clone(&r), Rc::clone(&a));
                        div().named("hit").width(40.0).height(40.0).on_click(move |_| {
                            r.set(r.get() + read.get_untracked());
                            owner.dispose();
                            shown.set(false);
                            a.set(a.get() + 1);
                        })
                    },
                ))
            },
            cold,
        )?;
        s.click(20.0, 20.0);
        s.settle()?;
        assert_eq!((runs.get(), after.get()), (5, 1), "the run went on past the disposals");
        assert!(!owner.is_alive() && !read.is_alive());
        assert!(s.last().walk().all(|n| n.name != Some("hit")), "the node is gone");
        s.click(20.0, 20.0);
        s.settle()?;
        assert_eq!((runs.get(), after.get()), (5, 1), "nothing runs for a click there");
        shown.dispose();
    }
    Ok(())
}

// ── Batch 1d: the handler edge ────────────────────────────────────────────

// A handler is one closure per caller's closure whose body is one call into
// a gate per event and answer type, which runs the caller's closure behind
// `&dyn` in its owner. These pin what that must keep: the answer a handler
// gives when it panics or its owner is gone (the default, not the fork's),
// the hold of its owner asked at each call, and the rest of a run that
// disposes its own owner.

/// `child` as a focusable node `n` inside a parent that counts in `parent`
/// each key the node does not consume. The node is built by the caller,
/// outside any component's render, so its handlers' owner is the scope the
/// caller built it in (`component::handler_owner` falls back to it).
fn keyed(child: gui::Div, parent: &Rc<Cell<u32>>, cold: bool) -> Result<Scenario, ScenarioError> {
    let p = Rc::clone(parent);
    let child = child.named("n").width(40.0).height(40.0).focusable().into_element();
    let mut s = Scenario::measuring(
        move || {
            let p = Rc::clone(&p);
            div()
                .on_key_down(move |_| {
                    p.set(p.get().saturating_add(1));
                    true
                })
                .child(child)
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    s.check_cold(cold);
    s.settle()?;
    s.click(20.0, 20.0);
    Ok(s)
}

/// Class 1: a key handler that consumes its keys panics: it answers as no
/// handler would (not consumed), so its parent hears the key, and its panic
/// reaches the caller; once it stops panicking it consumes again. Plain and
/// cold.
#[test]
fn class_1_a_key_handler_that_panics_answers_unconsumed() -> Result<(), ScenarioError> {
    for cold in [false, true] {
        let (parent, fail) = (Rc::new(Cell::new(0_u32)), Rc::new(Cell::new(true)));
        let f = Rc::clone(&fail);
        let mut s = keyed(
            div().on_key_down(move |_| {
                assert!(!f.get(), "a key handler panicked");
                true
            }),
            &parent,
            cold,
        )?;
        let out = catch_unwind(AssertUnwindSafe(|| {
            s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
        }));
        let Err(payload) = out else {
            panic!("the key handler's panic reaches the caller");
        };
        assert!(
            text(&*payload).contains("a key handler panicked"),
            "{}",
            text(&*payload)
        );
        assert_eq!(parent.get(), 1, "not consumed: the parent heard the key");
        fail.set(false);
        s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
        assert_eq!(parent.get(), 1, "consumed: the parent did not hear it");
    }
    Ok(())
}

/// Classes 3 and 19: the first of two click handlers of a node disposes the
/// scope it was made in (its own handler owner) while it runs. A scope it
/// made before (owned by its owner, so the owner is that scope) goes with
/// it; the rest of its run goes on; the second handler, asked after, is held
/// as gone and does not run. Later events to the node (a stray call into a
/// disposed owner) run nothing and answer as no handler would: a click runs
/// nothing, and a key its handler would consume goes on to the parent.
/// Plain and cold.
#[test]
fn class_3_19_a_handler_disposes_its_own_owner() -> Result<(), ScenarioError> {
    for cold in [false, true] {
        let (heard, parent) = (Rc::new(RefCell::new(Vec::new())), Rc::new(Cell::new(0_u32)));
        let made = Rc::new(Cell::new(None::<Scope>));
        let (h1, h2, h3, m) = (
            Rc::clone(&heard),
            Rc::clone(&heard),
            Rc::clone(&heard),
            Rc::clone(&made),
        );
        let mine = Scope::new();
        let node = mine.run(|| {
            div()
                .on_click(move |_| {
                    m.set(Some(Scope::new()));
                    h1.borrow_mut().push(1);
                    mine.dispose();
                    h1.borrow_mut().push(10);
                })
                .on_click(move |_| h2.borrow_mut().push(2))
                .on_key_down(move |_| {
                    h3.borrow_mut().push(3);
                    true
                })
        });
        let mut s = keyed(node, &parent, cold)?;
        // `keyed` clicked the node to focus it: that click disposed the owner.
        let Some(child) = made.get() else {
            panic!("the first handler ran");
        };
        assert!(!child.is_alive(), "what it made in its owner went with it");
        assert_eq!(*heard.borrow(), vec![1, 10], "its run went on; the second was held");
        s.click(20.0, 20.0);
        s.settle()?;
        assert_eq!(*heard.borrow(), vec![1, 10], "a later click runs nothing");
        s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
        assert_eq!(*heard.borrow(), vec![1, 10], "a later key runs nothing");
        assert_eq!(parent.get(), 1, "and goes on to the parent, not consumed");
    }
    Ok(())
}

// ── Batch 2a: reads and constructors of `Signal` and `Computed` ──────────
//
// A read is a per-value-type prologue (the slot, the link, the batch, the
// borrow) and the caller's closure called directly inside a lend entered as
// a guard; a computed's recompute is one closure per getter whose body calls
// the getter and hands its value to one per-value-type step. These pin what
// that must keep: the lend and the batch held for exactly the reader's call,
// the borrow released however the reader ends, and the store step's faults.

/// A reader closure given to `Computed::with` or `with_untracked` panics:
/// its panic comes out, and the computed, the runtime and what reads it are
/// free: it recomputes after a write and an effect over it runs.
#[test]
fn class_1_a_panicking_computed_reader_leaves_it_free() {
    let scope = Scope::new();
    let (s, seen) = (Signal::new(1_i32), Rc::new(Cell::new(0_i32)));
    let k = Rc::clone(&seen);
    let c = scope.run(|| {
        let c = Computed::new(move || s.get() + 100);
        Effect::new(move || k.set(c.get()));
        c
    });
    assert_eq!(seen.get(), 101);
    for untracked in [false, true] {
        let out = catch_unwind(AssertUnwindSafe(|| {
            let reader = |_: &i32| -> i32 { panic!("a computed's reader panicked") };
            if untracked {
                c.with_untracked(reader)
            } else {
                c.with(reader)
            }
        }));
        let Err(payload) = out else {
            panic!("the reader's panic came out");
        };
        assert_eq!(text(&*payload), "a computed's reader panicked");
    }
    s.set(5);
    assert_eq!(seen.get(), 105, "the effect over the computed ran after the panics");
    assert_eq!(c.with(|v| *v), 105);
    assert_eq!(c.with_untracked(|v| *v), 105);
    scope.dispose();
}

/// A reader closure given to `Signal::with_untracked` panics: the signal is
/// free to write, and what read it runs.
#[test]
fn class_1_a_panicking_untracked_signal_reader_leaves_it_free() {
    let scope = Scope::new();
    let (s, runs) = (Signal::new(1_i32), Rc::new(Cell::new(0_u32)));
    let r = Rc::clone(&runs);
    scope.run(|| {
        Effect::new(move || {
            s.get();
            r.set(r.get() + 1);
        });
    });
    let out = catch_unwind(AssertUnwindSafe(|| {
        s.with_untracked(|_| -> i32 { panic!("an untracked reader panicked") })
    }));
    assert!(out.is_err());
    s.set(2);
    assert_eq!(runs.get(), 2, "the write after the panic ran the effect");
    s.update(|v| *v += 1);
    assert_eq!((s.get_untracked(), runs.get()), (3, 3));
    scope.dispose();
}

/// Equal only while neither side is 7; comparing with a 7 panics (app code
/// in `T::eq`, run by the recompute's store step).
#[derive(Clone, Debug)]
struct Touchy(i32);

impl PartialEq for Touchy {
    fn eq(&self, other: &Self) -> bool {
        assert!(self.0 != 7 && other.0 != 7, "Touchy::eq panicked");
        self.0 == other.0
    }
}

/// The getter's value compared with the last one panics (`T::eq`): the read
/// that recomputed it gets that panic, the computed keeps no half-stored
/// value, and once its input moves on it computes and stores again.
#[test]
fn class_1_a_getter_whose_value_comparison_panics() {
    let scope = Scope::new();
    let s = Signal::new(1_i32);
    let runs = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&runs);
    let c = scope.run(|| {
        Computed::new(move || {
            r.set(r.get() + 1);
            Touchy(s.get())
        })
    });
    assert_eq!(c.get(), Touchy(1));
    s.set(7);
    let out = catch_unwind(AssertUnwindSafe(|| c.get()));
    let Err(payload) = out else {
        panic!("the comparison's panic came out");
    };
    assert!(text(&*payload).contains("Touchy::eq panicked"), "{}", text(&*payload));
    s.set(3);
    assert_eq!(c.get(), Touchy(3), "it computes and stores again");
    assert_eq!(c.with_untracked(Clone::clone), Touchy(3));
    assert_eq!(runs.get(), 3);
    scope.dispose();
}

/// Each reader closure runs as a lend of world state: a check opened inside
/// one is refused (`InUserCode`), and one opened after it, however it
/// ended, runs.
#[cfg(debug_assertions)]
#[test]
fn class_2_every_reader_closure_is_a_lend_and_ends_with_its_call() {
    use gui::engine::CheckReport;
    let refused =
        |r: &Result<i32, CheckReport>| matches!(r, Err(CheckReport::Skipped(why)) if why.contains("InUserCode"));
    let scope = Scope::new();
    let s = Signal::new(1_i32);
    let c = scope.run(|| Computed::new(move || s.get() + 1));
    let inside = [
        s.with(|_| gui::testing::check(|| 1)),
        s.with_untracked(|_| gui::testing::check(|| 1)),
        c.with(|_| gui::testing::check(|| 1)),
        c.with_untracked(|_| gui::testing::check(|| 1)),
    ];
    for (at, got) in inside.iter().enumerate() {
        assert!(refused(got), "reader {at}: a check inside it was not refused: {got:?}");
    }
    let mut in_update = None;
    s.update(|_| in_update = Some(gui::testing::check(|| 1)));
    assert!(
        in_update.as_ref().is_some_and(refused),
        "inside `update`: {in_update:?}"
    );
    let panicked = [
        catch_unwind(AssertUnwindSafe(|| c.with(|_| -> i32 { panic!("a reader panicked") }))).is_err(),
        catch_unwind(AssertUnwindSafe(|| s.with(|_| -> i32 { panic!("a reader panicked") }))).is_err(),
    ];
    assert_eq!(panicked, [true, true]);
    assert_eq!(
        gui::testing::check(|| 2).ok(),
        Some(2),
        "the lends ended with their calls"
    );
    scope.dispose();
}

/// A write inside a computed's reader closure runs its effects once the
/// read lets go, and the computed follows it then.
#[test]
fn class_2_a_write_inside_a_computed_reader_waits_for_the_read() {
    let scope = Scope::new();
    let (s, seen) = (Signal::new(1_i32), Rc::new(Cell::new(0_i32)));
    let k = Rc::clone(&seen);
    let c = scope.run(|| {
        Effect::new(move || k.set(s.get()));
        Computed::new(move || s.get() * 2)
    });
    for untracked in [false, true] {
        let write = |v: &i32| {
            s.set(*v + 1);
            assert_eq!(seen.get(), *v / 2, "the effect waits until the read lets go");
        };
        if untracked {
            c.with_untracked(write);
        } else {
            c.with(write);
        }
        assert_eq!(seen.get(), s.get_untracked(), "then it ran");
        assert_eq!(c.get(), s.get_untracked() * 2, "and the computed follows");
    }
    scope.dispose();
}

/// A getter that reads its own computed: today's misuse fault with its
/// text, and the runtime stays usable.
#[test]
fn class_2_a_getter_that_reads_itself_is_the_misuse_fault() {
    let scope = Scope::new();
    let me: Rc<Cell<Option<Computed<i32>>>> = Rc::new(Cell::new(None));
    let m = Rc::clone(&me);
    let c = scope.run(|| Computed::new(move || m.get().map_or(0, |c| c.get() + 1)));
    me.set(Some(c));
    let out = catch_unwind(AssertUnwindSafe(|| c.get()));
    let Err(payload) = out else {
        panic!("a getter reading itself is refused");
    };
    let message = text(&*payload);
    assert!(
        message.contains("the computed made at") && message.contains("itself"),
        "the misuse text: {message}"
    );
    let s = Signal::new(4_i32);
    assert_eq!(s.with(|v| *v), 4, "the runtime is usable");
    me.set(None);
    scope.dispose();
}

/// A reader closure disposes the node it reads: the call ends with the
/// value it borrowed, the node is gone after it, and a later read is the
/// disposed fault naming where it was made.
#[test]
fn class_3_a_node_disposed_inside_its_own_reader() {
    let scope = Scope::new();
    let s = scope.run(|| Signal::new(6_i32));
    let c = scope.run(|| Computed::new(move || s.get() * 7));
    assert_eq!(
        c.with(|v| {
            c.dispose();
            *v
        }),
        42
    );
    assert!(!c.is_alive());
    assert_eq!(
        s.with(|v| {
            s.dispose();
            *v
        }),
        6
    );
    assert!(!s.is_alive());
    type Read = Box<dyn Fn() -> i32>;
    let reads: [(&str, Read); 2] = [
        ("computed", Box::new(move || c.get())),
        ("signal", Box::new(move || s.get())),
    ];
    for (what, read) in reads {
        let Err(payload) = catch_unwind(AssertUnwindSafe(read)) else {
            panic!("a read of a disposed {what} is refused");
        };
        let message = text(&*payload);
        assert!(
            message.contains(&format!("this {what} was disposed")) && message.contains("mono_erasure.rs"),
            "{message}"
        );
    }
    scope.dispose();
}
