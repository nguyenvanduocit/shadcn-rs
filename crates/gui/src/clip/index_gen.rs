//! HIT-INDEX-GEN (D334; docs/research-2026-12-10-gpui-bounds-tree.md, T1
//! and finding 2): a seeded generator of raw hit tables and a referee for
//! [`super::HitIndex`].
//!
//! GPUI's `BoundsTree` got a brute-force oracle first (zed#67443), and it
//! found two float bugs (NaN comparisons, sub-pixel overlaps past 24 bits)
//! before any optimisation. The same rule here: the index may only pass over
//! boxes that cannot take the point, so for every point it finds exactly
//! what a walk of the table, topmost first, finds by `takes`, the one hit
//! rule. The referee is that walk: no tree, no pruning, no space placement.
//! Beside it, the trees' own invariants: each node's `top` is the greatest
//! entry under it, each node's bounds cover its children and its entries,
//! the spans of a level cover the level below once, and each box is in the
//! tree of its space or in its loose list, never both.
//!
//! Tables are raw (not laid out): rectangles with negative, zero, NaN,
//! infinite, `-0` and 1e7-scale coordinates; transforms with scale 0, flips,
//! turns and nested chains; clip chains; slop; every shape. Points fall in
//! and about the window, exactly on edges mapped out through the box's
//! transform, one ulp either side, and at edge values. A second frame moves
//! the spaces (the compositor's scroll: the same table, placed anew).

use super::{HitIndex, HitView, RNode, Rtree};
use crate::compositor::{Hit, Presented};
use crate::geometry::Bounds;
use crate::random::Rng;
use crate::scene::{Clip, ClipNode, GroupTransform, TransformNode};
use crate::shape::Shape;
use crate::style::{Corners, Edges};
use std::sync::Arc;

/// Seeds the acceptance asks for (zed's `test_random_iterations` runs
/// 1..=1000 as well).
const SEEDS: u64 = 1_000;
/// Points per seed in the frame first placed.
const POINTS: usize = 500;
/// Points per seed in the frame after the spaces moved.
const MOVED: usize = 100;

/// A frame of one box, as the compositor presents it: what a raw table is
/// put in (its target, its frame numbers and the fields hit testing does
/// not read).
fn base() -> Presented {
    use crate::element::{IntoElement, div};
    use crate::styled::Styled;
    let mut s = crate::app::Scenario::measuring(
        || div().width(40.0).height(40.0).on_click(|_| {}).into_element(),
        64,
        64,
        1.0,
    )
    .expect("a scenario");
    s.frame("one box").expect("a frame");
    (*s.presented()).clone()
}

fn f(n: u64) -> f32 {
    crate::convert::u32_to_f32(u32::try_from(n).unwrap_or(u32::MAX))
}

/// A value of 1e7 scale, either sign: where an f32 holds whole pixels only.
fn big(rng: &mut Rng) -> f32 {
    let v = 1.0e7 + f(rng.below(64)) + rng.unit();
    if rng.chance(0.5) { v } else { -v }
}

/// A coordinate: mostly in and about a 400 px window, else an edge value.
fn coord(rng: &mut Rng) -> f32 {
    match rng.below(100) {
        0..=54 => rng.unit() * 500.0 - 50.0,
        // The half-pixel grid: edges that coincide.
        55..=64 => f(rng.below(900)) * 0.5 - 25.0,
        65..=68 => 0.0,
        69..=72 => -0.0,
        73..=78 => big(rng),
        79..=81 => -(rng.unit() * 1.0e4),
        // Sub-pixel overlaps of a grid edge.
        82..=86 => f(rng.below(40)) * 10.0 + [3.0e-5, -3.0e-5, 1.0e-6, -1.0e-6][rng.index(4)],
        87..=89 => f32::NAN,
        90..=91 => f32::INFINITY,
        92..=93 => f32::NEG_INFINITY,
        _ => rng.unit() * 100.0,
    }
}

/// A width or height: mostly a control's, else zero, negative, sub-pixel,
/// huge or not finite.
fn size(rng: &mut Rng) -> f32 {
    match rng.below(100) {
        0..=69 => rng.unit() * 160.0,
        70..=77 => 0.0,
        78..=83 => -(rng.unit() * 40.0),
        84..=86 => f32::NAN,
        87..=88 => f32::INFINITY,
        89..=93 => [3.0e-5, 0.5, 1.0][rng.index(3)],
        _ => rng.unit() * 1.0e4,
    }
}

fn rect(rng: &mut Rng) -> Bounds {
    Bounds {
        x: coord(rng),
        y: coord(rng),
        width: size(rng),
        height: size(rng),
    }
}

fn corners(rng: &mut Rng) -> Corners {
    let mut r = || match rng.below(6) {
        0 | 1 => 0.0,
        2 => Corners::FULL,
        _ => rng.unit() * 30.0,
    };
    Corners {
        top_left: r(),
        top_right: r(),
        bottom_right: r(),
        bottom_left: r(),
    }
}

fn shape(rng: &mut Rng) -> Shape {
    match rng.below(10) {
        0..=4 => Shape::Rect,
        5 | 6 => Shape::Rounded(corners(rng)),
        7 => Shape::Stadium,
        _ => Shape::Superellipse {
            radii: corners(rng),
            k: [2.0, 0.5, 4.0][rng.index(3)],
        },
    }
}

fn slop(rng: &mut Rng) -> Edges<f32> {
    match rng.below(20) {
        0..=13 => Edges::all(0.0),
        14..=17 => {
            let mut e = || rng.unit() * 12.0 - 2.0;
            Edges {
                top: e(),
                right: e(),
                bottom: e(),
                left: e(),
            }
        }
        18 => Edges::all(8.0),
        _ => Edges {
            left: f32::NAN,
            ..Edges::all(4.0)
        },
    }
}

/// A transform's offset (resolved: the space's own, to the window).
fn offset(rng: &mut Rng) -> (f32, f32) {
    match rng.below(100) {
        0..=39 => (0.0, 0.0),
        40..=84 => (rng.unit() * 300.0 - 100.0, rng.unit() * 300.0 - 100.0),
        85..=91 => (big(rng), rng.unit() * 300.0 - 100.0),
        92..=95 => (coord(rng), coord(rng)),
        96 => (f32::MAX, 0.0),
        97 => (rng.unit() * 0.75, big(rng)),
        _ => ([f32::NAN, f32::INFINITY][rng.index(2)], 0.0),
    }
}

/// A scale and turn: none, scale 0 (on one axis or both), flips, tiny and
/// huge, a NaN scale, and turns square and not.
fn matrix(rng: &mut Rng) -> Option<GroupTransform> {
    if rng.chance(0.4) {
        return None;
    }
    let scale = match rng.below(12) {
        0 => (0.0, 0.0),
        1 => (0.0, 1.0),
        2 => (-1.0, 1.0),
        3 => (1.0, -1.0),
        4 => (-1.0, -1.0),
        5 => (1.0e-3, 1.0e-3),
        6 => (1.0e3, 1.0e3),
        7 => (f32::NAN, 1.0),
        8 => {
            let s = 0.25 + rng.unit() * 2.0;
            (s, s)
        }
        9 => (0.5, 2.0),
        10 => (1.0, 1.0),
        _ => (rng.unit() * 3.0, rng.unit() * 3.0),
    };
    let rotate = match rng.below(6) {
        0 => 0.0,
        1 => 90.0,
        2 => 180.0,
        3 => 45.0,
        4 => -15.0,
        _ => rng.unit() * 360.0,
    };
    Some(GroupTransform {
        origin: (rng.unit() * 200.0, rng.unit() * 200.0),
        scale,
        rotate,
    })
}

