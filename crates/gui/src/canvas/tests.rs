//! The canvas: deep zoom without jitter, tiles never blank (ADR-0017).

#![expect(clippy::as_conversions, reason = "test values are small and known")]

use super::{Camera, WorldPath, WorldView, world};
use crate::color::Color;
use crate::figure::PathStyle;
use crate::geometry::Bounds;
use crate::gpu::GpuRenderer;
use crate::image::Pixels;
use crate::scene::{Gradient, Item, Renderer, Scene};
use crate::text::Glyphs;
use std::sync::Arc;

fn gpu() -> GpuRenderer {
    let mut g = GpuRenderer::headless().expect("a GPU (CI paints on lavapipe)");
    // Each frame sees the plans the last asked for: runs repeat.
    g.set_raster_blocking(true);
    g
}

/// The most a frame's raster may spend: its budget, and the one step that
/// starts past it (a step is never split).
fn frame_bound() -> u32 {
    crate::gpu::RASTER_BUDGET + 8 + 64
}

fn black() -> PathStyle {
    PathStyle::fill(Gradient::Solid(Color::BLACK))
}

fn shoot(gpu: &mut GpuRenderer, view: WorldView, size: (u32, u32)) -> Pixels {
    let mut scene = Scene::new(size, 1.0, Some(Color::WHITE));
    scene.push(vec![Item::World(Arc::new(view))]);
    let shot = gpu.capture(&scene, None, &mut Glyphs::for_os()).expect("read back");
    gpu.end_frame();
    shot
}

/// Ink (0 white to 1 black) of each pixel.
fn ink(p: &Pixels) -> Vec<Vec<f64>> {
    (0..p.height())
        .map(|y| {
            (0..p.width())
                .map(|x| 1.0 - f64::from(p.pixel(x, y).map_or(255, |c| c[0])) / 255.0)
                .collect()
        })
        .collect()
}

/// The ink's centre and its sum.
fn centroid(p: &Pixels) -> (f64, f64, f64) {
    let (mut sx, mut sy, mut sum) = (0.0, 0.0, 0.0);
    for (y, row) in ink(p).iter().enumerate() {
        for (x, v) in row.iter().enumerate() {
            sx += *v * (x as f64 + 0.5);
            sy += *v * (y as f64 + 0.5);
            sum += *v;
        }
    }
    (sx / sum, sy / sum, sum)
}

/// The ink in column band `x0..x1`, summed down and divided by the height:
/// where a vertical edge stands (its covered width).
fn covered(p: &Pixels, x0: usize, x1: usize) -> f64 {
    let rows = ink(p);
    let h = rows.len() as f64;
    rows.iter()
        .map(|r| r.get(x0..x1).map_or(0.0, |s| s.iter().sum::<f64>()))
        .sum::<f64>()
        / h
}

#[test]
fn a_billionfold_zoom_moves_by_the_subpixel_it_was_panned() {
    // A square of 10⁻⁷ units far from the origin, 100 px at zoom 10⁹, and
    // an object 10⁶ units wide whose edge crosses the same view.
    let w = world();
    let (x, y) = (1_000.000_000_03, -2_000.000_000_07);
    w.add(WorldPath::rect(x, y, 1e-7, 1e-7), black());
    w.add(WorldPath::rect(x + 1.5e-7, -1e6, 1e6, 2e6), black());
    let size = (400_u32, 200_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 400.0,
        height: 200.0,
    };
    let mut gpu = gpu();
    let mut last: Option<(f64, f64, f64, f64)> = None;
    for step in 0..6_i32 {
        // Each step pans a quarter of a pixel: 2.5·10⁻¹⁰ units.
        let pan = f64::from(step) * 0.25e-9;
        let camera = Camera {
            center: (x + 0.5e-7 + 1e-7 - pan, y + 0.5e-7),
            zoom: 1e9,
            rotation: 0.0,
            settled: true,
        };
        let shot = shoot(
            &mut gpu,
            WorldView {
                key: 1,
                bounds,
                world: w.snapshot(),
                camera,
                tiled: false,
            },
            size,
        );
        // The square spans 50..150 px plus the pan; the huge object starts
        // at 200 px plus the pan and runs past the right edge.
        let (cx, cy, sum) = centroid(&shot.crop(0, 0, 180, 200).unwrap());
        let edge = 400.0 - covered(&shot, 180, 400);
        assert!((sum - 10_000.0).abs() < 50.0, "step {step}: the square's ink {sum}");
        assert!((cy - 100.0).abs() < 0.02, "step {step}: no vertical jitter: {cy}");
        assert!(
            (cx - (100.0 + pan * 1e9)).abs() < 0.02,
            "step {step}: the square at {cx}"
        );
        assert!(
            (edge - (200.0 + pan * 1e9)).abs() < 0.02,
            "step {step}: the edge at {edge}"
        );
        if let Some((lx, _, _, le)) = last {
            assert!(
                (cx - lx - 0.25).abs() < 0.01 && (edge - le - 0.25).abs() < 0.01,
                "step {step}: moved by a quarter pixel"
            );
        }
        last = Some((cx, cy, sum, edge));
    }
}

#[test]
fn a_fast_zoom_through_tiles_never_shows_one_blank() {
    // 40 000 squares of 0.8 units on a unit grid, filling the view from
    // zoom 6 on: up to zoom 500 any 128 px block holds ink.
    let w = world();
    w.extend(
        (0..200).flat_map(|i| (0..200).map(move |j| (WorldPath::rect(f64::from(i), f64::from(j), 0.8, 0.8), black()))),
    );
    let size = (1024_u32, 1024_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 1024.0,
        height: 1024.0,
    };
    let mut gpu = gpu();
    // A budget the settled raster cannot meet in one frame.
    gpu.set_raster_budget(256);
    let mut camera = Camera {
        center: (100.0, 100.0),
        zoom: 6.0,
        rotation: 0.0,
        settled: false,
    };
    let mut filled = 0;
    let check = |shot: &Pixels, what: &str| {
        let rows = ink(shot);
        for by in 0..8 {
            for bx in 0..8 {
                let block: f64 = rows
                    .iter()
                    .skip(by * 128)
                    .take(128)
                    .map(|r| r.iter().skip(bx * 128).take(128).sum::<f64>())
                    .sum();
                assert!(
                    block / 16384.0 > 0.05,
                    "{what}: block ({bx}, {by}) is blank: {}",
                    block / 16384.0
                );
            }
        }
    };
    for frame in 0..13 {
        camera.zoom *= 1.4;
        let shot = shoot(
            &mut gpu,
            WorldView {
                key: 7,
                bounds,
                world: w.snapshot(),
                camera,
                tiled: true,
            },
            size,
        );
        let (_, fill, spent) = gpu.canvas_raster();
        filled += fill;
        check(&shot, &format!("frame {frame} at zoom {}", camera.zoom));
        // The first frame shows the whole-world tiles at once; every
        // frame after spends no more than its budget.
        if frame > 0 {
            assert!(spent <= frame_bound(), "frame {frame} spent {spent}");
        }
    }
    assert!(filled > 0, "some frames needed coarser tiles");
    // Settled: the exact zoom. The tiles shown stay until the new ones are
    // all ready, frame by frame within the budget, never blank.
    camera.settled = true;
    let view = || WorldView {
        key: 7,
        bounds,
        world: w.snapshot(),
        camera,
        tiled: true,
    };
    let mut frames = 0;
    while {
        let shot = shoot(&mut gpu, view(), size);
        check(&shot, &format!("settling, frame {frames}"));
        assert!(gpu.canvas_raster().2 <= frame_bound(), "a settling frame over budget");
        gpu.raster_pending()
    } {
        frames += 1;
        assert!(frames < 600, "the settled tiles never finish");
    }
    assert!(frames > 1, "the settled raster took more than one frame: {frames}");
    let again = shoot(&mut gpu, view(), size);
    assert_eq!(gpu.canvas_raster().0, 0, "settled tiles are kept and complete");
    // Tiled and drawn straight agree once settled.
    let mut straight = view();
    straight.tiled = false;
    let direct = shoot(&mut gpu, straight, size);
    let diff = again
        .data()
        .iter()
        .zip(direct.data())
        .map(|(a, b)| f64::from(a.abs_diff(*b)))
        .sum::<f64>()
        / f64::from(u32::try_from(again.data().len()).unwrap());
    assert!(diff < 1.0, "tiles and straight drawing differ by {diff} a channel");
}

#[test]
fn culling_and_order_follow_edits() {
    let w = world();
    let a = w.add(
        WorldPath::rect(0.0, 0.0, 10.0, 10.0),
        PathStyle::fill(Gradient::Solid(Color::hex(0x00ff_0000))),
    );
    let b = w.add(
        WorldPath::rect(5.0, 5.0, 10.0, 10.0),
        PathStyle::fill(Gradient::Solid(Color::hex(0x0000_00ff))),
    );
    let s = w.snapshot();
    assert_eq!(s.visible(&[6.0, 6.0, 7.0, 7.0]), vec![a.0, b.0], "in draw order");
    assert!(s.visible(&[20.0, 20.0, 30.0, 30.0]).is_empty());
    w.raise_above(a, Some(b));
    assert_eq!(w.snapshot().visible(&[6.0, 6.0, 7.0, 7.0]), vec![b.0, a.0], "raised");
    assert_eq!(w.hit((6.0, 6.0), 0.0), Some(a));
    w.remove(a);
    assert_eq!(w.hit((6.0, 6.0), 0.0), Some(b));
    assert_eq!(w.len(), 1);
}

