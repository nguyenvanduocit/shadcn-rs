//! Candlestick chart: one candle a day with a body and a thin wick, hollow-tinted green when it closed up and filled
//! red when it closed down, volume underneath in quiet tints of the same tones. The candles, volume and the line
//! are `gui` GPU data chunks (ADR-0018): a series of millions of days uploads once and a change of range only moves
//! the view. The last price is tagged on the end axis with a dashed line across; the headline is the last close and
//! the change over the range. Pointing at a day, or the arrow keys, moves a crosshair and reads open, high, low,
//! close, the change on the close before, the volume and any event. Events sit on their day as small blue marks.
//! `Ohlc` draws a wick with an open tick to the start and a close tick to the end; `Line` an area of closes.

use std::rc::Rc;

use gui::chunk::plot::{Series, area, bars, candles, line, plot as gpu_plot, series};
use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Computed, Element, Role, Signal, Toggled, text_bound};

use super::parts::{
    CardOf, ChartCommon, Charted, DataValueFormat, TextTable, Walk, canvas, card_of, chart_card, fill, fl,
    format_amount, label_at, on_focus, plot_box, px32, stroke,
};
use crate::theme::use_chatcn;

/// One day.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Candle {
    /// The day (`2026-03-18`).
    pub t: String,
    /// Open.
    pub open: f64,
    /// High.
    pub high: f64,
    /// Low.
    pub low: f64,
    /// Close.
    pub close: f64,
    /// Volume.
    pub volume: Option<f64>,
}

impl Candle {
    /// The day `t` with its open, high, low and close.
    #[must_use]
    pub fn new(t: impl Into<String>, open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            t: t.into(),
            open,
            high,
            low,
            close,
            volume: None,
        }
    }

    setters!(volume: Option<f64>);

    fn up(&self) -> bool {
        self.close >= self.open
    }
}

/// Something that happened on a day.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CandleEvent {
    /// The day.
    pub t: String,
    /// What happened.
    pub label: String,
}

impl CandleEvent {
    /// `label` on day `t`.
    #[must_use]
    pub fn new(t: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            t: t.into(),
            label: label.into(),
        }
    }
}

/// How days are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CandlestickVariant {
    /// Candles.
    #[default]
    Candles,
    /// Open and close ticks on a wick.
    Ohlc,
    /// An area of closes.
    Line,
}

/// A candlestick chart's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CandlestickChartProps {
    /// The ticker or name.
    pub symbol: String,
    /// The days, oldest first.
    pub candles: Vec<Candle>,
    /// Marked days.
    pub events: Vec<CandleEvent>,
    /// Ranges as a label and trading days (`("3M", 63)`); none shows every day.
    pub ranges: Vec<(String, usize)>,
    /// How days are drawn.
    pub variant: CandlestickVariant,
    /// Caption and states.
    pub chart: ChartCommon,
}

impl CandlestickChartProps {
    setters!(
        symbol: String,
        candles: Vec<Candle>,
        events: Vec<CandleEvent>,
        ranges: Vec<(String, usize)>,
        variant: CandlestickVariant,
    );
    common_setters!();

    fn money(&self, v: f64) -> String {
        match &self.chart.value_format {
            DataValueFormat::Number => format_amount(v, &DataValueFormat::Decimal(2), &self.chart.unit),
            f => format_amount(v, f, &self.chart.unit),
        }
    }
}

impl Charted for CandlestickChartProps {
    fn chart(&self) -> &ChartCommon {
        &self.chart
    }
}

/// The days a range shows: `(first, end)` indices.
fn window(p: &CandlestickChartProps, range: Option<&str>) -> (usize, usize) {
    let n = p.candles.len();
    let days = range
        .and_then(|r| p.ranges.iter().find(|(l, _)| l == r))
        .map_or(n, |(_, d)| *d);
    (n.saturating_sub(days.max(1)), n)
}

/// The least low and greatest high in `[a, b)`, padded.
fn y_range(p: &CandlestickChartProps, (a, b): (usize, usize)) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for c in p.candles.get(a..b).unwrap_or(&[]) {
        let (l, h) = if p.variant == CandlestickVariant::Line {
            (c.close, c.close)
        } else {
            (c.low, c.high)
        };
        lo = lo.min(l);
        hi = hi.max(h);
    }
    if lo > hi {
        return (0.0, 1.0);
    }
    let pad = ((hi - lo) * 0.08).max(hi.abs() * 1e-6).max(1e-9);
    (lo - pad, hi + pad)
}