fn id(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

/// One raw hit table and the property trees it is hit through.
fn case(rng: &mut Rng, base: &Presented) -> Presented {
    let mut p = base.clone();
    let target = base.hits.first().expect("the box").target;
    p.scale = [1.0, 2.0, 1.5, 0.75, 3.0][rng.index(5)];
    p.viewport = [(0.0, 0.0), (800.0, 600.0), (400.0, 100.0)][rng.index(3)];
    p.stages = Vec::new().into();
    p.texts = Vec::new().into();
    let transforms = 1_usize.saturating_add(rng.index(12));
    p.properties.transforms = vec![TransformNode::default()];
    for t in 1..transforms {
        p.properties.transforms.push(TransformNode {
            parent: id(rng.index(t)),
            offset: offset(rng),
            scroll: (0.0, 0.0),
            matrix: matrix(rng),
        });
    }
    let clips = 1_usize.saturating_add(rng.index(6));
    p.properties.clips = vec![ClipNode::default()];
    for c in 1..clips {
        let b = if rng.chance(0.8) {
            Bounds {
                x: rng.unit() * 400.0 - 50.0,
                y: rng.unit() * 400.0 - 50.0,
                width: rng.unit() * 300.0,
                height: rng.unit() * 300.0,
            }
        } else {
            rect(rng)
        };
        p.properties.clips.push(ClipNode {
            clip: Clip {
                bounds: b,
                radius: if rng.chance(0.5) {
                    Corners::all(0.0)
                } else {
                    corners(rng)
                },
                curve: if rng.chance(0.3) { 2.0 } else { crate::shape::ROUND },
            },
            transform: id(rng.index(transforms)),
            parent: id(rng.index(c)),
        });
    }
    let n = match rng.below(20) {
        0 => 0,
        1 => 1,
        2..=17 => 2_usize.saturating_add(rng.index(60)),
        // Trees of two and three levels.
        _ => 200_usize.saturating_add(rng.index(200)),
    };
    let mut hits: Vec<Hit> = Vec::with_capacity(n);
    for _ in 0..n {
        let rect = match hits.last() {
            // Coincident with the box below, or a sub-pixel off it.
            Some(below) if rng.chance(0.1) => {
                let e = [0.0, 3.0e-5, -3.0e-5][rng.index(3)];
                below.rect.translated(e, e)
            }
            _ => rect(rng),
        };
        // Most boxes in a few spaces, so their trees have levels; the
        // spaces' paint orders interleave.
        let transform = if rng.chance(0.6) {
            rng.index(transforms.min(3))
        } else {
            rng.index(transforms)
        };
        hits.push(Hit {
            rect,
            shape: shape(rng),
            slop: slop(rng),
            transform: id(transform),
            clip: if rng.chance(0.6) { 0 } else { id(rng.index(clips)) },
            effect: 0,
            scroller: None,
            wheel: false,
            target,
            cursor: None,
            drawing: false,
            below_modal: false,
            window: crate::compositor::WindowPart::App,
        });
    }
    p.hits = hits.into();
    p
}

/// Where a box's local point `(x, y)` (its space, before its offset) lies on
/// the canvas, logical: its offset, then every scale and turn above it.
fn on_canvas(p: &Presented, h: &Hit, (x, y): (f32, f32)) -> (f32, f32) {
    let s = p.scale;
    let off = p.properties.transform(h.transform).offset;
    let q = [(x + off.0) * s, (y + off.1) * s];
    let q = super::compose(&p.properties, h.transform, 0).map_or(q, |m| super::apply(m, q));
    (q[0] / s, q[1] / s)
}

/// A value at, one ulp either side of, or a hair off `v`.
fn nudge(rng: &mut Rng, v: f32) -> f32 {
    match rng.below(8) {
        0 | 1 => v,
        2 => v.next_up(),
        3 => v.next_down(),
        4 => v + 1.0e-5,
        5 => v - 1.0e-5,
        6 => v + 3.0e-5,
        _ => v + (rng.unit() - 0.5) * 0.02,
    }
}

/// A point: about the window, on a box's edge or corner mapped out through
/// its transform, on the pixel grid, at 1e7 scale, or an edge value.
fn point(rng: &mut Rng, p: &Presented) -> (f32, f32) {
    let roll = rng.below(100);
    if (40..=74).contains(&roll)
        && let Some(h) = rng.pick(&p.hits)
    {
        let r = h.rect;
        let xs = [
            r.x,
            r.right(),
            r.x - h.slop.left,
            r.right() + h.slop.right,
            r.x + r.width * rng.unit(),
        ];
        let ys = [
            r.y,
            r.bottom(),
            r.y - h.slop.top,
            r.bottom() + h.slop.bottom,
            r.y + r.height * rng.unit(),
        ];
        let x = *rng.pick(&xs).unwrap_or(&0.0);
        let y = *rng.pick(&ys).unwrap_or(&0.0);
        let local = (nudge(rng, x), nudge(rng, y));
        let (cx, cy) = on_canvas(p, h, local);
        return (nudge(rng, cx), nudge(rng, cy));
    }
    match roll {
        0..=49 => (rng.unit() * 560.0 - 60.0, rng.unit() * 560.0 - 60.0),
        75..=84 => (f(rng.below(1000)) * 0.5 - 50.0, f(rng.below(1000)) * 0.5 - 50.0),
        85..=89 => (big(rng), big(rng)),
        90..=94 => (coord(rng), coord(rng)),
        _ => *rng
            .pick(&[
                (f32::NAN, 0.0),
                (0.0, f32::INFINITY),
                (-0.0, -0.0),
                (0.0, 0.0),
                (f32::MAX, f32::MIN),
            ])
            .unwrap_or(&(0.0, 0.0)),
    }
}

/// A view of `p` hit through `index` (the live path's own, or a broken one).
fn view(p: &Presented, index: Arc<HitIndex>) -> HitView<'_> {
    HitView {
        hits: &p.hits,
        texts: &p.texts,
        index,
        props: &p.properties,
        stages: &p.stages,
        scale: p.scale,
        walks: None,
        frame: super::FrameKey::of(p),
        viewport: p.viewport,
    }
}

/// The referee: the topmost box of the table that `accept` takes and that
/// takes the point by the one rule, found by a walk of the whole table from
/// the top. No tree, no space placement, no pruning.
fn walked(v: &HitView<'_>, at: (f32, f32), accept: &dyn Fn(&Hit) -> bool) -> Option<u32> {
    v.hits.iter().enumerate().rev().find_map(|(i, h)| {
        let i = u32::try_from(i).ok()?;
        (accept(h) && v.takes(i, h, at)).then_some(i)
    })
}

fn covers(outer: [f32; 4], inner: [f32; 4]) -> bool {
    outer[0] <= inner[0] && outer[1] <= inner[1] && outer[2] >= inner[2] && outer[3] >= inner[3]
}

fn finite(b: &[f32; 4]) -> bool {
    b.iter().all(|v| v.is_finite())
}

fn span(n: &RNode) -> std::ops::Range<usize> {
    let first = usize::try_from(n.first).unwrap_or(usize::MAX);
    first..first.saturating_add(usize::try_from(n.count).unwrap_or(0))
}

/// The entries under node `n` of level `l`, by descending the spans.
fn entries(t: &Rtree, levels: &[Vec<RNode>], l: usize, n: &RNode, out: &mut Vec<u32>) {
    if l == 0 {
        out.extend(t.items.get(span(n)).unwrap_or(&[]).iter().copied());
        return;
    }
    let below = levels.get(l.saturating_sub(1)).map_or(&[][..], Vec::as_slice);
    for c in below.get(span(n)).unwrap_or(&[]) {
        entries(t, levels, l.saturating_sub(1), c, out);
    }
}

/// The levels of `nodes` (tree `t`'s own, or a refit of them) apart, by
/// the ends `t` keeps, leaves first; none when the ends do not lie in
/// `nodes` in order, or leave nodes past the last.
fn levels_of(t: &Rtree, nodes: &[RNode]) -> Option<Vec<Vec<RNode>>> {
    let mut out = Vec::new();
    let mut start = 0_usize;
    for &e in &t.ends {
        let end = usize::try_from(e).ok()?;
        out.push(nodes.get(start..end)?.to_vec());
        start = end;
    }
    (start == nodes.len()).then_some(out)
}

/// The invariants of tree `t` through `nodes` (its own, or refit) over
/// entries `expect` whose bounds are `bounds`: the root alone at the top,
/// each level's spans cover the level below once, each node's `top` is the
/// greatest entry under it, its bounds cover its children and its entries,
/// and its leaves hold exactly `expect`.
fn tree(
    t: &Rtree,
    nodes: &[RNode],
    bounds: &dyn Fn(u32) -> Option<[f32; 4]>,
    expect: &[u32],
    what: &str,
    out: &mut Vec<String>,
) {
    if nodes.len() != t.nodes.len() {
        out.push(format!("{what}: {} nodes refit of {}", nodes.len(), t.nodes.len()));
        return;
    }
    let Some(levels) = levels_of(t, nodes) else {
        out.push(format!(
            "{what}: level ends {:?} do not cut {} nodes",
            t.ends,
            nodes.len()
        ));
        return;
    };
    let levels = levels.as_slice();
    let Some(roots) = levels.last() else {
        out.push(format!("{what}: no levels"));
        return;
    };
    if expect.is_empty() {
        if !roots.is_empty() || !t.items.is_empty() {
            out.push(format!("{what}: entries in a tree of none"));
        }
        return;
    }
    if roots.len() != 1 {
        out.push(format!("{what}: {} roots", roots.len()));
    }
    for (l, level) in levels.iter().enumerate() {
        let below = if l == 0 {
            t.items.len()
        } else {
            levels.get(l.saturating_sub(1)).map_or(0, Vec::len)
        };
        let mut seen = vec![0_u8; below];
        for n in level {
            for j in span(n) {
                match seen.get_mut(j) {
                    Some(c) => *c = c.saturating_add(1),
                    None => out.push(format!("{what}: level {l} spans past {below}")),
                }
            }
        }
        if let Some(j) = seen.iter().position(|&c| c != 1) {
            out.push(format!("{what}: level {l} covers {j} below {} times", seen[j]));
        }
        for n in level {
            let mut under = Vec::new();
            entries(t, levels, l, n, &mut under);
            let max = under.iter().copied().max();
            if max != Some(n.top) {
                out.push(format!(
                    "{what}: level {l} node top {} but the greatest under it is {max:?}",
                    n.top
                ));
            }
            for &e in &under {
                if !bounds(e).is_some_and(|b| covers(n.bounds, b)) {
                    out.push(format!(
                        "{what}: level {l} node {:?} does not cover entry {e}",
                        n.bounds
                    ));
                }
            }
            if l > 0 {
                let below = levels.get(l.saturating_sub(1)).map_or(&[][..], Vec::as_slice);
                for c in below.get(span(n)).unwrap_or(&[]) {
                    if !covers(n.bounds, c.bounds) {
                        out.push(format!(
                            "{what}: level {l} node {:?} does not cover {:?}",
                            n.bounds, c.bounds
                        ));
                    }
                }
            }
        }
    }
    let mut items = t.items.clone();
    items.sort_unstable();
    if items != expect {
        out.push(format!("{what}: holds {items:?}, not {expect:?}"));
    }
}