/// Class 26: a click hits the shape the canvas paints, not its box. Empty
/// space inside a diagonal stroke's box, a triangle's or a ring's hole
/// falls through to what is below.
#[test]
fn a_hit_takes_the_painted_shape_not_its_box() {
    use crate::figure::Stroke;
    let ink = Gradient::Solid(Color::BLACK);
    let w = world();
    let under = w.add(WorldPath::rect(0.0, 0.0, 100.0, 100.0), black());
    let line = w.add(
        WorldPath::new().move_to(0.0, 0.0).line_to(100.0, 100.0),
        PathStyle::stroke(ink.clone(), Stroke::new(4.0)),
    );
    assert_eq!(w.hit((80.0, 20.0), 1.0), Some(under), "beside the stroke, in its box");
    assert_eq!(w.hit((50.0, 50.0), 0.0), Some(line));
    // 1.41 from the line: within half its width.
    assert_eq!(w.hit((52.0, 50.0), 0.0), Some(line));
    // 2.83 from it: past half its width, within it and the slop.
    assert_eq!(w.hit((54.0, 50.0), 0.0), Some(under));
    assert_eq!(w.hit((54.0, 50.0), 1.0), Some(line));
    // A butt end stops at its point; a round one reaches half the width past it.
    assert_eq!(w.hit((-1.0, -1.0), 0.0), None, "past a butt end");
    let round = w.add(
        WorldPath::new().move_to(150.0, 0.0).line_to(150.0, 100.0),
        PathStyle::stroke(ink, Stroke::round(4.0)),
    );
    assert_eq!(w.hit((150.0, -1.5), 0.0), Some(round), "inside a round end");

    let tri = w.add(
        WorldPath::new()
            .move_to(200.0, 0.0)
            .line_to(300.0, 0.0)
            .line_to(200.0, 100.0)
            .close(),
        black(),
    );
    assert_eq!(w.hit((290.0, 90.0), 0.0), None, "the triangle's empty half");
    assert_eq!(w.hit((210.0, 10.0), 0.0), Some(tri));
    // 0.71 past its long side: only within the slop.
    assert_eq!(w.hit((250.5, 50.5), 0.0), None);
    assert_eq!(w.hit((250.5, 50.5), 1.0), Some(tri));

    let dot = w.add(WorldPath::rect(440.0, 40.0, 20.0, 20.0), black());
    let ring = w.add(
        WorldPath::rect(400.0, 0.0, 100.0, 100.0)
            .move_to(425.0, 25.0)
            .line_to(425.0, 75.0)
            .line_to(475.0, 75.0)
            .line_to(475.0, 25.0)
            .close(),
        black(),
    );
    assert_eq!(w.hit((450.0, 50.0), 0.0), Some(dot), "through the ring's hole");
    assert_eq!(w.hit((410.0, 10.0), 0.0), Some(ring));
}

/// A hit in a million objects stacked under the point examines about
/// `log n` tree nodes and objects, not the stack: the tree keeps each
/// subtree's greatest rank and the search stops at the first object taken.
#[test]
fn a_hit_in_a_million_stacked_objects_examines_about_log_n() {
    let n: u32 = 1_000_000;
    let w = world();
    let mut rng = crate::testing::Rng::new(9);
    let ids = w.extend((0..n).map(|_| {
        let (x, y) = (f64::from(rng.unit()) * 5.0, f64::from(rng.unit()) * 5.0);
        (WorldPath::rect(x, y, 10.0, 10.0), black())
    }));
    let log_n = u64::from(n.ilog2());
    let spent = |f: &dyn Fn() -> Option<super::ObjectId>| {
        let before = super::candidates();
        let hit = f();
        (hit, super::candidates() - before)
    };
    let (hit, cost) = spent(&|| w.hit((7.0, 7.0), 0.0));
    assert_eq!(hit, ids.last().copied());
    assert!(cost <= 4 * log_n, "the topmost of {n}: {cost} examined");
    // The ten on top refused: a path for each of the eleven objects taken
    // from the tree (the ranks are scattered across it by place).
    let top = n - 10;
    let (hit, cost) = spent(&|| w.hit_where((7.0, 7.0), 0.0, |id| id.get() < top));
    assert_eq!(hit, Some(super::ObjectId::new(top - 1)));
    assert!(cost <= 11 * 4 * log_n, "past ten refused: {cost} examined");
    // Raised from the bottom to the top.
    w.raise_above(ids[0], ids.last().copied());
    let (hit, cost) = spent(&|| w.hit((7.0, 7.0), 0.0));
    assert_eq!(hit, Some(ids[0]));
    assert!(cost <= 4 * log_n, "after a raise: {cost} examined");
    // Raised, then folded into the tree copy by objects added elsewhere:
    // the raised object is found by the tree.
    w.raise_above(ids[1], Some(ids[0]));
    let elsewhere: Vec<(WorldPath, PathStyle)> = (0..=super::FOLD)
        .map(|_| (WorldPath::rect(100.0, 100.0, 1.0, 1.0), black()))
        .collect();
    w.extend(elsewhere);
    let (hit, cost) = spent(&|| w.hit((7.0, 7.0), 0.0));
    assert_eq!(hit, Some(ids[1]));
    assert!(cost <= 4 * log_n, "after a raise and a fold: {cost} examined");
    // Removals while a snapshot holds the keys (review r1 D1): one costs a
    // path of keys and at most a page copied per key on it, never the
    // whole vector; a bulk delete keeps the search to about one path.
    let held = w.snapshot();
    let tops = || w.0.with_untracked(|s| s.tops.clone());
    let before = tops();
    w.remove(ids[n as usize - 1]);
    let (keys, pages) = tops().apart(&before);
    eprintln!("CANVAS-REMOVE 1M one: {keys} keys, {pages} pages copied");
    assert!(
        keys >= 1 && keys as u64 <= 2 * log_n && pages <= keys,
        "one removal: {keys} keys, {pages} pages"
    );
    let before = tops();
    let bulk = &ids[n as usize - 10_001..n as usize - 1];
    for id in bulk {
        w.remove(*id);
    }
    let (keys, pages) = tops().apart(&before);
    let (hit, cost) = spent(&|| w.hit((7.0, 7.0), 0.0));
    eprintln!("CANVAS-REMOVE 1M bulk 10000: {keys} keys, {pages} pages copied, a hit examines {cost}");
    assert!(keys <= bulk.len() * 2 * log_n as usize, "bulk: {keys} keys");
    assert!(
        hit.is_some() && cost <= 4 * log_n,
        "after 10000 removals: {cost} examined"
    );
    drop(held);
}

/// Review r1 (Codex 1, Claude C1), class 13: removals keep the search to
/// about one path. Removed objects' leaves in the tree copy carry no rank,
/// so a hit never opens them, and a removal costs a path, not the tree.
#[test]
fn a_hit_after_removals_examines_about_log_n() {
    let w = world();
    let ids = w.extend((0..8192).map(|_| (WorldPath::rect(0.0, 0.0, 10.0, 10.0), black())));
    let cost = || {
        let b = super::candidates();
        let h = w.hit((5.0, 5.0), 0.0);
        (h, super::candidates() - b)
    };
    let (_, initial) = cost();
    for id in &ids[4096..] {
        w.remove(*id);
    }
    let (hit, after) = cost();
    assert_eq!(hit, Some(ids[4095]));
    assert!(
        after <= initial + 24,
        "after 4096 removals: {after} examined (before {initial})"
    );
    // Moved away from the point: their leaves left behind carry no rank either.
    for id in &ids[2048..4096] {
        w.translate(*id, (1000.0, 0.0));
    }
    let (hit, moved) = cost();
    assert_eq!(hit, Some(ids[2047]));
    assert!(
        moved <= initial + 24,
        "after 2048 moves: {moved} examined (before {initial})"
    );
}

/// Review r1 (Codex 2), class 26: a quadratic whose control point lies past
/// its end on the same line paints out to the turn; the hit takes it there.
#[test]
fn a_curve_that_doubles_back_is_hit_where_it_is_painted() {
    use crate::figure::Stroke;
    let w = world();
    let id = w.add(
        WorldPath::new().move_to(0.0, 0.0).quad_to(100.0, 0.0, 10.0, 0.0),
        PathStyle::stroke(Gradient::Solid(Color::BLACK), Stroke::round(2.0)),
    );
    let view = WorldView {
        key: 1,
        bounds: Bounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        },
        world: w.snapshot(),
        camera: Camera::default().center((52.0, -0.5)),
        tiled: false,
    };
    let shot = shoot(&mut gpu(), view, (100, 100));
    assert_eq!(shot.pixel(50, 50).map(|c| c[0]), Some(0), "the GPU inks (52.5, 0)");
    assert_eq!(w.hit((52.5, 0.0), 0.0), Some(id));
}

