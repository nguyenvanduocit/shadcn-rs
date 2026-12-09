//! A quote with range-specific comparisons and a measured chart span.
use super::b31_parts::{AppWidgetStatus, money, radios, shell, stroke, unit_action};
use super::widget_skeletons::{action, column, heading, line, row, status};
use crate::generative_ui::parts::{fcount, grouped, narrow};
use gui::prelude::*;
use gui::{Computed, Element, NamedKey, Signal, TextField};
use std::collections::BTreeMap;

/// One sample in a range, in input order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StockPoint {
    /// Time or ordinal when there is no timestamp.
    pub t: i64,
    /// Last price for that sample.
    pub v: f64,
}
/// Name and value displayed beneath the chart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StockStat {
    /// Metric name.
    pub label: String,
    /// Formatted metric.
    pub value: String,
}
/// Market session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StockMarket {
    /// Regular session.
    #[default]
    Open,
    /// Outside market hours.
    Closed,
    /// Premarket session.
    Pre,
    /// After-hours session.
    Post,
}
/// Quote, price history, range selection and alert editor.
#[derive(Clone)]
#[non_exhaustive]
pub struct StockQuoteProps {
    /// Symbol.
    pub symbol: String,
    /// Name.
    pub name: String,
    /// Exchange.
    pub exchange: String,
    /// Price.
    pub price: gui::value::Value<Option<f64>>,
    /// Previous close.
    pub previous_close: gui::value::Value<Option<f64>>,
    /// Currency.
    pub currency: String,
    /// Locale.
    pub locale: String,
    /// Decimals.
    pub decimals: usize,
    /// Series.
    pub series: gui::value::Value<BTreeMap<String, Vec<StockPoint>>>,
    /// Ranges.
    pub ranges: Vec<(String, String)>,
    /// Range.
    pub range: gui::Bind<String>,
    /// Market.
    pub market: gui::value::Value<StockMarket>,
    /// Extended.
    pub extended: gui::value::Value<Option<(StockMarket, f64)>>,
    /// Open.
    pub open: gui::value::Value<Option<f64>>,
    /// Day range.
    pub day_range: gui::value::Value<Option<(f64, f64)>>,
    /// Year range.
    pub year_range: gui::value::Value<Option<(f64, f64)>>,
    /// Volume.
    pub volume: gui::value::Value<Option<f64>>,
    /// Market cap.
    pub market_cap: gui::value::Value<Option<f64>>,
    /// Pe.
    pub pe: gui::value::Value<Option<f64>>,
    /// Dividend yield.
    pub dividend_yield: gui::value::Value<Option<f64>>,
    /// Stats.
    pub stats: gui::value::Value<Vec<StockStat>>,
    /// Delayed.
    pub delayed: gui::value::Value<String>,
    /// Updated.
    pub updated: gui::value::Value<String>,
    /// Alert.
    pub alert: gui::Bind<Option<f64>>,
    /// On alert change.
    pub on_alert_change: Option<gui::Callback<Option<f64>, Result<(), String>>>,
    /// Status.
    pub status: gui::value::Value<AppWidgetStatus>,
    /// Disabled.
    pub disabled: gui::value::Value<bool>,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// On expand.
    pub on_expand: Option<gui::Callback<()>>,
    /// Error.
    pub error: String,
}
impl Default for StockQuoteProps {
    fn default() -> Self {
        Self {
            symbol: "QUOTE".to_owned(),
            name: "".to_owned(),
            exchange: "".to_owned(),
            price: gui::value::Value::Fixed(None),
            previous_close: gui::value::Value::Fixed(None),
            currency: "USD".to_owned(),
            locale: "en-GB".to_owned(),
            decimals: 2,
            series: gui::value::Value::Fixed(BTreeMap::new()),
            ranges: Default::default(),
            range: gui::Bind::default_value("1D".to_owned()),
            market: gui::value::Value::Fixed(StockMarket::Open),
            extended: gui::value::Value::Fixed(None),
            open: gui::value::Value::Fixed(None),
            day_range: gui::value::Value::Fixed(None),
            year_range: gui::value::Value::Fixed(None),
            volume: gui::value::Value::Fixed(None),
            market_cap: gui::value::Value::Fixed(None),
            pe: gui::value::Value::Fixed(None),
            dividend_yield: gui::value::Value::Fixed(None),
            stats: gui::value::Value::Fixed(Vec::new()),
            delayed: gui::value::Value::Fixed(String::new()),
            updated: gui::value::Value::Fixed(String::new()),
            alert: Default::default(),
            on_alert_change: Default::default(),
            status: gui::value::Value::Fixed(AppWidgetStatus::Ready),
            disabled: gui::value::Value::Fixed(false),
            on_retry: None,
            on_expand: None,
            error: "Quote unavailable".to_owned(),
        }
    }
}
impl StockQuoteProps {
    setters!(symbol: String, name: String, exchange: String, currency: String, locale: String, decimals: usize, ranges: Vec<(String,String)>, on_alert_change: Option<gui::Callback<Option<f64>,Result<(),String>>>, error: String);
    /// Set the price.
    pub fn price<M>(mut self, v: impl gui::value::IntoValue<Option<f64>, M>) -> Self {
        self.price = v.into_value();
        self
    }
    /// Set the previous close.
    pub fn previous_close<M>(mut self, v: impl gui::value::IntoValue<Option<f64>, M>) -> Self {
        self.previous_close = v.into_value();
        self
    }
    /// Set the series.
    pub fn series<M>(mut self, v: impl gui::value::IntoValue<BTreeMap<String, Vec<StockPoint>>, M>) -> Self {
        self.series = v.into_value();
        self
    }
    /// Set the controlled or default range.
    pub fn range(mut self, v: impl Into<gui::Bind<String>>) -> Self {
        self.range = v.into();
        self
    }
    /// Set the market.
    pub fn market<M>(mut self, v: impl gui::value::IntoValue<StockMarket, M>) -> Self {
        self.market = v.into_value();
        self
    }
    /// Set the extended.
    pub fn extended<M>(mut self, v: impl gui::value::IntoValue<Option<(StockMarket, f64)>, M>) -> Self {
        self.extended = v.into_value();
        self
    }
    /// Set the open.
    pub fn open<M>(mut self, v: impl gui::value::IntoValue<Option<f64>, M>) -> Self {
        self.open = v.into_value();
        self
    }
    /// Set the day range.
    pub fn day_range<M>(mut self, v: impl gui::value::IntoValue<Option<(f64, f64)>, M>) -> Self {
        self.day_range = v.into_value();
        self
    }
    /// Set the year range.
    pub fn year_range<M>(mut self, v: impl gui::value::IntoValue<Option<(f64, f64)>, M>) -> Self {
        self.year_range = v.into_value();
        self
    }
    /// Set the volume.
    pub fn volume<M>(mut self, v: impl gui::value::IntoValue<Option<f64>, M>) -> Self {
        self.volume = v.into_value();
        self
    }
    /// Set the market cap.
    pub fn market_cap<M>(mut self, v: impl gui::value::IntoValue<Option<f64>, M>) -> Self {
        self.market_cap = v.into_value();
        self
    }
    /// Set the pe.
    pub fn pe<M>(mut self, v: impl gui::value::IntoValue<Option<f64>, M>) -> Self {
        self.pe = v.into_value();
        self
    }
    /// Set the dividend yield.
    pub fn dividend_yield<M>(mut self, v: impl gui::value::IntoValue<Option<f64>, M>) -> Self {
        self.dividend_yield = v.into_value();
        self
    }
    /// Set the stats.
    pub fn stats<M>(mut self, v: impl gui::value::IntoValue<Vec<StockStat>, M>) -> Self {
        self.stats = v.into_value();
        self
    }
    /// Set the delayed.
    pub fn delayed<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.delayed = v.into_value();
        self
    }
    /// Set the updated.
    pub fn updated<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.updated = v.into_value();
        self
    }
    /// Set the controlled or default alert.
    pub fn alert(mut self, v: impl Into<gui::Bind<Option<f64>>>) -> Self {
        self.alert = v.into();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<AppWidgetStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the disabled.
    pub fn disabled<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
    /// Set the on expand callback.
    pub fn on_expand(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_expand = Some(gui::Callback::new(f));
        self
    }
}

