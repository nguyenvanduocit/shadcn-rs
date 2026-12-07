//! Figures: vector shapes an element draws in its own box (chart lines, areas, bars,
//! dots, icons): a [`Path`] and the [`PathStyle`] it is painted with
//! (ADR-0017). Coordinates are logical pixels from the element's top left.
//!
//! A path is immutable and shared (`Arc`); its key is a hash of its
//! content, so a path built again with the same points is the same path to
//! the renderer, which keeps what it binned for it. Each curve's Wang
//! constant (its largest second difference) and control-polygon length are
//! kept with it: the renderer bounds, from those and a transform's largest
//! scale, how many segments and tiles the GPU may write.

use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::Arc;

use crate::color::Color;
use crate::geometry::Bounds;
use crate::scene::Gradient;
use crate::style::Corners;

/// A quarter circle's cubic control distance, per unit of radius.
const KAPPA: f32 = 0.552_284_8;

/// Radii `r` of box `b` as used: none below 0, scaled down together where
/// two on a side overlap (CSS Backgrounds 3 §5.5).
fn used(b: Bounds, r: Corners) -> [f32; 4] {
    let r = crate::shape::Shape::Rounded(r).used(b.width, b.height);
    [r.top_left, r.top_right, r.bottom_right, r.bottom_left]
}

/// One step of a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verb {
    /// Starts a subpath at the next point.
    Move,
    /// To the next point.
    Line,
    /// Through the next control point to the point after it.
    Quad,
    /// Through the next two control points to the point after them.
    Cubic,
    /// Back to the subpath's start.
    Close,
}

/// Which points a fill covers, as SVG's `fill-rule`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FillRule {
    /// Fill where signed winding is nonzero.
    #[default]
    NonZero,
    /// Fill where an odd number of contours cover the point.
    EvenOdd,
}

/// One curve of a path in a renderer's terms: its points (two for a line,
/// three for a quadratic, four for a cubic), where it sits in its subpath.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Curve {
    /// Control polygon in traversal order, including the segment endpoints.
    pub points: [[f32; 2]; 4],
    /// 2, 3 or 4 points.
    pub order: u8,
    /// Its largest second difference (0 for a line): Wang's formula's constant.
    pub wang: f32,
    /// Its control polygon's length, which its arc length never exceeds.
    pub length: f32,
}

impl Curve {
    pub(crate) fn new(points: &[[f32; 2]]) -> Self {
        let mut p = [[0.0; 2]; 4];
        for (d, s) in p.iter_mut().zip(points) {
            *d = *s;
        }
        let order = u8::try_from(points.len()).unwrap_or(4);
        let second = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (a[0] - 2.0 * b[0] + c[0]).hypot(a[1] - 2.0 * b[1] + c[1]);
        let wang = match points {
            [a, b, c] => second(*a, *b, *c),
            [a, b, c, d] => second(*a, *b, *c).max(second(*b, *c, *d)),
            _ => 0.0,
        };
        let length = points
            .windows(2)
            .map(|w| match w {
                [a, b] => (b[0] - a[0]).hypot(b[1] - a[1]),
                _ => 0.0,
            })
            .sum();
        Self {
            points: p,
            order,
            wang,
            length,
        }
    }

    /// The first point.
    #[must_use]
    pub fn start(&self) -> [f32; 2] {
        self.points[0]
    }

    /// The last point.
    #[must_use]
    pub fn end(&self) -> [f32; 2] {
        let [a, b, c, d] = self.points;
        match self.order {
            0 | 1 => a,
            2 => b,
            3 => c,
            _ => d,
        }
    }

    /// The point at `t`.
    #[must_use]
    pub fn eval(&self, t: f32) -> [f32; 2] {
        let p = self.points;
        let u = 1.0 - t;
        match self.order {
            2 => [u * p[0][0] + t * p[1][0], u * p[0][1] + t * p[1][1]],
            3 => {
                let (a, b, c) = (u * u, 2.0 * u * t, t * t);
                [
                    a * p[0][0] + b * p[1][0] + c * p[2][0],
                    a * p[0][1] + b * p[1][1] + c * p[2][1],
                ]
            }
            _ => {
                let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                [
                    a * p[0][0] + b * p[1][0] + c * p[2][0] + d * p[3][0],
                    a * p[0][1] + b * p[1][1] + c * p[2][1] + d * p[3][1],
                ]
            }
        }
    }

