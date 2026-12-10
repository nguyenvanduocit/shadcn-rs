//! The outline a path is painted by: the `flatten` and `joins` passes of
//! `path_compute.wgsl` in plain Rust, step for step. Its lines' winding
//! (nonzero, or even-odd for a fill that asks for it) is the coverage the
//! GPU paints; the GPU is held to it within 1/255 a pixel
//! (`paths_are_covered_within_one_level_of_the_exact_area`), and the
//! canvas hit tests a point against it (class 26: one painted shape, not a
//! second derivation of flattening, caps, joins and dashes).

use super::{
    C_DOT, C_END_CAP, C_JOIN_IN, C_START_CAP, CurveInfo, FIX, Record, StrokeParams, TILE, TOLERANCE, TileRect,
    line_bounds, records, scales, segment_bound,
};
use crate::convert::{f32_to_u32, i32_to_f32, u32_to_f32};
use crate::figure::{Cap, Draw, Join, Path, PathStyle, Stroke};

/// The longest piece a line is cut into, device pixels.
const PIECE: f32 = 64.0;

type V = [f32; 2];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: V) -> V {
    mul(a, 1.0 / len(a))
}
fn left_normal(u: V) -> V {
    [-u[1], u[0]]
}
fn rotate(v: V, a: f32) -> V {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}
/// `i / n` as a float.
fn ratio(i: u32, n: u32) -> f32 {
    u32_to_f32(i) / u32_to_f32(n)
}

/// One job as the passes see it.
struct Job {
    m: [f32; 6],
    rect: TileRect,
    stroke: Option<StrokeParams>,
}

impl Job {
    fn apply(&self, p: V) -> V {
        super::apply(self.m, p)
    }

    /// Its stroke, or the shaders' default when it fills.
    fn stroke(&self) -> StrokeParams {
        self.stroke.unwrap_or_else(|| StrokeParams::new(&Stroke::new(1.0), 1.0))
    }
}

struct Out<'a> {
    job: &'a Job,
    lines: &'a mut Vec<[f32; 4]>,
    count: u32,
    bound: u32,
}

fn snap(p: V) -> V {
    [(p[0] * FIX).round() / FIX, (p[1] * FIX).round() / FIX]
}

fn put(out: &mut Out<'_>, a: V, b: V) {
    if a == b {
        return;
    }
    if out.count < out.bound {
        out.lines.push([a[0], a[1], b[0], b[1]]);
        out.count = out.count.saturating_add(1);
    }
}

fn pieces(out: &mut Out<'_>, a: V, b: V) {
    let d = sub(b, a);
    let n = f32_to_u32((d[0].abs().max(d[1].abs()) / PIECE).ceil().max(1.0));
    let mut prev = snap(a);
    for i in 1..=n {
        let next = if i == n {
            snap(b)
        } else {
            snap(add(a, mul(d, ratio(i, n))))
        };
        put(out, prev, next);
        prev = next;
    }
}

/// Line `a`–`b` cut to the job's tiles: above, below and right of them
/// dropped, left of them moved onto their left edge (so a point inside
/// keeps the winding the line gave it).
fn emit(out: &mut Out<'_>, a_in: V, b_in: V) {
    let r = out.job.rect;
    let x0 = i32_to_f32(r.x0) * TILE;
    let y0 = i32_to_f32(r.y0) * TILE;
    let x1 = x0 + u32_to_f32(r.w) * TILE;
    let y1 = y0 + u32_to_f32(r.h) * TILE;
    let left = x0 - 1.0 / FIX;
    let top = y0 - 1.0 / FIX;
    let (mut a, mut b) = (a_in, b_in);
    if a[1].max(b[1]) < top || a[1].min(b[1]) > y1 {
        return;
    }
    if a[1] < top {
        a = [a[0] + (b[0] - a[0]) * (top - a[1]) / (b[1] - a[1]), top];
    } else if a[1] > y1 {
        a = [a[0] + (b[0] - a[0]) * (y1 - a[1]) / (b[1] - a[1]), y1];
    }
    if b[1] < top {
        b = [b[0] + (a[0] - b[0]) * (top - b[1]) / (a[1] - b[1]), top];
    } else if b[1] > y1 {
        b = [b[0] + (a[0] - b[0]) * (y1 - b[1]) / (a[1] - b[1]), y1];
    }
    if a[0].min(b[0]) >= x1 {
        return;
    }
    if a[0] > x1 {
        a = [x1, a[1] + (b[1] - a[1]) * (x1 - a[0]) / (b[0] - a[0])];
    }
    if b[0] > x1 {
        b = [x1, b[1] + (a[1] - b[1]) * (x1 - b[0]) / (a[0] - b[0])];
    }
    if a[0] < left && b[0] < left {
        pieces(out, [left, a[1]], [left, b[1]]);
        return;
    }
    if a[0] < left {
        let c = [left, a[1] + (b[1] - a[1]) * (left - a[0]) / (b[0] - a[0])];
        pieces(out, [left, a[1]], c);
        pieces(out, c, b);
        return;
    }
    if b[0] < left {
        let c = [left, b[1] + (a[1] - b[1]) * (left - b[0]) / (a[0] - b[0])];
        pieces(out, a, c);
        pieces(out, c, [left, b[1]]);
        return;
    }
    pieces(out, a, b);
}

