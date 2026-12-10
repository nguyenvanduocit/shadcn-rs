//! The path passes of `path_compute.wgsl` and the coverage of
//! `path_render.wgsl` in plain Rust, step for step, for the tests to hold
//! the GPU to; and an oracle in `f64` that needs no tiles at all: the exact
//! area each line leaves to its right in a pixel, summed over every line,
//! the fill rule applied. The `flatten` and `joins` passes are
//! [`super::outline`], which the canvas hit shares.
#![expect(
    clippy::as_conversions,
    clippy::arithmetic_side_effects,
    reason = "a transcription of the shaders, whose integer and float steps it repeats"
)]

use super::TileRect;
use crate::figure::FillRule;

use super::{FIX, TILE};

pub(crate) use super::outline::lines;

const TILE_FIX: i32 = (TILE * FIX) as i32;
const NO_EDGE: f32 = -1.0e30;

/// One tile as the binning passes leave it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tile {
    pub backdrop: i32,
    /// Lines, where each crosses the tile's left edge (or `NO_EDGE`), and
    /// the least x of its part right of that edge, sorted by it.
    pub entries: Vec<([f32; 4], f32, f32)>,
}

pub(crate) struct Binned {
    pub rect: TileRect,
    pub tiles: Vec<Tile>,
    pub even_odd: bool,
}

fn floor_div(a: i32, b: i32) -> i32 {
    a.div_euclid(b)
}

fn edge_y(l: [f32; 4], x: f32, r: i32) -> f32 {
    let top = r as f32 * TILE;
    let y = if l[2] != l[0] {
        l[1] + (l[3] - l[1]) * (x - l[0]) / (l[2] - l[0])
    } else {
        l[1]
    };
    y.clamp(top, top + TILE)
}

/// The tiles line `l` passes, with where it enters each across its left
/// edge, and the winding it adds to tile rows: `count` and `write`'s walk.
fn walk(l: [f32; 4], mut visit: impl FnMut(i32, i32, f32), mut backdrop: impl FnMut(i32, i32, i32)) {
    let x0 = (l[0] * FIX).round() as i32;
    let y0 = (l[1] * FIX).round() as i32;
    let x1 = (l[2] * FIX).round() as i32;
    let y1 = (l[3] * FIX).round() as i32;
    let (dx, dy) = (x1 - x0, y1 - y0);
    let mut c = floor_div(x0, TILE_FIX);
    let mut r = floor_div(y0, TILE_FIX);
    let ce = floor_div(x1, TILE_FIX);
    let re = floor_div(y1, TILE_FIX);
    let sx = dx.signum();
    let sy = dy.signum();
    let mut edge = NO_EDGE;
    for _ in 0..64 {
        let done = c == ce && r == re;
        let mut go_x = false;
        if !done {
            if c == ce {
                go_x = false;
            } else if r == re {
                go_x = true;
            } else {
                let nx = if sx > 0 { (c + 1) * TILE_FIX } else { c * TILE_FIX };
                let ny = if sy > 0 { (r + 1) * TILE_FIX } else { r * TILE_FIX };
                go_x = (nx - x0).abs() * dy.abs() <= (ny - y0).abs() * dx.abs();
            }
        }
        let mut here = edge;
        if !done && go_x && sx < 0 {
            here = edge_y(l, c as f32 * TILE, r);
        }
        visit(c, r, here);
        if done {
            break;
        }
        edge = NO_EDGE;
        if go_x {
            if sx > 0 {
                c += 1;
                edge = edge_y(l, c as f32 * TILE, r);
            } else {
                c -= 1;
            }
        } else if sy > 0 {
            r += 1;
            backdrop(c, r, 1);
        } else {
            backdrop(c, r, -1);
            r -= 1;
        }
    }
}

/// `count`, `scan`, `write` and `compact`'s sort: the tiles of `rect`.
pub(crate) fn bin(lines: &[[f32; 4]], rect: TileRect, rule: FillRule) -> Binned {
    let (w, h) = (rect.w as i32, rect.h as i32);
    let mut tiles = vec![Tile::default(); (rect.w * rect.h) as usize];
    let index = |c: i32, r: i32| {
        let (tx, ty) = (c - rect.x0, r - rect.y0);
        (tx >= 0 && ty >= 0 && tx < w && ty < h).then(|| (ty * w + tx) as usize)
    };
    let mut deltas = vec![0_i32; tiles.len()];
    for l in lines {
        if l[0] == l[2] && l[1] == l[3] {
            continue;
        }
        let mut visits = Vec::new();
        walk(
            *l,
            |c, r, e| visits.push((c, r, e)),
            |c, r, d| {
                let col = (c + 1).max(rect.x0);
                if let Some(i) = index(col, r) {
                    deltas[i] += d;
                }
            },
        );
        for (c, r, e) in visits {
            if let Some(i) = index(c, r) {
                let left = c as f32 * TILE;
                tiles[i].entries.push((*l, e, l[0].min(l[2]).max(left)));
            }
        }
    }
    for row in 0..h {
        let mut winding = 0;
        for col in 0..w {
            let i = (row * w + col) as usize;
            winding += deltas[i];
            tiles[i].backdrop = winding;
        }
    }
    for t in &mut tiles {
        t.entries.sort_by(|a, b| a.2.total_cmp(&b.2));
    }
    Binned {
        rect,
        tiles,
        even_odd: rule == FillRule::EvenOdd,
    }
}