    /// The part from `t0` to `t1`, as a curve of the same order (de Casteljau).
    #[must_use]
    pub fn segment(&self, t0: f32, t1: f32) -> Self {
        let n = usize::from(self.order);
        let split = |[a, b, c, d]: [[f32; 2]; 4], t: f32| {
            let lerp = |l: [f32; 2], r: [f32; 2]| [l[0] + (r[0] - l[0]) * t, l[1] + (r[1] - l[1]) * t];
            let ab = lerp(a, b);
            let z = [0.0; 2];
            if n == 2 {
                return ([a, ab, z, z], [ab, b, z, z]);
            }
            let bc = lerp(b, c);
            let abc = lerp(ab, bc);
            if n == 3 {
                return ([a, ab, abc, z], [abc, bc, c, z]);
            }
            let cd = lerp(c, d);
            let bcd = lerp(bc, cd);
            let at = lerp(abc, bcd);
            ([a, ab, abc, at], [at, bcd, cd, d])
        };
        let (_, tail) = split(self.points, t0);
        let rest = if t0 < 1.0 { (t1 - t0) / (1.0 - t0) } else { 0.0 };
        let (piece, _) = split(tail, rest.clamp(0.0, 1.0));
        Self::new(piece.get(..n).unwrap_or_default())
    }
}

/// A path's data: its verbs, their points, its bounds, its fill rule and
/// the key it is cached by.
#[derive(Debug, PartialEq)]
pub struct PathData {
    verbs: Vec<Verb>,
    points: Vec<[f32; 2]>,
    /// Min x, min y, max x, max y of every point (so of every curve).
    bounds: [f32; 4],
    fill_rule: FillRule,
    key: u64,
}

/// An immutable path, shared; equal when their content is.
#[derive(Clone, Debug)]
pub struct Path(Arc<PathData>);

impl PartialEq for Path {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || (self.0.key == other.0.key && self.0 == other.0)
    }
}

/// One subpath as curves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Subpath {
    /// Segments in contour traversal order.
    pub curves: Vec<Curve>,
    /// Ended by a close: its end joins its start.
    pub closed: bool,
    /// Where it starts (a subpath of no curves is a point there).
    pub start: [f32; 2],
}

impl Path {
    /// A new path from its first point.
    #[must_use]
    pub fn builder() -> PathBuilder {
        PathBuilder::default()
    }

    /// A rectangle.
    #[must_use]
    pub fn rect(x: f32, y: f32, w: f32, h: f32) -> PathBuilder {
        Self::builder()
            .move_to(x, y)
            .line_to(x + w, y)
            .line_to(x + w, y + h)
            .line_to(x, y + h)
            .close()
    }

    /// A circle, as four cubic arcs.
    #[must_use]
    pub fn circle(cx: f32, cy: f32, r: f32) -> PathBuilder {
        Self::ellipse(cx, cy, r, r)
    }