fn change(p: &CandlestickChartProps, w: (usize, usize)) -> Option<(f64, f64)> {
    let first = p.candles.get(w.0)?;
    let last = p.candles.get(w.1.checked_sub(1)?)?;
    let base = if w.0 > 0 {
        p.candles.get(w.0.saturating_sub(1)).map_or(first.open, |c| c.close)
    } else {
        first.open
    };
    (base != 0.0).then(|| (last.close - base, (last.close - base) / base))
}

fn signed(p: &CandlestickChartProps, d: f64, r: f64) -> String {
    let s = if d >= 0.0 { "+" } else { "-" };
    format!("{s}{} ({s}{:.2}%)", p.money(d.abs()), (r * 100.0).abs())
}

fn table(p: &CandlestickChartProps) -> TextTable {
    TextTable {
        head: ["Day", "Open", "High", "Low", "Close", "Volume"]
            .map(String::from)
            .to_vec(),
        end: vec![false, true, true, true, true, true],
        rows: p
            .candles
            .iter()
            .map(|c| {
                vec![
                    c.t.clone(),
                    p.money(c.open),
                    p.money(c.high),
                    p.money(c.low),
                    p.money(c.close),
                    c.volume.map(super::parts::compact).unwrap_or_default(),
                ]
            })
            .collect(),
    }
}

fn readout(p: &CandlestickChartProps, i: Option<usize>) -> String {
    let Some((k, c)) = i.and_then(|i| Some((i, p.candles.get(i)?))) else {
        return "Point at a day, or focus the chart and use the arrow keys".to_owned();
    };
    let mut s = format!(
        "{}: open {}, high {}, low {}, close {}",
        c.t,
        p.money(c.open),
        p.money(c.high),
        p.money(c.low),
        p.money(c.close)
    );
    if let Some(prev) = k.checked_sub(1).and_then(|j| p.candles.get(j))
        && prev.close != 0.0
    {
        s.push_str(&format!(
            ", {}",
            signed(p, c.close - prev.close, (c.close - prev.close) / prev.close)
        ));
    }
    if let Some(v) = c.volume {
        s.push_str(&format!(", volume {}", super::parts::compact(v)));
    }
    for e in p.events.iter().filter(|e| e.t == c.t) {
        s.push_str(&format!(". {}", e.label));
    }
    s
}

/// A candlestick chart being built.
#[must_use = "a chart does nothing until placed"]
pub struct CandlestickChart {
    props: Rc<gui::value::Value<CandlestickChartProps>>,
    range: Bind<Option<String>>,
}

/// The chart of `props` (a value or a closure; every field may change while mounted).
pub fn candlestick_chart<M>(props: impl IntoValue<CandlestickChartProps, M>) -> CandlestickChart {
    CandlestickChart {
        props: Rc::new(props.into_value()),
        range: Bind::default_value(None),
    }
}

impl CandlestickChart {
    /// The range is the caller's (a range label, or none for every day).
    pub fn range(mut self, m: impl Into<gui::Model<Option<String>>>) -> Self {
        self.range = self.range.with_model(m);
        self
    }

    /// The range at the start.
    pub fn default_range(mut self, r: impl Into<String>) -> Self {
        self.range = self.range.with_default(Some(r.into()));
        self
    }

    /// Hears the range change.
    pub fn on_range_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.range = self.range.on_change(f);
        self
    }
}

/// The volume strip's share of the plot.
const VOLUME: f32 = 0.2;
/// The end axis.
const AXIS: f32 = 64.0;

