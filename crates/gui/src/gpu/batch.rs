//! How many batches a frame needs if draws that do not overlap could swap
//! places (D334 T4, `docs/research-2026-12-10-gpui-bounds-tree.md`): the
//! measure that decides whether reordering is worth building. It changes no
//! draw order.
//!
//! The rule is Skia Graphite's brute-force bounds manager
//! (`references/skia/src/gpu/graphite/geom/BoundsManager.h:79-120`) and Zed's
//! `BoundsTree::insert` (`references/zed/crates/gpui/src/bounds_tree.rs:122-150`):
//! a draw's order is one more than the highest order of an earlier draw it
//! overlaps. Draws of one order never overlap, so any order among them is
//! legal, and the levels in rising order keep every overlapping pair as it
//! was. Within a level the kinds go in one batch each, the kind the level
//! before ended with first and one the next level has last, as Graphite sorts
//! a pass by painter's order and then pipeline (`DrawPass.cpp`, `SortKey`).
//! `reached` is the fewer batches of that order and of the order as drawn,
//! both legal, so it is a count a reordering reaches: at or above the true
//! optimum (which the exhaustive search in the tests finds), never above the
//! runs of the order given. Greedy levels can sit above the optimum, so the
//! measure also gives `floor`, a count no legal order goes below (the kinds,
//! or the switches along a chain of overlapping draws, per stretch between
//! barriers). The gain of reordering is at most runs / floor and at least
//! runs / reached.
//!
//! A batch is a run of one [`Kind`]: draws of one kind share a pipeline and
//! the bind groups beside it, so a run costs one switch, as the encoder
//! (`frame.rs`, `encode_pass`) sets them. A draw's extent is its chunk's
//! shown rectangle (the finest the plan knows without reading the GPU's
//! records back), so the bound is looser than one over each primitive: a draw
//! covering more overlaps more and batches less. It is only gathered when
//! `GUI_DRAW_BOUND=1`: the order is quadratic in a part's draws.

use std::sync::OnceLock;

use super::damage::Rect;
use super::{Extra, Op};

/// The GPU calls an encoder issued, counted where each is issued: draw ops
/// encoded (a data chunk's replay is one), draw calls, pipeline sets and
/// bind group sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Calls {
    pub(crate) ops: usize,
    pub(crate) draws: usize,
    pub(crate) pipelines: usize,
    pub(crate) binds: usize,
}

impl Calls {
    /// Both counts.
    pub(crate) fn add(&mut self, o: Self) {
        self.ops = self.ops.saturating_add(o.ops);
        self.draws = self.draws.saturating_add(o.draws);
        self.pipelines = self.pipelines.saturating_add(o.pipelines);
        self.binds = self.binds.saturating_add(o.binds);
    }

    /// One draw call after `pipelines` pipeline and `binds` bind group sets.
    pub(crate) fn draw(&mut self, pipelines: usize, binds: usize) {
        self.draws = self.draws.saturating_add(1);
        self.pipelines = self.pipelines.saturating_add(pipelines);
        self.binds = self.binds.saturating_add(binds);
    }
}

/// What a draw switches on: draws of one kind share a pipeline and bind groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Quads(Extra),
    Path,
    Slug,
    /// A fill sets its pipeline and bind groups each time (`encode_pass`),
    /// so two are never one run: each is its own kind.
    Fill(u32),
    /// A data chunk's draws: its own pipelines, never merged.
    Data(u32),
    /// A destination read or backdrop layer ends the pass: nothing moves
    /// across it, and it is not a draw.
    Barrier,
}

/// `GUI_DRAW_BOUND` is `1`, read once.
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("GUI_DRAW_BOUND").is_some_and(|v| v == "1"))
}

/// The kind of `op`.
pub(super) fn kind_of(op: &Op) -> Kind {
    match op {
        Op::Quads { extra, .. } => Kind::Quads(*extra),
        Op::Path(_) => Kind::Path,
        Op::Slug(_) => Kind::Slug,
        Op::Fill(i) => Kind::Fill(*i),
        Op::Data(d) => Kind::Data(*d),
        Op::Read(_) | Op::BackdropLayer(_) => Kind::Barrier,
    }
}

/// One part's draws, in order, each with where it paints (`None`: anywhere),
/// kept level with the part's ops.
#[derive(Default)]
pub(super) struct PartDraws {
    kinds: Vec<Kind>,
    rects: Vec<Option<Rect>>,
}

