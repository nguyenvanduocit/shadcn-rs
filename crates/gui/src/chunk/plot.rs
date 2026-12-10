//! Plots (ADR-0018): series of points owned by a [`crate::Scope`], and an
//! element that draws marks of them as GPU data chunks.
//!
//! ```ignore
//! let s = series();
//! s.append(&xs, &ys);
//! plot().x(0, 1_000).y_auto().mark(line(s).color(c)).build().width(pct(100.0)).height(256.0)
//! ```
//!
//! A [`Series`] is a `Copy` handle as a [`Signal`] is: appending to it
//! uploads only the new points and records only the plots that read it.
//! A plot's view (`x`, `y`) is a value or a closure bound to signals; its
//! y can follow the visible points ([`YAuto`], O(log n) through the
//! series' min/max tree). Hovering a plot finds the point under the
//! pointer on the CPU from the same tree when the pointer or mounted plot changes.

use std::hash::{BuildHasher, Hash, Hasher};
use std::rc::Rc;

use super::series::{SeriesSnapshot, SeriesState};
use super::{
    BarParams, Bars, CandleParams, Candles, ChunkKind, DataItem, Drawing, GridSnapshot, Heatmap, HeatmapParams, KindId,
    LineCurve, LineDash, LineJoin, LineParams, Lines, MarkView, Picture, Scatter, ScatterParams, Source, Words,
};
use crate::color::Color;
use crate::element::{Drawn, drawing};
use crate::geometry::Bounds;
use crate::reactive::Signal;
use crate::scene::Item;
use crate::value::{IntoValue, Value};

/// A series of points: x (whole units of the caller's choosing: indices,
/// milliseconds, nanoseconds) never going back, y a float; a y that is not
/// finite is a gap. Owned by the scope it was made in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Series(Signal<SeriesState>);

/// A series keeping every point it is given.
#[must_use]
pub fn series() -> Series {
    Series(Signal::new(SeriesState::new(None, false)))
}

impl Series {
    /// A series keeping about the last `n` points: older ones go a whole
    /// page at a time, so a stream costs only what it appends.
    #[must_use]
    pub fn keeping(n: u64) -> Self {
        Self(Signal::new(SeriesState::new(Some(n), false)))
    }

    /// A series holding y in two floats (its high and low parts), for
    /// values whose f32 rounding shows (a price of 4 000.0001).
    #[must_use]
    pub fn precise() -> Self {
        Self(Signal::new(SeriesState::new(None, true)))
    }

    /// Append points (`xs` and `ys` pairwise).
    pub fn append(&self, xs: &[i64], ys: &[f64]) {
        if xs.is_empty() || ys.is_empty() {
            return;
        }
        self.0.update(|s| s.append(xs, ys));
    }

    /// Append one point.
    pub fn push(&self, x: i64, y: f64) {
        self.append(&[x], &[y]);
    }

    /// Replace every point.
    pub fn set(&self, xs: &[i64], ys: &[f64]) {
        self.0.update(|s| s.set(xs, ys));
    }

    /// What it holds now, tracked: a plot or binding that reads it runs
    /// again when it changes.
    #[must_use]
    pub fn snapshot(&self) -> SeriesSnapshot {
        self.0.with(SeriesState::snapshot)
    }

    /// What it holds now, untracked.
    #[must_use]
    pub fn snapshot_untracked(&self) -> SeriesSnapshot {
        self.0.with_untracked(SeriesState::snapshot)
    }

    /// Points it holds.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.0.with(SeriesState::len)
    }

    /// Whether the series has zero samples.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A grid of values for a heatmap, row by row from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Grid(Signal<GridSnapshot>);

/// A grid of `width` by `height` values.
#[must_use]
pub fn grid(width: u32, height: u32, values: Vec<f32>) -> Grid {
    Grid(Signal::new(GridSnapshot::new(width, height, values)))
}

impl Grid {
    /// Replace its values.
    pub fn set(&self, width: u32, height: u32, values: Vec<f32>) {
        self.0.set(GridSnapshot::new(width, height, values));
    }

    /// Capture the current grid for a renderer to read consistently.
    #[must_use]
    pub fn snapshot(&self) -> GridSnapshot {
        self.0.get()
    }
}

/// How a plot's y follows what it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct YAuto {
    /// Reach 0 too (bars, areas).
    pub zero: bool,
    /// Room above and below, as a share of the span.
    pub pad: f64,
}

impl YAuto {
    gui_api!(
        /// Set [`zero`](Self::zero).
        zero: bool => [const],
        /// Set [`pad`](Self::pad).
        pad: f64 => [const],
    );
}