/// Review r1 (Codex 3), class 26: a diagonal square end reaches half the
/// width times √2 past the path's box on an axis; the hit finds it there.
#[test]
fn a_diagonal_square_end_is_hit_at_its_painted_corner() {
    use crate::figure::{Cap, Stroke};
    let w = world();
    let id = w.add(
        WorldPath::new().move_to(0.0, 0.0).line_to(100.0, 100.0),
        PathStyle::stroke(Gradient::Solid(Color::BLACK), Stroke::new(20.0).cap(Cap::Square)),
    );
    // The cap's corner is at (-14.1, 0): (-12, 0) is inside it.
    assert_eq!(w.hit((-12.0, 0.0), 0.0), Some(id));
}

/// Review r1 (Codex 4), class 26: a square end on a path of no length
/// paints a square, as the renderer draws it, not a disc.
#[test]
fn a_zero_length_square_end_is_hit_as_a_square() {
    use crate::figure::{Cap, Stroke};
    let w = world();
    let id = w.add(
        WorldPath::new().move_to(50.0, 50.0).line_to(50.0, 50.0),
        PathStyle::stroke(Gradient::Solid(Color::BLACK), Stroke::new(20.0).cap(Cap::Square)),
    );
    assert_eq!(w.hit((58.0, 58.0), 0.0), Some(id), "in the square's corner");
    assert_eq!(w.hit((61.0, 50.0), 0.0), None, "past its side");
}

/// Review r1 (Claude), class 5: strokes at coordinates near the top of
/// `f64` are hit where they are, no product overflowing on the way.
#[test]
fn strokes_at_huge_coordinates_are_hit() {
    use crate::figure::Stroke;
    let ink = Gradient::Solid(Color::BLACK);
    let w = world();
    let under = w.add(WorldPath::rect(-10.0, -10.0, 20.0, 20.0), black());
    let wide = w.add(
        WorldPath::new().move_to(-1e200, 0.0).line_to(1e200, 0.0),
        PathStyle::stroke(ink.clone(), Stroke::new(2.0)),
    );
    assert_eq!(w.hit((0.0, 0.5), 0.0), Some(wide), "on a line from -1e200 to 1e200");
    assert_eq!(w.hit((0.0, 5.0), 0.0), Some(under), "beside it");
    let far = w.add(
        WorldPath::new().move_to(0.0, 0.0).line_to(2e160, 2e160),
        PathStyle::stroke(ink, Stroke::new(4.0)),
    );
    assert_eq!(w.hit((1e160, 1e160), 0.0), Some(far), "on a diagonal 2e160 long");
}

/// The hit's referee by pixels (class 26, review r1 D3): seeded worlds of
/// fills and strokes (curves that double back, sharp miters, every cap and
/// join, dots, dashes), each object its own opaque colour, shot by the GPU.
/// At a pixel whose neighbourhood (one pixel plus the slop) is all one
/// colour, the topmost object within the slop is the one of that colour
/// (none on the background): what `hit` picks must be that one. It shares
/// nothing with the hit but the world.
#[test]
fn hits_agree_with_the_pixels_the_gpu_paints() {
    use crate::figure::{Cap, Dash, Join, Stroke};
    let mut gpu = gpu();
    let side = 96_u32;
    let mut checked = 0_usize;
    for seed in 0..200_u64 {
        let w = world();
        let mut rng = crate::testing::Rng::new(7000 + seed);
        let mut unit = |lo: f64, hi: f64| lo + f64::from(rng.unit()) * (hi - lo);
        let mut palette: Vec<(super::ObjectId, [u8; 3])> = Vec::new();
        for k in 0..12_u8 {
            let rgb = [16 * k, 255 - 16 * k, (k % 4) * 60];
            let paint = Gradient::Solid(Color::hex(
                (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]),
            ));
            let p = |u: &mut dyn FnMut(f64, f64) -> f64| (u(8.0, 88.0), u(8.0, 88.0));
            let kind = (unit(0.0, 8.0) as u32).min(7);
            let (a, b, c) = (p(&mut unit), p(&mut unit), p(&mut unit));
            let width = unit(2.0, 30.0) as f32;
            let cap = [Cap::Butt, Cap::Round, Cap::Square][(unit(0.0, 3.0) as usize).min(2)];
            let join = [Join::Miter, Join::Round, Join::Bevel][(unit(0.0, 3.0) as usize).min(2)];
            let stroke = Stroke::new(width)
                .cap(cap)
                .join(join)
                .miter_limit(unit(1.0, 8.0) as f32);
            let (path, style) = match kind {
                0 => (
                    WorldPath::rect(a.0, a.1, unit(4.0, 30.0), unit(4.0, 30.0)),
                    PathStyle::fill(paint),
                ),
                1 => (
                    WorldPath::new()
                        .move_to(a.0, a.1)
                        .quad_to(b.0, b.1, c.0, c.1)
                        .line_to(b.0, a.1)
                        .close(),
                    PathStyle::fill(paint),
                ),
                2 => (
                    WorldPath::new().move_to(a.0, a.1).line_to(b.0, b.1).line_to(c.0, c.1),
                    PathStyle::stroke(paint, stroke),
                ),
                3 => {
                    // A quadratic doubling back along one line (Codex 2).
                    let t = unit(1.5, 4.0);
                    let ctrl = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    (
                        WorldPath::new().move_to(a.0, a.1).quad_to(ctrl.0, ctrl.1, b.0, b.1),
                        PathStyle::stroke(paint, stroke),
                    )
                }
                4 => (
                    // A path of no length: a dot by its cap (Codex 4).
                    WorldPath::new().move_to(a.0, a.1).line_to(a.0, a.1),
                    PathStyle::stroke(paint, stroke.width(unit(6.0, 20.0) as f32)),
                ),
                7 => (
                    WorldPath::new().move_to(a.0, a.1).line_to(b.0, b.1),
                    PathStyle::stroke(paint, stroke.cap(Cap::Square).join(Join::Round)),
                ),
                5 => (
                    WorldPath::new()
                        .move_to(a.0, a.1)
                        .cubic_to(b.0, b.1, c.0, c.1, b.0, a.1),
                    PathStyle::stroke(paint, stroke),
                ),
                _ => (
                    WorldPath::new().move_to(a.0, a.1).line_to(b.0, b.1),
                    PathStyle::stroke(
                        paint,
                        stroke.dash(Some(
                            Dash::default().array(vec![unit(3.0, 9.0) as f32, unit(3.0, 9.0) as f32]),
                        )),
                    ),
                ),
            };
            palette.push((w.add(path, style), rgb));
        }
        let view = WorldView {
            key: seed,
            bounds: Bounds {
                x: 0.0,
                y: 0.0,
                width: side as f32,
                height: side as f32,
            },
            world: w.snapshot(),
            camera: Camera::default().center((f64::from(side) / 2.0, f64::from(side) / 2.0)),
            tiled: false,
        };
        let shot = shoot(&mut gpu, view, (side, side));
        let colour = |x: i64, y: i64| {
            let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
            shot.pixel(x, y).map(|c| [c[0], c[1], c[2]])
        };
        let same = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(p, q)| p.abs_diff(q) <= 2);
        for _ in 0..400 {
            let (x, y) = (unit(0.0, f64::from(side)) as i64, unit(0.0, f64::from(side)) as i64);
            let slop = if unit(0.0, 1.0) < 0.5 { 0.0 } else { unit(0.0, 2.0) };
            let r = 1 + slop.ceil() as i64;
            let Some(here) = colour(x, y) else { continue };
            let uniform = (-r..=r).all(|dy| (-r..=r).all(|dx| colour(x + dx, y + dy).is_some_and(|c| same(c, here))));
            if !uniform {
                continue;
            }
            let expected = if same(here, [255, 255, 255]) {
                None
            } else {
                match palette.iter().find(|(_, c)| same(*c, here)) {
                    Some((id, _)) => Some(*id),
                    None => continue,
                }
            };
            let at = (x as f64 + 0.5, y as f64 + 0.5);
            assert_eq!(
                w.hit(at, slop),
                expected,
                "seed {seed}: at {at:?} within {slop}, the pixels show {here:?}"
            );
            checked += 1;
        }
    }
    assert!(checked > 40_000, "pixels judged: {checked}");
}

/// Classes 2 and 5: a `pick` that edits the world mid-search (raises,
/// removes, adds) leaves the search on the snapshot it started from, and
/// a point or slop that is NaN or infinite answers without a panic.
#[test]
fn a_hit_survives_a_pick_that_edits_the_world_and_odd_numbers() {
    let w = world();
    let ids = w.extend((0..2000).map(|i| (WorldPath::rect(f64::from(i % 7), 0.0, 10.0, 10.0), black())));
    let seen = std::cell::Cell::new(0_u32);
    let hit = w.hit_where((8.0, 5.0), 0.0, |id| {
        seen.set(seen.get() + 1);
        w.raise_above(id, None);
        w.remove(ids[0]);
        w.add(WorldPath::rect(0.0, 0.0, 20.0, 20.0), black());
        seen.get() == 3
    });
    assert_eq!(hit, Some(ids[1997]), "the third from the top as the search began");
    assert_eq!(w.hit((f64::NAN, 5.0), 0.0), None);
    assert!(w.hit((8.0, 5.0), f64::NAN).is_some(), "a NaN slop is no slop");
    assert!(w.hit((8.0, 5.0), f64::INFINITY).is_some());
    assert_eq!(w.hit((f64::INFINITY, 5.0), 1.0), None);
}

