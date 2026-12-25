//! Chart (`ui/chart`): the container, tooltip and legend shadcn wraps around
//! its charting library, and the marks that library draws (area, bar, line,
//! pie and donut), with grid lines, x-axis ticks and a hover tooltip per
//! category. An x-y chart's marks are
//! a `gui` plot (GPU data chunks, ADR-0018): its series live on the GPU,
//! hovering finds the row under the pointer from them, and a change of
//! data records the plot alone. Charts carry a text equivalent
//! ([`chart_summary`]).

use std::f32::consts::{FRAC_PI_2, TAU};

use gui::Computed;
use gui::chunk::plot::{Series, area, bars, line, plot, series};
use gui::component::{dynamic_view, each, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Color, Div, Figure, Path, PathBuilder, Positioning, Side, SideAlign, Signal, deferred, div, figures, px, text,
    watch,
};
use std::rc::Rc;

/// One entry of shadcn's `ChartConfig`: a series' name and colour. A chart's
/// config lists its series in the order of each row's values.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChartSeries {
    /// Legend and tooltip label for this series.
    pub label: String,
    /// Colour of this series in both the plot and its legend.
    pub color: Color,
}

impl ChartSeries {
    /// Creates the chart series from its required fields.
    #[must_use]
    pub fn new(label: String, color: Color) -> Self {
        Self { label, color }
    }
    setters!(
        label: String,
        color: Color,
    );
}

/// One category of data: where it sits, its x-axis tick, its tooltip label,
/// and one value per series.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChartRow {
    /// Its place on the continuous x axis for areas and lines. Bars use row order.
    pub x: f32,
    /// Under the x axis ("Jan").
    pub tick: String,
    /// Atop the tooltip ("January").
    pub label: String,
    /// One y value per series, in configuration order.
    pub values: Vec<f32>,
}

impl ChartRow {
    /// Creates the chart row from its required fields.
    #[must_use]
    pub fn new(x: f32, tick: String, label: String, values: Vec<f32>) -> Self {
        Self { x, tick, label, values }
    }
    setters!(const
        x: f32,
    );
    setters!(
        tick: String,
        label: String,
        values: Vec<f32>,
    );
}

/// What an x-y chart draws for its series.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum ChartMark {
    /// Areas stacked in config order away from zero on each side, each edged by a line.
    Area,
    /// Bars grouped side by side in equal category bands, in row order.
    Bar {
        /// Total fraction of each band left empty at its two edges.
        group_padding: f32,
        /// Gap in logical pixels between adjacent bars in a group.
        bar_padding: f32,
        /// Recharts' `radius` on each `<Bar>`, for every series' bars: corner radii in logical
        /// pixels, named on a bar standing above zero (`top_*` is its value
        /// end), mirrored on a bar below it; [`Corners::all`] for a number,
        /// `Corners::all(0.0)` for square bars, as Recharts' default. A
        /// change repaints the plot alone.
        radius: Corners,
    },
    /// One line per series.
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkKind {
    Area,
    Bar,
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlotShape {
    kind: MarkKind,
    series: usize,
    crosshair: bool,
}

impl gui::component::Choice for PlotShape {}

impl ChartXy {
    fn kind(&self) -> MarkKind {
        match self.mark {
            ChartMark::Area => MarkKind::Area,
            ChartMark::Bar { .. } => MarkKind::Bar,
            ChartMark::Line => MarkKind::Line,
        }
    }

    fn shape(&self) -> PlotShape {
        PlotShape {
            kind: self.kind(),
            series: self.config.len(),
            crosshair: self.crosshair.is_some(),
        }
    }
}

/// The swatch beside each tooltip row (`indicator`, or `hideIndicator`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ChartIndicator {
    /// Draw a square colour swatch beside each value.
    #[default]
    Dot,
    /// Draw a narrow colour bar beside each value.
    Line,
    /// Omit the series swatch from the tooltip.
    Hidden,
}

/// An x-y chart's marks, data and axes. Its layout slot supplies the size.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChartXy {
    /// Geometry used to draw the series on the x-y axes.
    pub mark: ChartMark,
    /// Series descriptions in the same order as each row's values.
    pub config: Vec<ChartSeries>,
    /// Observations in horizontal display order.
    pub rows: Vec<ChartRow>,
    /// Clearance below the plot for the category labels. None hides the x axis.
    pub x_tick_margin: Option<f32>,
    /// Reserve the y axis at the left of the plot.
    pub y_axis: bool,
    /// Draw horizontal grid lines across the plot.
    pub horizontal_grid: bool,
    /// How many ticks the y axis has in all, five by default (Recharts' `tickCount`). They
    /// are evenly spaced on round values, and the grid draws a line at each. The axis always
    /// has a tick at each of its ends and at zero: a count below those (two for data on one
    /// side of zero, three for data on both) gives those alone.
    pub y_ticks: u8,
    /// What hovering a row shows; `None` for a chart that only draws.
    pub crosshair: Option<ChartCrosshair>,
}

impl ChartXy {
    /// Creates the chart xy from its required fields.
    #[must_use]
    pub fn new(mark: ChartMark, config: Vec<ChartSeries>, rows: Vec<ChartRow>) -> Self {
        Self {
            mark,
            config,
            rows,
            x_tick_margin: None,
            y_axis: false,
            horizontal_grid: false,
            y_ticks: 5,
            crosshair: None,
        }
    }
    setters!(const
        x_tick_margin: Option<f32>,
        y_axis: bool,
        horizontal_grid: bool,
        y_ticks: u8,
    );
    setters!(
        mark: ChartMark,
        config: Vec<ChartSeries>,
        rows: Vec<ChartRow>,
        crosshair: Option<ChartCrosshair>,
    );
}

/// `ChartTooltip` and `ChartCrosshair`: hovering a row shows a dot on each
/// area or line, and a tooltip of the row's values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ChartCrosshair {
    /// Choose which colour swatch the crosshair tooltip displays.
    pub indicator: ChartIndicator,
    /// `hideLabel`: the tooltip shows no title row.
    pub hide_label: bool,
}

impl ChartCrosshair {
    setters!(const
        indicator: ChartIndicator,
        hide_label: bool,
    );
}

/// A pie, or a donut when `arc_width` is set: one slice per series of `row`.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct ChartPie<'a> {
    /// Series labels and colours in slice order.
    pub config: &'a [ChartSeries],
    /// Values giving the relative size of each slice.
    pub row: &'a ChartRow,
    /// Width and height of the square it fills.
    pub size: f32,
    /// Ring thickness for a donut. Omit it to fill the disk.
    pub arc_width: Option<f32>,
}

impl<'a> ChartPie<'a> {
    /// Creates the chart pie from its required fields.
    #[must_use]
    pub fn new(config: &'a [ChartSeries], row: &'a ChartRow, size: f32) -> Self {
        Self {
            config,
            row,
            size,
            arc_width: None,
        }
    }
    setters!(const
        config: &'a [ChartSeries],
        row: &'a ChartRow,
        size: f32,
        arc_width: Option<f32>,
    );
}

/// One row of a tooltip.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChartTooltipItem {
    /// Series name shown beside the formatted value.
    pub label: String,
    /// Already-formatted value displayed to the reader.
    pub value: String,
    /// Swatch colour for this tooltip entry.
    pub color: Color,
}

impl ChartTooltipItem {
    /// Creates the chart tooltip item from its required fields.
    #[must_use]
    pub fn new(label: String, value: String, color: Color) -> Self {
        Self { label, value, color }
    }
    setters!(
        label: String,
        value: String,
        color: Color,
    );
}

/// The x axis under the plot, as tall as unovis measures it: a 6px tick, 8px
/// padding and the 12px label's box.
const X_AXIS: f32 = 27.0;
/// Minimum height of a visible category axis, matching Recharts' default.
const MIN_CATEGORY_AXIS: f32 = 30.0;
/// Offset from the category tick's margin to the top of the native line box.
const CATEGORY_TICK: f32 = 2.5;
const TICK_LINE_HEIGHT: f32 = 16.0;
/// Where the tick labels' 16px line starts under the plot, so its middle sits
/// where unovis centres the label: tick, padding and half the font (20px).
const TICK_TOP: f32 = 12.0;
/// The y axis left of the plot: its 6px tick, drawn transparent, and half its stroke.
const Y_AXIS: f32 = 6.5;
/// How far the first and last points of an area or line sit from the sides, so their ticks fit.
const EDGE: f32 = 16.0;
/// The crosshair's dot on each series at the hovered row (`circleRadius`); the
/// plot keeps this much room above and beside it so a dot is never cut.
const DOT: f32 = 4.0;