/// The index's invariants for `hits`, and for the frame placed last.
fn faults(index: &HitIndex, hits: &[Hit]) -> Vec<String> {
    let mut out = Vec::new();
    if index.bounds.len() != hits.len() {
        out.push(format!("{} bounds for {} boxes", index.bounds.len(), hits.len()));
    }
    // Each box's bounds hold its rectangle grown by its slop.
    for (i, (h, b)) in hits.iter().zip(&index.bounds).enumerate() {
        let r = h.rect;
        let grown = [
            r.x - h.slop.left.max(0.0),
            r.y - h.slop.top.max(0.0),
            r.right().max(r.x) + h.slop.right.max(0.0),
            r.bottom().max(r.y) + h.slop.bottom.max(0.0),
        ];
        if finite(b) && finite(&grown) && !covers(*b, grown) {
            out.push(format!("box {i}: bounds {b:?} do not hold {grown:?}"));
        }
    }
    let mut transforms: Vec<u32> = index.spaces.iter().map(|s| s.transform).collect();
    transforms.sort_unstable();
    let mut wanted: Vec<u32> = hits.iter().map(|h| h.transform).collect();
    wanted.sort_unstable();
    wanted.dedup();
    if transforms != wanted {
        out.push(format!("spaces {transforms:?}, boxes in {wanted:?}"));
    }
    let bounds_of = |i: u32| index.bounds_of(i);
    for (k, sp) in index.spaces.iter().enumerate() {
        let members: Vec<u32> = (0_u32..)
            .zip(hits)
            .filter(|(_, h)| h.transform == sp.transform)
            .map(|(i, _)| i)
            .collect();
        let (boxed, loose): (Vec<u32>, Vec<u32>) = members
            .iter()
            .partition(|&&i| index.bounds_of(i).is_some_and(|b| finite(&b)));
        let mut have = sp.loose.clone();
        have.sort_unstable();
        if have != loose {
            out.push(format!("space {k}: loose {have:?}, not {loose:?}"));
        }
        if members.iter().copied().max() != Some(sp.top) {
            out.push(format!("space {k}: top {}, members {members:?}", sp.top));
        }
        match sp.extent {
            None if !boxed.is_empty() => out.push(format!("space {k}: no extent over {boxed:?}")),
            Some(e) => {
                for &i in &boxed {
                    if !bounds_of(i).is_some_and(|b| covers(e, b)) {
                        out.push(format!("space {k}: extent {e:?} does not cover box {i}"));
                    }
                }
            }
            None => {}
        }
        tree(
            &sp.boxes,
            &sp.boxes.nodes,
            &bounds_of,
            &boxed,
            &format!("space {k}"),
            &mut out,
        );
    }
    let placed = index.placed.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(frame) = placed.frames.front() {
        if frame.bounds.len() != index.spaces.len() {
            out.push(format!(
                "{} placed of {} spaces",
                frame.bounds.len(),
                index.spaces.len()
            ));
        }
        let on: Vec<u32> = (0_u32..)
            .zip(&frame.bounds)
            .filter(|(_, b)| finite(b))
            .map(|(k, _)| k)
            .collect();
        tree(
            &frame.shape.tree,
            &frame.levels,
            &|k| frame.bounds_of(k),
            &on,
            "the space tree",
            &mut out,
        );
        for (k, sp) in (0_u32..).zip(&index.spaces) {
            let off = frame.bounds_of(k).is_none_or(|b| !finite(&b));
            if (!sp.loose.is_empty() || (sp.extent.is_some() && off)) && !frame.always.contains(&k) {
                out.push(format!("space {k}: off the space tree and not mapped for every point"));
            }
            // Issue 936: a space mapped for every point and also in the
            // space tree is listed twice for a point its bounds hold.
            if !off && frame.always.contains(&k) {
                out.push(format!("space {k}: mapped for every point and in the space tree"));
            }
        }
    }
    out
}

/// `index` with each node's `top` its first entry, not its greatest: the
/// deliberately broken variant the referee must catch.
fn first_as_top(mut index: HitIndex) -> HitIndex {
    for sp in &mut index.spaces {
        let Rtree { items, nodes, ends } = &mut Arc::make_mut(sp).boxes;
        // Each level after the one below it, which spans `below..start`.
        let (mut below, mut start) = (0_usize, 0_usize);
        for &end in ends.iter() {
            let end = usize::try_from(end).unwrap_or(usize::MAX);
            let (done, rest) = nodes.split_at_mut(start);
            let level = rest.get_mut(..end.saturating_sub(start)).unwrap_or(&mut []);
            for n in level {
                let first = usize::try_from(n.first).unwrap_or(usize::MAX);
                n.top = if start == 0 {
                    items.get(first).copied()
                } else {
                    done.get(below.saturating_add(first)).map(|c| c.top)
                }
                .unwrap_or(0);
            }
            (below, start) = (start, end);
        }
    }
    index
}

/// What a run of the generator saw.
#[derive(Default)]
struct Outcome {
    /// Points judged, how many of them hit a box, and at how many
    /// `spaces_at` listed a space.
    compared: usize,
    hit: usize,
    spaced: usize,
    /// Points where the index judged (the broken one, in a broken run) and
    /// the walk disagreed, where the live index agreed with the walk; points
    /// that panicked; and invariants broken; each named by its seed.
    mismatches: Vec<String>,
    panics: Vec<String>,
    faults: Vec<String>,
}

/// The spaces `v`'s index lists at `at`, as a hit asks for them (issue
/// 936: each at most once, or its boxes are weighed twice).
fn listed(v: &HitView<'_>, at: (f32, f32)) -> Vec<u32> {
    let s = if v.scale > 0.0 { v.scale } else { 1.0 };
    let mut spaces = Vec::new();
    v.index.spaces_at(v.frame, v.props, s, v.viewport, at, &mut spaces);
    spaces
}

/// The table of `seed`, judged at [`POINTS`] points, then at [`MOVED`]
/// after the compositor moved its spaces; through the live index, or one
/// whose tops are each node's first entry (`broken`).
fn judge(base: &Presented, seed: u64, broken: bool, out: &mut Outcome) {
    let mut rng = Rng::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x4849_5447);
    let p = case(&mut rng, base);
    // Some cases pass over boxes by what `accept` takes (a modal floor).
    let filter = rng.below(3);
    let accept = move |h: &Hit| filter == 0 || !h.rect.x.to_bits().is_multiple_of(3);
    let live = Arc::new(HitIndex::made(&p.hits));
    let index = if broken {
        Arc::new(first_as_top(HitIndex::build(&p.hits)))
    } else {
        Arc::clone(&live)
    };
    let mut moved = p.clone();
    moved.frame = moved.frame.saturating_add(1);
    for t in moved.properties.transforms.iter_mut().skip(1) {
        if rng.chance(0.5) {
            t.offset.1 += [37.0, -12.5, 0.25, 1.0e6][rng.index(4)];
        }
    }
    for (frame, p, points) in [(0, &p, POINTS), (1, &moved, MOVED)] {
        let v = view(p, Arc::clone(&index));
        let lv = view(p, Arc::clone(&live));
        for _ in 0..points {
            let at = point(&mut rng, p);
            // A panic is a finding of its own, named by its seed.
            let judged = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let want = walked(&v, at, &accept);
                let found = v.hit_place(at, accept).map(|(i, _)| i);
                // In a broken run, only what the break alone changed.
                let live_agrees = !broken || lv.hit_place(at, accept).map(|(i, _)| i) == want;
                (want, found, live_agrees, listed(&v, at))
            }));
            let Ok((want, found, live_agrees, spaces)) = judged else {
                out.panics.push(format!(
                    "seed {seed} frame {frame} at ({:e}, {:e}) bits ({:#x}, {:#x}): panicked",
                    at.0,
                    at.1,
                    at.0.to_bits(),
                    at.1.to_bits()
                ));
                continue;
            };
            out.compared = out.compared.saturating_add(1);
            out.hit = out.hit.saturating_add(usize::from(want.is_some()));
            out.spaced = out.spaced.saturating_add(usize::from(!spaces.is_empty()));
            let mut once = spaces.clone();
            once.sort_unstable();
            once.dedup();
            if once.len() != spaces.len() {
                out.faults.push(format!(
                    "seed {seed} frame {frame} at ({:e}, {:e}): spaces_at lists a space twice: {spaces:?}",
                    at.0, at.1
                ));
            }
            if found != want && live_agrees {
                let named = |i: Option<u32>| {
                    let h = p.hits.get(usize::try_from(i?).ok()?)?;
                    Some((h.rect, p.properties.transform(h.transform).offset))
                };
                out.mismatches.push(format!(
                    "seed {seed} frame {frame} at ({:e}, {:e}) bits ({:#x}, {:#x}): index {found:?} {:?}, walk {want:?} {:?}",
                    at.0,
                    at.1,
                    at.0.to_bits(),
                    at.1.to_bits(),
                    named(found),
                    named(want)
                ));
            }
        }
        out.faults.extend(
            faults(&index, &p.hits)
                .into_iter()
                .map(|f| format!("seed {seed} frame {frame}: {f}")),
        );
    }
}