impl Default for YAuto {
    fn default() -> Self {
        Self { zero: false, pad: 0.05 }
    }
}

type XFn = Rc<dyn Fn() -> (i64, i64)>;
type YFn = Rc<dyn Fn() -> (f64, f64)>;

#[derive(Clone)]
enum XRange {
    /// From the first point to the last of the first mark's series.
    Data,
    Fixed(i64, i64),
    Bound(XFn),
}

#[derive(Clone)]
enum YRange {
    Auto(YAuto),
    Fixed(f64, f64),
    Bound(YFn),
}

#[derive(Clone, Debug, PartialEq)]
enum MarkKind {
    Line(LineParams),
    Bars(BarParams),
    Candles(CandleParams),
    Scatter(ScatterParams),
    Heatmap(HeatmapParams),
    Rule(RuleParams),
}

/// Reference lines across the plot at data values (Observable Plot's
/// `ruleX`, `ruleY`), drawn as stroked paths, not data chunks.
#[derive(Clone, Debug, PartialEq)]
struct RuleParams {
    at: RuleAt,
    color: Color,
    width: f32,
    dash: Option<(Vec<f32>, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
enum RuleAt {
    /// Vertical lines at these x.
    X(Vec<i64>),
    /// Horizontal lines at these y.
    Y(Vec<f64>),
}

/// A tracked property compares by the identity of its reader, without evaluating it.
#[derive(Clone, Default)]
struct Reader<T>(Option<Rc<dyn Fn() -> T>>);

impl<T> PartialEq for Reader<T> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl<T> std::fmt::Debug for Reader<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "bound" } else { "fixed" })
    }
}

impl<T> Reader<T> {
    fn set(&mut self, target: &mut T, value: Value<T>) {
        self.0 = match value {
            Value::Bound(f) => Some(f),
            Value::Fixed(v) => {
                *target = v;
                None
            }
        };
    }

    fn resolve(&self, fixed: T) -> T {
        self.0.as_ref().map_or(fixed, |read| read())
    }
}

/// One mark of a plot: what it draws and of which data.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    kind: MarkKind,
    ink: Reader<Color>,
    flat_fill: Reader<Color>,
    width: Reader<f32>,
    offset: Reader<f32>,
    centered: bool,
    edge_requested: bool,
    series: Vec<Series>,
    grid: Option<Grid>,
    floor: Option<Series>,
}

fn view_zero() -> MarkView {
    MarkView {
        x0: 0,
        x1: 1,
        y0: 0.0,
        y1: 1.0,
        base: None,
    }
}

/// A line through `s`'s points: 2 px wide, mitred, straight.
#[must_use]
pub fn line(s: Series) -> Mark {
    Mark {
        ink: Reader(None),
        flat_fill: Reader(None),
        width: Reader(None),
        offset: Reader(None),
        centered: false,
        edge_requested: true,
        kind: MarkKind::Line(LineParams {
            view: view_zero(),
            color: Color::BLACK,
            width: 2.0,
            area: None,
            join: LineJoin::Miter,
            miter_limit: 4.0,
            curve: LineCurve::Linear,
            floor: false,
            dash: None,
        }),
        series: vec![s],
        grid: None,
        floor: None,
    }
}

/// The area under `s`'s points down to the plot's base (or a series below,
/// [`Mark::on`]), with no line until [`Mark::stroke`] gives one.
#[must_use]
pub fn area(s: Series) -> Mark {
    let mut m = line(s);
    m.edge_requested = false;
    if let MarkKind::Line(p) = &mut m.kind {
        p.width = 0.0;
        p.area = Some((Color::BLACK.opacity(0.4), Color::BLACK.opacity(0.4)));
    }
    m
}

/// A bar from each of `s`'s points down to the base: 8 px wide, centred.
#[must_use]
pub fn bars(s: Series) -> Mark {
    Mark {
        ink: Reader(None),
        flat_fill: Reader(None),
        width: Reader(None),
        offset: Reader(None),
        centered: false,
        edge_requested: false,
        kind: MarkKind::Bars(BarParams {
            view: view_zero(),
            color: Color::BLACK,
            width: 8.0,
            offset: -4.0,
            radius: 0.0,
            floor: false,
        }),
        series: vec![s],
        grid: None,
        floor: None,
    }
}

