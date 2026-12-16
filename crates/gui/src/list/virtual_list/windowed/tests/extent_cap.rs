//! LIST-EXTENT-CAP (#1076, D450, D451): a list's heights hold at most a cap
//! of runs and forget those farthest from the anchor. The generator runs a
//! cap of 64 (down to 48), so most steps evict, at viewports whose kept rows
//! alone hold more than 64 runs and at ones that hold fewer.
//!
//! The referee is a model of its own (D451 C5). It records the rows measured
//! from each row's setup and cleanup, as the application sees them, and the
//! requests it makes. It works out each eviction by C3 over a plain vector
//! (`extent_tree::model`), never through the tree. The list tells it only
//! the state it read at each measure write (the anchor's row, whether a
//! request is pending, whether the pass was the last permitted one) and the
//! heights it kept, which must equal the model's. The frame is judged too:
//! a jump lands its row at its edge, a wheel step moves every row by its
//! delta, and every frame equals a cold rebuild given the evicted tree.
#![expect(clippy::arithmetic_side_effects, reason = "test geometry in pixels and row counts")]

use super::*;
use crate::Color;
use crate::list::extent_tree::model;
use crate::list::virtual_list::{BROKEN, Broken, EVICT_HOOK, EvictCheck, RUN_CAP, units};
use crate::list::{Edge, Hold, Stick};
use crate::reactive::{Scope, watch};

const ROWS: usize = 3_000;
const CAP: (usize, usize) = (64, 48);
const WIDTH: u32 = 100;

/// Row `i`'s height: 10 to 16 px, never its neighbour's, so each measured
/// row is a run of its own.
fn height(i: usize) -> f32 {
    10.0 + f32::from(u16::try_from((i * 3) % 7).unwrap())
}

enum Event {
    Setup(usize),
    Cleanup(usize),
    Asked(usize),
    Check(EvictCheck),
}

type Log = Rc<RefCell<Vec<Event>>>;

fn note(log: &Log, e: Event) {
    if !crate::engine::forking() && !crate::engine::is_cold() {
        log.borrow_mut().push(e);
    }
}

#[derive(Default)]
struct Coverage {
    evictions: usize,
    /// Evictions whose kept rows alone held more than the cap.
    overflows: usize,
    /// Measure writes on the last permitted pass with an eviction due.
    deferred: usize,
    /// Evictions while a request was pending (the origin its row).
    asked: usize,
}

struct Model {
    measured: Vec<Option<u32>>,
    mounted: Vec<u32>,
    due: bool,
    target: Option<usize>,
    seen: Coverage,
}

impl Model {
    fn new() -> Self {
        Self {
            measured: vec![None; ROWS],
            mounted: vec![0; ROWS],
            due: false,
            target: None,
            seen: Coverage::default(),
        }
    }

    fn apply(&mut self, e: Event, what: &str) {
        match e {
            Event::Setup(i) => self.mounted[i] += 1,
            Event::Cleanup(i) => self.mounted[i] -= 1,
            Event::Asked(i) => self.target = Some(i),
            Event::Check(c) => self.check(&c, what),
        }
    }