/// The curve of `order` points `p` at `t`.
fn eval(p: &[V; 4], order: u32, t: f32) -> V {
    let u = 1.0 - t;
    match order {
        2 => add(mul(p[0], u), mul(p[1], t)),
        3 => add(add(mul(p[0], u * u), mul(p[1], 2.0 * u * t)), mul(p[2], t * t)),
        _ => add(
            add(mul(p[0], u * u * u), mul(p[1], 3.0 * u * u * t)),
            add(mul(p[2], 3.0 * u * t * t), mul(p[3], t * t * t)),
        ),
    }
}

/// The last of the curve's `order` points.
fn last_point(p: &[V; 4], order: u32) -> V {
    match order {
        2 => p[1],
        3 => p[2],
        _ => p[3],
    }
}

/// Wang's formula: the segments that keep the curve within `tol`.
fn wang(p: &[V; 4], order: u32, tol: f32) -> u32 {
    match order {
        3 => {
            let m = len(add(sub(p[0], mul(p[1], 2.0)), p[2]));
            f32_to_u32((0.25 * m / tol).sqrt().ceil().max(1.0))
        }
        4 => {
            let m = len(add(sub(p[0], mul(p[1], 2.0)), p[2])).max(len(add(sub(p[1], mul(p[2], 2.0)), p[3])));
            f32_to_u32((0.75 * m / tol).sqrt().ceil().max(1.0))
        }
        _ => 1,
    }
}

/// The sides at `p` turning from normal `n0` to `n1`: on the inside the
/// two ends meet at `p`; outside, the join.
#[expect(clippy::too_many_arguments, reason = "as the shader's `connect`")]
fn connect(out: &mut Out<'_>, p: V, n0: V, n1: V, side: f32, from: V, to: V, round_only: bool) {
    let s = out.job.stroke();
    let h = s.half;
    let cross = n0[0] * n1[1] - n0[1] * n1[0];
    let back = cross.abs() < 1e-6 && dot(n0, n1) < 0.0;
    // A turn right back is outer on the plus side only, whatever sign
    // its rounded cross has: both sides outer would sweep a second half
    // disc back through the stroke and cancel the winding past the tip.
    let outer = if back { side > 0.0 } else { cross * side < 0.0 };
    if !outer {
        let c = out.job.apply(p);
        emit(out, from, c);
        emit(out, c, to);
        return;
    }
    let join = if round_only { Join::Round } else { s.join };
    let a = mul(n0, side);
    let b = mul(n1, side);
    match join {
        Join::Miter => {
            let cosine = dot(a, b).clamp(-1.0, 1.0);
            let ratio = 1.0 / ((1.0 + cosine) * 0.5).max(1e-12).sqrt();
            if ratio <= s.miter_limit {
                let m = out.job.apply(add(p, mul(add(a, b), h / (1.0 + cosine))));
                emit(out, from, m);
                emit(out, m, to);
                return;
            }
            emit(out, from, to);
        }
        Join::Bevel => emit(out, from, to),
        Join::Round => {
            if back {
                half_turn(out, p, a, [a[1], -a[0]], from, to);
            } else if side > 0.0 {
                arc(out, p, a, b, from, to);
            } else {
                // The minus side runs from n1 to n0: `from` lies at b.
                arc(out, p, b, a, from, to);
            }
        }
    }
}

fn arc(out: &mut Out<'_>, p: V, a: V, b: V, from: V, to: V) {
    let s = out.job.stroke();
    let angle = (a[0] * b[1] - a[1] * b[0]).atan2(dot(a, b));
    let steps = f32_to_u32((angle.abs() / s.theta).ceil()).clamp(1, s.arc_bound);
    let mut prev = from;
    for i in 1..steps {
        let q = out.job.apply(add(p, mul(rotate(a, angle * ratio(i, steps)), s.half)));
        emit(out, prev, q);
        prev = q;
    }
    emit(out, prev, to);
}