/// The chart's frame (`ChartContainer`): a column, centred, in `text-xs`.
#[must_use]
pub fn chart_container(items: impl FnOnce(&mut gui::Lay<gui::layout::lay::kind::Column>)) -> Div {
    gui::column(items)
        .named("chart")
        .width(pct(100.0))
        .text_size(12.0)
        .line_height(TICK_LINE_HEIGHT)
}

/// Units of data x a day of [`ChartRow::x`]: the plot's x is whole units,
/// this fine that a row lands within a 65536th of a day.
const X_UNIT: f32 = 65_536.0;

/// An area, bar or line chart, with a y grid and x ticks when it has axes, and a
/// tooltip for the hovered category when it has a crosshair. Its series are
/// retained across data, palette and size changes. A different mark kind or
/// series count rebuilds the plot with the corresponding marks.
#[must_use]
pub fn chart_xy<M>(chart: impl IntoValue<ChartXy, M>) -> Div {
    let source = chart.into_value();
    div()
        .named("chart-xy")
        .position(Position::Relative)
        .width(pct(100.0))
        .aspect_ratio(16.0 / 9.0)
        .child(once::component(move || {
            let slot = Signal::labeled("chart slot", (0.0, 0.0));
            let props = Computed::new(move || {
                Rc::new(match &source {
                    Value::Fixed(c) => c.clone(),
                    Value::Bound(f) => f(),
                })
            });
            let geometry = Computed::new(move || Geometry::new(props.get(), slot.get()));
            let layers = dynamic_view(
                move || props.with(|c| c.shape()),
                move |&shape| {
                    once::component(move || {
                        let data: Vec<Series> = (0..shape.series).map(|_| series()).collect();
                        let hover_rows = (shape.crosshair && shape.kind != MarkKind::Bar).then(series);
                        let floors: Vec<Series> = if shape.kind == MarkKind::Area {
                            (1..shape.series).map(|_| series()).collect()
                        } else {
                            Vec::new()
                        };
                        let sides: Vec<_> = if floors.is_empty() {
                            Vec::new()
                        } else {
                            data.iter().map(|_| [AreaBand::new(), AreaBand::new()]).collect()
                        };
                        let fill = (data.clone(), floors.clone(), sides.clone());
                        // The rows into the series, now and whenever they change. The
                        // mark's kind is this shape's; its paddings and radius reach
                        // the marks through their readers and load no rows.
                        let rows = move || props.with(|c| c.rows.clone());
                        let load = move |rows: &Vec<ChartRow>| {
                            let xs: Vec<i64> = rows
                                .iter()
                                .enumerate()
                                .map(|(i, row)| match shape.kind {
                                    MarkKind::Bar => band_edge(i).saturating_add(1),
                                    MarkKind::Area | MarkKind::Line => data_x(row.x),
                                })
                                .collect();
                            load_series(shape.kind, rows, &xs, &fill.0, &fill.1, &fill.2);
                            if let Some(hover_rows) = hover_rows {
                                let ys: Vec<_> = rows
                                    .iter()
                                    .map(|row| {
                                        if row.values.iter().take(shape.series).any(|v| v.is_finite()) {
                                            0.0
                                        } else {
                                            f64::NAN
                                        }
                                    })
                                    .collect();
                                hover_rows.set(&xs, &ys);
                            }
                        };
                        // Seed the mounted series once; the watch delivers every subsequent change of mark or rows.
                        load(&gui::untracked(rows));
                        let _rows = watch(rows, move |new, _| load(new));
                        xy(shape, geometry, props, &data, &floors, &sides, hover_rows)
                    })
                },
            );
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .size(pct(100.0))
                .on_measured(move |gui::Placed { bounds, .. }| slot.set((bounds.width, bounds.height)))
                .child(layers)
        }))
}

/// Each mark's floor and value at a row. Areas accumulate separately on each side of zero.
fn row_marks(kind: MarkKind, row: &ChartRow, n: usize) -> impl Iterator<Item = (f32, f32)> + '_ {
    let (mut negative, mut positive) = (0.0, 0.0);
    (0..n).map(move |j| {
        let value = sample(row, j);
        if kind == MarkKind::Area {
            let sum = if value < 0.0 { &mut negative } else { &mut positive };
            stack(sum, value)
        } else {
            (0.0, value)
        }
    })
}

fn sample(row: &ChartRow, j: usize) -> f32 {
    let value = row.values.get(j).copied().unwrap_or(0.0);
    if value.is_finite() { value } else { f32::NAN }
}

fn stack(sum: &mut f32, value: f32) -> (f32, f32) {
    let floor = *sum;
    let top = floor + value;
    if top.is_finite() {
        *sum = top;
    }
    (floor, top)
}

#[derive(Clone, Copy)]
struct AreaBand {
    top: Series,
    floor: Series,
}

impl AreaBand {
    fn new() -> Self {
        Self {
            top: series(),
            floor: series(),
        }
    }

    fn set(self, xs: &[i64], samples: &BandSamples) {
        self.top.set(xs, &samples.tops);
        self.floor.set(xs, &samples.floors);
    }
}

#[derive(Default)]
struct BandSamples {
    tops: Vec<f64>,
    floors: Vec<f64>,
}

impl BandSamples {
    fn push(&mut self, (floor, top): (f32, f32)) {
        self.tops.push(f64::from(top));
        self.floors.push(f64::from(floor));
    }
}

fn load_series(
    kind: MarkKind,
    rows: &[ChartRow],
    xs: &[i64],
    data: &[Series],
    floors: &[Series],
    sides: &[[AreaBand; 2]],
) {
    let split = !sides.is_empty()
        && rows
            .iter()
            .any(|row| row.values.iter().take(data.len()).any(|v| v.is_finite() && *v < 0.0));
    if split {
        let mut bands: Vec<_> = sides
            .iter()
            .map(|_| [BandSamples::default(), BandSamples::default()])
            .collect();
        let mut knots = Vec::new();
        split_area_samples(rows, &mut knots, &mut bands);
        for (sides, bands) in sides.iter().zip(bands) {
            for (side, samples) in sides.iter().zip(bands) {
                side.set(&knots, &samples);
            }
        }
        for series in data.iter().chain(floors) {
            series.set(&[], &[]);
        }
        return;
    }
    for side in sides.iter().flatten() {
        side.top.set(&[], &[]);
        side.floor.set(&[], &[]);
    }
    let mut values: Vec<_> = data.iter().map(|_| Vec::with_capacity(rows.len())).collect();
    let mut bases: Vec<_> = floors.iter().map(|_| Vec::with_capacity(rows.len())).collect();
    for row in rows {
        for (j, (samples, (floor, value))) in values.iter_mut().zip(row_marks(kind, row, data.len())).enumerate() {
            samples.push(f64::from(value));
            if let Some(samples) = j.checked_sub(1).and_then(|i| bases.get_mut(i)) {
                samples.push(f64::from(floor));
            }
        }
    }
    for (series, samples) in data.iter().zip(values).chain(floors.iter().zip(bases)) {
        series.set(xs, &samples);
    }
}

/// The knot where the thickness of one series crosses zero within a row interval.
fn crossing(a: f32, b: f32) -> Option<f64> {
    ((a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0)).then(|| f64::from(a) / (f64::from(a) - f64::from(b)))
}

#[expect(
    clippy::as_conversions,
    reason = "interpolated finite f32 samples stay within f32 range"
)]
fn interpolate(a: f32, b: f32, t: f64) -> f32 {
    (f64::from(a) * (1.0 - t) + f64::from(b) * t) as f32
}