fn run(seeds: std::ops::Range<u64>, broken: bool) -> Outcome {
    let base = base();
    let mut out = Outcome::default();
    for seed in seeds {
        judge(&base, seed, broken, &mut out);
    }
    out
}

fn shown(lines: &[String]) -> String {
    let mut s = lines.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    if lines.len() > 12 {
        s.push_str(&format!("\n... {} in all", lines.len()));
    }
    s
}

/// 1,000 seeded raw tables, each hit at 500 points and at 100 more after
/// its spaces moved: the index finds what a walk of the table finds, and
/// its trees keep their invariants.
#[test]
fn a_hit_index_of_generated_tables_finds_what_a_walk_of_the_table_finds() {
    let out = run(0..SEEDS, false);
    println!(
        "HIT-INDEX-GEN live: {} points, {} hit a box, {} listed a space",
        out.compared, out.hit, out.spaced
    );
    assert!(out.panics.is_empty(), "{}", shown(&out.panics));
    assert!(out.mismatches.is_empty(), "{}", shown(&out.mismatches));
    assert!(out.faults.is_empty(), "{}", shown(&out.faults));
    let points = usize::try_from(SEEDS)
        .unwrap_or(usize::MAX)
        .saturating_mul(POINTS.saturating_add(MOVED));
    assert_eq!(out.compared, points);
    assert!(
        out.hit > points / 10,
        "{} of {} points hit a box",
        out.hit,
        out.compared
    );
    assert!(
        out.spaced > points / 10,
        "{} of {} points listed a space",
        out.spaced,
        out.compared
    );
}

/// One box in a space of its own (transform 1: `offset`, then `matrix`)
/// under clip `clip` (none when `None`), in a frame at scale 1.
fn one(
    base: &Presented,
    rect: Bounds,
    offset: (f32, f32),
    matrix: Option<GroupTransform>,
    clip: Option<Bounds>,
) -> Presented {
    let mut p = base.clone();
    let mut h = *p.hits.first().expect("the box");
    p.scale = 1.0;
    p.stages = Vec::new().into();
    p.texts = Vec::new().into();
    p.properties.transforms = vec![
        TransformNode::default(),
        TransformNode {
            parent: 0,
            offset,
            scroll: (0.0, 0.0),
            matrix,
        },
    ];
    p.properties.clips = vec![ClipNode::default()];
    if let Some(bounds) = clip {
        p.properties.clips.push(ClipNode {
            clip: Clip {
                bounds,
                ..Clip::default()
            },
            transform: 0,
            parent: 0,
        });
    }
    h.rect = rect;
    h.shape = Shape::Rect;
    h.slop = Edges::all(0.0);
    h.transform = 1;
    h.clip = u32::from(clip.is_some());
    h.effect = 0;
    p.hits = vec![h].into();
    p
}

/// Generator seed 28 and 464 more (HIT-INDEX-GEN): a clip whose left
/// edge is not finite (NaN, or -inf, whose snapped width is NaN) passes
/// `coverage`'s empty-box guard, and its area rule clamps between NaN
/// bounds: `f32::clamp` panics in a hit.
#[test]
fn a_hit_through_a_clip_whose_edge_is_not_finite_does_not_panic() {
    let base = base();
    let r = Bounds {
        x: 0.0,
        y: 0.0,
        width: 40.0,
        height: 40.0,
    };
    for x in [f32::NAN, f32::NEG_INFINITY] {
        let clip = Bounds { x, ..r };
        let p = one(&base, r, (0.0, 0.0), None, Some(clip));
        let hit = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            super::hit_in(&p, (5.0, 5.0), |_| true).is_some()
        }));
        // A clip whose edge is not a number, or whose right edge lies at
        // -inf, keeps nothing: the box under it takes nothing.
        assert_eq!(hit.ok(), Some(false), "a hit through a clip at x = {x}");
    }
}

/// Generator seeds 494, 687 and 821 (HIT-INDEX-GEN): a box 0.296 px into a
/// space offset 300,000 px and zoomed out a hundred times. The rule adds
/// the offset to the box (`takes`: the edge rounds to 300,000.28125, a
/// hundredth of a pixel and more inside it), the index takes it from the
/// point (`q = p - off`, exact) and tests the box less [`super::SLACK`]:
/// past 2^17 px the two roundings differ by more than the slack, and the
/// index passes over a box the rule takes there.
#[test]
fn a_box_far_into_a_zoomed_out_space_is_found_where_the_rule_takes_it() {
    let base = base();
    let rect = Bounds {
        x: 0.296,
        y: 0.0,
        width: 40.0,
        height: 40.0,
    };
    let zoom = GroupTransform {
        origin: (0.0, 0.0),
        scale: (0.01, 0.01),
        rotate: 0.0,
    };
    for matrix in [Some(zoom), None] {
        let p = one(&base, rect, (300_000.0, 0.0), matrix, None);
        let h = *p.hits.first().expect("the box");
        // The box's left edge as the rule places it, on the canvas.
        let edge = rect.x + 300_000.0;
        let at = on_canvas(&p, &h, (edge - 300_000.0, 10.0));
        let v = view(&p, Arc::new(HitIndex::made(&p.hits)));
        let want = walked(&v, at, &|_| true);
        assert_eq!(want, Some(0), "{matrix:?}: the rule takes the box at {at:?}");
        assert_eq!(v.hit_place(at, |_| true).map(|(i, _)| i), want, "{matrix:?}: at {at:?}");
    }
}

/// The broken variant: each node's `top` its first entry. The referee
/// finds points where the broken index misses the topmost box and the live
/// one does not (counted alone: no panic and no point the live index also
/// misses stands in for it), and the invariants name the nodes.
#[test]
fn the_referee_catches_a_tree_whose_top_is_its_first_entry() {
    let out = run(0..200, true);
    println!(
        "HIT-INDEX-GEN broken: {} of {} points missed by the break alone",
        out.mismatches.len(),
        out.compared
    );
    assert!(
        out.mismatches.len() >= 10,
        "the walk saw {} differences the break alone made over {} points",
        out.mismatches.len(),
        out.compared
    );
    assert!(
        out.faults.iter().any(|f| f.contains("node top")),
        "the invariants did not see it: {}",
        shown(&out.faults)
    );
}

// ── Edits: an index made from the one before (HIT-TABLE-INCREMENTAL) ─────

/// Seeds of edit sequences, edits per sequence, and points judged after
/// each edit.
const EDIT_SEEDS: u64 = 300;
const EDITS: usize = 12;
const EDIT_POINTS: usize = 40;

/// What one edit of a table did: its kind, the places whose boxes changed
/// when it kept the table's length and every box's space (what a patch of
/// the tables knows and passes on, [`HitIndex::rebuilt`]), and whether the
/// table itself changed (a transform-only edit keeps it, and its index).
struct Edit {
    kind: &'static str,
    changed: Option<Vec<u32>>,
    table: bool,
}

/// A box like those of [`case`], in space `transform`.
fn fresh_box(rng: &mut Rng, target: crate::compositor::HitTarget, transform: u32, clips: usize) -> Hit {
    Hit {
        rect: rect(rng),
        shape: shape(rng),
        slop: slop(rng),
        transform,
        clip: if rng.chance(0.6) { 0 } else { id(rng.index(clips)) },
        effect: 0,
        scroller: None,
        wheel: false,
        target,
        cursor: None,
        drawing: false,
        below_modal: false,
        window: crate::compositor::WindowPart::App,
    }
}