impl IntoElement for CandlestickChart {
    fn into_element(self) -> Element {
        let source = self.props;
        let bind = self.range;
        once::component(move || {
            let c = use_chatcn();
            let src = source.clone();
            let data = Computed::new(move || crate::read(&src));
            let range = once::use_model(bind);
            let size = Signal::new((0.0_f32, 0.0_f32));
            let walk = Walk::new();
            let at = walk.active;
            let win = Computed::new(move || {
                let r = range.get().flatten();
                data.with(|p| window(p, r.as_deref()))
            });
            let _ = gui::watch(
                move || win.get(),
                move |&(a, b), _| {
                    if at.get_untracked().is_some_and(|i| i < a || i >= b) {
                        at.set(None);
                    }
                },
            );
            let card = card_of(
                c,
                data,
                source,
                CardOf {
                    name: names!("candlestick-chart"),
                    height: 300.0,
                    empty: |p| p.candles.is_empty(),
                    headline: Rc::new(move |p| {
                        let w = win.get();
                        let last = p.candles.get(w.1.checked_sub(1)?)?;
                        let ch = change(p, w).map(|(d, r)| signed(p, d, r)).unwrap_or_default();
                        Some((p.money(last.close), format!("{} {ch}", p.symbol)))
                    }),
                    readout: Rc::new(move || data.with(|p| readout(p, at.get()))),
                    table: Rc::new(table),
                },
            );
            let ranges = gui::div()
                .role(Role::Group)
                .aria_label("Range")
                .display(Display::Flex)
                .gap(2.0)
                .child(each(
                    move || data.with(|p| p.ranges.iter().map(|r| r.0.clone()).collect::<Vec<_>>()),
                    Clone::clone,
                    move |row| {
                        let label = row.key();
                        let l2 = label.clone();
                        let l3 = label.clone();
                        let i = Interaction::new();
                        let on = move || range.get().flatten().as_deref() == Some(label.as_str());
                        let on = Rc::new(on);
                        let (o1, o2, o3) = (on.clone(), on.clone(), on);
                        gui::div()
                            .named("candlestick-chart-range")
                            .interaction(i)
                            .role(Role::Button)
                            .focusable()
                            .aria_pressed(move || Some(if o1() { Toggled::True } else { Toggled::False }))
                            .padding_x(8.0)
                            .height(24.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .radius(move || c.get().radius.md)
                            .text_size(12.0)
                            .cursor(Cursor::Pointer)
                            .text_color(move || if o2() { c.get().fg } else { c.get().fg_muted })
                            .background(move || {
                                if o3() {
                                    Some(c.get().fill_active)
                                } else {
                                    i.hovered().then(|| c.get().fill_hover)
                                }
                            })
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| range.set(Some(l2.clone())))
                            .child(gui::text(l3))
                    },
                ));
            chart_card(card, Some(ranges), move || plot(data, win, size, walk))
        })
        .into_element()
    }
}