/// Interpolate the individual thicknesses before stacking. Every crossing is a
/// knot for the bands above it too, so their floors follow the stacks' bends.
fn split_area_samples(rows: &[ChartRow], xs: &mut Vec<i64>, bands: &mut [[BandSamples; 2]]) {
    let n = bands.len();
    let mut times = Vec::new();
    let mut emit = |x, value: &dyn Fn(usize) -> f32| {
        xs.push(data_x(x));
        let (mut positive, mut negative) = (0.0, 0.0);
        for (j, [above, below]) in bands.iter_mut().enumerate() {
            let value = value(j);
            above.push(stack(&mut positive, if value >= 0.0 { value } else { f32::NAN }));
            below.push(stack(&mut negative, if value <= 0.0 { value } else { f32::NAN }));
        }
    };
    for (j, row) in rows.iter().enumerate() {
        emit(row.x, &|series| sample(row, series));
        let Some(next) = rows.get(j.saturating_add(1)) else {
            break;
        };
        times.clear();
        times.extend((0..n).filter_map(|series| crossing(sample(row, series), sample(next, series))));
        times.sort_unstable_by(f64::total_cmp);
        times.dedup();
        for &t in &times {
            emit(interpolate(row.x, next.x, t), &|series| {
                let (a, b) = (sample(row, series), sample(next, series));
                if crossing(a, b) == Some(t) {
                    0.0
                } else {
                    interpolate(a, b, t)
                }
            });
        }
    }
}

/// A row's x in the plot's units.
#[expect(
    clippy::as_conversions,
    reason = "days times 65536 as whole units, far inside an i64"
)]
fn data_x(x: f32) -> i64 {
    (f64::from(x) * f64::from(X_UNIT)).round() as i64
}

/// Two plot units per band, with the series sample halfway between its edges.
fn band_edge(index: usize) -> i64 {
    i64::try_from(index).unwrap_or(i64::MAX).saturating_mul(2)
}

/// Pixels as whole data units at `per` pixels a unit.
#[expect(
    clippy::as_conversions,
    reason = "a pixel span as whole data units, far inside an i64"
)]
fn units(px: f32, per: f64) -> i64 {
    (f64::from(px) / per).round() as i64
}

/// The chart's frame, grid, plot and ticks. What hovering shows (the dots
/// and the tooltip) are instances of their own that read `active`, so
/// hovering renders them, not the plot.
fn xy(
    shape: PlotShape,
    g: Computed<Geometry>,
    chart: Computed<Rc<ChartXy>>,
    data: &[Series],
    floors: &[Series],
    sides: &[[AreaBand; 2]],
    hover_rows: Option<Series>,
) -> Div {
    let t = crate::theme::use_theme();
    let active: Signal<Option<usize>> = Signal::labeled("chart active", None);
    let set_hover = move |hit: Option<gui::chunk::plot::Hover>| {
        active.set(hit.and_then(|hit| usize::try_from(hit.index).ok()));
    };
    let mut marks = shape.marks(data, floors, sides, g);
    if shape.crosshair && shape.kind == MarkKind::Bar {
        // The same painted rectangle that admits the hover carries its original row index.
        marks = marks.on_hover(set_hover);
    }
    // This plot indexes original categories by x. Its only mark has no stroke
    // or fill, and the painted lines and areas never participate in its hit test.
    let hover_plot = hover_rows.map(|rows| {
        plot()
            .x_with(move || g.with(Geometry::x_range))
            .y(0.0, 1.0)
            .mark(line(rows).color(Color::TRANSPARENT).width(0.0))
            .on_hover(set_hover)
    });
    let left = Computed::new(move || g.with(|g| g.left));
    let bottom = Computed::new(move || g.with(|g| g.bottom));
    let width = Computed::new(move || g.with(|g| g.slot.0));
    let height = Computed::new(move || g.with(|g| g.slot.1));
    let plot_height = Computed::new(move || g.with(|g| g.height));
    let grid_values = Computed::new(move || g.with(Geometry::grid_values));
    let grid = grid_lines(g, grid_values, t, shape.kind);
    let zero = Computed::new(move || {
        g.with(|g| (g.min < 0.0 && !grid_values.with(|values| values.contains(&0.0))).then(|| g.y(0.0) - 0.5))
    });
    let zero_line = div()
        .position(Position::Absolute)
        .left(move || left.get())
        .right(0.0)
        .top(move || zero.get().unwrap_or(0.0))
        .height(1.0)
        .display(move || {
            if zero.get().is_some() {
                Display::Flex
            } else {
                Display::None
            }
        })
        .background(move || t.color(crate::theme::ColorRole::Border))
        .pass_through_all(true);
    let ticks = tick_labels(g, chart, t).when(shape.kind == MarkKind::Bar, |d| d.line_height(TICK_LINE_HEIGHT));
    let hovered = move || {
        let i = active.get()?;
        chart.with(|c| {
            let indices = c
                .rows
                .get(i)?
                .values
                .iter()
                .take(c.config.len())
                .enumerate()
                .filter_map(|(j, value)| value.is_finite().then_some(j))
                .collect::<Vec<_>>();
            (!indices.is_empty()).then_some((i, indices, c.crosshair?))
        })
    };
    let dots = gui::component::redraw(hovered, move |hit| {
        hit.as_ref().map(|(i, indices, _)| {
            let i = *i;
            let ys = Computed::new(move || g.with(|g| g.dot_positions(i)));
            div()
                .position(Position::Absolute)
                .left(move || g.with(|g| g.xs.get(i).copied().unwrap_or(0.0) - DOT))
                .top(0.0)
                .pass_through_all(true)
                .children(indices.iter().copied().map(|series| {
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(move || ys.with(|ys| ys.get(series).and_then(|y| *y).unwrap_or(0.0) - DOT))
                        .display(move || {
                            if ys.with(|ys| ys.get(series).is_some_and(Option::is_some)) {
                                Display::Flex
                            } else {
                                Display::None
                            }
                        })
                        .size(2.0 * DOT)
                        .radius(DOT)
                        .background(move || {
                            chart.with(|c| c.config.get(series).map_or(Color::TRANSPARENT, |s| s.color))
                        })
                }))
        })
    });
    let tooltip = gui::component::redraw(hovered, move |hit| {
        hit.as_ref()
            .map(|(i, series, crosshair)| category(g, chart, *i, series, *crosshair))
    });
    let place_plot = move |drawn: gui::Drawn| {
        drawn
            .position(Position::Absolute)
            .left(move || left.get())
            .top(move || bottom.get() - plot_height.get())
            .width(move || (width.get() - left.get()).max(0.0))
            .height(move || plot_height.get())
    };
    div()
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .width(move || width.get())
        .height(move || height.get())
        .child(grid)
        .child(zero_line)
        .when(shape.kind != MarkKind::Bar, |d| d.child(dots))
        .child(place_plot(marks.build().named("chart-plot")))
        .children(hover_plot.map(|p| place_plot(p.build())))
        .child(ticks)
        .child(tooltip)
}

/// Grid rules share one colour and are equally spaced between the first and last ticks.
fn grid_lines(g: Computed<Geometry>, values: Computed<Vec<f32>>, theme: crate::ThemeHandle, kind: MarkKind) -> Div {
    use gui::style::{Calc, LinearGradient, Stop, StopColor};
    let left = Computed::new(move || g.with(|g| g.left));
    let top = Computed::new(move || g.with(|g| values.with(|v| v.last().map_or(g.bottom, |&v| g.y(v)))));
    let bottom = Computed::new(move || g.with(|g| g.slot.1 - values.with(|v| v.first().map_or(g.bottom, |&v| g.y(v)))));
    let lines = each(
        // The ticks are evenly spaced, so a rule keeps its place when their values change.
        move || values.with(|values| (0..values.len()).collect()),
        |place| *place,
        |_| {
            // A single currentColor stop resolves to a solid fill. Newly visible
            // rules inherit the grid's ink just as tick labels inherit theirs.
            let ink = LinearGradient::new(
                0.0,
                [Stop {
                    color: StopColor::CURRENT,
                    at: Calc::px(0.0),
                }]
                .into(),
            );
            div()
                .height(0.0)
                .flex_shrink(0.0)
                .child(div().height(1.0).background_image(ink))
        },
    );
    div()
        .position(Position::Absolute)
        .left(move || left.get())
        .right(0.0)
        .top(move || top.get() - 0.5)
        .bottom(move || bottom.get() + 0.5)
        .display(Display::Flex)
        .flex_direction(FlexDirection::ColumnReverse)
        .justify_content(Justify::Between)
        .text_color(move || {
            let border = theme.color(crate::theme::ColorRole::Border);
            if kind == MarkKind::Bar {
                border.opacity(0.5)
            } else {
                border
            }
        })
        .child(lines)
}

