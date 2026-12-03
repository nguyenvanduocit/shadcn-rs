//! The reactive core (ADR-0012) under random op sequences, judged after
//! every step against a model that recomputes everything in creation order.
//!
//! The graph grows while it runs: signals, computeds and effects with read
//! sets that change with the values, "mirror" signals kept by an effect that
//! writes them (a re-entrant write), computeds and effects that panic on one
//! value (ordinary wrong app code, AGENTS.md threat model), batches with a
//! read inside, triggers, and effects disposed by handle or by their scope.
//!
//! "Correct" comes from the crate's docs and its own seeded test
//! (`reactive/tests.rs`, `seeded_graph`): every value read equals a full
//! recompute; a panicking computed panics when read and computes again
//! later; an effect sees the current value of what it reads, runs once per
//! update when something its last run read changed ("an effect wakes only
//! for what its last run read", "an equal write wakes nothing", "a diamond
//! runs its effect once", "a value written and written back in a batch wakes
//! nothing", "trigger notifies"); a disposed effect never runs; reads inside
//! a batch are fresh; disposing the root scope takes everything it made.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "a test harness: small numbers, and a failure is a failed test"
)]

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

mod common;

use ephyra::{Config, check, gens};
use gui::reactive::{Computed, Effect, Scope, Signal, batch, graph};

#[derive(Clone, Debug, ephyra::Arbitrary)]
struct SpecG {
    #[ephyra(gen = gens::int(0u8..=255))]
    a: u8,
    #[ephyra(gen = gens::int(0u8..=255))]
    b: u8,
    #[ephyra(gen = gens::int(0u8..=255))]
    c: u8,
    #[ephyra(gen = gens::int(3i64..=7))]
    modulo: i64,
    /// Panics (app code that is wrong) when its value is this one.
    #[ephyra(gen = gens::frequency(vec![(5, gens::constant(None).boxed()), (1, gens::option(gens::int(0i64..=6)).boxed())]).boxed())]
    panic_on: Option<i64>,
}