#[test]
fn a_huge_fill_cut_to_the_view_keeps_its_winding() {
    // A ring (outer square, inner square the other way round) far larger
    // than the area: inside the area only the ring's band shows.
    let ring = WorldPath::rect(-1e6, -1e6, 2e6, 2e6)
        .move_to(-10.0, -10.0)
        .line_to(-10.0, 10.0)
        .line_to(10.0, 10.0)
        .line_to(10.0, -10.0)
        .close();
    let p = ring.near((-20.0, -20.0), [-20.0, -20.0, 20.0, 20.0], 0.01, false);
    let [x0, y0, x1, y1] = p.bounds();
    assert_eq!(
        [x0, y0, x1, y1],
        [0.0, 0.0, 40.0, 40.0],
        "cut to the area about its anchor"
    );
    // A curve far away is its chord; one through the area is flattened.
    let curve = WorldPath::new().move_to(-1e6, 0.0).quad_to(0.0, 1e6, 1e6, 0.0);
    let near = curve.near((0.0, 0.0), [-100.0, 400_000.0, 100.0, 600_000.0], 0.01, true);
    let [_, cy0, _, cy1] = near.bounds();
    assert!(cy0 >= 400_000.0 - 1e-3 && cy1 <= 600_000.0 + 1e-3, "{cy0} {cy1}");
}

#[test]
fn small_objects_draw_as_boxes_of_their_area() {
    // Squares of 0.8 units on a unit grid at zoom 3: 2.4 px each, under the
    // box size, so boxes; their ink is their area, 64 % of the view.
    let w = world();
    w.extend(
        (0..100).flat_map(|i| (0..100).map(move |j| (WorldPath::rect(f64::from(i), f64::from(j), 0.8, 0.8), black()))),
    );
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 240.0,
        height: 240.0,
    };
    let mut gpu = gpu();
    let view = |tiled| WorldView {
        key: 3,
        bounds,
        world: w.snapshot(),
        camera: Camera {
            center: (50.0, 50.0),
            zoom: 3.0,
            rotation: 0.0,
            settled: true,
        },
        tiled,
    };
    let shot = shoot(&mut gpu, view(false), (240, 240));
    let (_, _, sum) = centroid(&shot);
    let share = sum / (240.0 * 240.0);
    assert!((share - 0.64).abs() < 0.01, "boxes cover {share}");
    let tiled = shoot(&mut gpu, view(true), (240, 240));
    let (_, _, tsum) = centroid(&tiled);
    assert!((tsum - sum).abs() / sum < 0.01, "tiles cover {tsum} against {sum}");
}

/// Frames until no canvas rasters, the last one's pixels.
fn finish(gpu: &mut GpuRenderer, view: &dyn Fn() -> WorldView, size: (u32, u32)) -> Pixels {
    let mut shot = shoot(gpu, view(), size);
    for _ in 0..2000 {
        if !gpu.raster_pending() {
            break;
        }
        shot = shoot(gpu, view(), size);
    }
    assert!(!gpu.raster_pending(), "raster never finished");
    shot
}

/// Many kinds of object over a 600 unit square: fills, strokes, curves,
/// objects small enough to be boxes, overlapping in order.
fn mixed() -> super::World {
    let w = world();
    let mut seed = 7_u64;
    let mut unit = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as f64 / f64::from(1_u32 << 31)
    };
    for i in 0..3000_u32 {
        let (x, y) = (unit() * 600.0, unit() * 600.0);
        let size = unit() * 20.0 + 0.5;
        let color = Color::hex([0x00e1_1d48, 0x0025_63eb, 0x0016_a34a, 0x000f_172a][(i % 4) as usize]);
        match i % 3 {
            0 => {
                w.add(
                    WorldPath::rect(x, y, size, size * 0.6),
                    PathStyle::fill(Gradient::Solid(color.opacity(0.7))),
                );
            }
            1 => {
                let r = size / 2.0;
                let p = WorldPath::new()
                    .move_to(x + r, y)
                    .quad_to(x + r, y + r, x, y + r)
                    .quad_to(x - r, y + r, x - r, y)
                    .quad_to(x - r, y - r, x, y - r)
                    .quad_to(x + r, y - r, x + r, y)
                    .close();
                w.add(p, PathStyle::fill(Gradient::Solid(color)));
            }
            _ => {
                let p = WorldPath::new()
                    .move_to(x, y)
                    .line_to(x + size, y + size * 0.5)
                    .line_to(x + size * 1.5, y);
                w.add(
                    p,
                    PathStyle::stroke(Gradient::Solid(color), crate::figure::Stroke::round(1.0)),
                );
            }
        }
    }
    w
}

#[test]
fn tiles_rastered_across_frames_equal_tiles_rastered_at_once() {
    // Incremental equals cold: the same tiles rastered a few steps a frame
    // and all at once give the same pixels, bit for bit.
    let w = mixed();
    let size = (640_u32, 480_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 640.0,
        height: 480.0,
    };
    let view = || WorldView {
        key: 11,
        bounds,
        world: w.snapshot(),
        camera: Camera {
            center: (300.0, 300.0),
            zoom: 1.7,
            rotation: 0.0,
            settled: true,
        },
        tiled: true,
    };
    let mut slow = gpu();
    slow.set_raster_budget(24);
    let a = finish(&mut slow, &view, size);
    let mut fast = gpu();
    fast.set_raster_budget(u32::MAX);
    let b = finish(&mut fast, &view, size);
    assert_eq!(a.data(), b.data(), "split raster differs from one raster");
    // And settled tiles agree with drawing straight.
    let mut straight = view();
    straight.tiled = false;
    let c = shoot(&mut fast, straight, size);
    let diff = b
        .data()
        .iter()
        .zip(c.data())
        .map(|(x, y)| f64::from(x.abs_diff(*y)))
        .sum::<f64>()
        / b.data().len() as f64;
    assert!(diff < 1.0, "tiles and straight drawing differ by {diff} a channel");
}

#[test]
fn a_turned_camera_turns_the_world() {
    // A bar 100 × 10 units at zoom 1, turned a quarter: it stands upright.
    let w = world();
    w.add(WorldPath::rect(0.0, 0.0, 100.0, 10.0), black());
    let size = (200_u32, 200_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 200.0,
    };
    let camera = Camera {
        center: (50.0, 5.0),
        zoom: 1.0,
        rotation: std::f64::consts::FRAC_PI_2,
        settled: true,
    };
    let mut gpu = gpu();
    let shot = shoot(
        &mut gpu,
        WorldView {
            key: 2,
            bounds,
            world: w.snapshot(),
            camera,
            tiled: false,
        },
        size,
    );
    let rows = ink(&shot);
    let at = |x: usize, y: usize| rows[y][x];
    assert!(at(100, 60) > 0.99 && at(100, 140) > 0.99, "upright");
    assert!(at(60, 100) < 0.01 && at(140, 100) < 0.01, "no longer lying");
    let (cx, cy, sum) = centroid(&shot);
    assert!(
        (cx - 100.0).abs() < 0.05 && (cy - 100.0).abs() < 0.05,
        "about the centre: {cx} {cy}"
    );
    assert!((sum - 1000.0).abs() < 5.0, "its area: {sum}");
}

#[test]
fn turned_tiles_match_drawing_straight_once_settled() {
    let w = mixed();
    let size = (512_u32, 384_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 512.0,
        height: 384.0,
    };
    let mut camera = Camera {
        center: (300.0, 300.0),
        zoom: 1.3,
        rotation: 0.4,
        settled: true,
    };
    let view = |camera: Camera, tiled: bool| WorldView {
        key: 5,
        bounds,
        world: w.snapshot(),
        camera,
        tiled,
    };
    let mut gpu = gpu();
    let tiled = finish(&mut gpu, &|| view(camera, true), size);
    let straight = shoot(&mut gpu, view(camera, false), size);

    let diff = tiled
        .data()
        .iter()
        .zip(straight.data())
        .map(|(x, y)| f64::from(x.abs_diff(*y)))
        .sum::<f64>()
        / tiled.data().len() as f64;
    assert!(
        diff < 1.0,
        "turned tiles and straight drawing differ by {diff} a channel"
    );
    // Turning on: the tiles of the last turn show, turned, until settled.
    camera.rotation = 0.9;
    camera.settled = false;
    let moving = shoot(&mut gpu, view(camera, true), size);
    assert_eq!(gpu.canvas_raster().0, 0, "a moving turn rasters nothing new on screen");
    let (_, _, sum) = centroid(&moving);
    assert!(sum > 1000.0, "the old tiles show, turned");
}

#[test]
fn the_camera_keeps_the_point_under_the_pointer() {
    let size = (800.0, 600.0);
    let c = Camera {
        center: (12.5, -3.0),
        zoom: 2.5,
        rotation: 0.3,
        settled: true,
    };
    let p = (123.0, 456.0);
    let w = c.to_world(p, size);
    let back = c.to_screen(w, size);
    assert!((back.0 - p.0).abs() < 1e-9 && (back.1 - p.1).abs() < 1e-9);
    for next in [c.zoomed(1.7, p, size), c.rotated(1.1, p, size)] {
        let s = next.to_screen(w, size);
        assert!((s.0 - p.0).abs() < 1e-9 && (s.1 - p.1).abs() < 1e-9, "{s:?}");
    }
    // A pan moves the world with the pointer, turned or not.
    let panned = c.panned((10.0, -4.0));
    let s = panned.to_screen(w, size);
    assert!(
        (s.0 - p.0 - 10.0).abs() < 1e-9 && (s.1 - p.1 + 4.0).abs() < 1e-9,
        "{s:?}"
    );
}