/// Labels sit at category centers for bars, or at the continuous x values
/// for areas and lines. Interval weights position them between the endpoints.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum TickSlot {
    Label(usize, String),
    Interval(usize, u32),
}

impl ChartXy {
    fn tick_slots(&self) -> Vec<TickSlot> {
        if self.x_tick_margin.is_none() {
            return Vec::new();
        }
        let intervals = self.rows.iter().zip(self.rows.iter().skip(1));
        let weight = |previous: &ChartRow, row: &ChartRow| match self.mark {
            ChartMark::Bar { .. } => 1.0,
            _ => row.x - previous.x,
        };
        let largest = intervals.clone().map(|(a, b)| weight(a, b)).fold(0.0, f32::max);
        // Ordinary intervals keep the same slot when a longer interval arrives.
        // Rescale only when the largest weight would exceed Lay's supported range.
        let scale = (largest / gui::layout::engine::typed::MAX_WEIGHT).max(1.0);
        let mut slots = Vec::with_capacity(self.rows.len().saturating_mul(2));
        if let Some(first) = self.rows.first() {
            slots.push(TickSlot::Label(0, first.tick.clone()));
        }
        for (index, (previous, row)) in intervals.enumerate() {
            slots.push(TickSlot::Interval(index, (weight(previous, row) / scale).to_bits()));
            slots.push(TickSlot::Label(index.saturating_add(1), row.tick.clone()));
        }
        slots
    }
}

fn tick_labels(g: Computed<Geometry>, chart: Computed<Rc<ChartXy>>, theme: crate::ThemeHandle) -> Div {
    let ends = Computed::new(move || {
        g.with(|g| {
            let first = g.xs.first().copied().unwrap_or(g.left);
            let last = g.xs.last().copied().unwrap_or(g.left);
            (first.min(last), g.slot.0 - first.max(last), first > last)
        })
    });
    let left = Computed::new(move || ends.with(|e| e.0));
    let right = Computed::new(move || ends.with(|e| e.1));
    let reversed = Computed::new(move || ends.with(|e| e.2));
    let top = Computed::new(move || g.with(|g| g.tick_top));
    gui::row(|axis| {
        axis.each(
            move || {
                let mut slots = chart.with(|c| c.tick_slots());
                if reversed.get() {
                    slots.reverse();
                }
                slots
            },
            Clone::clone,
            |axis, row| match row.key() {
                TickSlot::Interval(_, weight) => {
                    axis.fill(f32::from_bits(weight), div());
                }
                TickSlot::Label(_, label) => {
                    axis.fixed(
                        0.0,
                        div()
                            .named("chart-tick")
                            .width(0.0)
                            .display(Display::Flex)
                            .justify_content(Justify::Center)
                            .nowrap(true)
                            .child(text(label)),
                    );
                }
            },
        );
    })
    .position(Position::Absolute)
    .left(move || left.get())
    .right(move || right.get())
    .top(move || top.get())
    .text_color(move || theme.color(crate::theme::ColorRole::MutedForeground))
}

fn category(
    g: Computed<Geometry>,
    chart: Computed<Rc<ChartXy>>,
    i: usize,
    series: &[usize],
    crosshair: ChartCrosshair,
) -> Div {
    let bounds = Computed::new(move || g.with(|g| g.column(i).unwrap_or_default()));
    let title = (!crosshair.hide_label).then(|| {
        gui::text_bound(move || chart.with(|c| c.rows.get(i).map_or_else(String::new, |row| row.label.clone())))
    });
    let items = series.iter().copied().map(|j| {
        let label =
            gui::text_bound(move || chart.with(|c| c.config.get(j).map_or_else(String::new, |s| s.label.clone())));
        let value = gui::text_bound(move || {
            chart.with(|c| {
                c.rows
                    .get(i)
                    .and_then(|row| row.values.get(j))
                    .filter(|v| v.is_finite())
                    .map_or_else(String::new, |v| chart_value(*v))
            })
        });
        let color = move || chart.with(|c| c.config.get(j).map(|s| s.color));
        (label, value, color)
    });
    div()
        .named("chart-category")
        .pass_through()
        .position(Position::Absolute)
        .left(move || bounds.with(|b| px(b.0)))
        .top(0.0)
        .width(move || bounds.with(|b| (b.1 - b.0).max(0.0)))
        .height(move || g.with(|g| g.bottom))
        .child(deferred(
            Positioning::Anchored {
                side: Side::Right,
                align: SideAlign::Center,
                offset: 8.0,
                match_width: false,
                fit_height: false,
            },
            tooltip_card(title, items, crosshair.indicator),
        ))
}

/// A pie or donut, slices clockwise from twelve o'clock in config order.
#[must_use]
pub fn chart_pie(pie: &ChartPie<'_>) -> Div {
    let total: f32 = pie.row.values.iter().map(|v| v.max(0.0)).sum();
    let r = pie.size / 2.0;
    let inner = pie.arc_width.map_or(0.0, |w| (r - w).max(0.0));
    let mut start = 0.0_f32;
    let slices: Vec<Figure> = pie
        .config
        .iter()
        .zip(&pie.row.values)
        .filter(|_| total > 0.0)
        .map(|(series, v)| {
            let end = start + v.max(0.0) / total * TAU;
            let outer = arc(
                Path::builder().move_to(r + r * start.sin(), r - r * start.cos()),
                r,
                r,
                start,
                end,
            );
            let slice = if inner > 0.0 {
                arc(
                    outer.line_to(r + inner * end.sin(), r - inner * end.cos()),
                    r,
                    inner,
                    end,
                    start,
                )
            } else {
                outer.line_to(r, r)
            };
            start = end;
            slice.close().fill(series.color)
        })
        .collect();
    div()
        .named("chart-pie")
        .width(pie.size)
        .height(pie.size)
        .child(figures(slices).width(pie.size).height(pie.size))
}

/// The tooltip's card (`ChartTooltipContent`): an optional title, then one
/// row per series with its swatch, name and value.
#[must_use]
pub fn chart_tooltip_content(label: Option<&str>, items: &[ChartTooltipItem], indicator: ChartIndicator) -> Div {
    tooltip_card(
        label.map(text),
        items
            .iter()
            .map(|item| (text(item.label.clone()), text(item.value.clone()), item.color)),
        indicator,
    )
}

fn tooltip_card<C, M>(
    mut label: Option<gui::Text>,
    items: impl ExactSizeIterator<Item = (gui::Text, gui::Text, C)>,
    indicator: ChartIndicator,
) -> Div
where
    C: IntoValue<Option<Color>, M>,
{
    let t = crate::use_theme();
    let design = crate::use_design();
    let nest_label = items.len() == 1 && indicator != ChartIndicator::Dot;
    let mut nested = if nest_label { label.take() } else { None };
    div()
        .named("chart-tooltip")
        .display(Display::Grid)
        .min_width(128.0)
        .align_items(Align::Start)
        .gap(6.0)
        .radius(move || t.corner(design.chart().tooltip))
        .border(1.0)
        .border_color(move || t.colors().border.opacity(0.5))
        .background(move || t.colors().background)
        .text_color(move || t.colors().foreground)
        .padding_x(10.0)
        .padding_y(6.0)
        .text_size(12.0)
        .line_height(16.0)
        .shadow([
            Shadow::default()
                .x(0.0)
                .y(20.0)
                .blur(25.0)
                .spread(-5.0)
                .color(Color::BLACK.opacity(0.1)),
            Shadow::default()
                .x(0.0)
                .y(8.0)
                .blur(10.0)
                .spread(-6.0)
                .color(Color::BLACK.opacity(0.1)),
        ])
        .when_some(label, |d, l| d.child(l.font_weight(500)))
        .child(
            div()
                .display(Display::Grid)
                .gap(6.0)
                .children(items.map(|(name, value, color)| {
                    let swatch = match indicator {
                        ChartIndicator::Dot => Some(div().size(10.0)),
                        ChartIndicator::Line => Some(div().width(4.0)),
                        ChartIndicator::Hidden => None,
                    };
                    div()
                        .display(Display::Flex)
                        .width(pct(100.0))
                        .flex_wrap(true)
                        .gap(8.0)
                        .align_items(Align::Stretch)
                        .when(indicator == ChartIndicator::Dot, |d| d.align_items(Align::Center))
                        .when_some(swatch, |d, s| d.child(s.flex_shrink(0.0).radius(2.0).background(color)))
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex(Flex::grow(1.0))
                                .justify_content(Justify::Between)
                                .line_height(LineHeight::Relative(1.0))
                                .when(nest_label, |d| d.align_items(Align::End))
                                .when(!nest_label, |d| d.align_items(Align::Center))
                                .child(
                                    div()
                                        .display(Display::Grid)
                                        .gap(6.0)
                                        .when_some(nested.take(), |d, l| d.child(l.font_weight(500)))
                                        .child(name.text_color(move || t.colors().muted_foreground)),
                                )
                                .child(
                                    value
                                        .font_family(FontFamily::GEIST_MONO)
                                        .font_weight(500)
                                        .text_color(move || t.colors().foreground),
                                ),
                        )
                })),
        )
}