    /// One measure write: every row mounted is measured, then C1-C3.
    fn check(&mut self, c: &EvictCheck, what: &str) {
        let mut changed = false;
        for i in 0..ROWS {
            let h = Some(units(height(i)));
            if self.mounted[i] > 0 && self.measured[i] != h {
                self.measured[i] = h;
                changed = true;
            }
        }
        self.due |= changed;
        let origin = if c.asked {
            let t = self.target.expect("a request the model made");
            assert_eq!(
                usize::try_from(c.origin).unwrap(),
                t,
                "the pending request's row, {what}"
            );
            t
        } else {
            let a = usize::try_from(c.origin).unwrap();
            assert!(self.mounted[a] > 0, "the anchor row {a} is built, {what}");
            a
        };
        let mut evicted = false;
        // The cap the test set (the tie probe changes it between frames).
        let (max, keep) = RUN_CAP.get().unwrap_or(CAP);
        if self.due && model::runs(&self.measured) > max {
            if c.last {
                self.seen.deferred += 1;
            } else {
                let mounted = &self.mounted;
                let kept = |i: usize| mounted[i] > 0 || i == origin;
                let before = self.measured.clone();
                model::evict(&mut self.measured, keep, origin, &kept);
                evicted = before != self.measured;
                self.due = false;
                if evicted {
                    self.seen.evictions += 1;
                    if c.asked {
                        self.seen.asked += 1;
                    }
                    let only_kept: Vec<Option<u32>> =
                        (0..ROWS).map(|i| if kept(i) { before[i] } else { None }).collect();
                    if max == CAP.0 && model::runs(&only_kept) > max {
                        self.seen.overflows += 1;
                    }
                }
            }
        } else {
            self.due = false;
        }
        let mut live = vec![None; ROWS];
        for &(row, h) in &c.measured {
            live[usize::try_from(row).unwrap()] = Some(h);
        }
        let differ: Vec<(usize, Option<u32>, Option<u32>)> = (0..ROWS)
            .filter(|&i| live[i] != self.measured[i])
            .map(|i| (i, live[i], self.measured[i]))
            .take(8)
            .collect();
        assert!(
            differ.is_empty(),
            "heights kept differ from the model's (row, live, model) {differ:?}; origin {origin}, \
             last {}, {what}",
            c.last
        );
        assert_eq!(c.evicted, evicted, "an eviction ran, {what}");
        // Model and list agree: carry on from the list's (equal) record.
        self.measured = live;
    }
}

struct Fixture {
    scene: Scenario,
    list: ListState,
    log: Log,
    model: Model,
    vp: f32,
}

impl Fixture {
    fn new(vp: u32, cold: bool) -> Self {
        let list = ListState::new(13.0);
        let log: Log = Rc::default();
        let hook_log = Rc::clone(&log);
        RUN_CAP.set(Some(CAP));
        EVICT_HOOK.set(Some(Rc::new(move |c| note(&hook_log, Event::Check(c)))));
        let rows_log = Rc::clone(&log);
        let height_px = f32::from(u16::try_from(vp).unwrap());
        let mut scene = Scenario::measuring(
            move || {
                let rows_log = Rc::clone(&rows_log);
                div().background(Color::WHITE).child(
                    virtual_each(
                        &list,
                        || u64::try_from(ROWS).unwrap(),
                        |i| i,
                        move |row| {
                            let i = usize::try_from(row.index()).unwrap();
                            note(&rows_log, Event::Setup(i));
                            let l = Rc::clone(&rows_log);
                            on_cleanup(move || note(&l, Event::Cleanup(i)));
                            div().height(height(i)).background(Color::BLACK)
                        },
                    )
                    .height(height_px),
                )
            },
            WIDTH,
            vp,
            1.0,
        )
        .unwrap();
        scene.check_cold(cold);
        let mut f = Self {
            scene,
            list,
            log,
            model: Model::new(),
            vp: height_px,
        };
        f.settle("open");
        f
    }

    /// Feed the model what happened since, in order.
    fn judge(&mut self, what: &str) {
        let events: Vec<Event> = self.log.borrow_mut().drain(..).collect();
        for e in events {
            self.model.apply(e, what);
        }
    }

    fn settle(&mut self, what: &str) {
        self.scene.settle().unwrap();
        self.judge(what);
    }

    /// The rows mounted and where each one's top lies from the viewport's
    /// top, in pixels.
    fn mounted(&self) -> Vec<(usize, f32, f32)> {
        let frame = self.scene.last();
        let (viewport, node) = frame
            .entries()
            .find(|(_, n)| n.name == Some("virtual-list-viewport"))
            .unwrap();
        let inset = node.content_box(OUTSIDE).y - node.bounds(OUTSIDE).y;
        let top = node.scroll(OUTSIDE).unwrap().offset.1 + inset;
        frame
            .children(viewport)
            .filter_map(|(_, row)| {
                let i = usize::try_from(row.seg.element_key()?).ok()?;
                let b = row.bounds(OUTSIDE);
                Some((i, b.y - node.bounds(OUTSIDE).y - top, b.height))
            })
            .collect()
    }