    /// An ellipse, as four cubic arcs.
    #[must_use]
    pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> PathBuilder {
        let (kx, ky) = (KAPPA * rx, KAPPA * ry);
        Self::builder()
            .move_to(cx + rx, cy)
            .cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry)
            .cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy)
            .cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry)
            .cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy)
            .close()
    }

    /// A rectangle with rounded corners, clockwise from the top left; the
    /// radii scaled down where they overlap, as CSS does (`Shape::used`).
    #[must_use]
    pub fn rounded_rect(b: Bounds, r: Corners) -> PathBuilder {
        Self::rounded_rect_builder(Self::builder(), b, used(b, r))
    }

    fn rounded_rect_builder(p: PathBuilder, b: Bounds, [tl, tr, br, bl]: [f32; 4]) -> PathBuilder {
        let (x0, y0, x1, y1) = (b.x, b.y, b.x + b.width, b.y + b.height);
        let k = 1.0 - KAPPA;
        let mut p = p.move_to(x0 + tl, y0).line_to(x1 - tr, y0);
        if tr > 0.0 {
            p = p.cubic_to(x1 - tr * k, y0, x1, y0 + tr * k, x1, y0 + tr);
        }
        p = p.line_to(x1, y1 - br);
        if br > 0.0 {
            p = p.cubic_to(x1, y1 - br * k, x1 - br * k, y1, x1 - br, y1);
        }
        p = p.line_to(x0 + bl, y1);
        if bl > 0.0 {
            p = p.cubic_to(x0 + bl * k, y1, x0, y1 - bl * k, x0, y1 - bl);
        }
        p = p.line_to(x0, y0 + tl);
        if tl > 0.0 {
            p = p.cubic_to(x0, y0 + tl * k, x0 + tl * k, y0, x0 + tl, y0);
        }
        p.close()
    }

    /// The region between two rounded rectangles (a border), filled even-odd.
    #[must_use]
    pub fn band(outer: Bounds, outer_radius: Corners, inner: Bounds, inner_radius: Corners) -> PathBuilder {
        let p = Self::rounded_rect_builder(Self::builder(), outer, used(outer, outer_radius));
        if inner.is_empty() {
            return p;
        }
        Self::rounded_rect_builder(p, inner, used(inner, inner_radius)).fill_rule(FillRule::EvenOdd)
    }

    /// A box whose corners of radii `r` curve as CSS's `superellipse(k)`
    /// (`Shape::Superellipse`), clockwise from the top left, each corner
    /// traced as the draft's clip-out path traces it.
    #[must_use]
    pub fn superellipse(b: Bounds, r: Corners, k: f32) -> PathBuilder {
        Self::superellipse_builder(Self::builder(), b, used(b, r), k)
    }

    /// The region between two such boxes of one curve (a border), even-odd.
    #[must_use]
    pub fn superellipse_band(
        outer: Bounds,
        outer_radius: Corners,
        inner: Bounds,
        inner_radius: Corners,
        k: f32,
    ) -> PathBuilder {
        let p = Self::superellipse_builder(Self::builder(), outer, used(outer, outer_radius), k);
        if inner.is_empty() {
            return p;
        }
        Self::superellipse_builder(p, inner, used(inner, inner_radius), k).fill_rule(FillRule::EvenOdd)
    }

    fn superellipse_builder(mut p: PathBuilder, b: Bounds, [tl, tr, br, bl]: [f32; 4], k: f32) -> PathBuilder {
        let mut first = true;
        for corner in Self::superellipse_corners(b, [tl, tr, br, bl], k) {
            for [x, y] in corner {
                p = if std::mem::take(&mut first) {
                    p.move_to(x, y)
                } else {
                    p.line_to(x, y)
                };
            }
        }
        p.close()
    }

    /// The same corner samples as the fill contour, with each side running
    /// between the midpoints of the corners at its ends.
    pub(crate) fn superellipse_sides(b: Bounds, r: Corners, k: f32) -> [Self; 4] {
        let [tl, tr, br, bl] = Self::superellipse_corners(b, used(b, r), k);
        [(&tl, &tr), (&tr, &br), (&br, &bl), (&bl, &tl)].map(|(before, after)| {
            let mut points = before
                .clone()
                .skip(before.len() / 2)
                .chain(after.clone().take((after.len() / 2).saturating_add(1)));
            let mut path = Self::builder();
            if let Some([x, y]) = points.next() {
                path = path.move_to(x, y);
            }
            for [x, y] in points {
                path = path.line_to(x, y);
            }
            path.build()
        })
    }

    fn superellipse_corners(
        b: Bounds,
        [tl, tr, br, bl]: [f32; 4],
        k: f32,
    ) -> [impl ExactSizeIterator<Item = [f32; 2]> + Clone; 4] {
        const STEPS: u16 = 24;
        let (x0, y0, x1, y1) = (b.x, b.y, b.x + b.width, b.y + b.height);
        let n = crate::shape::curve_exponent(k);
        // Each corner: its start (on the side before it, clockwise), its end
        // (on the side after), its point, and its inner point.
        let corners = [
            (tl, (x0, y0 + tl), (x0 + tl, y0), (x0, y0), (x0 + tl, y0 + tl)),
            (tr, (x1 - tr, y0), (x1, y0 + tr), (x1, y0), (x1 - tr, y0 + tr)),
            (br, (x1, y1 - br), (x1 - br, y1), (x1, y1), (x1 - br, y1 - br)),
            (bl, (x0 + bl, y1), (x0, y1 - bl), (x0, y1), (x0 + bl, y1 - bl)),
        ];
        corners.map(|(r, start, end, outer, inner)| {
            // The draft's `mapPointToCorner`: about the inner point for a
            // convex curve, about the corner for a concave one.
            let centre = if k >= 0.0 { inner } else { outer };
            (0..if r > 0.0 { STEPS + 1 } else { 1 }).map(move |i| {
                if r <= 0.0 {
                    return [outer.0, outer.1];
                }
                let t = f32::from(i) / f32::from(STEPS);
                let (u, v) = (t.powf(1.0 / n), (1.0 - t).powf(1.0 / n));
                let x = centre.0 + (end.0 - centre.0) * u + (start.0 - centre.0) * v;
                let y = centre.1 + (end.1 - centre.1) * u + (start.1 - centre.1) * v;
                [x, y]
            })
        })
    }

    /// Return the path commands in replay order.
    #[must_use]
    pub fn verbs(&self) -> &[Verb] {
        &self.0.verbs
    }

    /// Return coordinates consumed by the path commands.
    #[must_use]
    pub fn points(&self) -> &[[f32; 2]] {
        &self.0.points
    }

    /// Min x, min y, max x, max y of every point; every curve lies inside.
    #[must_use]
    pub fn bounds(&self) -> [f32; 4] {
        self.0.bounds
    }

    /// Rule used to decide interior coverage.
    #[must_use]
    pub fn fill_rule(&self) -> FillRule {
        self.0.fill_rule
    }

    /// A hash of the content: equal paths have equal keys.
    #[must_use]
    pub fn key(&self) -> u64 {
        self.0.key
    }

    /// Whether the path has no geometry to draw.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.points.is_empty()
    }

    /// The path as subpaths of curves.
    #[must_use]
    pub(crate) fn subpaths(&self) -> Vec<Subpath> {
        let mut out: Vec<Subpath> = Vec::new();
        let mut points = self.0.points.iter().copied();
        let mut current: Option<Subpath> = None;
        let mut pen = [0.0_f32; 2];
        for verb in &self.0.verbs {
            match verb {
                Verb::Move => {
                    out.extend(current.take());
                    pen = points.next().unwrap_or(pen);
                    current = Some(Subpath {
                        curves: Vec::new(),
                        closed: false,
                        start: pen,
                    });
                }
                Verb::Line | Verb::Quad | Verb::Cubic => {
                    let n = match verb {
                        Verb::Line => 1,
                        Verb::Quad => 2,
                        _ => 3,
                    };
                    let mut pts = vec![pen];
                    pts.extend(points.by_ref().take(n));
                    pen = pts.last().copied().unwrap_or(pen);
                    let sub = current.get_or_insert_with(|| Subpath {
                        curves: Vec::new(),
                        closed: false,
                        start: pts.first().copied().unwrap_or_default(),
                    });
                    sub.curves.push(Curve::new(&pts));
                }
                Verb::Close => {
                    if let Some(mut sub) = current.take() {
                        if sub.start != pen {
                            sub.curves.push(Curve::new(&[pen, sub.start]));
                        }
                        sub.closed = true;
                        pen = sub.start;
                        out.push(sub);
                    }
                }
            }
        }
        out.extend(current);
        out
    }

    /// The path cut into dashes along its length: `array` alternates on and
    /// off lengths (repeated twice when odd, as SVG does), starting
    /// `offset` into the pattern. Done once in the path's own space, where a
    /// dash pattern is defined: a zoom scales the dashes with the path.
    #[must_use]
    pub fn dashed(&self, dash: &Dash) -> Self {
        let mut array: Vec<f64> = dash.array.iter().map(|v| f64::from(v.max(0.0))).collect();
        if array.len() % 2 == 1 {
            array.extend_from_within(..);
        }
        let period: f64 = array.iter().sum();
        if !period.is_finite() || period <= 0.0 || !dash.offset.is_finite() {
            return self.clone();
        }
        let mut b = Self::builder().fill_rule(self.fill_rule());
        for sub in self.subpaths() {
            // Where in the pattern the subpath starts.
            let mut phase = f64::from(dash.offset).rem_euclid(period);
            let mut index = 0;
            while phase > 0.0 && phase >= array.get(index).copied().unwrap_or(f64::MAX) {
                phase -= array.get(index).copied().unwrap_or(0.0);
                index = index.saturating_add(1).checked_rem(array.len()).unwrap_or(0);
            }
            let mut left = array.get(index).copied().unwrap_or(0.0) - phase;
            let mut on = index % 2 == 0;
            let mut open = false;
            for c in &sub.curves {
                // The curve as many short chords, their lengths to find t by length.
                let steps = c.dash_steps();
                let mut t0 = 0.0_f32;
                let mut prev = c.start();
                for i in 1..=steps {
                    let t1 = f32::from(i) / f32::from(steps);
                    let p = c.eval(t1);
                    let len = distance(prev, p);
                    if !len.is_finite() {
                        return self.clone();
                    }
                    let mut t = t0;
                    let mut at = 0.0_f64;
                    while len > 0.0 && (at < len || left == 0.0) {
                        if left == 0.0 {
                            if on && array.get(index) == Some(&0.0) {
                                // A zero-length on interval is a stroke with
                                // two caps at the same point, even at an end.
                                let [x, y] = c.eval(t);
                                b = b.move_to(x, y).line_to(x, y);
                            }
                            index = index.saturating_add(1).checked_rem(array.len()).unwrap_or(0);
                            left = array.get(index).copied().unwrap_or(0.0);
                            on = !on;
                            open = false;
                            continue;
                        }
                        let take = (len - at).min(left);
                        let next = at + take;
                        if next <= at {
                            break;
                        }
                        let t_end = t0 + (t1 - t0) * crate::convert::f64_to_f32(next / len);
                        if on && t_end > t {
                            let piece = c.segment(t, t_end);
                            if !open {
                                let s = piece.start();
                                b = b.move_to(s[0], s[1]);
                                open = true;
                            }
                            b = b.curve(&piece);
                        }
                        left -= take;
                        at = next;
                        t = t_end;
                    }
                    t0 = t1;
                    prev = p;
                }
            }
        }
        b.build()
    }

    /// Length in the same chord metric that consumes a dash pattern.
    pub(crate) fn dash_length(&self) -> f64 {
        self.subpaths()
            .iter()
            .flat_map(|sub| &sub.curves)
            .map(|c| {
                let mut prev = c.start();
                let steps = c.dash_steps();
                (1..=steps)
                    .map(|i| {
                        let p = c.eval(f32::from(i) / f32::from(steps));
                        distance(std::mem::replace(&mut prev, p), p)
                    })
                    .sum::<f64>()
            })
            .sum()
    }
}

