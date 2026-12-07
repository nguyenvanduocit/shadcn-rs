//! A tracked interaction reader follows its handle across binding, removal,
//! and replacement. Check the displayed hints and count unrelated reruns
//! against a model independent of the binding table (issues 384 and 639).

use std::cell::RefCell;
use std::rc::Rc;

use crate::app::Scenario;
use crate::component::show;
use crate::prelude::*;
use crate::testing::{Rng, run_seeded};
use crate::{Interaction, Signal, div, text};

/// Codex r1 repro: the first of 65 early readers (one past the old
/// history of 64) sees its node bind; its hint shows, and the cold
/// rebuild agrees.
#[test]
fn first_of_65_early_readers_observes_its_node() {
    let handles: [Interaction; 65] = std::array::from_fn(|_| Interaction::new());
    let mut s = Scenario::measuring(
        move || {
            let mut page = div().interaction(handles[0]).disabled(true);
            for h in handles {
                page = page.child(show(move || h.disabled(), || text("disabled")));
            }
            page.into_element()
        },
        200,
        200,
        1.0,
    )
    .unwrap_or_else(|e| panic!("scenario: {e}"));
    s.check_cold(true);
    s.settle().unwrap_or_else(|e| panic!("settle: {e}"));
    assert!(s.read(|| handles[0].disabled()));
    assert!(
        s.locate("disabled").is_ok(),
        "bound node is disabled but hint is absent"
    );
}

/// Live runs of each reader (a check's runs not counted).
type Runs = Rc<RefCell<Vec<u32>>>;