impl PartDraws {
    /// Mirror `ops` after an op covering `rect` was pushed (or merged into
    /// the last): `before` is the ops' length before the push.
    pub(super) fn mirror(&mut self, ops: &[Op], before: usize, rect: Option<Rect>) {
        if ops.len() > before {
            if let Some(op) = ops.last() {
                self.kinds.push(kind_of(op));
                self.rects.push(rect);
            }
        } else if let Some(last) = self.rects.last_mut() {
            *last = match (*last, rect) {
                (Some(l), Some(r)) => Some(l.union(&r)),
                _ => None,
            };
        }
    }

    /// Its draws, runs, and the floor and reach of a reordering.
    pub(super) fn measure(&self) -> Counts {
        measure(&self.kinds, &self.rects)
    }
}

/// Draws as made, the runs of one kind in the order drawn (each a pipeline
/// or bind group switch), and what reordering the draws that do not overlap
/// could do, bracketed: no legal order has fewer runs than `floor`, and one
/// legal order (the level order, or the order as drawn) has `reached`. The
/// gain of reordering is at most `runs / floor` and at least
/// `runs / reached`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counts {
    pub draws: usize,
    pub runs: usize,
    pub floor: usize,
    pub reached: usize,
}

impl Counts {
    /// Both parts' counts.
    pub(super) fn add(&mut self, o: Self) {
        self.draws = self.draws.saturating_add(o.draws);
        self.runs = self.runs.saturating_add(o.runs);
        self.floor = self.floor.saturating_add(o.floor);
        self.reached = self.reached.saturating_add(o.reached);
    }
}

/// Whether two draws must keep their order: a barrier stays where it is
/// whatever its rectangle, and a draw that may paint anywhere meets all.
type Meets = fn(Kind, Option<Rect>, Kind, Option<Rect>) -> bool;

fn meets(ka: Kind, a: Option<Rect>, kb: Kind, b: Option<Rect>) -> bool {
    if ka == Kind::Barrier || kb == Kind::Barrier {
        return true;
    }
    match (a, b) {
        (Some(a), Some(b)) => !a.intersect(&b).is_empty(),
        _ => true,
    }
}

/// The counts of `kinds` drawn over `rects`.
pub(super) fn measure(kinds: &[Kind], rects: &[Option<Rect>]) -> Counts {
    measure_by(kinds, rects, meets)
}

fn measure_by(kinds: &[Kind], rects: &[Option<Rect>], meets: Meets) -> Counts {
    let draws = kinds.iter().filter(|k| **k != Kind::Barrier).count();
    let runs = runs(kinds.iter().copied());
    let reached = reordered(kinds, rects, meets).min(runs);
    Counts {
        draws,
        runs,
        floor: floor(kinds, rects, meets),
        reached,
    }
}

/// Fewer runs than this no legal order has. Nothing moves across a barrier
/// and no run spans one, so the stretches between barriers add up. In a
/// stretch, each kind takes a run of its own; and along a chain of draws
/// each over the one before (which every legal order keeps in order), two
/// of other kinds next on the chain are in two runs, the switch between
/// them lying between them, so a chain with `c` switches takes `c + 1`
/// runs. The floor is the larger, the chain the one with most switches:
/// one pass over the overlap graph in drawn order (it is acyclic), O(V+E)
/// given the overlaps; finding them is the pairwise scan the level order
/// makes too.
fn floor(kinds: &[Kind], rects: &[Option<Rect>], meets: Meets) -> usize {
    let rect = |i: usize| rects.get(i).copied().flatten();
    let mut total = 0_usize;
    let mut start = 0_usize;
    // Runs along the chain with most switches ending at each draw.
    let mut chain: Vec<usize> = Vec::with_capacity(kinds.len());
    let mut distinct: Vec<Kind> = Vec::new();
    for (v, kv) in kinds.iter().copied().enumerate() {
        if kv == Kind::Barrier {
            total = total.saturating_add(stretch(&chain, &distinct));
            chain.clear();
            distinct.clear();
            start = v.saturating_add(1);
            continue;
        }
        let mut best = 1_usize;
        for (j, at) in chain.iter().enumerate() {
            let u = start.saturating_add(j);
            let Some(ku) = kinds.get(u).copied() else { continue };
            if meets(ku, rect(u), kv, rect(v)) {
                best = best.max(at.saturating_add(usize::from(ku != kv)));
            }
        }
        chain.push(best);
        if !distinct.contains(&kv) {
            distinct.push(kv);
        }
    }
    total.saturating_add(stretch(&chain, &distinct))
}