/// The legend (`ChartLegendContent`): each series' swatch and name, centred under the chart.
#[must_use]
pub fn chart_legend_content(config: &[ChartSeries]) -> Div {
    gui::row(|legend| {
        legend.spacer();
        for s in config {
            legend.hug(
                gui::row(|item| {
                    item.fixed(8.0, div().size(8.0).radius(2.0).background(s.color));
                    item.hug(text(s.label.clone()));
                })
                .align_items(Align::Center)
                .gap(6.0),
            );
        }
        legend.spacer();
    })
    .named("chart-legend")
    .align_items(Align::Center)
    .gap(16.0)
    .padding_top(12.0)
}

/// What the chart shows, in words: one sentence per row.
#[must_use]
pub fn chart_summary(config: &[ChartSeries], rows: &[ChartRow]) -> String {
    rows.iter()
        .map(|row| {
            let values: Vec<String> = config
                .iter()
                .zip(&row.values)
                .map(|(s, v)| format!("{} {}", s.label, chart_value(*v)))
                .collect();
            format!("{}: {}.", row.label, values.join(", "))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A value as `toLocaleString` writes it in English: thousands grouped, up to three decimals.
#[must_use]
pub fn chart_value(v: f32) -> String {
    let plain = format!("{}", (v * 1000.0).round() / 1000.0);
    let (sign, digits) = plain.strip_prefix('-').map_or(("", plain.as_str()), |d| ("-", d));
    let (int, frac) = digits.split_once('.').map_or((digits, None), |(i, f)| (i, Some(f)));
    let mut grouped = String::from(sign);
    for (i, c) in int.chars().enumerate() {
        if i > 0 && int.len().saturating_sub(i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if let Some(f) = frac {
        grouped.push('.');
        grouped.push_str(f);
    }
    grouped
}

/// Where each row and value lands. Bars follow Recharts' category bands.
#[derive(PartialEq)]
struct Geometry {
    slot: (f32, f32),
    chart: Rc<ChartXy>,
    /// Where the plot starts, right of the y axis.
    left: f32,
    /// The y of the plot's lower edge.
    bottom: f32,
    /// The y of the top of the tick label line box.
    tick_top: f32,
    /// From the plot's top to `bottom`.
    height: f32,
    /// The smallest value the y axis reaches.
    min: f32,
    /// The largest value the y axis reaches.
    max: f32,
    /// The y axis' ticks, from `min` to `max`.
    ticks: Vec<f32>,
    /// Width of one category band. Zero for areas and lines.
    band: f32,
    /// The x of each row.
    xs: Vec<f32>,
}

impl Geometry {
    fn new(chart: Rc<ChartXy>, slot: (f32, f32)) -> Self {
        let left = if chart.y_axis { Y_AXIS } else { 0.0 };
        let bars = matches!(chart.mark, ChartMark::Bar { .. });
        let (axis_height, tick_offset) = match chart.x_tick_margin {
            Some(margin) if bars => {
                let offset = margin + CATEGORY_TICK;
                ((offset + TICK_LINE_HEIGHT).max(MIN_CATEGORY_AXIS), offset)
            }
            Some(margin) => (margin + X_AXIS - TICK_TOP, margin),
            None => (0.0, 0.0),
        };
        let bottom = slot.1 - axis_height;
        // The crosshair's bleed: room for its dot past the axes' margins.
        let dot = if !bars && chart.crosshair.is_some() { DOT } else { 0.0 };
        let height = (bottom - dot).max(0.0);
        let width = (slot.0 - left).max(0.0);
        let (min, max) = chart
            .rows
            .iter()
            .flat_map(|row| row_marks(chart.kind(), row, row.values.len()))
            .filter(|(_, value)| value.is_finite())
            .fold((0.0_f32, 0.0_f32), |(min, max), (_, value)| {
                (min.min(value), max.max(value))
            });
        // Every mark's axis ends on ticks, where the grid draws its outer lines. The room this
        // leaves above most data also holds a smoothed curve, which rises past its own points;
        // a peak that is itself a tick has none.
        let ticks = axis_ticks(min, max, chart.y_ticks);
        let min = ticks.first().copied().unwrap_or(min);
        let max = ticks.last().copied().unwrap_or(max);
        let (band, xs) = if bars {
            let band = width / count(chart.rows.len().max(1));
            let xs = (0..chart.rows.len()).map(|i| left + (count(i) + 0.5) * band).collect();
            (band, xs)
        } else {
            // Leave room for the ticks and dots at the ends of the continuous range.
            let (from, to) = (left + EDGE.max(dot - left), left + width - EDGE.max(dot));
            let first = chart.rows.first().map_or(0.0, |r| r.x);
            let span = chart.rows.last().map_or(0.0, |r| r.x) - first;
            let xs = chart
                .rows
                .iter()
                .map(|row| {
                    if span > 0.0 {
                        from + (row.x - first) / span * (to - from)
                    } else {
                        left + width / 2.0
                    }
                })
                .collect();
            (0.0, xs)
        };
        Self {
            chart,
            slot,
            left,
            bottom,
            tick_top: bottom + tick_offset,
            height,
            min,
            max,
            ticks,
            band,
            xs,
        }
    }

    #[expect(clippy::as_conversions, reason = "the signed domain fraction fits in f32")]
    fn y(&self, value: f32) -> f32 {
        let fraction = if self.min == 0.0 {
            value / self.max
        } else {
            let (min, max) = self.y_range();
            ((f64::from(value) - min) / (max - min)) as f32
        };
        self.bottom - fraction * self.height
    }

    fn y_range(&self) -> (f64, f64) {
        (f64::from(self.min), f64::from(self.max))
    }

    /// Hit bounds for a single category, halfway to its neighbours.
    fn column(&self, i: usize) -> Option<(f32, f32)> {
        let x = *self.xs.get(i)?;
        let left = i
            .checked_sub(1)
            .and_then(|j| self.xs.get(j))
            .map_or(self.left, |&v| x.midpoint(v));
        let right = self.xs.get(i.saturating_add(1)).map_or(self.slot.0, |&v| x.midpoint(v));
        Some((left, right))
    }

    /// A grid line lies at every tick of the y axis.
    fn grid_values(&self) -> Vec<f32> {
        if self.chart.horizontal_grid {
            self.ticks.clone()
        } else {
            Vec::new()
        }
    }

    /// The plot's x domain, aligned with the row positions in [`Self::xs`].
    fn x_range(&self) -> (i64, i64) {
        let chart = &self.chart;
        if matches!(chart.mark, ChartMark::Bar { .. }) {
            return (0, band_edge(chart.rows.len().max(1)));
        }
        let width = (self.slot.0 - self.left).max(0.0);
        let first = chart.rows.first().map_or(0, |r| data_x(r.x));
        let last = chart.rows.last().map_or(0, |r| data_x(r.x));
        let (from, to) = (
            self.xs.first().copied().unwrap_or(self.left),
            self.xs.last().copied().unwrap_or(self.left),
        );
        // Pixels a unit, and the units left of the first row.
        let (per, x0) = if last > first && to > from {
            #[expect(clippy::as_conversions, reason = "a span of units to a scale")]
            let per = f64::from(to - from) / last.saturating_sub(first) as f64;
            (per, first.saturating_sub(units(from - self.left, per)))
        } else {
            (1.0, first.saturating_sub(units(from - self.left, 1.0)))
        };
        let x1 = x0.saturating_add(units(width, per).max(1));
        (x0, x1)
    }

    /// Bar `j` of a group: its left edge relative to the band center and its width.
    fn bar(&self, j: usize) -> (f32, f32) {
        let ChartMark::Bar {
            group_padding,
            bar_padding,
            ..
        } = self.chart.mark
        else {
            return (0.0, 0.0);
        };
        let n = count(self.chart.config.len().max(1));
        let group = self.band * (1.0 - group_padding.clamp(0.0, 1.0));
        let gap = bar_padding.max(0.0);
        let gaps = gap * (n - 1.0);
        // Recharts drops the gaps when the band is too narrow and truncates widths over one pixel.
        let (available, gap) = if gaps < group {
            (group - gaps, gap)
        } else {
            (group, 0.0)
        };
        let width = available / n;
        let width = if width > 1.0 { width.floor() } else { width };
        (-group / 2.0 + count(j) * (width + gap), width)
    }

    /// Heights of the crosshair dots at row `i`, stacked in series order for an area chart.
    fn dot_positions(&self, i: usize) -> Vec<Option<f32>> {
        let Some(row) = self.chart.rows.get(i) else {
            return Vec::new();
        };
        row_marks(self.chart.kind(), row, self.chart.config.len())
            .map(|(_, value)| value.is_finite().then(|| self.y(value)))
            .collect()
    }
}

/// The y axis' ticks, lowest first, over data from `min` (zero or less) to `max` (zero or more):
/// Recharts' `getNiceTickValues`. One step serves both sides of zero, so zero is always a tick and
/// the ticks are evenly spaced. They are `count` in all, or the axis' ends and zero alone when
/// `count` is fewer than those.
#[expect(clippy::as_conversions, reason = "a tick is capped at f32's range")]
fn axis_ticks(min: f32, max: f32, count: u8) -> Vec<f32> {
    // The decimal a value was written as: 0.3 as an f32 is a little more than 0.3, and would take a further step.
    let decimal = |v: f32| v.to_string().parse().unwrap_or(f64::from(v));
    let count = count.max(if min < 0.0 && max > 0.0 { 3 } else { 2 });
    let intervals = f64::from(count) - 1.0;
    let (low, high) = if min < 0.0 || max > 0.0 {
        (decimal(min), decimal(max))
    } else {
        (0.0, intervals)
    };
    let rough = (high - low) / intervals;
    let magnitude = rough.log10().floor();
    let quantum = 10_f64.powf(magnitude) * if magnitude == 0.0 { 1.0 } else { 0.5 };
    // A quotient's own rounding error is not a further step.
    let steps = |v: f64| (v - 1e-9).ceil().max(0.0);
    let mut quanta = steps(rough / quantum);
    let (step, below) = loop {
        let step = quanta * quantum;
        let (below, above) = (steps(-low / step), steps(high / step));
        let spare = intervals - below - above;
        if spare >= 0.0 {
            // Spare ticks go above, or below when no value is above zero.
            break (step, if high > 0.0 { below } else { below + spare });
        }
        quanta += 1.0;
    };
    (0..count)
        .map(|i| ((f64::from(i) - below) * step).clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32)
        .collect()
}

impl PlotShape {
    fn marks(
        self,
        data: &[Series],
        floors: &[Series],
        sides: &[[AreaBand; 2]],
        geometry: Computed<Geometry>,
    ) -> gui::chunk::plot::Plot {
        let mut p = plot()
            .x_with(move || geometry.with(Geometry::x_range))
            .y_with(move || geometry.with(Geometry::y_range))
            .base(0.0);
        for (j, s) in data.iter().enumerate() {
            let ink =
                Computed::new(move || geometry.with(|g| g.chart.config.get(j).map_or(Color::TRANSPARENT, |s| s.color)));
            let color = move || ink.get();
            p = p.mark(match self.kind {
                MarkKind::Area => {
                    let a = area(*s)
                        .natural()
                        .color(move || color().opacity(0.4))
                        .stroke(color, 1.0);
                    match j.checked_sub(1).and_then(|b| floors.get(b)) {
                        Some(below) => a.on(*below),
                        None => a,
                    }
                }
                MarkKind::Line => line(*s).natural().color(color).width(2.0),
                MarkKind::Bar => bars(*s)
                    .width(move || geometry.with(|g| g.bar(j).1))
                    .offset(move || geometry.with(|g| g.bar(j).0))
                    .corners(move || {
                        geometry.with(|g| match g.chart.mark {
                            ChartMark::Bar { radius, .. } => radius,
                            ChartMark::Area | ChartMark::Line => Corners::all(0.0),
                        })
                    })
                    .color(color),
            });
        }
        for (j, sides) in sides.iter().enumerate() {
            let ink =
                Computed::new(move || geometry.with(|g| g.chart.config.get(j).map_or(Color::TRANSPARENT, |s| s.color)));
            for side in sides {
                p = p.mark(
                    area(side.top)
                        .on(side.floor)
                        .color(move || ink.get().opacity(0.4))
                        .stroke(move || ink.get(), 1.0),
                );
            }
        }
        p
    }
}

/// Convert a count to the plot's pixel-coordinate precision.
#[expect(clippy::as_conversions, reason = "plot dimensions are f32")]
fn count(n: usize) -> f32 {
    n as f32
}

/// `shape` continued along the circle of radius `r` about `(c, c)` from angle
/// `from` to `to` (radians clockwise from twelve o'clock), in cubic pieces of
/// at most a quarter turn.
fn arc(mut shape: PathBuilder, c: f32, r: f32, from: f32, to: f32) -> PathBuilder {
    let point = |a: f32| (c + r * a.sin(), c - r * a.cos());
    let mut at = from;
    for _ in 0..8 {
        let step = (to - at).clamp(-FRAC_PI_2, FRAC_PI_2);
        if step.abs() < 1e-4 {
            break;
        }
        let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
        let (p0, p1) = (point(at), point(at + step));
        shape = shape.cubic_to(
            p0.0 + k * at.cos(),
            p0.1 + k * at.sin(),
            p1.0 - k * (at + step).cos(),
            p1.1 - k * (at + step).sin(),
            p1.0,
            p1.1,
        );
        at += step;
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_use_category_bands_and_a_rounded_y_domain() {
        let chart = ChartXy::new(
            ChartMark::Bar {
                group_padding: 0.2,
                bar_padding: 4.0,
                radius: Corners::all(0.0),
            },
            vec![ChartSeries::new("Desktop".into(), Color::BLACK); 2],
            [(90.0, 186.0), (5.0, 305.0), (5.0, 237.0)]
                .map(|(x, value)| ChartRow::new(x, "Month".into(), "Month".into(), vec![value]))
                .to_vec(),
        )
        .horizontal_grid(true)
        .x_tick_margin(Some(10.0))
        .crosshair(Some(ChartCrosshair::default()));
        let geometry = Geometry::new(Rc::new(chart), (300.0, 150.0));
        assert_eq!(geometry.xs, [50.0, 150.0, 250.0]);
        assert_eq!(geometry.column(1), Some((100.0, 200.0)));
        assert_eq!(geometry.bar(0), (-40.0, 38.0));
        assert_eq!(geometry.bar(1), (2.0, 38.0));
        assert_eq!(geometry.grid_values(), [0.0, 80.0, 160.0, 240.0, 320.0]);
        assert_eq!(geometry.y(0.0), 120.0);
        assert_eq!(geometry.y(80.0), 90.0);
    }

    /// The lines of Recharts 3.8.0 in Chrome, from the plot's top, in a plot 189 px high: `chart-area-stacked`,
    /// `chart-line-default`, and signed rows in a line and a bar chart of the same settings.
    #[test]
    fn every_marks_grid_lies_where_recharts_draws_it() {
        let bar = ChartMark::Bar {
            group_padding: 0.2,
            bar_padding: 4.0,
            radius: Corners::all(0.0),
        };
        let counted = |mark, rows: &[&[f32]], ticks| {
            let rows = (0_u8..)
                .zip(rows)
                .map(|(x, values)| ChartRow::new(f32::from(x), String::new(), String::new(), values.to_vec()))
                .collect();
            let chart = ChartXy::new(mark, Vec::new(), rows)
                .horizontal_grid(true)
                .y_ticks(ticks);
            let g = Geometry::new(Rc::new(chart), (390.0, 189.0));
            g.grid_values()
                .into_iter()
                .rev()
                .map(|v| (v, g.y(v)))
                .collect::<Vec<_>>()
        };
        let lines = |mark, rows: &[&[f32]]| counted(mark, rows, 5);
        let stacked: [&[f32]; 6] = [
            &[80.0, 186.0],
            &[200.0, 305.0],
            &[120.0, 237.0],
            &[190.0, 73.0],
            &[130.0, 209.0],
            &[140.0, 214.0],
        ];
        let desktop: [&[f32]; 6] = [&[186.0], &[305.0], &[237.0], &[73.0], &[209.0], &[214.0]];
        let at = |values: [f32; 5]| {
            values
                .into_iter()
                .zip([0.0, 47.25, 94.5, 141.75, 189.0])
                .collect::<Vec<_>>()
        };
        assert_eq!(lines(ChartMark::Area, &stacked), at([600.0, 450.0, 300.0, 150.0, 0.0]));
        assert_eq!(lines(ChartMark::Line, &desktop), at([320.0, 240.0, 160.0, 80.0, 0.0]));
        assert_eq!(
            lines(ChartMark::Line, &[&[10.0], &[-10.0], &[4.0]]),
            at([10.0, 5.0, 0.0, -5.0, -10.0])
        );
        assert_eq!(
            lines(bar, &[&[-10.0], &[20.0], &[5.0]]),
            at([30.0, 20.0, 10.0, 0.0, -10.0])
        );
        // `chart-area-axes`: `tickCount={3}`.
        assert_eq!(
            counted(ChartMark::Area, &stacked, 3),
            [(600.0, 0.0), (300.0, 94.5), (0.0, 189.0)]
        );
    }

    /// What Recharts 3.8.0's `getNiceTickValues([min, max], count, true, 'adaptive')` returns.
    #[test]
    fn axis_ticks_are_recharts_nice_ticks() {
        let table: &[(f32, f32, u8, &[f32])] = &[
            (0.0, 505.0, 5, &[0.0, 150.0, 300.0, 450.0, 600.0]),
            (0.0, 505.0, 3, &[0.0, 300.0, 600.0]),
            (0.0, 305.0, 2, &[0.0, 350.0]),
            (0.0, 90.875, 5, &[0.0, 25.0, 50.0, 75.0, 100.0]),
            (0.0, 100.0, 5, &[0.0, 25.0, 50.0, 75.0, 100.0]),
            (0.0, 7.0, 4, &[0.0, 3.0, 6.0, 9.0]),
            (0.0, 99999.0, 6, &[0.0, 20000.0, 40000.0, 60000.0, 80000.0, 100000.0]),
            (
                0.0,
                1234.0,
                10,
                &[0.0, 150.0, 300.0, 450.0, 600.0, 750.0, 900.0, 1050.0, 1200.0, 1350.0],
            ),
            (0.0, 0.3, 5, &[0.0, 0.075, 0.15, 0.225, 0.3]),
            (0.0, 0.7, 8, &[0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7]),
            (0.0, 1.1, 5, &[0.0, 0.3, 0.6, 0.9, 1.2]),
            (0.0, 0.007, 5, &[0.0, 0.002, 0.004, 0.006, 0.008]),
            (0.0, 0.0, 5, &[0.0, 1.0, 2.0, 3.0, 4.0]),
            (0.0, 0.0, 2, &[0.0, 1.0]),
            (-9.0, 0.0, 5, &[-12.0, -9.0, -6.0, -3.0, 0.0]),
            (-0.3, 0.0, 5, &[-0.3, -0.225, -0.15, -0.075, 0.0]),
            (-305.0, 0.0, 3, &[-400.0, -200.0, 0.0]),
            (-10.0, 10.0, 5, &[-10.0, -5.0, 0.0, 5.0, 10.0]),
            (-10.0, 10.0, 3, &[-10.0, 0.0, 10.0]),
            (-10.0, 20.0, 5, &[-10.0, 0.0, 10.0, 20.0, 30.0]),
            (-1.0, 100.0, 5, &[-35.0, 0.0, 35.0, 70.0, 105.0]),
            (-0.1, 0.3, 5, &[-0.1, 0.0, 0.1, 0.2, 0.3]),
            (-5.0, 15.0, 8, &[-6.0, -3.0, 0.0, 3.0, 6.0, 9.0, 12.0, 15.0]),
            (
                -250.0,
                40.0,
                10,
                &[-280.0, -240.0, -200.0, -160.0, -120.0, -80.0, -40.0, 0.0, 40.0, 80.0],
            ),
        ];
        for &(min, max, count, ticks) in table {
            assert_eq!(axis_ticks(min, max, count), ticks, "{count} ticks over {min}..{max}");
        }
    }

    /// Zero and the axis' ends are ticks whatever the count.
    #[test]
    fn a_small_tick_count_leaves_the_ends_and_zero() {
        for count in 0..=2 {
            assert_eq!(axis_ticks(0.0, 9.0, count), [0.0, 9.0]);
            assert_eq!(axis_ticks(-9.0, 0.0, count), [-9.0, 0.0]);
            assert_eq!(axis_ticks(-9.0, 17.0, count), [-20.0, 0.0, 20.0]);
        }
    }

    #[test]
    fn ticks_at_the_ends_of_f32_are_finite_and_rise() {
        for (min, max) in [(0.0, f32::MAX), (f32::MIN, f32::MAX), (0.0, f32::from_bits(1))] {
            let ticks = axis_ticks(min, max, u8::MAX);
            assert!(ticks.iter().all(|v| v.is_finite()) && ticks.contains(&0.0));
            assert!(ticks.is_sorted() && ticks.first() < ticks.last(), "{min}..{max}");
        }
    }

    #[test]
    fn signed_bars_round_both_ends_and_place_zero_in_the_domain() {
        let mark = ChartMark::Bar {
            group_padding: 0.0,
            bar_padding: 0.0,
            radius: Corners::all(0.0),
        };
        let negative = ChartRow::new(0.0, "A".into(), "A".into(), vec![-9.0]);
        let positive = ChartRow::new(1.0, "B".into(), "B".into(), vec![17.0]);
        let geometry = |rows| {
            let chart = ChartXy::new(mark, vec![ChartSeries::new("Series".into(), Color::BLACK)], rows);
            Geometry::new(Rc::new(chart.horizontal_grid(true)), (200.0, 100.0))
        };
        let mixed = geometry(vec![negative.clone(), positive]);
        assert_eq!(mixed.y_range(), (-9.0, 27.0));
        assert_eq!(mixed.grid_values(), [-9.0, 0.0, 9.0, 18.0, 27.0]);
        assert_eq!(mixed.y(0.0), 75.0);
        let negative = geometry(vec![negative]);
        assert_eq!(negative.y_range(), (-12.0, 0.0));
        assert_eq!(negative.y(0.0), 0.0);
    }

    #[test]
    fn signed_area_stacks_accumulate_on_each_side_of_zero() {
        let row = ChartRow::new(0.0, "A".into(), "A".into(), vec![7.0, -5.0, 4.0, -3.0]);
        assert_eq!(
            row_marks(MarkKind::Area, &row, row.values.len()).collect::<Vec<_>>(),
            [(0.0, 7.0), (0.0, -5.0), (7.0, 11.0), (-5.0, -8.0)]
        );
    }

    #[test]
    fn axis_clearance_and_grid_are_independent() {
        let chart = ChartXy::new(
            ChartMark::Line,
            Vec::new(),
            vec![ChartRow::new(0.0, "Jan".into(), "January".into(), vec![1.0])],
        );
        let x_only = Geometry::new(Rc::new(chart.clone().x_tick_margin(Some(10.0))), (160.0, 80.0));
        assert_eq!(x_only.left, 0.0);
        assert_eq!(x_only.y(0.0), 55.0);
        assert_eq!(x_only.chart.tick_slots().len(), 1);
        assert!(x_only.grid_values().is_empty());
        let y_only = Geometry::new(Rc::new(chart.y_axis(true).horizontal_grid(true)), (160.0, 80.0));
        assert_eq!(y_only.left, Y_AXIS);
        assert_eq!(y_only.y(0.0), 80.0);
        assert!(y_only.chart.tick_slots().is_empty());
        assert!(!y_only.grid_values().is_empty());
    }

    #[test]
    fn a_hovered_row_keeps_its_tooltip_through_resize_and_value_changes() -> Result<(), gui::ScenarioError> {
        let width = Signal::new(180_u16);
        let value = Signal::new(10_u8);
        let mut scene = gui::Scenario::measuring(
            move || {
                div()
                    .width(move || f32::from(width.get()))
                    .child(chart_xy(move || ChartXy {
                        mark: ChartMark::Line,
                        config: vec![ChartSeries {
                            label: "Series".into(),
                            color: Color::BLACK,
                        }],
                        rows: [(0.0, value.get()), (1.0, 40)]
                            .map(|(x, v)| ChartRow {
                                x,
                                tick: String::new(),
                                label: "Row".into(),
                                values: vec![f32::from(v)],
                            })
                            .to_vec(),
                        x_tick_margin: None,
                        y_axis: false,
                        horizontal_grid: false,
                        y_ticks: 5,
                        crosshair: Some(ChartCrosshair::default()),
                    }))
            },
            360,
            200,
            1.0,
        )?;
        scene.settle()?;
        scene.hover(25.0, 45.0);
        scene.settle()?;
        let tooltip = |s: &gui::Scenario| s.last().walk().find(|n| n.name == Some("chart-tooltip")).map(|n| n.id);
        let original = tooltip(&scene).expect("hovered tooltip");
        let before = gui::component::stats();
        scene.act("resize and grow the hovered value", || {
            width.set(280);
            value.set(32);
        });
        scene.settle()?;
        assert_eq!(tooltip(&scene), Some(original));
        assert!(scene.last().walk().any(|n| matches!(&n.content,
            gui::layout::Content::Text { content, .. } if content.as_ref() == "32")));
        let after = gui::component::stats();
        assert_eq!((after.setups, after.unmounts), (before.setups, before.unmounts));
        Ok(())
    }

    #[test]
    fn a_mounted_chart_repaints_a_changed_series_value() -> Result<(), gui::ScenarioError> {
        let first = Signal::new(0_u8);
        let mut scene = gui::Scenario::measuring(
            move || {
                chart_xy(move || ChartXy {
                    mark: ChartMark::Bar {
                        group_padding: 0.0,
                        bar_padding: 0.0,
                        radius: Corners::all(0.0),
                    },
                    config: vec![ChartSeries {
                        label: "Series".into(),
                        color: Color::hex(0xff0000),
                    }],
                    rows: [first.get(), 1]
                        .into_iter()
                        .enumerate()
                        .map(|(i, v)| ChartRow {
                            x: if i == 0 { 0.0 } else { 1.0 },
                            tick: String::new(),
                            label: String::new(),
                            values: vec![f32::from(v)],
                        })
                        .collect(),
                    x_tick_margin: None,
                    y_axis: false,
                    horizontal_grid: false,
                    y_ticks: 5,
                    crosshair: None,
                })
                .width(180.0)
                .height(100.0)
            },
            180,
            100,
            1.0,
        )?;
        scene.settle()?;
        let ink = Some([255, 0, 0, 255]);
        let before = scene.shot(false)?;
        assert_ne!(before.pixel(30, 50), ink);
        assert_eq!(before.pixel(150, 50), ink);
        scene.act("grow first bar", || first.set(1));
        scene.settle()?;
        assert_eq!(scene.shot(false)?.pixel(30, 50), ink);
        Ok(())
    }

    /// PLOT-MARK-RADIUS r1 (Codex F1): a radius change reaches the bars
    /// through their corner reader and loads no rows: it uploads as much for
    /// 4,096 rows as for 8, and as much as a colour change, which loads none
    /// (what that is beyond a frame of the same bars, the 48-byte bar style,
    /// gui's `chunk::tests::a_bar_style_change_writes_only_its_style` pins).
    #[test]
    fn a_bar_radius_change_uploads_no_rows() -> Result<(), gui::ScenarioError> {
        let mark = |r: f32| ChartMark::Bar {
            group_padding: 0.2,
            bar_padding: 0.0,
            radius: Corners::all(r),
        };
        let measure = |n: u16, radius: bool| -> Result<u64, gui::ScenarioError> {
            let rows = (0..n)
                .map(|i| ChartRow::new(f32::from(i), String::new(), String::new(), vec![1.0]))
                .collect();
            let chart = Signal::new(ChartXy::new(
                mark(0.0),
                vec![ChartSeries::new("A".into(), Color::BLACK)],
                rows,
            ));
            let mut s = gui::Scenario::measuring(move || chart_xy(move || chart.get()).size(200.0), 200, 200, 1.0)?;
            s.settle()?;
            s.act("style", || {
                chart.update(|c| {
                    if radius {
                        c.mark = mark(4.0);
                    } else {
                        c.config = vec![ChartSeries::new("A".into(), Color::hex(0xff0000))];
                    }
                });
            });
            let frame = s.frame("style")?;
            assert_eq!(frame.paint.repainted, 1, "{n} rows");
            Ok(frame.drawn.uploaded)
        };
        let colour = measure(8, false)?;
        assert_eq!(measure(4096, false)?, colour, "a colour change at 4,096 rows");
        assert_eq!(measure(8, true)?, colour, "a radius change at 8 rows");
        assert_eq!(measure(4096, true)?, colour, "a radius change at 4,096 rows");
        Ok(())
    }

    /// Issue 362: a mounted bar chart follows its bars' `radius` (Recharts'
    /// `radius`) by repainting its plot: no setup, unmount, layout or new
    /// node, and it paints as a fresh chart given the same radius does.
    #[test]
    fn a_mounted_bar_chart_follows_its_bar_radius_in_place() -> Result<(), gui::ScenarioError> {
        let radius = Signal::new(Corners::all(0.0));
        let chart = move |r: Corners| {
            ChartXy::new(
                ChartMark::Bar {
                    group_padding: 0.2,
                    bar_padding: 4.0,
                    radius: r,
                },
                vec![
                    ChartSeries::new("Desktop".into(), Color::hex(0xff0000)),
                    ChartSeries::new("Mobile".into(), Color::hex(0x0000ff)),
                ],
                [(0.0, 186.0, 80.0), (1.0, -120.0, 200.0)]
                    .map(|(x, a, b)| ChartRow::new(x, String::new(), String::new(), vec![a, b]))
                    .to_vec(),
            )
        };
        let scene = |live: bool, fixed: Corners| {
            gui::Scenario::measuring(
                move || {
                    if live {
                        chart_xy(move || chart(radius.get())).width(200.0).height(120.0)
                    } else {
                        chart_xy(chart(fixed)).width(200.0).height(120.0)
                    }
                },
                200,
                120,
                1.0,
            )
        };
        let mut mounted = scene(true, Corners::all(0.0))?;
        mounted.settle()?;
        let ids = |s: &gui::Scenario| s.last().walk().map(|n| n.id).collect::<Vec<_>>();
        let original = ids(&mounted);
        let square = mounted.shot(false)?;
        for next in [
            Corners::all(4.0),
            Corners {
                top_left: 8.0,
                top_right: 8.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            Corners::all(0.0),
        ] {
            let before = gui::component::stats();
            mounted.act("bar radius", || radius.set(next));
            let frame = mounted.frame("bar radius")?;
            let after = gui::component::stats();
            assert_eq!((after.setups, after.unmounts), (before.setups, before.unmounts));
            assert!(frame.setups.is_empty());
            assert_eq!(frame.paint.repainted, 1, "{next:?}");
            assert_eq!((frame.layout.measures, frame.layout.placements), (0, 0), "{next:?}");
            assert_eq!(ids(&mounted), original);
            let picture = mounted.shot(false)?;
            let mut fresh = scene(false, next)?;
            fresh.settle()?;
            assert_eq!(picture.data(), fresh.shot(false)?.data(), "{next:?}");
            assert_eq!(picture.data() == square.data(), next == Corners::all(0.0), "{next:?}");
        }
        Ok(())
    }
}