#[test]
fn long_lines_are_simplified_per_level_of_detail() {
    // A line of 4 001 points wiggling by 0.01 units over 1 000, and one
    // real corner.
    let mut p = WorldPath::new().move_to(0.0, 0.0);
    for i in 1..=4000 {
        let x = f64::from(i) * 0.25;
        let wiggle = if i % 2 == 0 { 0.01 } else { -0.01 };
        let y = if i > 2000 { (x - 500.0) + wiggle } else { wiggle };
        p = p.line_to(x, y);
    }
    let simple = p.simplified(0.05);
    assert!(simple.points.len() <= 4, "kept {} points", simple.points.len());
    // The corner stays.
    assert!(
        simple
            .points
            .iter()
            .any(|q| (q[0] - 500.0).abs() < 0.5 && q[1].abs() < 0.1)
    );
    // Within tolerance: no simplification at all.
    assert_eq!(p.simplified(0.001).points.len(), p.points.len());
    // Per level: zoomed out it draws few points, zoomed in all of them.
    let w = world();
    w.add(
        p.clone(),
        PathStyle::stroke(Gradient::Solid(Color::BLACK), crate::figure::Stroke::round(1.0)),
    );
    let s = w.snapshot();
    let o = s.object(0).unwrap();
    let body = o.as_path().unwrap();
    assert!(body.at_level(1.0, o.anchor).points().len() < 10, "zoomed out");
    assert_eq!(
        body.at_level(1000.0, o.anchor).points().len(),
        p.points.len(),
        "zoomed in"
    );
    // And what it draws zoomed out looks the same.
    let size = (500_u32, 300_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 500.0,
        height: 300.0,
    };
    let camera = Camera {
        center: (500.0, 250.0),
        zoom: 0.5,
        rotation: 0.0,
        settled: true,
    };
    let mut gpu = gpu();
    let shot = shoot(
        &mut gpu,
        WorldView {
            key: 4,
            bounds,
            world: s.clone(),
            camera,
            tiled: false,
        },
        size,
    );
    let full = world();
    full.add(
        p,
        PathStyle::stroke(Gradient::Solid(Color::BLACK), crate::figure::Stroke::round(1.0)),
    );
    // Below the simplification bound, the same line drawn whole.
    let whole = shoot(
        &mut gpu,
        WorldView {
            key: 4,
            bounds,
            world: full.snapshot(),
            camera: Camera { zoom: 0.5, ..camera },
            tiled: false,
        },
        size,
    );
    let (_, _, a) = centroid(&shot);
    let (_, _, b) = centroid(&whole);
    assert!((a - b).abs() / b < 0.02, "simplified ink {a} against {b}");
}

#[test]
fn text_in_a_canvas_is_drawn_from_its_curves_and_as_bars_far_out() {
    let mut text = crate::text::TextSystem::new();
    let w = world();
    w.add_text(super::WorldText::new("Hello canvas", (0.0, 0.0), 10.0));
    // The paint shapes it.
    let picture = super::CanvasPicture {
        world: w.snapshot(),
        camera: Camera::default(),
    };
    crate::chunk::Picture::shape(&picture, &mut text);
    let s = picture.labelled();
    let o = s.object(0).unwrap();
    let super::Body::Text(t) = &o.body else { panic!("text") };
    let shaped = s.labels.get(t).expect("shaped");
    assert_eq!(shaped.glyphs.len(), 12, "a glyph a character");
    assert!(
        shaped.width > 4.0 && shaped.width < 8.0,
        "about half an em a letter: {}",
        shaped.width
    );
    let size = (400_u32, 100_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 400.0,
        height: 100.0,
    };
    let mut glyphs = text.glyphs();
    let mut shoot_text = |gpu: &mut GpuRenderer, camera: Camera| {
        let mut scene = Scene::new(size, 1.0, Some(Color::WHITE));
        scene.push(vec![Item::World(Arc::new(WorldView {
            key: 9,
            bounds,
            world: Arc::clone(&s),
            camera,
            tiled: false,
        }))]);
        let shot = gpu.capture(&scene, None, &mut glyphs).expect("read back");
        gpu.end_frame();
        shot
    };
    let mut gpu = gpu();
    // 20 px an em: curves, the line short enough to stay inside the
    // canvas turned.
    let near = Camera {
        center: (30.0, 6.0),
        zoom: 2.0,
        rotation: 0.0,
        settled: true,
    };
    let (cx, _, sum) = centroid(&shoot_text(&mut gpu, near));
    assert!(sum > 200.0, "letters inked: {sum}");
    assert!((cx - 200.0).abs() < 40.0, "about the middle: {cx}");
    // Turned, about the same ink: edges no longer fall on pixel rows, and
    // a partly covered pixel, blended in linear light and stored as sRGB,
    // reads lighter than its coverage, so the sum drops a little.
    let (_, _, turned) = centroid(&shoot_text(&mut gpu, Camera { rotation: 0.5, ..near }));
    assert!((turned - sum).abs() / sum < 0.2, "turned ink {turned} against {sum}");
    // At 2 px an em: a grey bar, no glyphs.
    let far = Camera { zoom: 0.2, ..near };
    let view = super::plan::View {
        center: far.center,
        k: far.zoom,
        cs: far.turn(),
        origin: (200.0, 50.0),
        cut: [0.0, 0.0, 400.0, 100.0],
    };
    let mut steps = Vec::new();
    super::plan::plan(&s, &view, &mut |_, _| None, &mut steps);
    assert!(
        matches!(steps.as_slice(), [super::plan::Step::Boxes(_)]),
        "a bar: {steps:?}"
    );
    let (_, _, bar) = centroid(&shoot_text(&mut gpu, far));
    assert!(bar > 1.0, "the bar shows");
}

#[test]
fn raster_workers_plan_the_most_urgent_first() {
    use super::planner::{Planner, Request, TileKey};
    let w = mixed();
    let s = w.snapshot();
    let view = super::plan::View {
        center: (0.0, 0.0),
        k: 1.0,
        cs: (1.0, 0.0),
        origin: (0.0, 0.0),
        cut: [0.0, 0.0, 256.0, 256.0],
    };
    let key = |x: i64| TileKey {
        world: s.id,
        scale: 1.0_f64.to_bits(),
        turn: 0,
        phase: [0, 0],
        x,
        y: 0,
    };
    let request = |x: i64| Request {
        key: key(x),
        world: Arc::clone(&s),
        view: super::plan::View {
            center: (x as f64 * 256.0, 0.0),
            ..view
        },
    };
    let mut p = Planner::new(1);
    p.want((0..6).map(request).collect());
    assert!(p.wait_idle(std::time::Duration::from_secs(30)));
    let order: Vec<i64> = p.take().into_iter().map(|(k, _, _)| k.x).collect();
    assert_eq!(order, vec![0, 1, 2, 3, 4, 5], "in the order wanted");
    // What still waits is replaced by what is wanted now. The workers are
    // held while both wants come, so none has taken any of the first: a
    // loaded machine may otherwise run the worker through all 30 before
    // the second want, which is no replacement to test.
    p.hold(true);
    p.want((10..40).map(request).collect());
    p.want(vec![request(99), request(98)]);
    p.hold(false);
    assert!(p.wait_idle(std::time::Duration::from_secs(30)));
    let got: Vec<i64> = p.take().into_iter().map(|(k, _, _)| k.x).collect();
    assert_eq!(got, vec![99, 98], "only the latest want, in its order");
    // A plan is the same wherever it is made.
    let direct = super::planner::plan_tile(&s, &request(1).view);
    assert!(!direct.is_empty());
}

/// Mean channel difference of `a` and `b` over pixels `x0..x1`, `y0..y1`.
fn diff_in(a: &Pixels, b: &Pixels, (x0, y0, x1, y1): (u32, u32, u32, u32)) -> f64 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let (p, q) = (a.pixel(x, y).unwrap(), b.pixel(x, y).unwrap());
            for c in 0..4 {
                sum += f64::from(p[c].abs_diff(q[c]));
                n += 1.0;
            }
        }
    }
    sum / n
}

/// Frames until no canvas rasters: the last one's pixels and the tiles
/// rastered on the way.
fn finish_counting(gpu: &mut GpuRenderer, view: &dyn Fn() -> WorldView, size: (u32, u32)) -> (Pixels, usize) {
    let mut shot = shoot(gpu, view(), size);
    let mut tiles = gpu.canvas_raster().0;
    for _ in 0..2000 {
        if !gpu.raster_pending() {
            break;
        }
        shot = shoot(gpu, view(), size);
        tiles = tiles.saturating_add(gpu.canvas_raster().0);
    }
    assert!(!gpu.raster_pending(), "raster never finished");
    (shot, tiles)
}