/// Places `0..n` picked at random, one to `most` of them, ascending, once
/// each.
fn places(rng: &mut Rng, n: usize, most: usize) -> Vec<usize> {
    if n == 0 {
        return Vec::new();
    }
    let k = 1_usize.saturating_add(rng.index(most));
    let mut out: Vec<usize> = (0..k).map(|_| rng.index(n)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// One seeded edit of `p`'s table or property trees: boxes moved or resized
/// (their places known, or not), boxes added or removed, one box moved into
/// another space, the transforms alone changed (the compositor's scroll and
/// motion), or a window of rows shifted (the first rows of a space leave, as
/// many come after its last).
fn edit(rng: &mut Rng, p: &mut Presented, target: crate::compositor::HitTarget) -> Edit {
    let mut hits = p.hits.to_vec();
    let n = hits.len();
    let transforms = p.properties.transforms.len();
    let clips = p.properties.clips.len();
    let done = |p: &mut Presented, hits: Vec<Hit>, kind, changed| {
        p.hits = hits.into();
        Edit {
            kind,
            changed,
            table: true,
        }
    };
    match rng.below(9) {
        // Only what the index does not read (a shape, the wheel, a clip),
        // where a patch knows: every space kept, none packed (review r1
        // C1: rounding one row repacked its space).
        8 => {
            let at = places(rng, n, 6);
            for &i in &at {
                if let Some(h) = hits.get_mut(i) {
                    match rng.below(3) {
                        0 => h.shape = shape(rng),
                        1 => h.wheel = !h.wheel,
                        _ => h.clip = if rng.chance(0.5) { 0 } else { id(rng.index(clips)) },
                    }
                }
            }
            let changed = at.iter().map(|&i| id(i)).collect();
            done(p, hits, "fields", Some(changed))
        }
        // Moved, or resized, where a patch knows.
        kind @ 0..=2 => {
            let at = places(rng, n, 6);
            for &i in &at {
                if let Some(h) = hits.get_mut(i) {
                    h.rect = match kind {
                        0 => h.rect.translated(rng.unit() * 40.0 - 20.0, rng.unit() * 40.0 - 20.0),
                        1 => Bounds {
                            width: size(rng),
                            height: size(rng),
                            ..h.rect
                        },
                        _ => rect(rng),
                    };
                }
            }
            let changed = at.iter().map(|&i| id(i)).collect();
            let kind = ["move", "resize", "replace"][usize::try_from(kind).unwrap_or(0)];
            done(p, hits, kind, Some(changed))
        }
        // Moved where no patch says (a walk made the table).
        3 => {
            for i in places(rng, n, 6) {
                if let Some(h) = hits.get_mut(i) {
                    h.rect = h.rect.translated(3.0, -2.0);
                }
            }
            done(p, hits, "move unsaid", None)
        }
        4 => {
            for _ in 0..1_usize.saturating_add(rng.index(4)) {
                let t = id(rng.index(transforms));
                let at = rng.index(hits.len().saturating_add(1));
                hits.insert(at, fresh_box(rng, target, t, clips));
            }
            done(p, hits, "add", None)
        }
        5 => {
            for i in places(rng, n, 4).into_iter().rev() {
                hits.remove(i);
            }
            done(p, hits, "remove", None)
        }
        6 => {
            // Another space for one box, said: a patch that names it must
            // not keep its old space's tree.
            let at = places(rng, n, 1);
            for &i in &at {
                if let Some(h) = hits.get_mut(i) {
                    h.transform = id(rng.index(transforms));
                }
            }
            let changed = at.iter().map(|&i| id(i)).collect();
            done(p, hits, "space", Some(changed))
        }
        _ if rng.chance(0.5) => {
            // A window shift: the first rows of a space leave, as many
            // come after the table's last box.
            let t = hits.first().map_or(0, |h| h.transform);
            let leave = 1_usize.saturating_add(rng.index(5));
            let mut left = 0;
            hits.retain(|h| {
                let goes = h.transform == t && left < leave;
                left = left.saturating_add(usize::from(goes));
                !goes
            });
            for _ in 0..left {
                let mut h = fresh_box(rng, target, t, clips);
                if let Some(last) = hits.last() {
                    h.rect.y = last.rect.bottom();
                }
                hits.push(h);
            }
            done(p, hits, "window", None)
        }
        _ => {
            // The compositor's scroll and motion: the table kept.
            p.frame = p.frame.saturating_add(1);
            for t in p.properties.transforms.iter_mut().skip(1) {
                if rng.chance(0.5) {
                    t.offset.1 += [37.0, -12.5, 0.25][rng.index(3)];
                }
            }
            Edit {
                kind: "transforms",
                changed: None,
                table: false,
            }
        }
    }
}

/// The distinct spaces of the boxes at `changed` in `hits`.
fn spaces_of(hits: &[Hit], changed: &[u32]) -> usize {
    let mut t: Vec<u32> = changed
        .iter()
        .filter_map(|&i| hits.get(usize::try_from(i).ok()?).map(|h| h.transform))
        .collect();
    t.sort_unstable();
    t.dedup();
    t.len()
}

/// What a run of edit sequences saw.
#[derive(Default)]
struct Edited {
    steps: usize,
    patched: usize,
    /// Patches that changed only what the index does not read.
    fields: usize,
    compared: usize,
    /// Indexes made from the one before that differ from one made fresh,
    /// points where one finds what the walk does not, invariants broken,
    /// and patches that packed more spaces than their boxes are in.
    unequal: Vec<String>,
    mismatches: Vec<String>,
    faults: Vec<String>,
    costly: Vec<String>,
}

/// Seed `seed`'s table through [`EDITS`] edits. After each, the index is
/// made from the one before ([`HitIndex::rebuilt`], with the places a patch
/// knows), and judged by a referee that shares none of it: an index made
/// fresh from the table ([`HitIndex::build`]), compared whole, and a walk of
/// the table by the one rule at [`EDIT_POINTS`] points. `broken` forgets the
/// last place a patch names: its space may keep a stale tree.
fn judge_edits(base: &Presented, seed: u64, broken: bool, out: &mut Edited) {
    let mut rng = Rng::new(seed.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ 0x4544_4954);
    let target = base.hits.first().expect("the box").target;
    let mut p = case(&mut rng, base);
    let mut index = Arc::new(HitIndex::made(&p.hits));
    for step in 0..EDITS {
        // Placed first, so the space tree packed last is there to keep.
        let v = view(&p, Arc::clone(&index));
        let _ = v.hit_place(point(&mut rng, &p), |_| true);
        drop(v);
        let Edit { kind, changed, table } = edit(&mut rng, &mut p, target);
        out.steps = out.steps.saturating_add(1);
        if table {
            let said = changed.map(|mut c| {
                if broken {
                    c.pop();
                }
                c
            });
            let before = super::spaces_built();
            index = Arc::new(index.rebuilt(&p.hits, said.as_deref()));
            let packed = super::spaces_built().saturating_sub(before);
            if let Some(c) = said.as_deref().filter(|_| kind != "space") {
                out.patched = out.patched.saturating_add(1);
                // No bounds changed: no space packed.
                let most = if kind == "fields" {
                    out.fields = out.fields.saturating_add(1);
                    0
                } else {
                    u64::try_from(spaces_of(&p.hits, c)).unwrap_or(u64::MAX)
                };
                if packed > most {
                    out.costly.push(format!(
                        "seed {seed} step {step} ({kind}): {packed} spaces packed for {} boxes in {most}",
                        c.len()
                    ));
                }
            }
            if !index.indexes(&p.hits) {
                out.unequal
                    .push(format!("seed {seed} step {step} ({kind}): not this table's index"));
            }
            let fresh = HitIndex::build(&p.hits);
            if *index != fresh {
                out.unequal.push(format!(
                    "seed {seed} step {step} ({kind}): made from the one before, unlike one made fresh"
                ));
            }
        }
        let v = view(&p, Arc::clone(&index));
        for _ in 0..EDIT_POINTS {
            let at = point(&mut rng, &p);
            let want = walked(&v, at, &|_| true);
            let found = v.hit_place(at, |_| true).map(|(i, _)| i);
            out.compared = out.compared.saturating_add(1);
            if found != want {
                out.mismatches.push(format!(
                    "seed {seed} step {step} ({kind}) at ({:e}, {:e}): index {found:?}, walk {want:?}",
                    at.0, at.1
                ));
            }
        }
        out.faults.extend(
            faults(&index, &p.hits)
                .into_iter()
                .map(|f| format!("seed {seed} step {step} ({kind}): {f}")),
        );
    }
}

fn run_edits(seeds: std::ops::Range<u64>, broken: bool) -> Edited {
    let base = base();
    let mut out = Edited::default();
    for seed in seeds {
        judge_edits(&base, seed, broken, &mut out);
    }
    out
}

/// 300 seeded tables through 12 edits each (moves, resizes, boxes added
/// and removed, a box into another space, the transforms alone, a window
/// of rows shifted): each index made from the one before equals one made
/// fresh, finds what a walk of the table finds, keeps the trees'
/// invariants, and a patch packs no more spaces than the boxes it names
/// are in, and none when it changed only what the index does not read.
#[test]
fn an_index_made_from_the_one_before_equals_one_made_fresh_through_edits() {
    let out = run_edits(0..EDIT_SEEDS, false);
    println!(
        "HIT-INDEX-GEN edits: {} steps, {} patched ({} fields only), {} points",
        out.steps, out.patched, out.fields, out.compared
    );
    assert!(out.fields > 0, "no edit changed only what the index does not read");
    assert!(out.unequal.is_empty(), "{}", shown(&out.unequal));
    assert!(out.mismatches.is_empty(), "{}", shown(&out.mismatches));
    assert!(out.faults.is_empty(), "{}", shown(&out.faults));
    assert!(out.costly.is_empty(), "{}", shown(&out.costly));
    assert!(
        out.patched > out.steps / 5,
        "{} of {} steps patched",
        out.patched,
        out.steps
    );
}

/// The broken variant: a patch that forgets one box it moved leaves that
/// box's space with a stale tree. The referee sees it.
#[test]
fn the_referee_catches_an_index_whose_moved_space_was_not_packed_again() {
    let out = run_edits(0..100, true);
    println!(
        "HIT-INDEX-GEN edits broken: {} unequal, {} mismatched points",
        out.unequal.len(),
        out.mismatches.len()
    );
    assert!(
        out.unequal.len() >= 10,
        "a fresh index saw {} stale ones",
        out.unequal.len()
    );
}

// ── Growth: rows appended to and inserted into one big space (APPEND-ALLOC)

/// Seeds of growth sequences, edits per sequence, and points judged after
/// each besides the centre of every box the edit put in.
const GROWN_SEEDS: u64 = 60;
const GROWTHS: usize = 8;
const GROWN_POINTS: usize = 24;

/// A row of a list at `y`, `height` tall, in space `transform`; one in ten
/// a box of any rectangle ([`rect`]).
fn row(rng: &mut Rng, target: crate::compositor::HitTarget, transform: u32, clips: usize, y: f32, height: f32) -> Hit {
    let mut h = fresh_box(rng, target, transform, clips);
    if rng.chance(0.9) {
        h.rect = Bounds {
            x: [0.0, 8.0, -0.0][rng.index(3)],
            y,
            width: 100.0 + rng.unit() * 60.0,
            height,
        };
    }
    h
}

/// A table of one big space (200 to 3,050 rows of one height, the
/// height of a control, a hair, or none to speak of), a few boxes of the
/// case's other spaces among them, in a case's property trees; and the
/// big space and its rows' height.
fn rows_case(rng: &mut Rng, base: &Presented) -> (Presented, u32, f32) {
    let mut p = case(rng, base);
    let target = base.hits.first().expect("the box").target;
    let transforms = p.properties.transforms.len();
    let clips = p.properties.clips.len();
    let big = id(rng.index(transforms.min(3)));
    let height = [10.0, 24.0, 0.5, 3.0e-5][rng.index(4)];
    let n = [200_usize, 700, 1_500, 3_000][rng.index(4)].saturating_add(rng.index(50));
    let hits: Vec<Hit> = (0..n)
        .map(|i| {
            if rng.chance(0.03) {
                let t = id(rng.index(transforms));
                fresh_box(rng, target, t, clips)
            } else {
                row(
                    rng,
                    target,
                    big,
                    clips,
                    f(u64::try_from(i).unwrap_or(0)) * height,
                    height,
                )
            }
        })
        .collect();
    p.hits = hits.into();
    (p, big, height)
}

/// One growth of `p`'s table: rows appended after the big space's last
/// (`append`), inserted among its rows (`insert`), put before them all
/// (`prepend`), removed (`remove`), or a box appended in another space
/// (`elsewhere`). The places of the boxes it put in, in the table after it.
fn grow(
    rng: &mut Rng,
    p: &mut Presented,
    big: u32,
    height: f32,
    target: crate::compositor::HitTarget,
) -> (&'static str, Vec<usize>) {
    let mut hits = p.hits.to_vec();
    let transforms = p.properties.transforms.len();
    let clips = p.properties.clips.len();
    let k = 1_usize.saturating_add(rng.index(8));
    let bottom = |hits: &[Hit]| {
        hits.iter()
            .filter(|h| h.transform == big)
            .map(|h| h.rect.bottom())
            .filter(|v| v.is_finite())
            .fold(0.0_f32, f32::max)
    };
    let (kind, put) = match rng.below(5) {
        0 => {
            let mut put = Vec::new();
            for _ in 0..k {
                let y = bottom(&hits);
                put.push(hits.len());
                hits.push(row(rng, target, big, clips, y, height));
            }
            ("append", put)
        }
        1 => {
            let mut put: Vec<usize> = Vec::new();
            for _ in 0..k {
                let at = rng.index(hits.len().saturating_add(1));
                let y = hits.get(at).map_or_else(|| bottom(&hits), |h| h.rect.y);
                hits.insert(at, row(rng, target, big, clips, y, height));
                for q in &mut put {
                    if *q >= at {
                        *q = q.saturating_add(1);
                    }
                }
                put.push(at);
            }
            ("insert", put)
        }
        2 => {
            let rows: Vec<Hit> = (1..=k)
                .map(|i| {
                    row(
                        rng,
                        target,
                        big,
                        clips,
                        -f(u64::try_from(i).unwrap_or(0)) * height,
                        height,
                    )
                })
                .collect();
            hits.splice(0..0, rows);
            ("prepend", (0..k).collect())
        }
        3 => {
            for _ in 0..k {
                if !hits.is_empty() {
                    hits.remove(rng.index(hits.len()));
                }
            }
            ("remove", Vec::new())
        }
        _ => {
            let others: Vec<u32> = (0..transforms).map(id).filter(|&t| t != big).collect();
            let t = rng.pick(&others).copied().unwrap_or(big);
            hits.push(fresh_box(rng, target, t, clips));
            ("elsewhere", vec![hits.len().saturating_sub(1)])
        }
    };
    p.hits = hits.into();
    (kind, put)
}

/// `index` with box `i` left out of its space's tree (its place in the
/// table and its bounds kept): the deliberately broken variant, an insert
/// that forgot to place the entry it was given.
fn forgotten(mut index: HitIndex, i: u32) -> HitIndex {
    let Some(k) = usize::try_from(i).ok().and_then(|i| index.space_of.get(i)).copied() else {
        return index;
    };
    let Some(sp) = usize::try_from(k).ok().and_then(|k| index.spaces.get(k)) else {
        return index;
    };
    let leaves: Vec<(u32, [f32; 4], u32)> = sp
        .boxes
        .items
        .iter()
        .filter(|&&e| e != i)
        .filter_map(|&e| index.bounds_of(e).map(|b| (e, b, e)))
        .collect();
    if let Some(sp) = usize::try_from(k).ok().and_then(|k| index.spaces.get_mut(k)) {
        Arc::make_mut(sp).boxes = Rtree::pack(leaves);
    }
    index
}

/// What a run of growth sequences saw.
#[derive(Default)]
struct Grown {
    steps: usize,
    /// Boxes put into the big space, and the most rows it held.
    put: usize,
    most: usize,
    compared: usize,
    unequal: Vec<String>,
    mismatches: Vec<String>,
    faults: Vec<String>,
    /// Growths at the table's end that packed a space they left alone.
    costly: Vec<String>,
}

/// Seed `seed`'s big space through [`GROWTHS`] growths. After each, the
/// index is made from the one before ([`HitIndex::rebuilt`]: the table's
/// length changed, so no place is known) and judged as the edits are
/// ([`judge_edits`]): against an index made fresh, a walk of the table at
/// [`GROWN_POINTS`] points and at the centre of each box put in, and the
/// trees' invariants. `broken` leaves the last box put into the big space
/// out of its tree.
fn judge_growth(base: &Presented, seed: u64, broken: bool, out: &mut Grown) {
    let mut rng = Rng::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x4752_4f57);
    let target = base.hits.first().expect("the box").target;
    let (mut p, big, height) = rows_case(&mut rng, base);
    let mut index = Arc::new(HitIndex::made(&p.hits));
    for step in 0..GROWTHS {
        let v = view(&p, Arc::clone(&index));
        let _ = v.hit_place(point(&mut rng, &p), |_| true);
        drop(v);
        let (kind, put) = grow(&mut rng, &mut p, big, height, target);
        out.steps = out.steps.saturating_add(1);
        let before = super::spaces_built();
        let mut next = index.rebuilt(&p.hits, None);
        let packed = super::spaces_built().saturating_sub(before);
        // At the table's end, only the space a box came into is packed.
        if matches!(kind, "append" | "elsewhere") && packed > 1 {
            out.costly
                .push(format!("seed {seed} step {step} ({kind}): {packed} spaces packed"));
        }
        let into_big: Vec<usize> = put
            .iter()
            .copied()
            .filter(|&i| p.hits.get(i).is_some_and(|h| h.transform == big))
            .collect();
        out.put = out.put.saturating_add(into_big.len());
        out.most = out.most.max(p.hits.iter().filter(|h| h.transform == big).count());
        if broken && let Some(&last) = into_big.last() {
            next = forgotten(next, id(last));
        }
        index = Arc::new(next);
        if *index != HitIndex::build(&p.hits) {
            out.unequal.push(format!(
                "seed {seed} step {step} ({kind}): made from the one before, unlike one made fresh"
            ));
        }
        let v = view(&p, Arc::clone(&index));
        let centres = put.iter().filter_map(|&i| p.hits.get(i)).map(|h| {
            let r = h.rect;
            on_canvas(&p, h, (r.x + r.width * 0.5, r.y + r.height * 0.5))
        });
        let points: Vec<(f32, f32)> = centres.chain((0..GROWN_POINTS).map(|_| point(&mut rng, &p))).collect();
        for at in points {
            let want = walked(&v, at, &|_| true);
            let found = v.hit_place(at, |_| true).map(|(i, _)| i);
            out.compared = out.compared.saturating_add(1);
            if found != want {
                out.mismatches.push(format!(
                    "seed {seed} step {step} ({kind}) at ({:e}, {:e}): index {found:?}, walk {want:?}",
                    at.0, at.1
                ));
            }
        }
        drop(v);
        out.faults.extend(
            faults(&index, &p.hits)
                .into_iter()
                .map(|f| format!("seed {seed} step {step} ({kind}): {f}")),
        );
    }
}

fn run_growth(seeds: std::ops::Range<u64>, broken: bool) -> Grown {
    let base = base();
    let mut out = Grown::default();
    for seed in seeds {
        judge_growth(&base, seed, broken, &mut out);
    }
    out
}

/// Issues 1001, 1003 (D382): 60 seeded big spaces (200 to 3,050 rows)
/// through 8 growths each (rows appended, inserted, put first, removed, a
/// box appended elsewhere): each index made from the one before equals one
/// made fresh, finds what a walk of the table finds at every box put in
/// and about, keeps the trees' invariants, and a growth at the table's end
/// packs only the space it grew.
#[test]
fn rows_appended_and_inserted_into_one_big_space_are_found_as_a_fresh_index_finds_them() {
    let out = run_growth(0..GROWN_SEEDS, false);
    println!(
        "HIT-INDEX-GEN growth: {} steps, {} boxes put into a big space of at most {} rows, {} points",
        out.steps, out.put, out.most, out.compared
    );
    assert!(out.put > out.steps, "{} boxes put in {} steps", out.put, out.steps);
    assert!(out.most >= 3_000, "the biggest space held {} rows", out.most);
    assert!(out.unequal.is_empty(), "{}", shown(&out.unequal));
    assert!(out.mismatches.is_empty(), "{}", shown(&out.mismatches));
    assert!(out.faults.is_empty(), "{}", shown(&out.faults));
    assert!(out.costly.is_empty(), "{}", shown(&out.costly));
}

/// The broken variant: an index that leaves the last row put into the big
/// space out of its tree. A fresh index, the walk at the rows put in, and
/// the trees' invariants each see it.
#[test]
fn the_referee_catches_an_index_that_forgot_to_place_a_row_put_in() {
    let out = run_growth(0..20, true);
    println!(
        "HIT-INDEX-GEN growth broken: {} unequal, {} mismatched points, {} faults",
        out.unequal.len(),
        out.mismatches.len(),
        out.faults.len()
    );
    assert!(
        out.unequal.len() >= 40,
        "a fresh index saw {} forgotten rows",
        out.unequal.len()
    );
    assert!(!out.mismatches.is_empty(), "the walk saw no forgotten row");
    assert!(
        out.faults.iter().any(|f| f.contains(": holds ")),
        "the invariants did not see it: {}",
        shown(&out.faults)
    );
}

/// Sort-Tile-Recursive as Leutenegger, Lopez and Edgington write it, kept
/// apart from [`Rtree::pack`] (the pack before APPEND-ALLOC, a level per
/// buffer and stable sorts): the leaf order, and each level's nodes as
/// (bounds, first, count, top).
fn str_reference(entries: &[(u32, [f32; 4])]) -> (Vec<u32>, Vec<Vec<RNode>>) {
    const FAN: usize = 16;
    fn sorted(mut e: Vec<(u32, [f32; 4], u32)>) -> Vec<(u32, [f32; 4], u32)> {
        let leaves = e.len().div_ceil(FAN);
        let mut slices = 1_usize;
        while slices.saturating_mul(slices) < leaves {
            slices = slices.saturating_add(1);
        }
        let x = |b: &[f32; 4]| (b[0] + b[2]) * 0.5;
        let y = |b: &[f32; 4]| (b[1] + b[3]) * 0.5;
        // Ties by the entry, as `str_sort` documents (rows of one width
        // pack by their rows).
        e.sort_by(|a, b| x(&a.1).total_cmp(&x(&b.1)).then(a.0.cmp(&b.0)));
        for s in e.chunks_mut(slices.saturating_mul(FAN).max(1)) {
            s.sort_by(|a, b| y(&a.1).total_cmp(&y(&b.1)).then(a.0.cmp(&b.0)));
        }
        e
    }
    let union = |r: &[(u32, [f32; 4], u32)]| {
        r.iter().fold(
            [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY],
            |u, e| [u[0].min(e.1[0]), u[1].min(e.1[1]), u[2].max(e.1[2]), u[3].max(e.1[3])],
        )
    };
    let leaves = sorted(entries.iter().map(|&(i, b)| (i, b, i)).collect());
    let items = leaves.iter().map(|e| e.0).collect();
    let mut levels = Vec::new();
    let mut below = leaves;
    loop {
        let level: Vec<RNode> = below
            .chunks(FAN)
            .enumerate()
            .map(|(c, run)| RNode {
                bounds: union(run),
                first: id(c.saturating_mul(FAN)),
                count: id(run.len()),
                top: run.iter().map(|e| e.2).max().unwrap_or(0),
            })
            .collect();
        if level.len() <= 1 {
            levels.push(level);
            return (items, levels);
        }
        let next = sorted(
            level
                .iter()
                .enumerate()
                .map(|(i, n)| (id(i), n.bounds, n.top))
                .collect(),
        );
        levels.push(
            next.iter()
                .filter_map(|e| usize::try_from(e.0).ok().and_then(|i| level.get(i)).copied())
                .collect(),
        );
        below = next.iter().enumerate().map(|(i, e)| (id(i), e.1, e.2)).collect();
    }
}

/// Claude r1 NIT: a pack that is a valid R-tree but not STR's (another
/// leaf order, another grouping) would pass every referee above, which
/// judge what a hit finds, not how many boxes it tests. Fixed tables (a
/// grid given in a shuffled order, a column of 3,001 rows, boxes whose
/// centres tie, one box, none) packed by [`Rtree::pack`] are, node for
/// node, the tree [`str_reference`] packs.
#[test]
fn a_pack_is_the_sort_tile_recursive_tree_node_for_node() {
    let square = |x: f32, y: f32, s: f32| [x, y, x + s, y + s];
    // Slot `i * 7 mod 400` of a 20 by 20 grid: every slot once, shuffled.
    let grid: Vec<(u32, [f32; 4])> = (0..400_u64)
        .map(|i| {
            let slot = i.wrapping_mul(7).checked_rem(400).unwrap_or(0);
            let (col, row) = (slot.checked_rem(20).unwrap_or(0), slot.checked_div(20).unwrap_or(0));
            (
                id(usize::try_from(i).unwrap_or(0)),
                square(f(col) * 50.0, f(row) * 50.0, 40.0),
            )
        })
        .collect();
    let column: Vec<(u32, [f32; 4])> = (0..3_001_u64)
        .map(|i| {
            (
                id(usize::try_from(i).unwrap_or(0)),
                [0.0, f(i) * 10.0, 100.0, f(i) * 10.0 + 10.0],
            )
        })
        .collect();
    let ties: Vec<(u32, [f32; 4])> = (0..300_u64)
        .map(|i| {
            let (a, b) = (i.checked_rem(3).unwrap_or(0), i.checked_rem(5).unwrap_or(0));
            (id(usize::try_from(i).unwrap_or(0)), square(f(a), f(b), 8.0))
        })
        .collect();
    for (what, entries) in [
        ("grid", grid),
        ("column", column),
        ("ties", ties),
        ("one", vec![(0, square(1.0, 2.0, 3.0))]),
        ("none", Vec::new()),
    ] {
        let t = Rtree::pack(entries.iter().map(|&(i, b)| (i, b, i)).collect());
        let (items, levels) = str_reference(&entries);
        assert_eq!(t.items, items, "{what}: the leaf order");
        assert_eq!(levels_of(&t, &t.nodes), Some(levels), "{what}: the levels");
    }
}

// ── Clips: what a hit keeps against what paint keeps ─────────────────────

/// Review r1 (Codex 1, class 26): paint leaves out a clip that keeps the
/// pixel whole ([`super::holds`], the renderer's elision), so a hit through
/// it must keep that pixel whole too. A clip infinite on its right kept
/// (5.5, 5.5) whole for paint and nothing for a hit.
#[test]
fn a_pixel_paint_keeps_whole_through_an_infinite_clip_a_hit_keeps_whole() {
    let rect = [0.0, 0.0, f32::INFINITY, 10.0];
    let identity = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    assert!(super::holds(rect, [0.0; 4], identity, 1.0, &[[5.5, 5.5]; 4]));
    assert_eq!(super::coverage_at(rect, [0.0; 4], 1.0, [5.5, 5.5], 1.0, true), 1.0);
    // Rounded, and measured by distance (a scaled space): paths whose
    // shader arithmetic made NaN of an infinite side.
    let radii = [4.0; 4];
    assert!(super::holds(rect, radii, identity, 2.0, &[[5.5, 5.0]; 4]));
    assert_eq!(super::coverage_at(rect, radii, 1.0, [5.5, 5.0], 1.0, true), 1.0);
    assert_eq!(super::coverage_at(rect, radii, 2.0, [5.5, 5.0], 2.0, true), 1.0);
}

/// The overlap of the pixel centred on `p` with box `rect` (x, y, width,
/// height), in f64 from its edges: the area rule worked out apart from
/// [`super::coverage`]. An edge that is not a number keeps nothing; an
/// infinite side is unbounded.
fn overlap(rect: [f32; 4], p: [f32; 2]) -> f64 {
    let [x, y, w, h] = rect.map(f64::from);
    let span = |c: f32, lo: f64, len: f64| {
        let hi = lo + len;
        if lo.is_nan() || hi.is_nan() || hi <= lo {
            return 0.0;
        }
        let c = f64::from(c);
        ((c + 0.5).min(hi) - (c - 0.5).max(lo)).max(0.0)
    };
    span(p[0], x, w) * span(p[1], y, h)
}

/// A clip's side: mostly a control's, else an edge value.
fn side(rng: &mut Rng) -> f32 {
    match rng.below(20) {
        0..=12 => rng.unit() * 300.0,
        13 => 0.0,
        14 => -(rng.unit() * 20.0),
        15 => f32::NAN,
        16 | 17 => f32::INFINITY,
        18 => 3.0e-5,
        _ => rng.unit() * 2.0e5,
    }
}

/// A clip's corner: in and about a window, on the half-pixel grid, at
/// `-0`, far off, or an edge value.
fn corner(rng: &mut Rng) -> f32 {
    match rng.below(20) {
        0..=10 => rng.unit() * 800.0 - 200.0,
        11..=13 => f(rng.below(1600)) * 0.5 - 200.0,
        14 => -0.0,
        15 => rng.unit() * 2.0e5 - 1.0e5,
        16 => f32::NAN,
        17 => f32::NEG_INFINITY,
        18 => f32::INFINITY,
        _ => 0.0,
    }
}

/// A point of a pixel the clip `rect` decides: by one of its finite edges
/// (within two pixels), or inside or about it.
fn near(rng: &mut Rng, rect: [f32; 4]) -> [f32; 2] {
    let pick = |rng: &mut Rng, lo: f32, len: f32| {
        let hi = lo + len;
        let at = match rng.below(4) {
            0 if lo.is_finite() => lo,
            1 if hi.is_finite() => hi,
            2 if lo.is_finite() => lo + rng.unit() * len.min(400.0),
            _ => rng.unit() * 800.0 - 200.0,
        };
        at + (rng.unit() - 0.5) * 4.0
    };
    [pick(rng, rect[0], rect[2]), pick(rng, rect[1], rect[3])]
}

/// What a run of the clip referee saw: the checks made and those failed.
#[derive(Default)]
struct Kept {
    checked: usize,
    failed: Vec<String>,
}

/// Clips of `seeds`, each judged at points of the pixels it decides: a
/// hit keeps whole every pixel paint keeps whole ([`super::holds`], which
/// leaves the clip out of a chain, so paint draws it as kept at 1), by the
/// area rule, by distance and with corners; and a square clip at one
/// device pixel to the logical one keeps the overlap [`overlap`] works out
/// apart. Points stay within 2^17 px, where f32 holds a pixel's edges to
/// a hundredth of a pixel and an unbounded side, written `super::FAR`
/// past a finite start (at most 1e5 away), lies beyond them.
fn clips(seeds: std::ops::Range<u64>) -> Kept {
    let identity = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut out = Kept::default();
    for seed in seeds {
        let mut rng = Rng::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x434c_4950);
        for _ in 0..50 {
            let rect = [corner(&mut rng), corner(&mut rng), side(&mut rng), side(&mut rng)];
            let round = rng.chance(0.5);
            let radii = if round {
                [0; 4].map(|_| rng.unit() * 12.0)
            } else {
                [0.0; 4]
            };
            let k = if rng.chance(0.7) { 1.0 } else { 2.0 };
            let scale = [1.0, 1.0, 2.0, 0.5, 1.5][rng.index(5)];
            for _ in 0..10 {
                let p = near(&mut rng, rect);
                if !p.iter().all(|v| v.is_finite() && v.abs() < 131_072.0) {
                    continue;
                }
                out.checked = out.checked.saturating_add(1);
                let cov = super::coverage_at(rect, radii, k, p, scale, true);
                // f32 rounding of the area rule's spans (a hair over 1 is
                // still whole).
                let tol = 1.0e-4 + 8.0 * f32::EPSILON * (p[0].abs() + p[1].abs());
                if super::holds(rect, radii, identity, scale, &[p; 4]) && cov < 1.0 - tol {
                    out.failed.push(format!(
                        "seed {seed}: paint keeps {p:?} whole through {rect:?} radii {radii:?} k {k} at {scale}, a hit keeps {cov}"
                    ));
                }
                if !round && k == 1.0 && scale == 1.0 {
                    let want = overlap(rect, p);
                    let tol = 1.0e-4 + 8.0 * f64::from(f32::EPSILON) * f64::from(p[0].abs() + p[1].abs());
                    if (f64::from(cov) - want).abs() > tol {
                        out.failed.push(format!(
                            "seed {seed}: {rect:?} keeps {cov} of the pixel at {p:?}, its area is {want}"
                        ));
                    }
                }
            }
        }
    }
    out
}