#[derive(Clone, Debug, ephyra::Arbitrary)]
enum Op {
    Set(
        #[ephyra(gen = gens::int(0u8..=255))] u8,
        #[ephyra(gen = gens::int(0i64..=9))] i64,
    ),
    Batch(#[ephyra(gen = gens::vec((gens::int(0u8..=255), gens::int(0i64..=9))).len(1..=4))] Vec<(u8, i64)>),
    /// Write, then read a node inside the same batch.
    BatchRead(
        #[ephyra(gen = gens::int(0u8..=255))] u8,
        #[ephyra(gen = gens::int(0i64..=9))] i64,
        #[ephyra(gen = gens::int(0u8..=255))] u8,
    ),
    Trigger(#[ephyra(gen = gens::int(0u8..=255))] u8),
    NewSignal(#[ephyra(gen = gens::int(0i64..=9))] i64),
    NewComputed(SpecG),
    NewEffect(SpecG),
    /// A signal an effect keeps equal to `(source + add) % 10`.
    NewMirror(
        #[ephyra(gen = gens::int(0u8..=255))] u8,
        #[ephyra(gen = gens::int(0i64..=9))] i64,
    ),
    Dispose(#[ephyra(gen = gens::int(0u8..=255))] u8, bool),
}

#[derive(Clone, Copy, Debug)]
struct Spec {
    deps: [usize; 3],
    modulo: i64,
    panic_on: Option<i64>,
}

type Val = Result<i64, ()>;

fn eval(spec: &Spec, get: &mut dyn FnMut(usize) -> Val) -> Val {
    let first = get(spec.deps[0])?;
    let second = if first % 2 == 0 {
        get(spec.deps[1])?
    } else {
        get(spec.deps[2])?
    };
    let v = (first + second).rem_euclid(spec.modulo);
    if spec.panic_on == Some(v) { Err(()) } else { Ok(v) }
}

/// What `spec` reads when the nodes hold `vals`.
fn reads(spec: &Spec, vals: &[Val]) -> Vec<usize> {
    let first = spec.deps[0];
    match vals[first] {
        Err(()) => vec![first],
        Ok(v) => vec![first, if v % 2 == 0 { spec.deps[1] } else { spec.deps[2] }],
    }
}

#[derive(Clone, Copy)]
enum Live {
    Signal(Signal<i64>),
    Computed(Computed<i64>),
}

impl Live {
    fn get(self) -> i64 {
        match self {
            Self::Signal(s) => s.get(),
            Self::Computed(c) => c.get(),
        }
    }
}

/// Run app-facing code whose panic (an effect's, raised again after the
/// flush) is expected; whether it panicked.
fn guarded(f: impl FnOnce()) -> bool {
    catch_unwind(AssertUnwindSafe(f)).is_err()
}

/// Read a node; a panic is `Err`.
fn read(node: Live) -> Val {
    catch_unwind(AssertUnwindSafe(|| node.get())).map_err(|_| ())
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Signal(i64),
    Computed(Spec),
    Mirror { src: usize, add: i64, value: i64 },
}

#[derive(Default)]
struct Seen {
    runs: u32,
    last: Option<i64>,
}

struct Watcher {
    spec: Spec,
    scope: Scope,
    effect: Effect,
    alive: bool,
    seen: Rc<RefCell<Seen>>,
}

struct World {
    kinds: Vec<Kind>,
    live: Vec<Live>,
    watchers: Vec<Watcher>,
    root: Scope,
    /// Whether app code may panic (`SpecG::panic_on` kept).
    panics: bool,
}

impl World {
    /// Every node's value, computed in creation order; a mirror follows its
    /// source only when `mirrors` (its effect has run).
    fn model(&self, mirrors: bool) -> Vec<Val> {
        let mut vals: Vec<Val> = Vec::with_capacity(self.kinds.len());
        for kind in &self.kinds {
            let v = match *kind {
                Kind::Signal(v) => Ok(v),
                Kind::Computed(spec) => eval(&spec, &mut |i| vals[i]),
                Kind::Mirror { src, add, value } => match vals[src] {
                    Ok(s) if mirrors => Ok((s + add).rem_euclid(10)),
                    _ => Ok(value),
                },
            };
            vals.push(v);
        }
        vals
    }

    /// Store the mirrors' new values after a settle.
    fn settle_mirrors(&mut self, vals: &[Val]) {
        for (k, kind) in self.kinds.iter_mut().enumerate() {
            if let Kind::Mirror { value, .. } = kind
                && let Ok(v) = vals[k]
            {
                *value = v;
            }
        }
    }

    fn writable(&self) -> Vec<usize> {
        (0..self.kinds.len())
            .filter(|&k| matches!(self.kinds[k], Kind::Signal(_)))
            .collect()
    }

    fn spec(&self, g: &SpecG) -> Spec {
        let n = self.kinds.len();
        Spec {
            deps: [usize::from(g.a) % n, usize::from(g.b) % n, usize::from(g.c) % n],
            modulo: g.modulo,
            panic_on: g.panic_on.filter(|_| self.panics),
        }
    }

    /// Nodes `k` depends on, itself included.
    fn cone(&self, k: usize, out: &mut Vec<usize>) {
        if out.contains(&k) {
            return;
        }
        out.push(k);
        match self.kinds[k] {
            Kind::Computed(spec) => {
                for d in spec.deps {
                    self.cone(d, out);
                }
            }
            Kind::Mirror { src, .. } => self.cone(src, out),
            Kind::Signal(_) => {}
        }
    }
}

fn body(spec: Spec, live: &[Live]) -> impl Fn() -> i64 + 'static {
    let nodes = [live[spec.deps[0]], live[spec.deps[1]], live[spec.deps[2]]];
    move || {
        let first = nodes[0].get();
        let second = if first % 2 == 0 { nodes[1].get() } else { nodes[2].get() };
        let v = (first + second).rem_euclid(spec.modulo);
        assert!(spec.panic_on != Some(v), "app code panicked on {v}");
        v
    }
}

fn run_case(ops: &[Op], panics: bool) {
    let baseline = graph();
    let root = Scope::new();
    let mut w = World {
        kinds: vec![Kind::Signal(0)],
        live: vec![Live::Signal(root.run(|| Signal::new(0_i64)))],
        watchers: Vec::new(),
        root,
        panics,
    };
    for (step, op) in ops.iter().enumerate() {
        let before = w.model(true);
        let runs_before: Vec<u32> = w.watchers.iter().map(|x| x.seen.borrow().runs).collect();
        let mut triggered: Option<usize> = None;
        let writable = w.writable();
        let pick = |i: u8| writable[usize::from(i) % writable.len()];
        match op {
            Op::Set(i, v) => {
                let k = pick(*i);
                w.kinds[k] = Kind::Signal(*v);
                if let Live::Signal(s) = w.live[k] {
                    let _panicked = guarded(|| s.set(*v));
                }
            }
            Op::Batch(writes) => {
                let mut targets = Vec::new();
                for &(i, v) in writes {
                    let k = pick(i);
                    w.kinds[k] = Kind::Signal(v);
                    targets.push((k, v));
                }
                let live = w.live.clone();
                let _panicked = guarded(|| {
                    batch(|| {
                        for &(k, v) in &targets {
                            if let Live::Signal(s) = live[k] {
                                s.set(v);
                            }
                        }
                    });
                });
            }
            Op::BatchRead(i, v, r) => {
                let k = pick(*i);
                w.kinds[k] = Kind::Signal(*v);
                let inside = w.model(false);
                let r = usize::from(*r) % w.kinds.len();
                let (s, node) = (w.live[k], w.live[r]);
                let mut got = None;
                let _panicked = guarded(|| {
                    batch(|| {
                        if let Live::Signal(s) = s {
                            s.set(*v);
                        }
                        got = Some(read(node));
                    });
                });
                assert_eq!(
                    got,
                    Some(inside[r]),
                    "step {step} {op:?}: a read inside a batch is fresh"
                );
            }
            Op::Trigger(i) => {
                let k = pick(*i);
                triggered = Some(k);
                if let Live::Signal(s) = w.live[k] {
                    let _panicked = guarded(|| s.trigger());
                }
            }
            Op::NewSignal(v) => {
                w.kinds.push(Kind::Signal(*v));
                let s = w.root.run(|| Signal::new(*v));
                w.live.push(Live::Signal(s));
            }
            Op::NewComputed(g) => {
                let spec = w.spec(g);
                let f = body(spec, &w.live);
                let c = w.root.run(|| Computed::new(f));
                w.kinds.push(Kind::Computed(spec));
                w.live.push(Live::Computed(c));
            }
            Op::NewEffect(g) => {
                let spec = w.spec(g);
                let f = body(spec, &w.live);
                let seen = Rc::new(RefCell::new(Seen::default()));
                let s = Rc::clone(&seen);
                let (scope, effect) = w.root.run(|| {
                    let own = Scope::new();
                    let e = own.run(|| {
                        catch_unwind(AssertUnwindSafe(|| {
                            Effect::new(move || {
                                s.borrow_mut().runs += 1;
                                let v = f();
                                s.borrow_mut().last = Some(v);
                            })
                        }))
                    });
                    (own, e)
                });
                match effect {
                    Ok(effect) => w.watchers.push(Watcher {
                        spec,
                        scope,
                        effect,
                        alive: true,
                        seen,
                    }),
                    // The first run panicked out of `Effect::new`: there is
                    // no handle to keep; its scope takes it.
                    Err(_) => scope.dispose(),
                }
            }
            Op::NewMirror(src, add) => {
                let src = usize::from(*src) % w.kinds.len();
                let source = w.live[src];
                let add = *add;
                let m = w.root.run(|| Signal::new(0_i64));
                let _panicked = guarded(|| {
                    w.root.run(|| {
                        Effect::new(move || {
                            let v = source.get();
                            m.set((v + add).rem_euclid(10));
                        });
                    });
                });
                let value = match before[src] {
                    Ok(s) => (s + add).rem_euclid(10),
                    Err(()) => 0,
                };
                w.kinds.push(Kind::Mirror { src, add, value });
                w.live.push(Live::Signal(m));
            }
            Op::Dispose(i, by_scope) => {
                if !w.watchers.is_empty() {
                    let x = usize::from(*i) % w.watchers.len();
                    let watcher = &mut w.watchers[x];
                    if watcher.alive {
                        if *by_scope {
                            watcher.scope.dispose();
                        } else {
                            watcher.effect.dispose();
                        }
                        watcher.alive = false;
                        assert!(
                            !watcher.effect.is_alive(),
                            "step {step}: watcher {x} alive after dispose"
                        );
                    }
                }
            }
        }
        let after = w.model(true);
        w.settle_mirrors(&after);
        // Every node reads as a full recompute says.
        for (k, &node) in w.live.iter().enumerate() {
            let got = read(node);
            if got != after[k] {
                // Told apart so one known defect does not hide others in a
                // long run (`EPHYRA_FAILURES=n`).
                let mut cone = Vec::new();
                w.cone(k, &mut cone);
                ephyra::signature(if cone.iter().any(|&d| before[d].is_err() || after[d].is_err()) {
                    "a node read wrong near a panicking computed"
                } else {
                    "a node read wrong"
                });
            }
            assert_eq!(got, after[k], "step {step} {op:?}: node {k} ({:?})", w.kinds[k]);
        }
        let changed = |k: usize| before.get(k) != after.get(k) || triggered == Some(k);
        for (x, watcher) in w.watchers.iter().enumerate() {
            if x >= runs_before.len() {
                continue; // made this step
            }
            let seen = watcher.seen.borrow();
            let ran = seen.runs - runs_before[x];
            if !watcher.alive {
                assert_eq!(ran, 0, "step {step} {op:?}: disposed effect {x} ran");
                continue;
            }
            let mut cone = Vec::new();
            for d in watcher.spec.deps {
                w.cone(d, &mut cone);
            }
            if cone.iter().all(|&k| !changed(k)) {
                assert_eq!(
                    ran, 0,
                    "step {step} {op:?}: effect {x} ran with nothing it reads changed"
                );
            }
            let exact = cone
                .iter()
                .all(|&k| before[k].is_ok() && after[k].is_ok() && !matches!(w.kinds[k], Kind::Mirror { .. }));
            if exact {
                let woke = reads(&watcher.spec, &before).into_iter().any(changed);
                assert_eq!(
                    ran,
                    u32::from(woke),
                    "step {step} {op:?}: effect {x} {:?} ran {ran}",
                    watcher.spec
                );
            }
            if let Ok(v) = eval(&watcher.spec, &mut |i| after[i]) {
                assert_eq!(seen.last, Some(v), "step {step} {op:?}: effect {x} saw a stale value");
            }
        }
    }
    let World { root, .. } = w;
    root.dispose();
    assert_eq!(graph(), baseline, "disposing the root scope took everything it made");
}

#[test]
#[ignore = "issue (EPHYRA, architect): a panicked computed answers a stale value; Signal::trigger's forced flag stays set (tests/repros.rs)"]
fn a_growing_graph_matches_a_full_recompute_after_every_step() {
    let config = Config::default().name("reactive_graph").tests(2_000);
    common::done(&check(
        &config,
        gens::vec(ephyra::any::<Op>()).len(0..=40),
        |ops: Vec<Op>| run_case(&ops, true),
    ));
}

/// The same with no app code that panics: what fails here is not the
/// panic-recovery path.
#[test]
#[ignore = "issue (EPHYRA, architect): Signal::trigger's forced flag stays set (tests/repros.rs)"]
fn a_growing_graph_without_panics_matches_a_full_recompute_after_every_step() {
    let config = Config::default().name("reactive_graph_no_panics").tests(2_000);
    common::done(&check(
        &config,
        gens::vec(ephyra::any::<Op>()).len(0..=40),
        |ops: Vec<Op>| run_case(&ops, false),
    ));
}