#[test]
fn a_dragged_object_draws_live_and_rasters_only_the_tiles_it_touched() {
    // Among 3 000 objects, a red bar in the middle of the order with a
    // translucent blue square above it: lifted and dragged under the
    // square, it must show beneath it, as drawing straight shows it.
    let w = mixed();
    let red = w.add(
        WorldPath::rect(290.0, 290.0, 30.0, 20.0),
        PathStyle::fill(Gradient::Solid(Color::hex(0x00ff_0000))),
    );
    w.add(
        WorldPath::rect(318.0, 284.0, 40.0, 40.0),
        PathStyle::fill(Gradient::Solid(Color::hex(0x0000_00ff).opacity(0.5))),
    );
    let size = (1024_u32, 768_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 1024.0,
        height: 768.0,
    };
    let camera = Camera {
        center: (300.0, 300.0),
        zoom: 1.7,
        rotation: 0.0,
        settled: true,
    };
    let view = |key: u64, tiled: bool| WorldView {
        key,
        bounds,
        world: w.snapshot(),
        camera,
        tiled,
    };
    // Where the bar and the square are on screen, and around.
    let near = (512 - 40, 384 - 40, 512 + 140, 384 + 90);
    let mut gpu = gpu();
    let (_, all) = finish_counting(&mut gpu, &|| view(12, true), size);
    assert!(all >= 12, "the canvas took {all} tiles");
    let check = |gpu: &mut GpuRenderer, what: &str| {
        let tiled = shoot(gpu, view(12, true), size);
        let rastered = gpu.canvas_raster().0;
        let straight = shoot(gpu, view(13, false), size);
        let d = diff_in(&tiled, &straight, near);
        assert!(d < 1.0, "{what}: tiles and live differ from drawing straight by {d}");
        rastered
    };
    // Lifted: the very next frame shows it right (no ghost in the tiles
    // below, which are still of before), drawn live.
    w.lift(red);
    check(&mut gpu, "lifted");
    assert!(gpu.canvas_live().0 >= 1, "drawn live");
    let (_, again) = finish_counting(&mut gpu, &|| view(12, true), size);
    // At most the four tiles of its tiling it touched, and the whole-world tile.
    assert!((1..=5).contains(&again), "lifting rastered {again} tiles of {all}");
    // Dragged: nothing rastered, every frame as drawing straight.
    for step in 0..8 {
        w.translate(red, (5.0, 2.0));
        let rastered = check(&mut gpu, &format!("drag step {step}"));
        assert_eq!(rastered, 0, "a drag frame rasters no tile");
        assert!(!gpu.raster_pending(), "nothing waits for raster while dragging");
    }
    assert!(w.snapshot().live_object(red.0).is_some());
    assert_eq!(
        w.hit((330.0, 302.0), 0.0),
        w.hit((339.0, 305.0), 0.0),
        "hit testing sees it where it is"
    );
    // Landed: the tiles where it lands rastered, then all as before.
    w.land(red);
    check(&mut gpu, "landed");
    let (_, landed) = finish_counting(&mut gpu, &|| view(12, true), size);
    assert!((1..=5).contains(&landed), "landing rastered {landed} tiles");
    assert!(w.lifted().is_empty());
    let tiled = shoot(&mut gpu, view(12, true), size);
    let straight = shoot(&mut gpu, view(13, false), size);
    assert!(diff_in(&tiled, &straight, (0, 0, size.0, size.1)) < 1.0);
}

#[test]
fn a_large_change_shows_all_at_once() {
    // Thousands of objects added across the view: too much to draw live,
    // so the tiles of before show until every visible tile is rastered
    // anew, then the new ones, never a mix.
    let w = mixed();
    let size = (640_u32, 480_u32);
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 640.0,
        height: 480.0,
    };
    let view = || WorldView {
        key: 14,
        bounds,
        world: w.snapshot(),
        camera: Camera {
            center: (300.0, 300.0),
            zoom: 1.7,
            rotation: 0.0,
            settled: true,
        },
        tiled: true,
    };
    let mut gpu = gpu();
    gpu.set_raster_budget(200);
    let before = finish(&mut gpu, &view, size);
    w.extend((0..60).flat_map(|i| {
        (0..60).map(move |j| {
            (
                WorldPath::rect(f64::from(i) * 10.0, f64::from(j) * 10.0, 4.0, 4.0),
                PathStyle::fill(Gradient::Solid(Color::hex(0x0016_a34a))),
            )
        })
    }));
    let mut frames = Vec::new();
    for _ in 0..2000 {
        frames.push(shoot(&mut gpu, view(), size));
        if !gpu.raster_pending() {
            break;
        }
    }
    let after = frames.last().unwrap().clone();
    assert!(frames.len() > 2, "rastered over {} frames", frames.len());
    assert_ne!(before.data(), after.data());
    for (n, f) in frames.iter().enumerate() {
        assert!(
            f.data() == before.data() || f.data() == after.data(),
            "frame {n} mixes tiles of before and after"
        );
    }
}

#[test]
fn objects_too_small_to_draw_keep_their_tone() {
    // Squares of 0.4 units on a unit grid at zoom 1: 0.4 px each, under
    // the drop size. Not drawn they would leave the view white; gathered
    // per pixel they cover 16 % of it, as their area does.
    let w = world();
    w.extend(
        (0..100).flat_map(|i| (0..100).map(move |j| (WorldPath::rect(f64::from(i), f64::from(j), 0.4, 0.4), black()))),
    );
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
    };
    let view = |tiled| WorldView {
        key: 15,
        bounds,
        world: w.snapshot(),
        camera: Camera {
            center: (50.0, 50.0),
            zoom: 1.0,
            rotation: 0.0,
            settled: true,
        },
        tiled,
    };
    let mut gpu = gpu();
    let shot = shoot(&mut gpu, view(false), (100, 100));
    // Each pixel 16 % black (boxes blend as the UI's rects do, in the
    // target's encoding, as Chrome blends).
    let want = 0.16;
    let rows = ink(&shot);
    let mean = rows.iter().flatten().sum::<f64>() / 10_000.0;
    assert!((mean - want).abs() < 0.01, "ink {mean}, want {want}");
    let spread = rows.iter().flatten().fold(0.0_f64, |m, v| m.max((v - mean).abs()));
    assert!(spread < 0.02, "an even tone: {spread}");
    let tiled = finish(&mut gpu, &|| view(true), (100, 100));
    let tmean = ink(&tiled).iter().flatten().sum::<f64>() / 10_000.0;
    assert!((tmean - mean).abs() < 0.01, "tiles {tmean} against {mean}");
}

#[test]
fn text_in_a_canvas_wraps_to_its_width() {
    let mut text = crate::text::TextSystem::new();
    let w = world();
    let content = "The quick brown fox jumps over the lazy dog, again and again and again";
    let para = w.add_text(super::WorldText::new(content, (0.0, 0.0), 10.0).width(120.0));
    let line = w.add_text(super::WorldText::new(content, (0.0, 200.0), 10.0));
    let picture = super::CanvasPicture {
        world: w.snapshot(),
        camera: Camera::default(),
    };
    crate::chunk::Picture::shape(&picture, &mut text);
    let s = picture.labelled();
    let shaped = |id: super::ObjectId| {
        let super::Body::Text(t) = &s.object(id.0).unwrap().body else {
            panic!("text")
        };
        s.labels.get(t).expect("shaped").clone()
    };
    let (p, l) = (shaped(para), shaped(line));
    assert_eq!(l.lines.len(), 1, "unwrapped, one line");
    assert!(p.lines.len() >= 4, "wrapped into {} lines", p.lines.len());
    assert_eq!(p.glyphs.len(), l.glyphs.len(), "the same glyphs, broken into lines");
    // Every line within the width (12 ems), one under the other.
    for (a, b) in p.lines.iter().zip(p.lines.iter().skip(1)) {
        assert!(b[1] >= a[3] - 1e-3, "lines stack: {a:?} {b:?}");
    }
    assert!(p.lines.iter().all(|l| l[2] <= 12.0 + 1e-3), "{:?}", p.lines);
    assert!(p.glyphs.iter().all(|(_, pen, _)| pen.0 < 12.0));
    // Its box holds its ink.
    let o = s.object(para.0).unwrap();
    assert!(
        o.bbox[3] >= p.height * 10.0 && o.bbox[2] >= p.width * 10.0,
        "{:?}",
        o.bbox
    );
    // Near: every glyph from its curves, turned or not; far out, a bar a line.
    for rotation in [0.0, 0.6] {
        let view = super::plan::View {
            center: (60.0, 30.0),
            k: 4.0,
            cs: super::cos_sin(rotation),
            origin: (300.0, 200.0),
            cut: [0.0, 0.0, 600.0, 400.0],
        };
        let mut steps = Vec::new();
        super::plan::plan(&s, &view, &mut |_, _| None, &mut steps);
        let glyphs = steps
            .iter()
            .filter(|s| matches!(s, super::plan::Step::Glyph { .. }))
            .count();
        assert_eq!(glyphs, p.glyphs.len(), "turned {rotation}");
    }
    let far = super::plan::View {
        center: (60.0, 30.0),
        k: 0.2,
        cs: (1.0, 0.0),
        origin: (50.0, 50.0),
        cut: [0.0, 0.0, 100.0, 100.0],
    };
    let mut steps = Vec::new();
    super::plan::plan(&s, &far, &mut |_, _| None, &mut steps);
    let [super::plan::Step::Boxes(bars)] = steps.as_slice() else {
        panic!("bars: {steps:?}")
    };
    // (The one-line copy below is in view too.)
    assert_eq!(bars.len() / super::boxes::BOX, p.lines.len() + 1, "a bar a line");
    // Drawn, it inks within its box.
    let size = (300_u32, 300_u32);
    let mut glyphs = text.glyphs();
    let mut scene = Scene::new(size, 1.0, Some(Color::WHITE));
    scene.push(vec![Item::World(Arc::new(WorldView {
        key: 16,
        bounds: Bounds {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 300.0,
        },
        world: s.clone(),
        camera: Camera {
            center: (60.0, 30.0),
            zoom: 2.0,
            rotation: 0.0,
            settled: true,
        },
        tiled: false,
    }))]);
    let mut gpu = gpu();
    let shot = gpu.capture(&scene, None, &mut glyphs).expect("read back");
    let (cx, cy, sum) = centroid(&shot);
    assert!(sum > 500.0, "inked {sum}");
    assert!((cx - 150.0).abs() < 40.0 && (cy - 150.0).abs() < 60.0, "{cx} {cy}");
}