impl Curve {
    fn dash_steps(&self) -> u16 {
        if self.order == 2 { 1 } else { 64 }
    }
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f64 {
    (f64::from(b[0]) - f64::from(a[0])).hypot(f64::from(b[1]) - f64::from(a[1]))
}

/// Fit the gaps without shortening the marks. Closed contours start in a
/// gap so the seam cannot split a mark into two strokes with end caps.
pub(crate) fn fitted_dash(length: f64, mark: f32, gap: f32, closed: bool) -> Option<Dash> {
    // A pathological aspect ratio or sub-pixel width must not produce an
    // unbounded number of paths. Keep each mark's size and spread them out.
    const MAX_GAPS: f64 = 8192.0;
    let (mark, gap) = (f64::from(mark), f64::from(gap));
    let available = length - if closed { 0.0 } else { mark };
    if !available.is_finite() || available <= mark || !gap.is_finite() || gap <= 0.0 {
        return None;
    }
    let ideal = available / (mark + gap);
    let lower = ideal.floor().clamp(1.0, MAX_GAPS);
    let upper = (lower + 1.0).min(MAX_GAPS);
    let a = available / lower - mark;
    let b = available / upper - mark;
    let fitted = if b > 0.0 && (b - gap).abs() < (a - gap).abs() {
        b
    } else {
        a
    };
    let fitted = crate::convert::f64_to_f32(fitted);
    // Round toward the interior for endpoint dots on an open path.
    let fitted = if mark == 0.0 && !closed {
        fitted.next_down().max(fitted * 0.5)
    } else {
        fitted
    };
    Some(Dash {
        array: vec![crate::convert::f64_to_f32(mark), fitted],
        offset: if closed {
            crate::convert::f64_to_f32(mark) + fitted / 2.0
        } else {
            0.0
        },
    })
}

/// Builds a [`Path`]; [`PathBuilder::fill`] and [`PathBuilder::stroke`]
/// finish it as a [`Figure`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathBuilder {
    verbs: Vec<Verb>,
    points: Vec<[f32; 2]>,
    fill_rule: FillRule,
    open: bool,
    /// The current subpath's start, where a close takes the pen.
    start: [f32; 2],
}