/// Candles of four series sharing x: open, high, low and close.
#[must_use]
pub fn candles(open: Series, high: Series, low: Series, close: Series) -> Mark {
    Mark {
        ink: Reader(None),
        flat_fill: Reader(None),
        width: Reader(None),
        offset: Reader(None),
        centered: false,
        edge_requested: false,
        kind: MarkKind::Candles(CandleParams {
            view: view_zero(),
            width: 7.0,
            wick: 1.0,
            up: Color::hex(0x0016_a34a),
            down: Color::hex(0x00dc_2626),
        }),
        series: vec![open, high, low, close],
        grid: None,
        floor: None,
    }
}

/// A dot at each of `s`'s points, 2 px in radius.
#[must_use]
pub fn scatter(s: Series) -> Mark {
    Mark {
        ink: Reader(None),
        flat_fill: Reader(None),
        width: Reader(None),
        offset: Reader(None),
        centered: false,
        edge_requested: false,
        kind: MarkKind::Scatter(ScatterParams {
            view: view_zero(),
            color: Color::BLACK,
            radius: 2.0,
        }),
        series: vec![s],
        grid: None,
        floor: None,
    }
}

/// Vertical lines across the plot at each of `xs`: 1 px wide, black.
#[must_use]
pub fn rule_x(xs: &[i64]) -> Mark {
    rule(RuleAt::X(xs.to_vec()))
}

/// Horizontal lines across the plot at each of `ys` (an auto y reaches
/// them): 1 px wide, black.
#[must_use]
pub fn rule_y(ys: &[f64]) -> Mark {
    rule(RuleAt::Y(ys.to_vec()))
}

fn rule(at: RuleAt) -> Mark {
    Mark {
        ink: Reader(None),
        flat_fill: Reader(None),
        width: Reader(None),
        offset: Reader(None),
        centered: false,
        edge_requested: false,
        kind: MarkKind::Rule(RuleParams {
            at,
            color: Color::BLACK,
            width: 1.0,
            dash: None,
        }),
        series: Vec::new(),
        grid: None,
        floor: None,
    }
}

/// `g`'s values over the plot's box, from `low` at 0 to `high` at 1.
#[must_use]
pub fn heatmap(g: Grid) -> Mark {
    Mark {
        ink: Reader(None),
        flat_fill: Reader(None),
        width: Reader(None),
        offset: Reader(None),
        centered: false,
        edge_requested: false,
        kind: MarkKind::Heatmap(HeatmapParams {
            low: Color::WHITE,
            high: Color::BLACK,
            min: 0.0,
            max: 1.0,
        }),
        series: Vec::new(),
        grid: Some(g),
        floor: None,
    }
}

impl Mark {
    /// On an area, sets the flat fill until a width or stroke setter has
    /// requested an edge. Subsequent colours target that edge, including
    /// when its width is zero. Fixed and bound setters follow the same order.
    /// On a line, bar, dot or rule, sets its ink.
    #[must_use]
    pub fn color<M>(mut self, color: impl IntoValue<Color, M>) -> Self {
        if let MarkKind::Line(p) = &mut self.kind
            && !self.edge_requested
            && p.area.is_some()
        {
            match color.into_value() {
                Value::Fixed(c) => {
                    p.area = Some((c, c));
                    self.flat_fill.0 = None;
                }
                Value::Bound(read) => self.flat_fill.0 = Some(read),
            }
        } else {
            self.set_ink(color.into_value());
        }
        self
    }

    fn set_ink(&mut self, color: Value<Color>) {
        let target = match &mut self.kind {
            MarkKind::Line(p) => &mut p.color,
            MarkKind::Bars(p) => &mut p.color,
            MarkKind::Scatter(p) => &mut p.color,
            MarkKind::Rule(p) => &mut p.color,
            MarkKind::Candles(_) | MarkKind::Heatmap(_) => return,
        };
        self.ink.set(target, color);
    }

    /// A line's width; a bar's; a candle body's (logical pixels).
    #[must_use]
    pub fn width<M>(mut self, w: impl IntoValue<f32, M>) -> Self {
        let target = match &mut self.kind {
            MarkKind::Line(p) => &mut p.width,
            MarkKind::Bars(p) => {
                self.centered = true;
                self.offset.0 = None;
                &mut p.width
            }
            MarkKind::Candles(p) => &mut p.width,
            MarkKind::Rule(p) => &mut p.width,
            MarkKind::Scatter(_) | MarkKind::Heatmap(_) => return self,
        };
        self.edge_requested = true;
        self.width.set(target, w.into_value());
        self
    }

    /// An area's fill, `top` at the plot's top fading to `bottom` at its bottom.
    #[must_use]
    pub fn fill(mut self, top: Color, bottom: Color) -> Self {
        if let MarkKind::Line(p) = &mut self.kind {
            self.flat_fill.0 = None;
            p.area = Some((top, bottom));
        }
        self
    }