#[test]
fn snapshots_find_what_a_scan_finds_through_edits() {
    // Adds (boxes, diagonal strokes, triangles), moves, raises, removals
    // and lifts, past the point where the tree is copied again: what a
    // snapshot finds in an area, in order, is what a scan of every object
    // finds; and the object a hit picks (topmost, by the painted shape,
    // past `pick`) is the one a scan of every object by its order key
    // picks with the same shape test, independent of the tree and ranks.
    use crate::figure::{Cap, Stroke};
    let w = world();
    let mut rng = crate::testing::Rng::new(41);
    let mut ids: Vec<super::ObjectId> = Vec::new();
    let mut unit = || f64::from(rng.unit());
    let mut hits = 0_usize;
    for step in 0..3000 {
        let r = unit();
        if ids.len() < 50 || r < 0.35 {
            let (x, y) = (unit() * 1000.0, unit() * 1000.0);
            let (dx, dy) = (unit() * 60.0 - 30.0, unit() * 60.0 - 30.0);
            let kind = unit();
            ids.push(if kind < 0.4 {
                w.add(WorldPath::rect(x, y, 5.0 + dx.abs(), 5.0 + dy.abs()), black())
            } else if kind < 0.7 {
                let cap = [Cap::Butt, Cap::Round, Cap::Square][((kind - 0.4) * 10.0) as usize % 3];
                w.add(
                    WorldPath::new().move_to(x, y).line_to(x + dx, y + dy),
                    PathStyle::stroke(Gradient::Solid(Color::BLACK), Stroke::new(3.0).cap(cap)),
                )
            } else {
                w.add(
                    WorldPath::new()
                        .move_to(x, y)
                        .line_to(x + dx, y)
                        .quad_to(x + dx, y + dy, x, y + dy)
                        .close(),
                    black(),
                )
            });
        } else {
            let at = ((unit() * ids.len() as f64) as usize).min(ids.len() - 1);
            let id = ids[at];
            if r < 0.7 {
                w.translate(id, (unit() * 40.0 - 20.0, unit() * 40.0 - 20.0));
            } else if r < 0.8 {
                let below = ids[((unit() * ids.len() as f64) as usize).min(ids.len() - 1)];
                if below != id {
                    w.raise_above(id, Some(below));
                }
            } else if r < 0.9 {
                w.remove(id);
                ids.swap_remove(at);
            } else if w.lifted().contains(&id) {
                w.land(id);
            } else {
                w.lift(id);
            }
        }
        if step % 250 == 0 || step == 2999 {
            let s = w.snapshot();
            let area = [200.0, 300.0, 700.0, 650.0];
            let found: Vec<u32> = s.drawn(&area).iter().map(|(i, _)| *i).collect();
            let mut scan: Vec<(super::zkey::ZKey, u32)> = ids
                .iter()
                .filter_map(|id| {
                    let o = s.live_object(id.0).or_else(|| s.object(id.0))?;
                    super::aabb::overlaps(&o.bbox, &area).then(|| (o.z.clone(), id.0))
                })
                .collect();
            scan.sort();
            let scan: Vec<u32> = scan.into_iter().map(|(_, i)| i).collect();
            assert_eq!(found, scan, "step {step}");
        }
        // The tree copy's tops, each the greatest rank under it (GPUI's
        // structural check on its bounds tree, here every step).
        if let Err(e) = w.snapshot().base.tops_hold() {
            panic!("step {step}: {e}");
        }
        // Hits at every step, at points near objects (on, beside, inside),
        // some refusing every third id.
        for q in 0..4 {
            let near = ids[((unit() * ids.len() as f64) as usize).min(ids.len() - 1)];
            let s = w.snapshot();
            let Some(o) = s.live_object(near.0).or_else(|| s.object(near.0)) else {
                continue;
            };
            let b = o.bbox;
            let at = (
                b[0] + (b[2] - b[0]) * unit() * 1.2 - (b[2] - b[0]) * 0.1,
                b[1] + (b[3] - b[1]) * unit() * 1.2 - (b[3] - b[1]) * 0.1,
            );
            let slop = if q % 2 == 0 { 0.0 } else { unit() * 3.0 };
            let pick = |id: super::ObjectId| q < 2 || !id.get().is_multiple_of(3);
            let found = w.hit_where(at, slop, pick);
            let mut scan: Vec<(super::zkey::ZKey, u32)> = ids
                .iter()
                .filter_map(|id| {
                    let o = s.live_object(id.0).or_else(|| s.object(id.0))?;
                    (o.takes(at, slop) && pick(*id)).then(|| (o.z.clone(), id.0))
                })
                .collect();
            scan.sort();
            let expected = scan.last().map(|(_, i)| super::ObjectId::new(*i));
            assert_eq!(found, expected, "step {step}: hit at {at:?} within {slop}");
            hits += usize::from(expected.is_some());
        }
    }
    assert!(hits > 2000, "most hits find an object: {hits}");
}

/// The shape test the hit and its referee share, against points worked out
/// by hand: a fill's winding by its rule, a stroke's ends by their caps.
#[test]
fn the_shape_test_follows_winding_and_caps() {
    use crate::figure::{Cap, Stroke};
    let ink = Gradient::Solid(Color::BLACK);
    let w = world();
    // A bow tie: two triangles meeting at (50, 50), one wound each way.
    let tie = w.add(
        WorldPath::new()
            .move_to(0.0, 0.0)
            .line_to(100.0, 100.0)
            .line_to(100.0, 0.0)
            .line_to(0.0, 100.0)
            .close(),
        black(),
    );
    // An open fill closes itself: an L of two lines fills a triangle.
    let open = w.add(
        WorldPath::new()
            .move_to(200.0, 0.0)
            .line_to(300.0, 0.0)
            .line_to(300.0, 100.0),
        black(),
    );
    let square = w.add(
        WorldPath::new().move_to(400.0, 50.0).line_to(500.0, 50.0),
        PathStyle::stroke(ink.clone(), Stroke::new(10.0).cap(Cap::Square)),
    );
    let butt = w.add(
        WorldPath::new().move_to(600.0, 50.0).line_to(700.0, 50.0),
        PathStyle::stroke(ink, Stroke::new(10.0)),
    );
    let s = w.snapshot();
    let o = |id: super::ObjectId| s.object(id.0).unwrap();
    assert!(o(tie).takes((90.0, 50.0), 0.0) && o(tie).takes((10.0, 50.0), 0.0));
    assert!(!o(tie).takes((50.0, 10.0), 0.0) && !o(tie).takes((50.0, 90.0), 0.0));
    assert!(o(open).takes((290.0, 10.0), 0.0) && !o(open).takes((210.0, 90.0), 0.0));
    // Past the square end by 4 (within its 5), and past it by 6.
    assert!(o(square).takes((504.0, 54.0), 0.0) && !o(square).takes((506.0, 50.0), 0.0));
    assert!(o(square).takes((506.0, 50.0), 1.5));
    // Past the butt end by 0.9: only with a slop of 1 (exactly 1 past is
    // the slop's edge, judged either way within rounding).
    assert!(!o(butt).takes((700.9, 50.0), 0.0) && o(butt).takes((700.9, 50.0), 1.0));
    // Beside the butt line: 4 from it (within 5), 6 from it.
    assert!(o(butt).takes((650.0, 54.0), 0.0) && !o(butt).takes((650.0, 56.0), 0.0));
}

/// Text a cold frame's paint shapes is its own: the live paint after it
/// still finds the text unshaped, and the labels it had are as they were.
#[cfg(debug_assertions)]
#[test]
fn a_cold_paint_does_not_shape_text_for_the_live_one() {
    let mut text = crate::text::TextSystem::new();
    let w = world();
    let seen = w.add_text(super::WorldText::new("Seen live", (0.0, 0.0), 10.0));
    let picture = || super::CanvasPicture {
        world: w.snapshot(),
        camera: Camera::default(),
    };
    let body = |s: &super::WorldSnapshot, id: super::ObjectId| {
        let super::Body::Text(t) = &s.object(id.0).unwrap().body else {
            panic!("text")
        };
        Arc::clone(t)
    };
    crate::chunk::Picture::shape(&picture(), &mut text);
    let live = picture().labelled();
    assert!(
        live.labels.get(&body(&live, seen)).is_some(),
        "the live paint shaped it"
    );
    let later = w.add_text(super::WorldText::new("Added since", (0.0, 40.0), 10.0));
    {
        let _cold = crate::engine::ColdFrame::begin();
        let p = picture();
        crate::chunk::Picture::shape(&p, &mut text);
        let cold = p.labelled();
        assert!(
            cold.labels.get(&body(&cold, later)).is_some(),
            "the cold paint shaped it"
        );
    }
    let after = picture().labelled();
    assert!(
        after.labels.get(&body(&after, later)).is_none(),
        "the cold shaping is gone with the cold frame"
    );
    assert!(
        after.labels.get(&body(&after, seen)).is_some(),
        "the live labels are kept"
    );
    assert!(Arc::ptr_eq(&after.labels, &live.labels), "the live labels unchanged");
}