fn half_turn(out: &mut Out<'_>, p: V, a: V, toward: V, from: V, to: V) {
    let s = out.job.stroke();
    let pi = std::f32::consts::PI;
    let sense = (a[0] * toward[1] - a[1] * toward[0]).signum();
    let steps = f32_to_u32((pi / s.theta).ceil()).clamp(2, s.arc_bound);
    let mut prev = from;
    for i in 1..steps {
        let q = out
            .job
            .apply(add(p, mul(rotate(a, sense * pi * ratio(i, steps)), s.half)));
        emit(out, prev, q);
        prev = q;
    }
    emit(out, prev, to);
}

/// What `flatten` leaves for `joins`: ends and directions.
#[derive(Clone, Copy, Default)]
struct Head {
    start_plus: V,
    start_minus: V,
    tail_plus: V,
    tail_minus: V,
    start: V,
    end: V,
    first_u: V,
    last_u: V,
    has: bool,
}

fn flatten(job: &Job, rec: &Record, info: &CurveInfo, s: f32, lines: &mut Vec<[f32; 4]>) -> Head {
    let (a_slots, _) = line_bounds(info, s, job.stroke.as_ref());
    let mut out = Out {
        job,
        lines,
        count: 0,
        bound: a_slots,
    };
    let order = rec.order;
    let l = rec.points;
    let d = l.map(|p| job.apply(p));
    let n = wang(&d, order, TOLERANCE).clamp(1, segment_bound(info, s));
    let mut head = Head::default();
    let Some(st) = job.stroke else {
        let end = last_point(&d, order);
        let mut prev = d[0];
        for i in 1..=n {
            let next = if i == n { end } else { eval(&d, order, ratio(i, n)) };
            emit(&mut out, prev, next);
            prev = next;
        }
        return head;
    };
    let h = st.half;
    let lend = last_point(&l, order);
    let a = l[0];
    let mut b = if n == 1 { lend } else { eval(&l, order, ratio(1, n)) };
    let mut u = sub(b, a);
    let has = len(u) > 0.0;
    if has {
        u = norm(u);
    }
    let first_u = u;
    let mut start_plus = job.apply(add(a, mul(left_normal(u), h)));
    let mut start_minus = job.apply(sub(a, mul(left_normal(u), h)));
    head.start_plus = start_plus;
    head.start_minus = start_minus;
    for i in 1..=n {
        let mut c = b;
        let mut v = u;
        if i < n {
            let next = i.saturating_add(1);
            c = if next == n {
                lend
            } else {
                eval(&l, order, ratio(next, n))
            };
            let w = sub(c, b);
            if len(w) > 0.0 {
                v = norm(w);
            }
        }
        let n0 = left_normal(u);
        let n1 = left_normal(v);
        let joint = i < n && u != v;
        let (end_plus, end_minus, next_plus, next_minus);
        if joint && dot(n0, n1) >= st.smooth {
            let m = mul(add(n0, n1), h / (1.0 + dot(n0, n1)));
            end_plus = job.apply(add(b, m));
            end_minus = job.apply(sub(b, m));
            next_plus = end_plus;
            next_minus = end_minus;
        } else {
            end_plus = job.apply(add(b, mul(n0, h)));
            end_minus = job.apply(sub(b, mul(n0, h)));
            next_plus = job.apply(add(b, mul(n1, h)));
            next_minus = job.apply(sub(b, mul(n1, h)));
        }
        emit(&mut out, start_plus, end_plus);
        emit(&mut out, end_minus, start_minus);
        if joint && dot(n0, n1) < st.smooth {
            connect(&mut out, b, n0, n1, 1.0, end_plus, next_plus, true);
            connect(&mut out, b, n0, n1, -1.0, next_minus, end_minus, true);
        }
        if i == n {
            head.tail_plus = end_plus;
            head.tail_minus = end_minus;
        }
        start_plus = next_plus;
        start_minus = next_minus;
        b = c;
        u = v;
    }
    head.start = l[0];
    head.end = lend;
    head.first_u = first_u;
    head.last_u = u;
    head.has = has;
    head
}