    /// An area's edge: a line of `color` and `width` along its top.
    #[must_use]
    pub fn stroke<M>(mut self, color: impl IntoValue<Color, M>, width: f32) -> Self {
        if let MarkKind::Line(p) = &mut self.kind {
            self.width.0 = None;
            self.edge_requested = true;
            p.width = width;
            self.set_ink(color.into_value());
        }
        self
    }

    /// d3's natural cubic spline through the points (`curveNatural`).
    #[must_use]
    pub fn natural(mut self) -> Self {
        if let MarkKind::Line(p) = &mut self.kind {
            p.curve = LineCurve::Natural;
        }
        self
    }

    /// A line dashed by `array` (SVG's `stroke-dasharray`, logical pixels)
    /// from `offset` into it; an empty or all-zero pattern draws it solid.
    #[must_use]
    pub fn dash(mut self, array: &[f32], offset: f32) -> Self {
        match &mut self.kind {
            MarkKind::Line(p) => p.dash = LineDash::new(array, offset),
            MarkKind::Rule(p) => {
                let solid = array.is_empty() || array.iter().sum::<f32>() <= 0.0;
                p.dash = (!solid).then(|| (array.to_vec(), offset));
            }
            _ => {}
        }
        self
    }

    /// How a line turns at its points.
    #[must_use]
    pub fn join(mut self, join: LineJoin) -> Self {
        if let MarkKind::Line(p) = &mut self.kind {
            p.join = join;
        }
        self
    }

    /// An area or bars standing on `below` (the series under it in a stack)
    /// rather than on the base.
    #[must_use]
    pub fn on(mut self, below: Series) -> Self {
        match &mut self.kind {
            MarkKind::Line(p) => p.floor = true,
            MarkKind::Bars(p) => p.floor = true,
            _ => return self,
        }
        self.floor = Some(below);
        self
    }

    /// Bars moved `offset` right of their point (logical pixels; their left
    /// edge's distance from it).
    #[must_use]
    pub fn offset<M>(mut self, offset: impl IntoValue<f32, M>) -> Self {
        if let MarkKind::Bars(p) = &mut self.kind {
            self.centered = false;
            self.offset.set(&mut p.offset, offset.into_value());
        }
        self
    }

    /// Bars' far corners rounded; dots' radius.
    #[must_use]
    pub fn radius(mut self, r: f32) -> Self {
        match &mut self.kind {
            MarkKind::Bars(p) => p.radius = r,
            MarkKind::Scatter(p) => p.radius = r,
            _ => {}
        }
        self
    }

    /// Candles' colours, rising and falling.
    #[must_use]
    pub fn up_down(mut self, up: Color, down: Color) -> Self {
        if let MarkKind::Candles(p) = &mut self.kind {
            p.up = up;
            p.down = down;
        }
        self
    }

    /// A heatmap's colours and the values they stand for.
    #[must_use]
    pub fn scale(mut self, low: Color, high: Color, min: f32, max: f32) -> Self {
        if let MarkKind::Heatmap(p) = &mut self.kind {
            *p = HeatmapParams { low, high, min, max };
        }
        self
    }

    /// Its data and parameters for `view`, or how its paths are drawn.
    fn resolve(&self, view: MarkView) -> Option<PlotMark> {
        if let MarkKind::Rule(p) = &self.kind {
            let mut rule = p.clone();
            rule.width = self.width.resolve(rule.width);
            rule.color = self.ink.resolve(rule.color);
            return Some(PlotMark::Rule { rule, view });
        }
        let mut sources: Vec<Source> = self.series.iter().map(|s| Source::Series(s.snapshot())).collect();
        if let Some(f) = self.floor {
            sources.push(Source::Series(f.snapshot()));
        }
        if let Some(g) = self.grid {
            sources.push(Source::Grid(g.snapshot()));
        }
        let (kind, words, reach) = match &self.kind {
            MarkKind::Line(p) => {
                let width = self.width.resolve(p.width);
                let area = self
                    .flat_fill
                    .0
                    .as_ref()
                    .map(|read| {
                        let c = read();
                        (c, c)
                    })
                    .or(p.area);
                (
                    KindId::of::<Lines>(),
                    LineParams {
                        view,
                        width,
                        area,
                        color: self.ink.resolve(p.color),
                        ..*p
                    }
                    .words(),
                    width * p.miter_limit.max(1.0) / 2.0 + 1.0,
                )
            }
            MarkKind::Bars(p) => {
                let width = self.width.resolve(p.width);
                let offset = if self.centered {
                    -width / 2.0
                } else {
                    self.offset.resolve(p.offset)
                };
                (
                    KindId::of::<Bars>(),
                    BarParams {
                        view,
                        width,
                        offset,
                        floor: matches!(sources.as_slice(), [Source::Series(data), Source::Series(floor)] if data.aligned_floor(floor)),
                        color: self.ink.resolve(p.color),
                        ..*p
                    }
                    .words(),
                    (offset.abs() + width).max(0.0) + 1.0,
                )
            }
            MarkKind::Candles(p) => {
                let width = self.width.resolve(p.width);
                (
                    KindId::of::<Candles>(),
                    CandleParams { view, width, ..*p }.words(),
                    width / 2.0 + 1.0,
                )
            }
            MarkKind::Scatter(p) => (
                KindId::of::<Scatter>(),
                ScatterParams {
                    view,
                    color: self.ink.resolve(p.color),
                    ..*p
                }
                .words(),
                p.radius + 1.0,
            ),
            MarkKind::Heatmap(p) => (KindId::of::<Heatmap>(), p.words(), 0.0),
            MarkKind::Rule(_) => return None,
        };
        Some(PlotMark::Data {
            kind,
            params: words,
            sources,
            reach,
        })
    }
}