/// A cold paint shapes every text it draws, not only what the live
/// snapshots left unshaped: text the live paint shaped before an edit is
/// in the cold scene, drawn with the glyphs the live one has.
#[cfg(debug_assertions)]
#[test]
fn a_cold_paint_draws_text_the_live_paint_shaped_before_an_edit() {
    let mut text = crate::text::TextSystem::new();
    let w = world();
    let a = w.add_text(super::WorldText::new("Shaped live", (0.0, 0.0), 10.0));
    let picture = || super::CanvasPicture {
        world: w.snapshot(),
        camera: Camera::default(),
    };
    let view = |p: &super::CanvasPicture| {
        let mut out = Vec::new();
        crate::chunk::Picture::draw(
            p,
            Bounds {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 100.0,
            },
            1.0,
            7,
            &mut out,
        );
        let Some(Item::World(v)) = out.pop() else {
            panic!("a world")
        };
        v
    };
    crate::chunk::Picture::shape(&picture(), &mut text);
    // An edit, and the live paint again: A no longer waits to be shaped.
    w.add_text(super::WorldText::new("Added since", (0.0, 40.0), 10.0));
    let p = picture();
    crate::chunk::Picture::shape(&p, &mut text);
    let live = view(&p);
    let cold = crate::engine::in_cold_frame(|| {
        let p = picture();
        crate::chunk::Picture::shape(&p, &mut text);
        view(&p)
    });
    let super::Body::Text(t) = &cold.world.object(a.0).unwrap().body else {
        panic!("text")
    };
    assert!(cold.world.labels.get(t).is_some(), "A is in the cold scene");
    assert!(*cold == *live, "drawn with the same glyphs");
    let bare = super::WorldView {
        world: w.snapshot(),
        ..(*live).clone()
    };
    assert!(bare != *live, "a view is told apart by its text's glyphs");
}

/// A world's snapshot made first in a cold frame is the frame's: the
/// world's cache of it stays empty, its unshaped text as it was.
#[cfg(debug_assertions)]
#[test]
fn a_cold_snapshot_leaves_the_worlds_caches_empty() {
    let w = world();
    w.add_text(super::WorldText::new("Never drawn live", (0.0, 0.0), 10.0));
    let cold = crate::engine::in_cold_frame(|| w.snapshot());
    assert!(cold.unshaped.is_empty(), "the cold paint shapes everything itself");
    w.0.with_untracked(|s| {
        assert!(s.snapshot.with(Option::is_none), "no snapshot cached");
        assert!(s.base.with(Option::is_none), "no base cached");
        assert_eq!(s.unshaped.with(Vec::len), 1, "the text still waits for the live paint");
    });
}

/// Pixel referee seed 5 (class 26): a quadratic turning right back, a
/// round join inside it. The renderer's minus-side round join swept its
/// arc from the wrong end (from, near to, …, near from, to); at a cusp
/// that winding cancelled the other side's and left a hole past the tip,
/// at some scales only. Painted and hit at a sweep of zooms about a point
/// 1.9 past the tip, both take it.
#[test]
fn a_curve_turning_right_back_is_painted_and_hit_past_its_tip() {
    use crate::figure::{Cap, Join, Stroke};
    let src = WorldPath::new()
        .move_to(47.539127349853516, 35.353267669677734)
        .quad_to(
            23.34858253029668,
            105.43818806595627,
            36.632683753967285,
            66.95144939422607,
        );
    let st = PathStyle::stroke(
        Gradient::Solid(Color::BLACK),
        Stroke::new(26.449123).cap(Cap::Square).join(Join::Round),
    );
    let at = (34.5, 83.5);
    let w = world();
    let id = w.add(src, st);
    assert_eq!(w.hit(at, 0.0), Some(id), "the hit at its own scale");
    let mut gpu = gpu();
    let side = 64_u32;
    let mut holes = Vec::new();
    for i in 0..48_u32 {
        let zoom = 0.5 + f64::from(i) * 0.0625;
        let view = WorldView {
            key: u64::from(i),
            bounds: Bounds {
                x: 0.0,
                y: 0.0,
                width: side as f32,
                height: side as f32,
            },
            world: w.snapshot(),
            camera: Camera::default().center(at).zoom(zoom),
            tiled: false,
        };
        let shot = shoot(&mut gpu, view, (side, side));
        // The pixel holding the point: dark where the stroke paints it.
        let c = shot.pixel(side / 2, side / 2).unwrap();
        if c[0] > 128 {
            holes.push((zoom, c));
        }
    }
    assert!(
        holes.is_empty(),
        "painted past the tip at every zoom: holes at {holes:?}"
    );
}

/// How an ancestor of a 200 px canvas shows it (issue 931).
#[derive(Clone, Copy)]
enum Above {
    /// Scaled by 0.5 about its top left.
    Half,
    /// Turned a quarter clockwise about its centre.
    Quarter,
}

/// A 200 px `canvas_editor` under `above`, its camera at the world's
/// origin (the canvas's centre) at zoom 1, one movable 40 unit square
/// around that origin.
fn editor_under(
    above: Above,
) -> (
    crate::Scenario,
    super::World,
    super::ObjectId,
    crate::reactive::Signal<Camera>,
) {
    use crate::element::{IntoElement, div};
    use crate::prelude::*;
    let w = world();
    let card = w.add(WorldPath::rect(-20.0, -20.0, 40.0, 40.0), black());
    let camera = crate::reactive::Signal::new(Camera::default());
    let mut sc = crate::Scenario::measuring(
        move || {
            let d = div().size(200.0);
            let d = match above {
                Above::Half => d.origin(crate::Origin::At([crate::Calc::px(0.0); 2])).scale(0.5),
                Above::Quarter => d.origin(crate::Origin::At([crate::Calc::px(100.0); 2])).rotate(90.0),
            };
            d.child(super::canvas_editor(w, camera, move |id| id == card).size(200.0))
                .into_element()
        },
        400,
        400,
        1.0,
    )
    .expect("mounts");
    sc.settle().expect("settles");
    (sc, w, card, camera)
}

/// Issue 931: a press on a canvas under a scaled ancestor lifts the object
/// drawn under it, and a drag moves it by what the pointer moved in the
/// canvas's own pixels (window pixels halved back), as the window shows it.
#[test]
fn a_drag_on_a_canvas_under_a_scaled_ancestor_moves_what_it_pressed() {
    let (mut sc, w, card, camera) = editor_under(Above::Half);
    // The square's centre, world (0, 0), is the canvas's local (100, 100),
    // shown at window (50, 50); 10 window px right is 20 of its own.
    sc.drag((50.0, 50.0), (60.0, 50.0));
    sc.settle().expect("settles");
    assert_eq!(
        camera.get_untracked().center,
        (0.0, 0.0),
        "the press lifted, not panned"
    );
    assert_eq!(w.hit((30.0, 0.0), 0.0), Some(card), "moved 20 to the right");
    assert_eq!(w.hit((-15.0, 0.0), 0.0), None, "its old left edge is left behind");
}

/// Issue 931: under an ancestor turned a quarter, a drag down the window is
/// a drag along the canvas's own x.
#[test]
fn a_drag_on_a_canvas_under_a_turned_ancestor_moves_along_its_own_axes() {
    let (mut sc, w, card, camera) = editor_under(Above::Quarter);
    // Local (100, 100) is the centre the turn is about; local (120, 100)
    // shows 20 px below it.
    sc.drag((100.0, 100.0), (100.0, 120.0));
    sc.settle().expect("settles");
    assert_eq!(
        camera.get_untracked().center,
        (0.0, 0.0),
        "the press lifted, not panned"
    );
    assert_eq!(w.hit((30.0, -10.0), 0.0), Some(card), "moved 20 along its own x");
    assert_eq!(w.hit((-10.0, 30.0), 0.0), None, "not along the window's y");
}

/// Issue 931: the wheel zooms about the world point the pointer is over
/// where the window shows it, under a scaled ancestor.
#[test]
fn a_wheel_on_a_canvas_under_a_scaled_ancestor_zooms_about_the_pointer() {
    let (mut sc, _w, _card, camera) = editor_under(Above::Half);
    // Window (60, 50) is the canvas's local (120, 100): world (20, 0).
    sc.hover(60.0, 50.0);
    sc.settle().expect("settles");
    assert!(sc.wheel(-240.0), "the canvas takes the wheel");
    sc.settle().expect("settles");
    let c = camera.get_untracked();
    assert!((c.zoom - 2.0).abs() < 1e-9, "zoomed twice: {}", c.zoom);
    let w = c.to_world((120.0, 100.0), (200.0, 200.0));
    assert!(
        (w.0 - 20.0).abs() < 1e-6 && w.1.abs() < 1e-6,
        "kept under the pointer: {w:?}"
    );
}