/// 1,000 seeds of 50 clips with sides not finite, `-0`, sub-pixel and far,
/// square and rounded, each at 10 points: a hit keeps what paint keeps
/// ([`clips`]), judged apart from `takes`.
#[test]
fn generated_clips_keep_for_a_hit_what_paint_keeps() {
    let out = clips(0..SEEDS);
    println!(
        "HIT-INDEX-GEN clips: {} points, {} failed",
        out.checked,
        out.failed.len()
    );
    assert!(out.checked > 200_000, "{} points", out.checked);
    assert!(out.failed.is_empty(), "{}", shown(&out.failed));
}

// ── Cost: an offset on one axis does not widen the other ────────────────

/// A frame of `n` boxes 200 wide in one space offset `offset`, each `t`
/// thick along the axis that is not `axis` (0: x), laid one after another
/// along it (`t > 0`) or all on one place (`t = 0`: a pile 1 thick).
fn stacked(base: &Presented, n: u32, t: f32, axis: usize, offset: f32) -> Presented {
    let mut p = one(base, Bounds::default(), (0.0, 0.0), None, None);
    let mut h = *p.hits.first().expect("the box");
    if let Some(tr) = p.properties.transforms.get_mut(1) {
        tr.offset = if axis == 0 { (offset, 0.0) } else { (0.0, offset) };
    }
    p.hits = (0..n)
        .map(|i| {
            let along = if t > 0.0 { f(u64::from(i)) * t } else { 0.0 };
            let thick = if t > 0.0 { t } else { 1.0 };
            h.rect = if axis == 0 {
                Bounds {
                    x: 0.0,
                    y: along,
                    width: 200.0,
                    height: thick,
                }
            } else {
                Bounds {
                    x: along,
                    y: 0.0,
                    width: thick,
                    height: 200.0,
                }
            };
            h
        })
        .collect::<Vec<_>>()
        .into();
    p
}