/// The point under the pointer: which, where in data, where on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Hover {
    /// The hovered mark, in the order given.
    pub mark: usize,
    /// The point's index in its series' snapshot.
    pub index: u32,
    /// Horizontal coordinate in the series domain.
    pub x: i64,
    /// Sample value in the series' vertical domain.
    pub y: f64,
    /// Where it is drawn, window pixels.
    pub at: (f32, f32),
}

/// A plot of marks over one view.
#[derive(Clone)]
pub struct Plot {
    x: XRange,
    y: YRange,
    base: Option<f64>,
    marks: Vec<Mark>,
    hover: Option<Rc<dyn Fn(Option<Hover>)>>,
    hover_radius: f32,
}

/// A plot with no marks, showing x from the first point to the last and y
/// following the visible points.
#[must_use]
pub fn plot() -> Plot {
    Plot {
        x: XRange::Data,
        y: YRange::Auto(YAuto::default()),
        base: None,
        marks: Vec::new(),
        hover: None,
        hover_radius: 24.0,
    }
}

/// A plot's view resolved for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Resolved {
    x0: i64,
    x1: i64,
    y0: f64,
    y1: f64,
}

impl Plot {
    /// Show x from `x0` (left edge) to `x1` (right edge).
    #[must_use]
    pub fn x(mut self, x0: i64, x1: i64) -> Self {
        self.x = XRange::Fixed(x0, x1);
        self
    }

    /// Show the x range `f` returns, bound to the signals it reads.
    #[must_use]
    pub fn x_with(mut self, f: impl Fn() -> (i64, i64) + 'static) -> Self {
        self.x = XRange::Bound(Rc::new(f));
        self
    }

    /// Show y from `y0` (bottom) to `y1` (top).
    #[must_use]
    pub fn y(mut self, y0: f64, y1: f64) -> Self {
        self.y = YRange::Fixed(y0, y1);
        self
    }

    /// Show the y range `f` returns, bound to the signals it reads.
    #[must_use]
    pub fn y_with(mut self, f: impl Fn() -> (f64, f64) + 'static) -> Self {
        self.y = YRange::Bound(Rc::new(f));
        self
    }

    /// Follow the visible points' least and greatest y.
    #[must_use]
    pub fn y_auto(mut self, auto: YAuto) -> Self {
        self.y = YRange::Auto(auto);
        self
    }

    /// Areas and bars stand on y = `base` (default: the bottom).
    #[must_use]
    pub fn base(mut self, base: f64) -> Self {
        self.base = Some(base);
        self
    }

    /// Draw `m`, over the marks before it.
    #[must_use]
    pub fn mark(mut self, m: Mark) -> Self {
        self.marks.push(m);
        self
    }

    /// How near the pointer a dot is hovered, pixels (24 by default): of
    /// a plot, whatever handlers hear it ([`Self::on_hover`]).
    #[must_use]
    pub fn hover_radius(mut self, radius: f32) -> Self {
        self.hover_radius = radius;
        self
    }