    fn y_of(&self, row: usize) -> Option<f32> {
        self.mounted()
            .into_iter()
            .find(|&(i, _, _)| i == row)
            .map(|(_, y, _)| y)
    }

    /// The first row whose top is at or below `y`.
    fn row_from(&self, y: f32) -> Option<(usize, f32)> {
        let mut rows = self.mounted();
        rows.sort_unstable_by_key(|&(i, _, _)| i);
        rows.into_iter()
            .find(|&(_, top, _)| top >= y)
            .map(|(i, top, _)| (i, top))
    }
}

fn jump(f: &mut Fixture, row: usize, edge: Edge, pin: Option<usize>) {
    note(&f.log, Event::Asked(row));
    let list = f.list;
    f.scene.act("jump", || {
        if let Some(p) = pin {
            list.set_active(Some(u64::try_from(p).unwrap()));
        }
        list.set_stick(Stick::Row {
            row: u64::try_from(row).unwrap(),
            key: Some(u64::try_from(row).unwrap()),
            edge,
            margin: 0.0,
            hold: Hold::UntilPlaced,
            then_end: false,
        });
    });
}

/// A tie only the pending request's row decides (C3). Rows `a` and `b` are
/// measured alone, 400 rows either side of `m`, and the cap lets exactly
/// one of them go when a request to `m` measures a third row: from `m`
/// they tie and `a` goes (the lower index); from the window's first row,
/// above `m`, `b` would.
fn tie(f: &mut Fixture, rng: &mut crate::testing::Rng, seed: u64) {
    let list = f.list;
    let m = 1_000 + usize::try_from(rng.below(200)).unwrap();
    let (a, b, p) = (m - 400, m + 400, m + 500);
    // Everything but the window at `m` goes.
    RUN_CAP.set(Some((1, 0)));
    jump(f, m, Edge::End, None);
    f.settle("tie: clear");
    RUN_CAP.set(Some((usize::MAX, usize::MAX)));
    for pin in [Some(a), Some(b), None] {
        f.scene
            .act("pin", || list.set_active(pin.map(|r| u64::try_from(r).unwrap())));
        f.settle("tie: pin");
    }
    let runs = model::runs(&f.model.measured);
    RUN_CAP.set(Some((runs + 1, runs)));
    jump(f, m, Edge::End, Some(p));
    f.settle(&format!("seed {seed} tie at {m}"));
    assert!(
        f.model.measured[a].is_none() && f.model.measured[b].is_some(),
        "the tie probe evicted exactly row {a}, seed {seed}"
    );
    RUN_CAP.set(Some(CAP));
    f.scene.act("unpin", || list.set_active(None));
    f.settle("tie: unpin");
}