/// A stretch's floor: its longest chain's runs or its kinds, the larger.
fn stretch(chain: &[usize], distinct: &[Kind]) -> usize {
    chain.iter().copied().max().unwrap_or(0).max(distinct.len())
}

/// Runs of one kind: a draw of another kind than the one before starts one,
/// and a barrier ends the one before.
fn runs(kinds: impl Iterator<Item = Kind>) -> usize {
    let mut prev = None;
    let mut n = 0_usize;
    for k in kinds {
        if k == Kind::Barrier {
            prev = None;
        } else if prev != Some(k) {
            n = n.saturating_add(1);
            prev = Some(k);
        }
    }
    n
}

/// The runs of the order by level (Skia's brute-force manager), kinds
/// grouped within a level.
fn reordered(kinds: &[Kind], rects: &[Option<Rect>], meets: Meets) -> usize {
    let rect = |i: usize| rects.get(i).copied().flatten();
    let mut order: Vec<(u32, usize)> = Vec::with_capacity(kinds.len());
    for (v, kv) in kinds.iter().enumerate() {
        let level = order
            .iter()
            .zip(kinds)
            .filter(|((_, u), ku)| meets(**ku, rect(*u), *kv, rect(v)))
            .map(|((o, _), _)| *o)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        order.push((level, v));
    }
    order.sort_unstable();
    // The distinct kinds of each level, by level, in first-drawn order.
    let mut levels: Vec<Vec<Kind>> = Vec::new();
    let mut at = None;
    for (level, v) in order {
        let Some(k) = kinds.get(v).copied() else { continue };
        if at != Some(level) {
            levels.push(Vec::new());
            at = Some(level);
        }
        if let Some(l) = levels.last_mut()
            && !l.contains(&k)
        {
            l.push(k);
        }
    }
    let mut prev: Option<Kind> = None;
    let mut n = 0_usize;
    for (i, level) in levels.iter().enumerate() {
        if level.contains(&Kind::Barrier) {
            // Alone on its level: everything before is below it, after above.
            prev = None;
            continue;
        }
        let first = prev.filter(|p| level.contains(p));
        n = n
            .saturating_add(level.len())
            .saturating_sub(usize::from(first.is_some()));
        let next = levels.get(i.saturating_add(1));
        let free = |k: &&Kind| level.len() == 1 || Some(**k) != first;
        prev = level
            .iter()
            .filter(free)
            .find(|k| next.is_some_and(|after| after.contains(*k)))
            .or_else(|| level.iter().find(free))
            .copied();
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x0: i32, x1: i32) -> Option<Rect> {
        Some(Rect { x0, y0: 0, x1, y1: 10 })
    }

    const A: Kind = Kind::Path;
    const B: Kind = Kind::Slug;
    const C: Kind = Kind::Fill(0);
    const Q: Kind = Kind::Quads(Extra::None);
    const BAR: Kind = Kind::Barrier;

    /// The referee's own rule of what must keep its order, written apart
    /// from the measure's (class 11): open intervals on both axes.
    fn must_keep(ka: Kind, a: Option<Rect>, kb: Kind, b: Option<Rect>) -> bool {
        if matches!(ka, Kind::Barrier) || matches!(kb, Kind::Barrier) {
            return true;
        }
        let (Some(a), Some(b)) = (a, b) else { return true };
        a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
    }

    fn bit(v: usize) -> usize {
        u32::try_from(v).ok().and_then(|s| 1_usize.checked_shl(s)).unwrap_or(0)
    }

    /// The fewest runs over every legal order (each pair that must keep its
    /// order keeps it), by exhaustive search over the sets placed and the
    /// last placed: a barrier costs nothing and ends a run, a draw of
    /// another kind than the last starts one.
    fn optimum(kinds: &[Kind], rects: &[Option<Rect>]) -> usize {
        let n = kinds.len();
        let before: Vec<usize> = (0..n)
            .map(|v| {
                (0..v)
                    .filter(|&u| must_keep(kinds[u], rects[u], kinds[v], rects[v]))
                    .fold(0, |m, u| m | bit(u))
            })
            .collect();
        let cost = |last: Option<usize>, v: usize| -> usize {
            if kinds[v] == Kind::Barrier {
                0
            } else {
                usize::from(last.is_none_or(|l| kinds[l] == Kind::Barrier || kinds[l] != kinds[v]))
            }
        };
        let all = bit(n).wrapping_sub(1);
        let mut best = vec![vec![usize::MAX; n]; bit(n)];
        for v in 0..n {
            if before[v] == 0 {
                best[bit(v)][v] = cost(None, v);
            }
        }
        for mask in 1..=all {
            for last in 0..n {
                let have = best[mask][last];
                if have == usize::MAX {
                    continue;
                }
                for v in 0..n {
                    if mask & bit(v) != 0 || before[v] & !mask != 0 {
                        continue;
                    }
                    let runs = have.saturating_add(cost(Some(last), v));
                    let slot = &mut best[mask | bit(v)][v];
                    *slot = (*slot).min(runs);
                }
            }
        }
        best[all].iter().copied().min().unwrap_or(0)
    }

    /// The runs of the order as given, counted by the referee.
    fn given(kinds: &[Kind]) -> usize {
        let mut n = 0;
        for (i, k) in kinds.iter().enumerate() {
            let prev = i.checked_sub(1).map(|p| kinds[p]);
            if *k != Kind::Barrier && (prev.is_none() || prev == Some(Kind::Barrier) || prev != Some(*k)) {
                n = usize::saturating_add(n, 1);
            }
        }
        n
    }

    /// Seeded small frames: kinds (a barrier now and then), rectangles on
    /// both axes, some painting anywhere.
    fn frames(seeds: usize) -> Vec<(Vec<Kind>, Vec<Option<Rect>>)> {
        let mut seed = 0x9e37_79b9_u32;
        let mut next = move |m: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            i32::try_from(seed.checked_rem(m).unwrap_or(0)).unwrap_or(0)
        };
        (0..seeds)
            .map(|_| {
                let n = usize::try_from(next(8)).unwrap_or(0).saturating_add(2);
                // A fill is its own kind each time, as the encoder sets it.
                let kinds = (0..n)
                    .map(|i| match next(13) {
                        0 => BAR,
                        1..=3 => Q,
                        4..=6 => A,
                        7..=9 => B,
                        _ => Kind::Fill(u32::try_from(i).unwrap_or(0)),
                    })
                    .collect();
                let rects = (0..n)
                    .map(|_| {
                        if next(16) == 0 {
                            return None;
                        }
                        let (x, y) = (next(40), next(20));
                        Some(Rect {
                            x0: x,
                            y0: y,
                            x1: x.saturating_add(1).saturating_add(next(12)),
                            y1: y.saturating_add(1).saturating_add(next(10)),
                        })
                    })
                    .collect();
                (kinds, rects)
            })
            .collect()
    }

    /// A measure under judgement: the counts of a frame.
    type Measure = fn(&[Kind], &[Option<Rect>]) -> Counts;

    /// What the seeded frames showed: how often reordering reached fewer
    /// runs than drawn, how often the floor is the optimum, and how often
    /// the order reached is above it.
    #[derive(Debug)]
    struct Seen {
        fewer: usize,
        tight: usize,
        above: usize,
    }

    /// Each seeded frame checked against the referee: the floor at or
    /// below the exhaustive optimum, the reach at or above it and at or
    /// below the runs drawn. The first frame it rejects, if any.
    fn judge(measure: Measure, seeds: usize) -> Result<Seen, String> {
        let mut seen = Seen {
            fewer: 0,
            tight: 0,
            above: 0,
        };
        for (kinds, rects) in frames(seeds) {
            let got = measure(&kinds, &rects);
            let best = optimum(&kinds, &rects);
            let drawn = kinds.iter().filter(|k| **k != BAR).count();
            let as_given = given(&kinds);
            if got.draws != drawn || got.runs != as_given {
                return Err(format!(
                    "{kinds:?}: {got:?}, the referee counts {drawn} draws, {as_given} runs"
                ));
            }
            if got.floor > best {
                return Err(format!(
                    "{kinds:?} {rects:?}: floor {} above the optimum {best}",
                    got.floor
                ));
            }
            if got.reached < best {
                return Err(format!(
                    "{kinds:?} {rects:?}: {} reached, below the optimum {best}",
                    got.reached
                ));
            }
            if got.reached > as_given {
                return Err(format!("{kinds:?} {rects:?}: {} over {as_given} runs", got.reached));
            }
            seen.fewer = seen.fewer.saturating_add(usize::from(got.reached < as_given));
            seen.tight = seen.tight.saturating_add(usize::from(got.floor == best));
            seen.above = seen.above.saturating_add(usize::from(got.reached > best));
        }
        Ok(seen)
    }

    #[test]
    fn apart_draws_merge_and_overlapping_ones_keep_their_order() {
        let apart = [A, B, A, B];
        let rects = [r(0, 5), r(10, 15), r(20, 25), r(30, 35)];
        assert_eq!(
            measure(&apart, &rects),
            Counts {
                draws: 4,
                runs: 4,
                floor: 2,
                reached: 2
            }
        );
        // The same, each over the one before: nothing may move.
        let stacked = [r(0, 10), r(5, 15), r(10, 20), r(15, 25)];
        let got = measure(&apart, &stacked);
        assert_eq!((got.floor, got.reached), (4, 4));
        // A barrier is not a draw and holds everything behind it, whatever
        // rectangle it was given.
        let kinds = [A, BAR, A];
        let rects = [r(0, 5), r(100, 105), r(20, 25)];
        assert_eq!(
            measure(&kinds, &rects),
            Counts {
                draws: 2,
                runs: 2,
                floor: 2,
                reached: 2
            }
        );
    }

    /// Two overlapping draws of one kind are one run, as the encoder binds
    /// them once: the level order must not count them as two batches.
    #[test]
    fn overlapping_draws_of_one_kind_are_one_batch() {
        assert_eq!(measure(&[Q, Q], &[r(0, 10), r(5, 15)]).reached, 1);
        // [Fill, Path, Path, Path]: Paths over each other on three levels.
        let kinds = [C, A, A, A];
        let rects = [r(29, 37), r(25, 34), r(30, 32), r(21, 24)];
        let got = measure(&kinds, &rects);
        assert_eq!(got.runs, 2);
        assert_eq!(got.reached, optimum(&kinds, &rects));
    }

    /// Two fills side by side are two runs: the encoder sets the fill's
    /// pipeline and bind groups for each.
    #[test]
    fn adjacent_fills_are_a_run_each() {
        let kinds = [Kind::Fill(0), Kind::Fill(1)];
        let got = measure(&kinds, &[r(0, 5), r(10, 15)]);
        assert_eq!((got.runs, got.floor, got.reached), (2, 2, 2));
    }

    /// Codex r1 C2: a frame drawn `[Path, Quads, Slug, Quads]`, the first
    /// quad apart from the rest. Moving it last keeps every overlap and
    /// reaches 3 runs, the optimum (three kinds). The level order reaches 4:
    /// the floor, not the reach, is what bounds the gain.
    #[test]
    fn a_legal_three_run_order_is_not_claimed_as_four() {
        let (l, far) = (r(0, 1), r(2, 3));
        let kinds = [A, Q, B, Q];
        let rects = [l, far, l, l];
        let legal = measure(&[A, B, Q, Q], &[l, l, l, far]);
        assert_eq!(legal.runs, 3);
        assert_eq!(optimum(&kinds, &rects), 3);
        let got = measure(&kinds, &rects);
        assert_eq!(got.runs, 4);
        assert!(got.reached >= 3, "{got:?}");
        assert_eq!(got.floor, 3, "the floor is the legal order's runs: {got:?}");
    }

    /// Claude r1 P2: `[A1, B1, C1, B2, C2]`, A1 under B1 under C1, B2 and C2
    /// apart from all (C is quads: a fill is a kind of its own each time).
    /// Greedy levels put C2 on the first level and reach 4; `A1 B2 B1 C1 C2`
    /// is legal with 3. The floor must say 3.
    #[test]
    fn greedy_levels_above_the_optimum_keep_the_floor_at_it() {
        let kinds = [A, B, Q, B, Q];
        let rects = [r(0, 10), r(5, 15), r(12, 20), r(100, 110), r(200, 210)];
        assert_eq!(optimum(&kinds, &rects), 3);
        let got = measure(&kinds, &rects);
        assert_eq!(got.reached, 4, "the level order's reach: {got:?}");
        assert_eq!(got.floor, 3, "{got:?}");
    }

    /// The exhaustive optimum judges the measure on 1,000 seeded frames:
    /// floor <= optimum <= reached <= runs drawn. The reach is below the
    /// runs often enough that the reorder is what is counted (a reach that
    /// only repeats the runs fails), the floor is the optimum in most
    /// frames, and the level order is above the optimum in some (so a floor
    /// copied from the reach is caught).
    #[test]
    fn floor_and_reach_bracket_the_optimum() {
        let seen = judge(measure, 1_000).unwrap_or_else(|e| panic!("{e}"));
        assert!(seen.fewer > 100, "the reorder lowered the runs in only {seen:?}");
        assert!(seen.tight > 900, "the floor is loose: {seen:?}");
        assert!(seen.above > 0, "no frame tells a floor from a reach: {seen:?}");
    }

    /// The referee rejects a measure that lets overlapping draws swap
    /// (class 11: a deliberately broken variant is caught).
    #[test]
    fn the_referee_catches_a_measure_that_ignores_overlap() {
        let apart: Measure = |k, r| measure_by(k, r, |_, _, _, _| false);
        assert!(
            judge(apart, 1_000).is_err(),
            "a measure ignoring overlap passed the referee"
        );
    }

    /// The referee rejects a measure that moves draws across a barrier
    /// given a rectangle (the first version's bug).
    #[test]
    fn the_referee_catches_a_measure_that_moves_draws_across_a_barrier() {
        let rects_only: Measure = |k, r| {
            measure_by(k, r, |_, a, _, b| match (a, b) {
                (Some(a), Some(b)) => !a.intersect(&b).is_empty(),
                _ => true,
            })
        };
        assert!(
            judge(rects_only, 1_000).is_err(),
            "a measure ignoring barriers passed the referee"
        );
    }

    /// The referee rejects a floor that is the reach (r1's claim: the level
    /// order's runs as the bound on what reordering gains).
    #[test]
    fn the_referee_catches_a_floor_that_is_the_reach() {
        let claimed: Measure = |k, r| {
            let c = measure(k, r);
            Counts { floor: c.reached, ..c }
        };
        assert!(
            judge(claimed, 1_000).is_err(),
            "a floor equal to the reach passed the referee"
        );
    }

    /// Claude r1 NIT, D1 (class 45): an overlay drawn over the frame submits
    /// its own calls, and they stay out of the frame's: the counts after the
    /// overlay are the frame's alone.
    #[test]
    fn an_overlay_keeps_its_calls_out_of_the_frames() {
        use crate::color::Color;
        use crate::geometry::Bounds;
        use crate::scene::{Changed, Chunk, ChunkId, Display, Item, Renderer, Scene, State};
        let scene_of = |id: u64, bounds: Bounds, color: Color, background: Option<Color>| {
            let mut scene = Scene::new((64, 64), 1.0, background);
            scene.chunks.push(Chunk {
                id: ChunkId::new(id),
                state: State::default(),
                display: std::sync::Arc::new(Display::new(vec![Item::Rect { bounds, color }])),
            });
            scene
        };
        let b = |x: f32, w: f32| Bounds {
            x,
            y: x,
            width: w,
            height: w,
        };
        let mut gpu = super::super::GpuRenderer::with_virtual_window((64, 64)).expect("a GPU");
        let mut text = crate::text::Glyphs::for_os();
        let scene = scene_of(1, b(0.0, 64.0), Color::WHITE, Some(Color::WHITE));
        let overlay = scene_of(9, b(20.0, 10.0), Color::hex(0x0000ff), None);
        let _ = gpu.acquire();
        gpu.render(&scene, &Changed::all(), &mut text);
        let frame = gpu.drawn();
        assert!(frame.draws > 0, "the frame drew: {frame:?}");
        gpu.overlay_as_of(&overlay, 1, &mut text);
        let after = gpu.drawn();
        assert_eq!(
            (after.draws, after.pipeline_sets, after.bind_sets),
            (frame.draws, frame.pipeline_sets, frame.bind_sets),
            "the overlay's calls are its own"
        );
        gpu.end_frame();
    }

    /// The mirror stays level with the ops `push_op` builds: a merge widens
    /// the last draw's rectangle, and one painting anywhere stays anywhere.
    #[test]
    fn the_mirror_follows_push_op_merges() {
        let mut ops = Vec::new();
        let mut part = PartDraws::default();
        let quads = |a, b| Op::Quads {
            extra: Extra::None,
            instances: a..b,
        };
        for (op, rect) in [
            (quads(0, 2), r(0, 5)),
            (quads(2, 4), r(20, 25)),
            (Op::Read(0), r(0, 1)),
            (Op::Path(0..1), r(0, 5)),
            (Op::Path(1..2), None),
            (Op::Path(2..3), r(8, 9)),
        ] {
            let before = ops.len();
            super::super::push_op(&mut ops, op);
            part.mirror(&ops, before, rect);
        }
        assert_eq!(part.kinds, [Q, BAR, A]);
        assert_eq!(part.rects, [r(0, 25), r(0, 1), None]);
        assert_eq!(
            part.measure(),
            Counts {
                draws: 2,
                runs: 2,
                floor: 2,
                reached: 2
            }
        );
    }
}