    /// Told the point under the pointer (`None` when there is none or it
    /// leaves). A change to the presented picture or its box updates the hit
    /// under a resting pointer. A view bound to it paints in the following frame.
    /// A bar is hit within its painted
    /// shape; overlapping bars use paint order. Lines and areas nominate
    /// their nearest point by x, and dots nominate the nearest within
    /// [`Self::hover_radius`].
    /// Each given is told, in the order given.
    #[must_use]
    pub fn on_hover(mut self, f: impl Fn(Option<Hover>) + 'static) -> Self {
        self.hover = Some(match self.hover.take() {
            Some(before) => Rc::new(move |h| {
                before(h);
                f(h);
            }),
            None => Rc::new(f),
        });
        self
    }

    fn resolve(&self) -> Resolved {
        let first = self.marks.iter().find_map(|m| m.series.first().copied());
        let (x0, x1) = match &self.x {
            XRange::Fixed(a, b) => (*a, *b),
            XRange::Bound(f) => f(),
            XRange::Data => first
                .map(|s| s.snapshot())
                .and_then(|s| Some((s.get(0)?.0, s.get(s.len().checked_sub(1)?)?.0)))
                .unwrap_or((0, 1)),
        };
        let x1 = if x1 > x0 { x1 } else { x0.saturating_add(1) };
        let (y0, y1) = match &self.y {
            YRange::Fixed(a, b) => (*a, *b),
            YRange::Bound(f) => f(),
            YRange::Auto(auto) => {
                let mut lo = f64::INFINITY;
                let mut hi = f64::NEG_INFINITY;
                for m in &self.marks {
                    for s in m.series.iter().chain(m.floor.iter()) {
                        if let Some((a, b)) = s.snapshot().range_y(x0, x1.saturating_add(1)) {
                            lo = lo.min(f64::from(a));
                            hi = hi.max(f64::from(b));
                        }
                    }
                }
                for m in &self.marks {
                    if let MarkKind::Rule(RuleParams { at: RuleAt::Y(ys), .. }) = &m.kind {
                        for y in ys.iter().filter(|y| y.is_finite()) {
                            lo = lo.min(*y);
                            hi = hi.max(*y);
                        }
                    }
                }
                if auto.zero || self.base.is_some() {
                    let b = self.base.unwrap_or(0.0);
                    lo = lo.min(b);
                    hi = hi.max(b);
                }
                if lo > hi {
                    (0.0, 1.0)
                } else {
                    let span = (hi - lo).max(f64::MIN_POSITIVE.max(hi.abs() * 1e-9));
                    let pad = span * auto.pad;
                    let lo = if auto.zero && lo >= 0.0 { lo } else { lo - pad };
                    let hi = if auto.zero && hi <= 0.0 { hi } else { hi + pad };
                    if hi > lo { (lo, hi) } else { (lo - 0.5, hi + 0.5) }
                }
            }
        };
        Resolved { x0, x1, y0, y1 }
    }

    /// The plot's element (give it a size).
    #[must_use]
    pub fn build(mut self) -> Drawn {
        let hover = self.hover.take();
        let hover_radius = hover.as_ref().map(|_| self.hover_radius.to_bits());
        let el = drawing(move || {
            let v = self.resolve();
            let view = MarkView {
                x0: v.x0,
                x1: v.x1,
                y0: v.y0,
                y1: v.y1,
                base: self.base,
            };
            let marks = self.marks.iter().filter_map(|m| m.resolve(view)).collect();
            Drawing::new(PlotPicture {
                view,
                marks,
                hover_radius,
            })
        });
        let Some(hover) = hover else { return el };
        el.with_plot_hover(move |hit| hover(hit))
    }
}