fn valid(v: Option<f64>) -> Option<f64> {
    v.filter(|v| v.is_finite())
}
fn change(from: f64, to: f64, decimals: usize) -> String {
    let change = to - from;
    let direction = if change > 0.0 {
        "↑ up"
    } else if change < 0.0 {
        "↓ down"
    } else {
        "unchanged"
    };
    let percent = if from == 0.0 {
        "percentage unavailable".to_owned()
    } else {
        format!("{:+.2}%", 100.0 * change / from.abs())
    };
    format!("{direction} {change:+.decimals$} · {percent}")
}
/// Build the quote and chart scrubbing controls.
pub fn stock_quote(props: StockQuoteProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let series = Computed::new(move || crate::read(&p.series));
        let range = gui::use_model(p.range);
        let price = Computed::new(move || valid(crate::read(&p.price)));
        let close = Computed::new(move || valid(crate::read(&p.previous_close)));
        let disabled = Computed::new(move || crate::read(&p.disabled));
        let load = Computed::new(move || crate::read(&p.status));
        let awake = move || !disabled.get() && load.get() == AppWidgetStatus::Ready;
        let active_range = move || {
            range
                .get()
                .filter(|name| series.with(|series| series.contains_key(name)))
                .or_else(|| {
                    (!range.is_controlled())
                        .then(|| series.with(|series| series.keys().next().cloned()))
                        .flatten()
                })
        };
        let samples = Computed::new(move || {
            active_range()
                .and_then(|range| series.with(|series| series.get(&range).cloned()))
                .unwrap_or_default()
                .into_iter()
                .filter(|point| point.v.is_finite())
                .collect::<Vec<_>>()
        });
        let current = Signal::new(None::<i64>);
        let anchor = Signal::new(None::<i64>);
        let drag = Signal::new(None::<(i64, f32)>);
        let _prune = gui::watch(active_range, move |_, _| {
            current.set(None);
            anchor.set(None);
            drag.set(None);
        });
        let span = move || {
            samples.with(|samples| {
                let left = anchor.get().and_then(|id| samples.iter().find(|point| point.t == id));
                let right = current.get().and_then(|id| samples.iter().find(|point| point.t == id));
                (left.copied(), right.copied())
            })
        };
        let decimals = p.decimals.min(12);
        let currency = std::rc::Rc::<str>::from(p.currency);
        let locale = std::rc::Rc::<str>::from(p.locale);
        let price_currency = currency;
        let price_locale = locale;
        let price_label = move || {
            span().1.map(|point| point.v).or_else(|| price.get()).map_or_else(
                || "Price unknown".to_owned(),
                |v| money(v, &price_currency, &price_locale),
            )
        };
        let readout = move || match span() {
            (Some(from), Some(to)) => format!("{} to {} · {}", from.t, to.t, change(from.v, to.v, decimals)),
            (_, Some(point)) => format!("{} · {}", point.t, grouped(point.v, decimals, false)),
            _ => {
                let baseline = if active_range().as_deref() == Some("1D") {
                    close.get()
                } else {
                    samples.with(|v| v.first().map(|p| p.v))
                };
                baseline
                    .zip(price.get())
                    .map_or_else(|| "Change unknown".to_owned(), |(from, to)| change(from, to, decimals))
            }
        };
        let alert = gui::use_model(p.alert);
        let bounds = Signal::new((0.0_f32, 132.0_f32));
        let limits = move || {
            samples.with(|points| {
                points.iter().map(|p| p.v).fold(None::<(f64, f64)>, |bounds, v| {
                    Some(bounds.map_or((v, v), |(low, high)| (low.min(v), high.max(v))))
                })
            })
        };
        let c = crate::use_chatcn();
        let chart = gui::div()
            .named("stock-chart")
            .role(gui::Role::Slider)
            .focusable()
            .height(132.0)
            .aria_label(move || {
                Some(limits().map_or_else(
                    || "Price history".to_owned(),
                    |(low, high)| format!("Price history, low {low}, high {high}"),
                ))
            })
            .aria_value_range(move || {
                let limit = samples.with(|v| v.len().saturating_sub(1));
                let index = samples.with(|v| v.iter().position(|p| Some(p.t) == current.get()));
                gui::ValueRange::default()
                    .min(0.0)
                    .max(f64::from(fcount(limit)))
                    .now(index.map(|i| f64::from(fcount(i))))
                    .text(Some(readout()))
            })
            .on_measured(move |gui::Placed { bounds: b, .. }| bounds.set((b.width, b.height)))
            .on_pointer_move(move |event| {
                if awake() && drag.get_untracked().is_none() {
                    let b = event.bounds;
                    current.set(at_point(samples, event.x, b.x, b.width));
                }
            })
            .on_hover(move |over| {
                if !over && drag.get_untracked().is_none() && anchor.get_untracked().is_none() {
                    current.set(None);
                }
            })
            .on_drag(move |event| {
                if !awake() {
                    return;
                }
                let id = at_point(samples, event.x, event.bounds.x, event.bounds.width);
                match event.phase {
                    gui::DragPhase::Start => drag.set(id.map(|id| (id, event.x))),
                    gui::DragPhase::Move => {
                        if let Some((origin, start)) = drag.get_untracked()
                            && (event.x - start).abs() > primitives::carousel::CLICK_SLOP
                        {
                            gui::interact::claim_press();
                            anchor.set(Some(origin));
                            current.set(id);
                        }
                    }
                    gui::DragPhase::End => {
                        drag.set(None);
                        if anchor.get_untracked().is_none() {
                            current.set(None);
                        }
                    }
                    gui::DragPhase::Cancel => {
                        drag.set(None);
                        anchor.set(None);
                        current.set(None);
                    }
                }
            })
            .on_key_down(move |event| {
                if event.is(NamedKey::Escape) {
                    current.set(None);
                    anchor.set(None);
                    return true;
                }
                if !awake() {
                    return false;
                }
                let step = if event.is(NamedKey::ArrowLeft) {
                    -1_i8
                } else if event.is(NamedKey::ArrowRight) {
                    1
                } else {
                    0
                };
                let home = event.is(NamedKey::Home);
                let end = event.is(NamedKey::End);
                if step == 0 && !home && !end {
                    return false;
                }
                let next = samples.with(|points| {
                    let last = points.len().saturating_sub(1);
                    let from = points
                        .iter()
                        .position(|p| Some(p.t) == current.get_untracked())
                        .unwrap_or(last);
                    let next = if home {
                        0
                    } else if end {
                        last
                    } else if step < 0 {
                        from.saturating_sub(1)
                    } else {
                        from.saturating_add(1).min(last)
                    };
                    (points.get(from).map(|p| p.t), points.get(next).map(|p| p.t))
                });
                if event.modifiers.shift {
                    if anchor.get_untracked().is_none() {
                        anchor.set(next.0);
                    }
                } else {
                    anchor.set(None);
                }
                current.set(next.1);
                true
            })
            .child(gui::component::dynamic_view(
                move || {
                    let (width, height) = bounds.get();
                    let (low, high) = limits().unwrap_or((0.0, 1.0));
                    let value_y = |v: f64| {
                        height - 8.0 - (height - 16.0) * narrow(((v - low) / (high - low).max(0.00001)).clamp(0.0, 1.0))
                    };
                    let points = samples.with(|points| {
                        let denominator = fcount(points.len().saturating_sub(1)).max(1.0);
                        points
                            .iter()
                            .enumerate()
                            .map(|(i, p)| ((width * fcount(i) / denominator).to_bits(), value_y(p.v).to_bits()))
                            .collect::<Vec<_>>()
                    });
                    let alert = alert
                        .get()
                        .flatten()
                        .filter(|v| v.is_finite())
                        .map(|v| value_y(v).to_bits());
                    let baseline = close
                        .get()
                        .filter(|_| active_range().as_deref() == Some("1D"))
                        .map(|v| value_y(v).to_bits());
                    (
                        points,
                        alert,
                        baseline,
                        width.to_bits(),
                        c.get().primary.to_rgba8(),
                        c.get().status.amber.fg.to_rgba8(),
                    )
                },
                move |(points, alert, baseline, width, _, _)| {
                    let points = points
                        .iter()
                        .map(|(x, y)| (f32::from_bits(*x), f32::from_bits(*y)))
                        .collect::<Vec<_>>();
                    let rule = |y: u32, color| {
                        stroke(
                            &[(0.0, f32::from_bits(y)), (f32::from_bits(*width), f32::from_bits(y))],
                            color,
                            1.0,
                        )
                    };
                    let mut figures: Vec<_> = stroke(&points, c.get().primary, 2.0).into_iter().collect();
                    figures.extend(alert.and_then(|y| rule(y, c.get().status.amber.fg)));
                    figures.extend(baseline.and_then(|y| rule(y, c.get().fg_muted)));
                    gui::figures(figures)
                        .height(pct(100.0))
                        .width(pct(100.0))
                        .pass_through()
                },
            ));
        let ranges = p.ranges;
        let choices = radios(
            "stock-range",
            "Chart range",
            move || {
                if ranges.is_empty() {
                    series.with(|series| series.keys().map(|key| (key.clone(), key.clone(), false)).collect())
                } else {
                    ranges
                        .iter()
                        .map(|(key, label)| (key.clone(), label.clone(), false))
                        .collect()
                }
            },
            active_range,
            move || !awake(),
            move |id| range.set(id),
        );
        let editing = Signal::new(false);
        let reason = Signal::new(None::<String>);
        let field = TextField::new("");
        let save = p.on_alert_change;
        let has_save = save.is_some();
        let guard = crate::evals::scores_parts::OnePress::new(|| ());
        let commit = move || {
            if !awake() {
                return;
            }
            let text = field.text();
            let text = text.trim().replace(',', ".");
            let result = if text.is_empty() {
                Ok(None)
            } else {
                text.parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && *n > 0.0)
                    .map(Some)
                    .ok_or_else(|| "Enter a positive price".to_owned())
            };
            guard.run(|| {
                match result.and_then(|value| {
                    if let Some(save) = &save
                        && let Some(Err(error)) = save.call(value)
                    {
                        return Err(error);
                    }
                    alert.set(value);
                    Ok(())
                }) {
                    Ok(()) => {
                        editing.set(false);
                        reason.set(None);
                    }
                    Err(e) => reason.set(Some(e)),
                }
            });
        };
        let editor = gui::component::show(
            move || editing.get(),
            move || {
                let save = commit.clone();
                let key = commit.clone();
                column()
                    .child(gui::text("Alert price"))
                    .child(shadcn::input().named("stock-alert-price").field(field).into_element())
                    .on_key_down(move |e| {
                        if e.is(NamedKey::Enter) && field.edit.with(|e| e.preedit().is_none()) {
                            key();
                            true
                        } else if e.is(NamedKey::Escape) {
                            editing.set(false);
                            true
                        } else if e.is(NamedKey::ArrowUp) || e.is(NamedKey::ArrowDown) {
                            let value = field.text().parse::<f64>().unwrap_or(0.0);
                            field.set_text(format!(
                                "{:.2}",
                                (value + if e.is(NamedKey::ArrowUp) { 0.01 } else { -0.01 }).max(0.01)
                            ));
                            true
                        } else {
                            false
                        }
                    })
                    .child(action("stock-alert-save", || "Save alert".to_owned(), save))
                    .child(status("stock-alert-error", move || reason.get()))
            },
        );
        let mut body = column()
            .child(heading(move || format!("{} · {}", p.symbol, p.name)))
            .child(gui::text(p.exchange))
            .child(gui::text_bound(price_label).text_size(30.0))
            .child(line(readout))
            .child(line(move || {
                let market = crate::read(&p.market);
                match crate::read(&p.extended) {
                    Some((state, price)) => format!("{market:?} · {state:?} {price:.decimals$}"),
                    None => format!("{market:?}"),
                }
            }))
            .child(chart)
            .child(choices);
        body = body
            .child(line(move || {
                let mut stats = crate::read(&p.stats);
                if stats.is_empty() {
                    for (label, value) in [
                        ("Open", crate::read(&p.open)),
                        ("Volume", crate::read(&p.volume)),
                        ("Market cap", crate::read(&p.market_cap)),
                        ("P/E", crate::read(&p.pe)),
                        ("Dividend yield", crate::read(&p.dividend_yield)),
                    ] {
                        if let Some(value) = valid(value) {
                            stats.push(StockStat {
                                label: label.to_owned(),
                                value: grouped(value, decimals, true),
                            });
                        }
                    }
                    for (label, value) in [
                        ("Day range", crate::read(&p.day_range)),
                        ("52 weeks", crate::read(&p.year_range)),
                    ] {
                        if let Some((low, high)) = value {
                            stats.push(StockStat {
                                label: label.to_owned(),
                                value: format!("low {low} · high {high}"),
                            });
                        }
                    }
                }
                stats
                    .iter()
                    .map(|s| format!("{} {}", s.label, s.value))
                    .collect::<Vec<_>>()
                    .join(" · ")
            }))
            .child(line(move || {
                format!("{} {}", crate::read(&p.delayed), crate::read(&p.updated))
            }));
        if has_save || !alert.is_controlled() {
            body = body
                .child(
                    row().child(
                        action(
                            "stock-alert",
                            move || {
                                if alert.get().flatten().is_some() {
                                    "Edit alert"
                                } else {
                                    "Set alert"
                                }
                                .to_owned()
                            },
                            move || {
                                if !awake() {
                                    return;
                                }
                                field.set_text(alert.get().flatten().map_or_else(String::new, |v| v.to_string()));
                                reason.set(None);
                                editing.set(true);
                            },
                        )
                        .disabled(move || !awake()),
                    ),
                )
                .child(editor);
        }
        if p.on_expand.is_some() {
            body = body.child(unit_action("stock-expand", "Expand", p.on_expand));
        }
        shell(
            "stock-quote",
            move || load.get(),
            move || p.error.clone(),
            p.on_retry,
            body,
        )
    })
    .into_element()
}
fn at_point(samples: Computed<Vec<StockPoint>>, x: f32, left: f32, width: f32) -> Option<i64> {
    if width <= 0.0 {
        return None;
    }
    samples.with(|points| {
        let last = points.len().saturating_sub(1);
        let fraction = ((x - left) / width).clamp(0.0, 1.0);
        let index = usize::try_from(crate::generative_ui::parts::whole(f64::from(fraction * fcount(last)))).ok()?;
        points.get(index).map(|p| p.t)
    })
}