fn right_area(u: f32) -> f32 {
    if u <= 0.0 {
        u
    } else if u >= 1.0 {
        0.5
    } else {
        u - 0.5 * u * u
    }
}

fn line_area(l: [f32; 4], px: f32, py: f32) -> f32 {
    let (mut a, mut b) = ([l[0], l[1]], [l[2], l[3]]);
    if a[1] == b[1] || (a[0] < 0.0 && b[0] < 0.0) {
        return 0.0;
    }
    if a[0] < 0.0 {
        a = [0.0, a[1] + (b[1] - a[1]) * (0.0 - a[0]) / (b[0] - a[0])];
    } else if b[0] < 0.0 {
        b = [0.0, b[1] + (a[1] - b[1]) * (0.0 - b[0]) / (a[0] - b[0])];
    }
    let d = (b[1] - a[1]).signum();
    let ya = a[1].min(b[1]).max(py);
    let yb = a[1].max(b[1]).min(py + 1.0);
    if yb <= ya {
        return 0.0;
    }
    let inv = (b[0] - a[0]) / (b[1] - a[1]);
    let xa = a[0] + (ya - a[1]) * inv - px;
    let xb = a[0] + (yb - a[1]) * inv - px;
    let avg = if (xb - xa).abs() > 1e-6 {
        (right_area(xb) - right_area(xa)) / (xb - xa)
    } else {
        (1.0 - 0.5 * (xa + xb)).clamp(0.0, 1.0)
    };
    d * (yb - ya) * avg
}

/// `path_render.wgsl`'s coverage of pixel (`x`, `y`) (binned coordinates).
pub(crate) fn coverage(b: &Binned, x: i32, y: i32) -> f32 {
    let (c, r) = (floor_div(x, 16), floor_div(y, 16));
    let (tx, ty) = (c - b.rect.x0, r - b.rect.y0);
    if tx < 0 || ty < 0 || tx >= b.rect.w as i32 || ty >= b.rect.h as i32 {
        return 0.0;
    }
    let tile = &b.tiles[(ty * b.rect.w as i32 + tx) as usize];
    let origin = [c as f32 * TILE, r as f32 * TILE];
    let px = (x - c * 16) as f32;
    let py = (y - r * 16) as f32;
    let mut acc = tile.backdrop as f32;
    for (l, e, min_x) in &tile.entries {
        if min_x - origin[0] >= px + 1.0 {
            break;
        }
        let l = [l[0] - origin[0], l[1] - origin[1], l[2] - origin[0], l[3] - origin[1]];
        if *e > -1.0e29 {
            let s = -(l[2] - l[0]).signum();
            acc += s * (py + 1.0 - (e - origin[1])).clamp(0.0, 1.0);
        }
        acc += line_area(l, px, py);
    }
    rule(f64::from(acc), b.even_odd) as f32
}

fn rule(acc: f64, even_odd: bool) -> f64 {
    if even_odd {
        (acc - 2.0 * (0.5 * acc).round()).abs()
    } else {
        acc.abs().min(1.0)
    }
}

/// The oracle: in `f64`, with no tiles, the area pixel (`x`, `y`) has right
/// of each line (signed by its direction), summed, the fill rule applied.
pub(crate) fn exact(lines: &[[f32; 4]], x: i32, y: i32, even_odd: bool) -> f64 {
    let (px, py) = (f64::from(x), f64::from(y));
    let mut acc = 0.0;
    for l in lines {
        let [ax, ay, bx, by] = l.map(f64::from);
        if ay == by {
            continue;
        }
        let d = (by - ay).signum();
        let (y0, y1) = (ay.min(by).max(py), ay.max(by).min(py + 1.0));
        if y1 <= y0 {
            continue;
        }
        let at = |yy: f64| ax + (bx - ax) * (yy - ay) / (by - ay);
        // ∫ clamp(px + 1 − x(y), 0, 1) dy over [y0, y1], exactly: x(y) is
        // linear, so split where it crosses px and px + 1.
        let mut cuts = vec![y0, y1];
        for xx in [px, px + 1.0] {
            if bx != ax {
                let yy = ay + (by - ay) * (xx - ax) / (bx - ax);
                if yy > y0 && yy < y1 {
                    cuts.push(yy);
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        let g = |xx: f64| (px + 1.0 - xx).clamp(0.0, 1.0);
        let mut area = 0.0;
        for w in cuts.windows(2) {
            let (s, e) = (w[0], w[1]);
            // Linear on each piece: the trapezoid rule is exact.
            area += (e - s) * (g(at(s)) + g(at(e))) / 2.0;
        }
        acc += d * area;
    }
    rule(acc, even_odd)
}