fn generated(seed: u64) -> Coverage {
    let mut rng = crate::testing::Rng::new(seed);
    let cold = crate::app::cold_check_asked();
    // 640 px keeps more than 64 runs built; 200 px fewer.
    let vp = [200_u32, 640, 320][usize::try_from(seed % 3).unwrap()];
    let mut f = Fixture::new(vp, cold);
    f.scene.hover(50.0, 20.0);
    let list = f.list;
    let far =
        |rng: &mut crate::testing::Rng| 100 + usize::try_from(rng.below(u64::try_from(ROWS - 300).unwrap())).unwrap();
    tie(&mut f, &mut rng, seed);
    for step in 0..24 {
        let what = format!("seed {seed} step {step}, viewport {vp}");
        let top_row = f.row_from(0.0).map_or(0, |(i, _)| i);
        let op = rng.below(10);
        match op {
            3..=6 if (150..ROWS - 200).contains(&top_row) => {
                // A wheel step moves every row in view by its delta.
                let d = f32::from(u16::try_from(20 + rng.below(u64::from(vp / 2))).unwrap());
                let (row, y) = f.row_from(d).unwrap();
                f.scene.wheel(d);
                f.settle(&what);
                assert_eq!(f.y_of(row), Some(y - d), "row {row} moved by the wheel, {what}");
            }
            7 => {
                let pin = (rng.below(2) == 0).then(|| u64::try_from(far(&mut rng)).unwrap());
                f.scene.act("pin", || list.set_active(pin));
                f.settle(&what);
            }
            8 => {
                // Requests made between passes until the pass limit: the
                // last permitted pass measures, and may not evict.
                let next = Rc::new(Cell::new(rng.below(1 << 30)));
                let log = Rc::clone(&f.log);
                let scope = Scope::new();
                scope.run(|| {
                    watch(
                        move || list.view().top,
                        move |_, _| {
                            let mut r = crate::testing::Rng::new(next.get());
                            next.set(r.below(1 << 30));
                            let row = 100 + usize::try_from(r.below(u64::try_from(ROWS - 300).unwrap())).unwrap();
                            note(&log, Event::Asked(row));
                            list.scroll_to_row(u64::try_from(row).unwrap());
                        },
                    )
                });
                let row = far(&mut rng);
                note(&f.log, Event::Asked(row));
                f.scene
                    .act("feedback", || list.scroll_to_row(u64::try_from(row).unwrap()));
                f.scene.frame(&what).unwrap();
                f.judge(&what);
                scope.dispose();
                f.settle(&what);
            }
            9 => f.settle(&what),
            _ => {
                // A jump lands its row at its edge.
                let row = far(&mut rng);
                let edge = if rng.below(2) == 0 { Edge::Start } else { Edge::End };
                jump(&mut f, row, edge, None);
                f.settle(&what);
                let want = match edge {
                    Edge::End => f.vp - height(row),
                    _ => 0.0,
                };
                assert_eq!(f.y_of(row), Some(want), "row {row} lands at its edge, {what}");
            }
        }
    }
    RUN_CAP.set(None);
    EVICT_HOOK.set(None);
    f.model.seen
}

fn run(seeds: u64) -> Coverage {
    let mut all = Coverage::default();
    crate::testing::run_seeded(seeds, &[], |seed| {
        let c = generated(seed);
        all.evictions += c.evictions;
        all.overflows += c.overflows;
        all.deferred += c.deferred;
        all.asked += c.asked;
    });
    all
}

#[test]
fn class11_cap64_evictions_match_the_model() {
    let c = run(6);
    eprintln!(
        "LIST-CAP evictions {}, with more than 64 kept runs {}, due on a last pass {}, while asked {}",
        c.evictions, c.overflows, c.deferred, c.asked
    );
    assert!(c.evictions > 0, "no eviction ran");
    assert!(c.asked > 0, "no eviction while a request was pending");
    assert!(c.overflows > 0, "no eviction with more than 64 kept runs");
    assert!(c.deferred > 0, "no eviction was due on the last permitted pass");
}

/// Each broken eviction is caught by the generator.
fn caught(variant: Broken) {
    BROKEN.set(Some(variant));
    let result = std::panic::catch_unwind(|| run(6));
    BROKEN.set(None);
    RUN_CAP.set(None);
    EVICT_HOOK.set(None);
    assert!(result.is_err(), "{variant:?} was not caught");
}

#[test]
fn class11_cap64_broken_window_row_is_caught() {
    caught(Broken::EvictWindowRow);
}

#[test]
fn class11_cap64_broken_compensation_is_caught() {
    caught(Broken::EvictNoCompensation);
}

#[test]
fn class11_cap64_broken_request_target_is_caught() {
    caught(Broken::EvictDropTarget);
}

#[test]
fn class11_cap64_broken_last_pass_is_caught() {
    caught(Broken::EvictLastPass);
}