fn joins(job: &Job, rec: &Record, info: &CurveInfo, s: f32, heads: &[Head], me: usize, lines: &mut Vec<[f32; 4]>) {
    let Some(st) = job.stroke else { return };
    let (_, b_slots) = line_bounds(info, s, job.stroke.as_ref());
    let mut out = Out {
        job,
        lines,
        count: 0,
        bound: b_slots,
    };
    let h = st.half;
    let Some(head) = heads.get(me).copied() else { return };
    let p = head.start;
    let u = head.first_u;
    if rec.flags & C_DOT != 0 {
        let p = rec.points[0];
        match st.cap {
            Cap::Round => {
                let a = [0.0, 1.0];
                let s0 = job.apply(add(p, mul(a, h)));
                let e = job.apply(sub(p, mul(a, h)));
                half_turn(&mut out, p, a, [-1.0, 0.0], s0, e);
                half_turn(&mut out, p, mul(a, -1.0), [1.0, 0.0], e, s0);
            }
            Cap::Square => {
                let [c0, c1, c2, c3] = [[-h, -h], [h, -h], [h, h], [-h, h]].map(|o| job.apply(add(p, o)));
                emit(&mut out, c0, c1);
                emit(&mut out, c1, c2);
                emit(&mut out, c2, c3);
                emit(&mut out, c3, c0);
            }
            Cap::Butt => {}
        }
        return;
    }
    if !head.has {
        return;
    }
    if rec.flags & C_JOIN_IN != 0 {
        let prev = usize::try_from(rec.prev)
            .ok()
            .and_then(|i| heads.get(i))
            .copied()
            .unwrap_or_default();
        let pu = prev.last_u;
        connect(
            &mut out,
            p,
            left_normal(pu),
            left_normal(u),
            1.0,
            prev.tail_plus,
            head.start_plus,
            false,
        );
        connect(
            &mut out,
            p,
            left_normal(pu),
            left_normal(u),
            -1.0,
            head.start_minus,
            prev.tail_minus,
            false,
        );
    } else if rec.flags & C_START_CAP != 0 {
        let n = left_normal(u);
        match st.cap {
            Cap::Round => half_turn(
                &mut out,
                p,
                mul(n, -1.0),
                mul(u, -1.0),
                head.start_minus,
                head.start_plus,
            ),
            Cap::Square => {
                let a = job.apply(sub(sub(p, mul(n, h)), mul(u, h)));
                let b = job.apply(sub(add(p, mul(n, h)), mul(u, h)));
                emit(&mut out, head.start_minus, a);
                emit(&mut out, a, b);
                emit(&mut out, b, head.start_plus);
            }
            Cap::Butt => emit(&mut out, head.start_minus, head.start_plus),
        }
    }
    if rec.flags & C_END_CAP != 0 {
        let e = head.end;
        let v = head.last_u;
        let n = left_normal(v);
        match st.cap {
            Cap::Round => half_turn(&mut out, e, n, v, head.tail_plus, head.tail_minus),
            Cap::Square => {
                let a = job.apply(add(add(e, mul(n, h)), mul(v, h)));
                let b = job.apply(add(sub(e, mul(n, h)), mul(v, h)));
                emit(&mut out, head.tail_plus, a);
                emit(&mut out, a, b);
                emit(&mut out, b, head.tail_minus);
            }
            Cap::Butt => emit(&mut out, head.tail_plus, head.tail_minus),
        }
    }
}

/// The lines `flatten` and `joins` make of `path` drawn with `style`
/// through `m` (binned coordinates, device pixels), cut to tile rectangle
/// `rect` (left of it moved onto its left edge), dashed first as the
/// renderer dashes.
#[must_use]
pub(crate) fn lines(path: &Path, style: &PathStyle, m: [f32; 6], rect: TileRect) -> Vec<[f32; 4]> {
    let (s, _) = scales(m);
    let stroke = match &style.draw {
        Draw::Fill => None,
        Draw::Stroke(st) => Some(StrokeParams::new(st, s)),
    };
    let dashed = match &style.draw {
        Draw::Stroke(st) => st.dash.as_ref().map(|d| path.dashed(d)),
        Draw::Fill => None,
    };
    let path = dashed.as_ref().unwrap_or(path);
    let job = Job { m, rect, stroke };
    let recs = records(path, stroke.is_some());
    let mut out = Vec::new();
    let heads: Vec<Head> = recs.iter().map(|(r, i)| flatten(&job, r, i, s, &mut out)).collect();
    for (k, (r, i)) in recs.iter().enumerate() {
        joins(&job, r, i, s, &heads, k, &mut out);
    }
    out
}