/// The candidates a hit at `at` (the space's own point, `axis` offset by
/// `offset`) examined in `p`, the frame placed already, against the bound
/// for the boxes whose rectangle a pixel about the point lies in; and
/// whether the index found what a walk of the table finds.
fn far_cost(p: &Presented, axis: usize, offset: f32, local: (f32, f32)) -> Result<(), String> {
    let at = if axis == 0 {
        (local.0 + offset, local.1)
    } else {
        (local.0, local.1 + offset)
    };
    let v = view(p, Arc::new(HitIndex::made(&p.hits)));
    let _ = v.hit_place((0.0, 0.0), |_| true);
    let before = super::candidates();
    let found = v.hit_place(at, |_| true).map(|(i, _)| i);
    let spent = super::candidates().saturating_sub(before);
    let k = p
        .hits
        .iter()
        .filter(|h| {
            let r = h.rect;
            local.0 >= r.x - 1.0 && local.0 <= r.right() + 1.0 && local.1 >= r.y - 1.0 && local.1 <= r.bottom() + 1.0
        })
        .count();
    let most = super::tests::bound(p.hits.len(), u64::try_from(k).unwrap_or(u64::MAX));
    if spent > most {
        return Err(format!(
            "offset {offset} on axis {axis}, at {local:?}: {spent} candidates, at most {most} (k = {k})"
        ));
    }
    let want = walked(&v, at, &|_| true);
    if found != want {
        return Err(format!(
            "offset {offset} on axis {axis}, at {local:?}: index {found:?}, walk {want:?}"
        ));
    }
    Ok(())
}