impl PlotPicture {
    /// The point under window pixel `(px, py)` of a plot in `b`.
    pub(crate) fn hit(&self, px: f32, py: f32, b: Bounds, scale: f32, radius: f32) -> Option<Hover> {
        if !b.contains(px, py) {
            return None;
        }
        let v = self.view;
        let span = i128::from(v.x1).saturating_sub(i128::from(v.x0)).max(1);
        let kx = f64::from(b.width.max(1e-3)) / super::kinds::i128_f64(span);
        let ky = f64::from(b.height.max(1e-3)) / (v.y1 - v.y0).abs().max(f64::MIN_POSITIVE);
        let to_x = |px: f32| -> i64 {
            let d = (f64::from(px - b.x) / kx).round();
            v.x0.saturating_add(f64_to_i64(d))
        };
        let x = to_x(px);
        let y = v.y1 - f64::from(py - b.y) / ky;
        let screen = |xi: i64, yi: f64| {
            let dx = super::kinds::i128_f64(i128::from(xi).saturating_sub(i128::from(v.x0)));
            (
                b.x + crate::convert::f64_to_f32(dx * kx),
                b.y + crate::convert::f64_to_f32((v.y1 - yi) * ky),
            )
        };
        let r = f64::from(radius);
        let mut best: Option<(f64, Hover)> = None;
        for (k, m) in self.marks.iter().enumerate().rev() {
            let PlotMark::Data {
                kind, params, sources, ..
            } = m
            else {
                continue;
            };
            let Some(Source::Series(snap)) = sources.first() else {
                continue;
            };
            if *kind == KindId::of::<Bars>() {
                let p = BarParams::from_words(params);
                let floor = match sources.get(1) {
                    Some(Source::Series(s)) if p.floor => Some(s),
                    _ => None,
                };
                if let Some((index, at)) = p.hit(snap, floor, b, scale, (px, py))
                    && let Some((x, y)) = snap.get(index)
                {
                    if let Some((0.0, above)) = best {
                        return Some(above);
                    }
                    return Some(Hover {
                        mark: k,
                        index,
                        x,
                        y,
                        at,
                    });
                }
                continue;
            }
            let found = if *kind == KindId::of::<Scatter>() {
                let reach = f64_to_i64((r / kx).ceil()).max(0);
                let lo = snap.lower_bound(x.saturating_sub(reach));
                let hi = snap.lower_bound(x.saturating_add(reach).saturating_add(1));
                snap.nearest_within(lo, hi, (x, y), (kx, ky), r)
            } else {
                snap.nearest(x)
            };
            let Some(i) = found else { continue };
            let Some((xi, yi)) = snap.get(i) else { continue };
            let at = screen(xi, yi);
            let d = f64::from(at.0 - px).hypot(f64::from(at.1 - py));
            if best.as_ref().is_none_or(|(bd, _)| d < *bd) {
                best = Some((
                    d,
                    Hover {
                        mark: k,
                        index: i,
                        x: xi,
                        y: yi,
                        at,
                    },
                ));
            }
        }
        best.map(|(_, h)| h)
    }
}

impl crate::element::IntoElement for Plot {
    fn into_element(self) -> crate::element::Element {
        self.build().into_element()
    }
}

#[derive(Debug, PartialEq)]
enum PlotMark {
    /// A data chunk.
    Data {
        kind: KindId,
        params: Words,
        sources: Vec<Source>,
        reach: f32,
    },
    /// Rules, as paths over the view.
    Rule { rule: RuleParams, view: MarkView },
}

impl RuleParams {
    /// The rules as one path in `area` (its top left the origin), and how
    /// they are stroked; `None` when none is within the view.
    fn path(&self, view: &MarkView, area: Bounds) -> Option<(crate::figure::Path, crate::figure::PathStyle)> {
        let (w, h) = (f64::from(area.width), f64::from(area.height));
        let f = crate::convert::f64_to_f32;
        let mut b = crate::figure::Path::builder();
        let mut any = false;
        match &self.at {
            RuleAt::Y(ys) => {
                let span = view.y1 - view.y0;
                for y in ys {
                    let t = (view.y1 - y) / span;
                    if t.is_finite() && (0.0..=1.0).contains(&t) {
                        let py = f(t * h);
                        b = b.move_to(0.0, py).line_to(f(w), py);
                        any = true;
                    }
                }
            }
            RuleAt::X(xs) => {
                let span = super::kinds::i128_f64(i128::from(view.x1).saturating_sub(i128::from(view.x0)).max(1));
                for x in xs {
                    let t = super::kinds::i128_f64(i128::from(*x).saturating_sub(i128::from(view.x0))) / span;
                    if (0.0..=1.0).contains(&t) {
                        let px = f(t * w);
                        b = b.move_to(px, 0.0).line_to(px, f(h));
                        any = true;
                    }
                }
            }
        }
        if !any {
            return None;
        }
        let mut stroke = crate::figure::Stroke::new(self.width);
        if let Some((array, offset)) = &self.dash {
            stroke = stroke.dash(Some(crate::Dash::default().array(array.clone()).offset(*offset)));
        }
        Some((
            b.build(),
            crate::figure::PathStyle::stroke(crate::scene::Gradient::Solid(self.color), stroke),
        ))
    }
}

/// A plot as one frame drew it.
#[derive(Debug, PartialEq)]
pub(crate) struct PlotPicture {
    view: MarkView,
    marks: Vec<PlotMark>,
    // Preserve equality of the mounted picture even for a NaN radius.
    hover_radius: Option<u32>,
}

impl PlotPicture {
    pub(crate) fn interactive(drawing: &Drawing) -> Option<(&Self, f32)> {
        let plot = drawing.get::<Self>()?;
        Some((plot, f32::from_bits(plot.hover_radius?)))
    }
}