impl PathBuilder {
    /// Append independent contours before building a combined path.
    pub(crate) fn append_contours(mut self, path: &Path) -> Self {
        self.verbs.extend_from_slice(path.verbs());
        self.points.extend_from_slice(path.points());
        self.open = false;
        self
    }

    /// Begin a new contour at the supplied point.
    #[must_use]
    pub fn move_to(mut self, x: f32, y: f32) -> Self {
        self.verbs.push(Verb::Move);
        self.points.push([x, y]);
        self.open = true;
        self.start = [x, y];
        self
    }

    fn ensure_open(&mut self) {
        if !self.open {
            // After a close the pen is back at the subpath's start.
            let at = if self.verbs.last() == Some(&Verb::Close) {
                self.start
            } else {
                self.points.last().copied().unwrap_or_default()
            };
            self.verbs.push(Verb::Move);
            self.points.push(at);
            self.open = true;
            self.start = at;
        }
    }

    /// Append a straight segment ending at the supplied point.
    #[must_use]
    pub fn line_to(mut self, x: f32, y: f32) -> Self {
        self.ensure_open();
        self.verbs.push(Verb::Line);
        self.points.push([x, y]);
        self
    }

    /// Append a quadratic Bézier segment with one control point.
    #[must_use]
    pub fn quad_to(mut self, cx: f32, cy: f32, x: f32, y: f32) -> Self {
        self.ensure_open();
        self.verbs.push(Verb::Quad);
        self.points.extend([[cx, cy], [x, y]]);
        self
    }