fn plot(
    data: Computed<CandlestickChartProps>,
    win: Computed<(usize, usize)>,
    size: Signal<(f32, f32)>,
    walk: Walk,
) -> gui::Div {
    let c = use_chatcn();
    let at = walk.active;
    let (open, high, low, close, volume): (Series, Series, Series, Series, Series) =
        (series(), series(), series(), series(), series());
    let load = move || {
        data.with(|p| {
            let xs: Vec<i64> = (0..p.candles.len())
                .map(|i| i64::try_from(i).unwrap_or(i64::MAX))
                .collect();
            let col = |f: fn(&Candle) -> f64| p.candles.iter().map(f).collect::<Vec<f64>>();
            (
                xs,
                col(|c| c.open),
                col(|c| c.high),
                col(|c| c.low),
                col(|c| c.close),
                col(|c| c.volume.unwrap_or(f64::NAN)),
            )
        })
    };
    type CandleColumns = (Vec<i64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>);
    let put = move |(xs, o, h, l, cl, v): &CandleColumns| {
        open.set(xs, o);
        high.set(xs, h);
        low.set(xs, l);
        close.set(xs, cl);
        volume.set(xs, v);
    };
    // Seed once; the watch delivers every later change of the days.
    put(&gui::untracked(load));
    let _ = gui::watch(load, move |v, _| put(v));
    let yr = Computed::new(move || {
        let w = win.get();
        data.with(|p| y_range(p, w))
    });
    let vmax = Computed::new(move || {
        let (a, b) = win.get();
        data.with(|p| {
            p.candles
                .get(a..b)
                .unwrap_or(&[])
                .iter()
                .filter_map(|c| c.volume)
                .fold(0.0_f64, f64::max)
                .max(1.0)
        })
    });
    let x_view = move || {
        let (a, b) = win.get();
        (
            i64::try_from(a).unwrap_or(0).saturating_sub(1),
            i64::try_from(b).unwrap_or(0),
        )
    };
    let variant = move || data.with(|p| p.variant);
    let price = dynamic_marks(variant, open, high, low, close, x_view, yr);
    let vol = gpu_plot()
        .x_with(x_view)
        .y_with(move || (0.0, vmax.get()))
        .mark(bars(volume).color(move || c.get().fg_subtle.opacity(0.35)).width(3.0))
        .build()
        .position(Position::Absolute)
        .left(0.0)
        .right(AXIS)
        .bottom(0.0)
        .height(move || size.get().1 * VOLUME)
        .pass_through();
    // Crosshair, the last price line, events and OHLC ticks, drawn over the chunks in the same view.
    let overlay = canvas(move || {
        let t = c.get();
        let (w, h) = size.get();
        let pw = (w - AXIS).max(1.0);
        let ph = h * (1.0 - VOLUME) - 4.0;
        let (a, b) = win.get();
        let span = px32(fl(b.saturating_sub(a).saturating_add(1)));
        let x = |i: usize| (px32(fl(i)) - px32(fl(a)) + 1.0) / span * pw;
        let (lo, hi) = yr.get();
        let y = |v: f64| px32((hi - v) / (hi - lo).max(1e-12)) * ph;
        let mut out = Vec::new();
        data.with(|p| {
            if let Some(last) = p.candles.get(b.saturating_sub(1)) {
                out.push(stroke(
                    gui::Path::builder()
                        .move_to(0.0, y(last.close))
                        .line_to(pw, y(last.close)),
                    t.fg_subtle,
                    1.0,
                    Some(&[3.0, 3.0]),
                ));
            }
            if p.variant == CandlestickVariant::Ohlc && b.saturating_sub(a) <= 4_000 {
                let tick = (pw / span * 0.35).clamp(1.0, 6.0);
                for (i, cd) in p.candles.iter().enumerate().take(b).skip(a) {
                    let col = if cd.up() { t.status.green.fg } else { t.status.red.fg };
                    let xi = x(i);
                    out.push(stroke(
                        gui::Path::builder()
                            .move_to(xi, y(cd.high))
                            .line_to(xi, y(cd.low))
                            .move_to(xi - tick, y(cd.open))
                            .line_to(xi, y(cd.open))
                            .move_to(xi, y(cd.close))
                            .line_to(xi + tick, y(cd.close)),
                        col,
                        1.25,
                        None,
                    ));
                }
            }
            for e in &p.events {
                if let Some(i) = p.candles.iter().position(|c| c.t == e.t).filter(|i| (a..b).contains(i)) {
                    out.push(fill(gui::Path::circle(x(i), ph - 3.0, 3.0), t.status.blue.fg));
                }
            }
            if let Some(i) = at.get().filter(|i| (a..b).contains(i)) {
                out.push(stroke(
                    gui::Path::builder().move_to(x(i), 0.0).line_to(x(i), h),
                    t.fg_muted,
                    1.0,
                    None,
                ));
                if let Some(cd) = p.candles.get(i) {
                    out.push(stroke(
                        gui::Path::builder().move_to(0.0, y(cd.close)).line_to(pw, y(cd.close)),
                        t.fg_muted,
                        1.0,
                        Some(&[2.0, 3.0]),
                    ));
                }
            }
        });
        out
    })
    .position(Position::Absolute)
    .left(0.0)
    .top(0.0)
    .size(pct(100.0))
    .pass_through();
    let price_tag = label_at(
        move || size.get().0 - AXIS + 4.0,
        move || {
            let (lo, hi) = yr.get();
            let ph = size.get().1 * (1.0 - VOLUME) - 4.0;
            let v = data.with(|p| {
                at.get()
                    .or(Some(win.get().1.saturating_sub(1)))
                    .and_then(|i| p.candles.get(i))
                    .map_or(lo, |c| c.close)
            });
            px32((hi - v) / (hi - lo).max(1e-12)) * ph - 9.0
        },
    )
    .named("candlestick-chart-price")
    .padding_x(4.0)
    .radius(4.0)
    .text_size(11.0)
    .tabular_nums(true)
    .background(move || c.get().fg)
    .text_color(move || c.get().card)
    .child(text_bound(move || {
        data.with(|p| {
            at.get()
                .or(Some(win.get().1.saturating_sub(1)))
                .and_then(|i| p.candles.get(i))
                .map(|c| p.money(c.close))
                .unwrap_or_default()
        })
    }));
    let day_tag = show(
        move || at.get().is_some(),
        move || {
            label_at(
                move || {
                    let (a, b) = win.get();
                    let pw = (size.get().0 - AXIS).max(1.0);
                    let span = px32(fl(b.saturating_sub(a).saturating_add(1)));
                    let i = at.get().unwrap_or(a);
                    (px32(fl(i)) - px32(fl(a)) + 1.0) / span * pw - 36.0
                },
                move || size.get().1 + 2.0,
            )
            .named("candlestick-chart-day")
            .width(72.0)
            .text_align(TextAlign::Center)
            .text_size(11.0)
            .text_color(move || c.get().fg_muted)
            .child(text_bound(move || {
                data.with(|p| {
                    at.get()
                        .and_then(|i| p.candles.get(i))
                        .map(|c| c.t.clone())
                        .unwrap_or_default()
                })
            }))
        },
    );
    let hit = move |x: f32, w: f32| {
        let (a, b) = win.get_untracked();
        let pw = (w - AXIS).max(1.0);
        let span = b.saturating_sub(a).saturating_add(1);
        super::parts::slot(x, pw, span)
            .and_then(|k| k.checked_sub(1))
            .map(|k| a.saturating_add(k))
            .filter(|i| *i < b)
    };
    let i = Interaction::new();
    on_focus(i, move || {
        if at.get_untracked().is_none() {
            at.set(win.get_untracked().1.checked_sub(1));
        }
    });
    super::parts::draw_in(
        plot_box(
            "candlestick-chart-plot",
            c,
            size,
            move || {
                data.with(|p| {
                    let w = win.get();
                    let ch = change(p, w).map(|(d, r)| signed(p, d, r)).unwrap_or_default();
                    format!(
                        "{} {}. Candlestick chart of {} days, {} over the range.",
                        p.symbol,
                        p.chart.title,
                        w.1.saturating_sub(w.0),
                        ch
                    )
                })
            },
            i,
        )
        .height(move || data.with(|p| p.chart.height.unwrap_or(300.0)))
        .margin_bottom(16.0)
        .on_pointer_move(move |e| {
            let h = hit(e.x - e.bounds.x, e.bounds.width);
            if at.get_untracked() != h {
                at.set(h);
            }
        })
        .on_hover(move |on| {
            if !on {
                at.set(None);
            }
        })
        .on_key_down(move |e| {
            let (a, b) = win.get_untracked();
            walk.key_in(e, a, b, b.saturating_sub(1))
        })
        .child(price)
        .child(vol)
        .child(overlay)
        .child(price_tag)
        .child(day_tag),
        0.64,
    )
}