impl Picture for PlotPicture {
    fn draw(&self, area: Bounds, _scale: f32, key: u64, out: &mut Vec<Item>) {
        for (i, m) in self.marks.iter().enumerate() {
            match m {
                PlotMark::Data {
                    kind,
                    params,
                    sources,
                    reach,
                } => {
                    let mut h = foldhash::fast::FixedState::with_seed(0x0d47_a1c3).build_hasher();
                    key.hash(&mut h);
                    i.hash(&mut h);
                    out.push(Item::Data(std::sync::Arc::new(DataItem {
                        kind: *kind,
                        key: h.finish(),
                        bounds: area,
                        region: area.outset(*reach),
                        params: params.to_vec(),
                        sources: sources.clone(),
                        readback: None,
                    })));
                }
                PlotMark::Rule { rule, view } => {
                    if let Some((path, style)) = rule.path(view, area) {
                        out.push(Item::Path {
                            origin: (area.x, area.y),
                            path,
                            style,
                        });
                    }
                }
            }
        }
    }
}

/// An item of kind `K` standing alone, for a caller drawing its own
/// [`Picture`] of a kind of its own.
#[must_use]
pub fn item<K: ChunkKind>(key: u64, bounds: Bounds, region: Bounds, params: &K::Params, sources: Vec<Source>) -> Item {
    Item::Data(std::sync::Arc::new(DataItem::new::<K>(
        key, bounds, region, params, sources,
    )))
}

#[expect(
    clippy::as_conversions,
    reason = "a float offset to whole x units, saturating as intended"
)]
fn f64_to_i64(v: f64) -> i64 {
    v as i64
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A plot's hover handlers add up, as a node's do; its radius is its own.
    #[test]
    fn a_plots_hover_handlers_add_up() {
        let log: Rc<RefCell<Vec<&'static str>>> = Rc::default();
        let (a, b) = (Rc::clone(&log), Rc::clone(&log));
        let p = super::plot()
            .on_hover(move |_| a.borrow_mut().push("first"))
            .hover_radius(8.0)
            .on_hover(move |_| b.borrow_mut().push("second"));
        if let Some(f) = &p.hover {
            f(None);
        }
        assert_eq!(*log.borrow(), ["first", "second"]);
        assert!((p.hover_radius - 8.0).abs() < f32::EPSILON);
    }

    /// Issue 920: is a dot's hover reach screen pixels under a scaled
    /// ancestor? The ancestor scales the plot about its top left by `k`;
    /// the dot at (50, 0) sits at window `(200 k, 100 k)`; the pointer is
    /// `screen` window pixels right of it. Whether the dot is hovered.
    fn hovered_under(k: f32, screen: f32) -> bool {
        use crate::app::Scenario;
        use crate::element::{IntoElement, div};
        use crate::prelude::*;
        use crate::reactive::Signal;
        let dots = super::series();
        dots.append(&[50], &[0.0]);
        let hovered: Signal<Option<super::Hover>> = Signal::new(None);
        let mut sc = Scenario::measuring(
            move || {
                div()
                    .size(400.0)
                    .origin(crate::Origin::At([crate::Calc::px(0.0); 2]))
                    .scale(k)
                    .child(
                        super::plot()
                            .x(0, 100)
                            .y(-1.0, 1.0)
                            .mark(super::scatter(dots).radius(2.0))
                            .hover_radius(24.0)
                            .on_hover(move |h| hovered.set(h))
                            .build()
                            .width(400.0)
                            .height(200.0),
                    )
                    .into_element()
            },
            900,
            500,
            1.0,
        )
        .expect("mounts");
        sc.settle().expect("settles");
        sc.hover(200.0 * k + screen, 100.0 * k);
        sc.settle().expect("settles");
        hovered.get_untracked().is_some()
    }

    #[test]
    #[ignore = "issue 920, red: the reach is mapped in `interact::plot_hover`, held by POINTER-SCOPE"]
    fn a_dots_hover_reach_under_a_scaled_ancestor() {
        // Unscaled: 18 px is within the 24 px reach, 30 px is not.
        assert!(hovered_under(1.0, 18.0) && !hovered_under(1.0, 30.0));
        // Halved: 18 window px is 36 of the plot's own.
        assert!(hovered_under(0.5, 18.0), "under scale 0.5, 18 screen px from the dot");
        // Doubled: 30 window px is 15 of the plot's own.
        assert!(!hovered_under(2.0, 30.0), "under scale 2, 30 screen px from the dot");
    }
}