    /// Append a cubic Bézier segment with two control points.
    #[must_use]
    pub fn cubic_to(mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) -> Self {
        self.ensure_open();
        self.verbs.push(Verb::Cubic);
        self.points.extend([[c1x, c1y], [c2x, c2y], [x, y]]);
        self
    }

    /// `c` from the pen (its first point is taken to be the pen).
    #[must_use]
    pub(crate) fn curve(self, c: &Curve) -> Self {
        let p = c.points;
        match c.order {
            2 => self.line_to(p[1][0], p[1][1]),
            3 => self.quad_to(p[1][0], p[1][1], p[2][0], p[2][1]),
            _ => self.cubic_to(p[1][0], p[1][1], p[2][0], p[2][1], p[3][0], p[3][1]),
        }
    }

    /// Connect the contour to its starting point and close it.
    #[must_use]
    pub fn close(mut self) -> Self {
        if self.open {
            self.verbs.push(Verb::Close);
            self.open = false;
        }
        self
    }

    /// Select how overlapping contours determine interior coverage.
    #[must_use]
    pub fn fill_rule(mut self, rule: FillRule) -> Self {
        self.fill_rule = rule;
        self
    }

    /// The path, its key and bounds computed.
    #[must_use]
    pub fn build(self) -> Path {
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in &self.points {
            bounds = [
                bounds[0].min(p[0]),
                bounds[1].min(p[1]),
                bounds[2].max(p[0]),
                bounds[3].max(p[1]),
            ];
        }
        if self.points.is_empty() {
            bounds = [0.0; 4];
        }
        let mut h = foldhash::fast::FixedState::with_seed(0x9e37_79b9).build_hasher();
        self.verbs.hash(&mut h);
        self.fill_rule.hash(&mut h);
        for p in &self.points {
            p[0].to_bits().hash(&mut h);
            p[1].to_bits().hash(&mut h);
        }
        Path(Arc::new(PathData {
            verbs: self.verbs,
            points: self.points,
            bounds,
            fill_rule: self.fill_rule,
            key: h.finish(),
        }))
    }