/// Review r1 (Codex 2, class 13): 4,096 boxes piled on one place, a miss
/// 5 px above them. Scrolled 10,000,000 px across, the space's x widened
/// every box's y by the rounding of x: the miss tested every box.
#[test]
fn a_far_horizontal_scroll_does_not_turn_a_vertical_miss_into_a_walk() {
    let base = base();
    let p = stacked(&base, 4_096, 0.0, 0, 1.0e7);
    far_cost(&p, 0, 1.0e7, (100.0, -5.0)).unwrap_or_else(|e| panic!("{e}"));
}

/// Seeded: boxes piled or laid along one axis (some 0.05 px thick), the
/// space offset far along the other (up to 1e7 either way), and misses
/// before, between and after them and hits in them: each costs what the
/// same frame costs unscrolled, the logarithm and the boxes under it.
#[test]
fn generated_far_offsets_on_one_axis_cost_the_logarithm() {
    let base = base();
    let mut failed = Vec::new();
    for seed in 0..40_u64 {
        let mut rng = Rng::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x4641_5221);
        let axis = rng.index(2);
        let offset = [0.0, 1.0e5, -1.0e6, 1.0e7, -1.0e7, 3.0e6][rng.index(6)];
        let t = [0.0, 0.05, 1.0, 3.0][rng.index(4)];
        let n = [1_024, 4_096][rng.index(2)];
        let p = stacked(&base, n, t, axis, offset);
        let end = if t > 0.0 { f(u64::from(n)) * t } else { 1.0 };
        for _ in 0..12 {
            let along = match rng.below(4) {
                0 => -5.0 - rng.unit() * 10.0,
                1 => end + 5.0 + rng.unit() * 10.0,
                _ => rng.unit() * end,
            };
            let across = rng.unit() * 200.0;
            let local = if axis == 0 { (across, along) } else { (along, across) };
            if let Err(e) = far_cost(&p, axis, offset, local) {
                failed.push(format!("seed {seed}: {e}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", shown(&failed));
}