/// The price marks for a variant: candles (and OHLC, whose ticks the overlay draws over thin candles) or the line.
fn dynamic_marks(
    variant: impl Fn() -> CandlestickVariant + 'static,
    open: Series,
    high: Series,
    low: Series,
    close: Series,
    x_view: impl Fn() -> (i64, i64) + Clone + 'static,
    yr: Computed<(f64, f64)>,
) -> gui::Div {
    let c = use_chatcn();
    gui::div()
        .position(Position::Absolute)
        .left(0.0)
        .right(AXIS)
        .top(0.0)
        .bottom(move || 0.0)
        .height(pct(100.0 * (1.0 - VOLUME)))
        .child(gui::component::dynamic_view(variant, move |v| {
            let x_view = x_view.clone();
            let t = gui::untracked(|| c.get());
            let p = gpu_plot().x_with(x_view).y_with(move || yr.get());
            let p = match v {
                CandlestickVariant::Candles => p.mark(
                    candles(open, high, low, close)
                        .up_down(t.status.green.fg, t.status.red.fg)
                        .width(6.0),
                ),
                // The ticks are the overlay's; the chunk keeps the hit-free wick out of the way.
                CandlestickVariant::Ohlc => p,
                CandlestickVariant::Line => p
                    .mark(area(close).fill(t.status.blue.fg.opacity(0.25), t.status.blue.fg.opacity(0.0)))
                    .mark(line(close).color(move || c.get().status.blue.fg).width(1.5)),
            };
            p.build().size(pct(100.0)).pass_through()
        }))
}