    /// The path filled with `color`.
    #[must_use]
    pub fn fill(self, color: Color) -> Figure {
        Figure {
            path: self.build(),
            style: PathStyle::fill(Gradient::Solid(color)),
        }
    }

    /// The path's outline in `color`, `width` wide, with round caps and
    /// joins (as Lucide's icons and the charts draw theirs).
    #[must_use]
    pub fn stroke(self, color: Color, width: f32) -> Figure {
        Figure {
            path: self.build(),
            style: PathStyle::stroke(Gradient::Solid(color), Stroke::round(width)),
        }
    }
}

/// How an open stroke ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cap {
    /// End the stroke at the path endpoint.
    #[default]
    Butt,
    /// Extend the endpoint with a semicircle of half the stroke width.
    Round,
    /// Extend the endpoint by half the stroke width with a square edge.
    Square,
}

/// How a stroke turns a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Join {
    /// Join edges at their intersection, subject to the miter limit.
    #[default]
    Miter,
    /// Round the outside corner of the stroke.
    Round,
    /// Cut off the outer corner with a straight edge.
    Bevel,
}

/// A dash pattern: on and off lengths, and where in it the path starts.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Dash {
    /// Alternating dash and gap lengths along the path.
    pub array: Vec<f32>,
    /// Starting displacement into the repeating pattern.
    pub offset: f32,
}

impl Dash {
    gui_api!(
        /// Set [`array`](Self::array).
        array: Vec<f32> => [],
        /// Set [`offset`](Self::offset).
        offset: f32 => [const],
    );
}

/// How a path's outline is drawn, as SVG's `stroke-*` properties.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Stroke {
    /// Distance between the two stroke edges.
    pub width: f32,
    /// Shape used at each open endpoint.
    pub cap: Cap,
    /// Shape connecting consecutive stroke segments.
    pub join: Join,
    /// Maximum miter length as a multiple of stroke width.
    pub miter_limit: f32,
    /// Repeating pattern, or a continuous stroke when absent.
    pub dash: Option<Dash>,
}

impl Stroke {
    gui_api!(
        /// Set the stroke width in logical pixels.
        width: f32 => [const],
    );

    /// SVG's defaults: butt caps, miter joins up to 4.
    #[must_use]
    pub fn new(width: f32) -> Self {
        Self {
            width,
            cap: Cap::Butt,
            join: Join::Miter,
            miter_limit: 4.0,
            dash: None,
        }
    }

    /// Round caps and joins.
    #[must_use]
    pub fn round(width: f32) -> Self {
        Self {
            cap: Cap::Round,
            join: Join::Round,
            ..Self::new(width)
        }
    }

    /// Select the treatment of open endpoints.
    #[must_use]
    pub fn cap(mut self, cap: Cap) -> Self {
        self.cap = cap;
        self
    }

    /// Select how adjacent stroke segments meet.
    #[must_use]
    pub fn join(mut self, join: Join) -> Self {
        self.join = join;
        self
    }