fn check_move(remove_first: bool, cold: bool) {
    let h = Interaction::new();
    let stage = Signal::new(0);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(show(move || h.disabled(), || text("hint")))
                .child(show(
                    move || stage.get() >= 1 && (!remove_first || stage.get() == 1),
                    move || div().interaction(h),
                ))
                .child(show(
                    move || stage.get() == 3,
                    move || div().interaction(h).disabled(true),
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.check_cold(cold);
    s.settle().expect("initial frame");
    for next in 1..=3 {
        s.act("advance", move || stage.set(next));
        s.settle().expect("advance");
        assert_eq!(s.read(|| h.disabled()), next == 3);
        assert_eq!(s.locate("hint").is_ok(), next == 3, "stage {next}");
    }
    assert_eq!(s.frame("steady").expect("steady frame").bindings, 0);
}

#[test]
fn unbind_false_then_rebind() {
    check_move(true, false);
}
#[test]
fn unbind_false_then_rebind_cold() {
    check_move(true, true);
}
#[test]
fn move_while_bound() {
    check_move(false, false);
}
#[test]
fn move_while_bound_cold() {
    check_move(false, true);
}

fn count(runs: &Runs, i: usize) {
    if !crate::engine::forking()
        && let Some(n) = runs.borrow_mut().get_mut(i)
    {
        *n = n.saturating_add(1);
    }
}

/// Hint text of reader `i`.
fn hint(i: usize) -> String {
    format!("hint {i}")
}

/// Each handle can appear on an enabled node and on a disabled node.
/// Its reader displays a hint while the handle names the disabled node.
struct Page {
    s: Scenario,
    readers: Vec<Signal<bool>>,
    nodes: Vec<Signal<bool>>,
    enabled_nodes: Vec<Signal<bool>>,
    runs: Runs,
}

fn page(n: usize, readers_on: &[bool], cold: bool) -> Page {
    let handles: Vec<Interaction> = (0..n).map(|_| Interaction::new()).collect();
    let readers: Vec<Signal<bool>> = readers_on.iter().map(|&on| Signal::new(on)).collect();
    let nodes: Vec<Signal<bool>> = (0..n).map(|_| Signal::new(false)).collect();
    let runs: Runs = Rc::new(RefCell::new(vec![0; n]));
    let enabled_nodes: Vec<_> = (0..n).map(|_| Signal::new(false)).collect();
    let enabled = enabled_nodes.clone();
    let (r, m, c) = (readers.clone(), nodes.clone(), Rc::clone(&runs));
    let mut s = Scenario::measuring(
        move || {
            let mut page = div();
            for (i, &h) in handles.iter().enumerate() {
                let (ri, mi, ci) = (r[i], m[i], Rc::clone(&c));
                let ei = enabled[i];
                page = page
                    .child(show(
                        move || ri.get(),
                        move || {
                            let ci = Rc::clone(&ci);
                            show(
                                move || {
                                    count(&ci, i);
                                    h.disabled()
                                },
                                move || text(hint(i)),
                            )
                        },
                    ))
                    .child(show(move || ei.get(), move || div().interaction(h).disabled(false)))
                    .child(show(
                        move || mi.get(),
                        move || div().width(2.0).height(2.0).interaction(h).disabled(true),
                    ));
            }
            page.into_element()
        },
        400,
        400,
        1.0,
    )
    .unwrap_or_else(|e| panic!("scenario: {e}"));
    s.check_cold(cold);
    s.settle().unwrap_or_else(|e| panic!("settle: {e}"));
    Page {
        s,
        readers,
        nodes,
        enabled_nodes,
        runs,
    }
}

/// One edit: bind (mount) node `i`, unbind it, or mount or unmount
/// reader `i`.
#[derive(Clone, Copy, Debug)]
enum Edit {
    Node(usize, bool),
    EnabledNode(usize, bool),
    Reader(usize, bool),
}

/// The enabled node mounts first, so the disabled node takes the handle
/// when it appears. A hint is visible exactly while its reader and its
/// disabled node are mounted. Each edit can wake only its own reader.
fn generated(seed: u64, cold: bool) -> Option<String> {
    let mut rng = Rng::new(seed);
    let n = rng.index(201);
    if n == 0 {
        let _empty = page(0, &[], cold);
        return None;
    }
    let moving = rng.index(n);
    let remove_first = rng.chance(0.5);
    let mut readers_on: Vec<bool> = (0..n).map(|_| rng.chance(0.9)).collect();
    readers_on[moving] = true;
    let mut p = page(n, &readers_on, cold);
    let mut readers = readers_on;
    let mut nodes = vec![false; n];
    for step in 0..28 {
        let i = rng.index(n);
        // Hand the selected reader an enabled node, then a disabled node.
        // Vary whether the enabled node survives the handover.
        let edit = match step {
            0 => Edit::EnabledNode(moving, true),
            1 => Edit::EnabledNode(moving, !remove_first),
            2 => Edit::Node(moving, true),
            3 => Edit::EnabledNode(moving, false),
            _ => match rng.below(4) {
                0 | 1 => Edit::Node(i, !nodes[i]),
                2 => Edit::Reader(i, !readers[i]),
                _ => Edit::Node(i, true),
            },
        };
        let runs_before = p.runs.borrow().clone();
        match edit {
            Edit::EnabledNode(i, on) => {
                let enabled = p.enabled_nodes[i];
                p.s.act("enabled node", move || enabled.set(on));
            }
            Edit::Node(i, on) => {
                let m = p.nodes[i];
                p.s.act("node", move || m.set(on));
                nodes[i] = on;
            }
            Edit::Reader(i, on) => {
                let r = p.readers[i];
                p.s.act("reader", move || r.set(on));
                readers[i] = on;
            }
        }
        if let Err(e) = p.s.settle() {
            return Some(format!("seed {seed} n {n} step {step} {edit:?}: cold check: {e}"));
        }
        let runs_now = p.runs.borrow().clone();
        for k in 0..n {
            let want = readers[k] && nodes[k];
            let shown = p.s.locate(&hint(k)).is_ok();
            if shown != want {
                return Some(format!(
                    "seed {seed} n {n} step {step} {edit:?}: hint {k} shown {shown}, want {want}"
                ));
            }
            let touched = match edit {
                Edit::Node(j, _) | Edit::EnabledNode(j, _) | Edit::Reader(j, _) => j == k,
            };
            let ran = runs_now[k].saturating_sub(runs_before[k]);
            if readers[k] && !touched && ran > 0 {
                return Some(format!(
                    "seed {seed} n {n} step {step} {edit:?}: reader {k} re-ran {ran} times for another handle"
                ));
            }
        }
    }
    None
}

#[test]
fn seeded_early_readers_wake_only_on_their_own_handle_and_match_a_cold_rebuild() {
    run_seeded(16, &[], |seed| {
        if let Some(failed) = generated(seed, true) {
            panic!("{failed}");
        }
    });
}

/// Claude r1 case, counted: readers of handles that never bind run 0
/// times while ten other handles bind, one at a time and then together.
#[test]
fn readers_of_never_bound_handles_rerun_zero_times_when_others_bind() {
    const N: usize = 60;
    let mut p = page(N, &[true; N], true);
    let before = p.runs.borrow().clone();
    for i in 0..5 {
        let m = p.nodes[i];
        p.s.act("bind one", move || m.set(true));
        p.s.settle().unwrap_or_else(|e| panic!("{e}"));
    }
    let batch: Vec<Signal<bool>> = p.nodes[5..10].to_vec();
    p.s.act("bind five", move || {
        for m in &batch {
            m.set(true);
        }
    });
    p.s.settle().unwrap_or_else(|e| panic!("{e}"));
    let after = p.runs.borrow().clone();
    let reran: Vec<usize> = (10..N).filter(|&k| after[k] != before[k]).collect();
    assert!(reran.is_empty(), "readers of never-bound handles re-ran: {reran:?}");
    for k in 0..10 {
        assert!(p.s.locate(&hint(k)).is_ok(), "hint {k} after its node bound");
    }
}

/// Readers that go leave no waiter: 150 tracked readers of handles that
/// never bind hold one waiter each; disposed, a sweep leaves none. An
/// untracked read makes none.
#[test]
fn early_readers_that_go_leave_no_waiter() {
    super::sweep_now();
    let base = super::waiters_held();
    let handles: Vec<Interaction> = (0..150).map(|_| Interaction::new()).collect();
    assert!(!crate::reactive::untracked(|| handles[0].hovered()));
    assert_eq!(super::waiters_held(), base, "an untracked read waits on nothing");
    let scope = crate::reactive::Scope::new();
    scope.run(|| {
        for &h in &handles {
            let _reader = crate::reactive::Effect::new(move || {
                assert!(!h.hovered());
            });
        }
    });
    assert_eq!(
        super::waiters_held(),
        base.saturating_add(handles.len()),
        "one waiter per handle read early"
    );
    scope.dispose();
    super::sweep_now();
    assert_eq!(super::waiters_held(), base, "a reader that went leaves no waiter");
}

/// Readers that stay keep their waiters through sweeps: 100 readers of
/// unbound handles past a forced sweep, then every handle bound at once:
/// each reader sees its node and keeps tracking which node the handle names.
#[test]
fn a_sweep_keeps_the_waiters_that_are_read() {
    const N: usize = 100;
    super::sweep_now();
    let base = super::waiters_held();
    let mut p = page(N, &[true; N], true);
    super::sweep_now();
    assert!(super::waiters_held() >= N, "each mounted reader keeps its waiter");
    let all = p.nodes.clone();
    p.s.act("bind all", move || {
        for m in &all {
            m.set(true);
        }
    });
    p.s.settle().unwrap_or_else(|e| panic!("{e}"));
    for k in 0..N {
        assert!(p.s.locate(&hint(k)).is_ok(), "hint {k} after its node bound");
    }
    super::sweep_now();
    assert_eq!(
        super::waiters_held(),
        base.saturating_add(N),
        "bound readers still track the handle"
    );
    drop(p);
    super::sweep_now();
    assert_eq!(
        super::waiters_held(),
        base,
        "disposed readers release their binding signals"
    );
}