    /// Limit the extension of sharp miter joins.
    #[must_use]
    pub fn miter_limit(mut self, limit: f32) -> Self {
        self.miter_limit = limit;
        self
    }

    gui_api!(
        /// Set the dash pattern, or clear it for a continuous stroke.
        dash: Option<Dash> => [],
    );
}

/// Filled, or stroked along its outline.
#[derive(Clone, Debug, PartialEq)]
pub enum Draw {
    /// Paint the interior according to the path's fill rule.
    Fill,
    /// Paint along the contour with the supplied stroke parameters.
    Stroke(Stroke),
}

/// What a path is painted with and how.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PathStyle {
    /// Colour or gradient sampled over the path.
    pub paint: Gradient,
    /// Select whether coverage comes from the interior or the stroke.
    pub draw: Draw,
}

impl PathStyle {
    gui_api!(
        /// Set [`paint`](Self::paint).
        paint: Gradient => [],
        /// Set [`draw`](Self::draw).
        draw: Draw => [],
    );
}

impl PathStyle {
    /// Combine a paint with its coverage rule.
    #[must_use]
    pub fn new(paint: Gradient, draw: Draw) -> Self {
        Self { paint, draw }
    }

    /// Paint the covered interior with the supplied paint.
    #[must_use]
    pub fn fill(paint: Gradient) -> Self {
        Self::new(paint, Draw::Fill)
    }

    /// Paint the stroked outline with the supplied paint.
    #[must_use]
    pub fn stroke(paint: Gradient, stroke: Stroke) -> Self {
        Self::new(paint, Draw::Stroke(stroke))
    }
}

/// A path and how it is painted: what an element of figures draws (`gui::figures`).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Figure {
    /// Geometry in the figure's local coordinate system.
    pub path: Path,
    /// Coverage rule and paint applied to the geometry.
    pub style: PathStyle,
}

impl Figure {
    gui_api!(
        /// Set [`path`](Self::path).
        path: Path => [],
        /// Set [`style`](Self::style).
        style: PathStyle => [],
    );
}

impl Figure {
    /// Pair path geometry with its fill or stroke.
    #[must_use]
    pub fn new(path: Path, style: PathStyle) -> Self {
        Self { path, style }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_content_is_one_path() {
        let a = Path::circle(10.0, 10.0, 4.0).build();
        let b = Path::circle(10.0, 10.0, 4.0).build();
        assert_eq!(a, b);
        assert_eq!(a.key(), b.key());
        assert_ne!(a.key(), Path::circle(10.0, 10.0, 5.0).build().key());
    }

    #[test]
    fn a_close_adds_the_closing_line() {
        let p = Path::builder()
            .move_to(0.0, 0.0)
            .line_to(4.0, 0.0)
            .line_to(4.0, 4.0)
            .close()
            .build();
        let subs = p.subpaths();
        assert_eq!(subs.len(), 1);
        let s = subs.first().expect("a subpath");
        assert!(s.closed);
        assert_eq!(s.curves.len(), 3);
        assert_eq!(s.curves.last().map(Curve::end), Some([0.0, 0.0]));
    }

    #[test]
    fn dashes_cut_by_length() {
        let p = Path::builder().move_to(0.0, 0.0).line_to(10.0, 0.0).build();
        let d = p.dashed(&Dash {
            array: vec![2.0, 3.0],
            offset: 0.0,
        });
        let subs = d.subpaths();
        // On 0–2, 5–7: two dashes.
        assert_eq!(subs.len(), 2, "{subs:?}");
        let ends: Vec<[f32; 2]> = subs
            .iter()
            .map(|s| [s.start[0], s.curves.last().map_or(0.0, |c| c.end()[0])])
            .collect();
        for (got, want) in ends.iter().zip([[0.0, 2.0], [5.0, 7.0]]) {
            assert!(
                (got[0] - want[0]).abs() < 1e-3 && (got[1] - want[1]).abs() < 1e-3,
                "{ends:?}"
            );
        }
    }
}
