//! Ticker card: a stock or crypto quote. The price, its change in words with an arrow, a price line to scrub (by
//! pointer 1:1, or by keys), ranges, the market's state and an amber note when the data is stale. Props only: the
//! card never fetches.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bounds, Callback, Color, Computed, Div, Element, Icon, NamedKey, Role, Signal, ValueRange, div, drawing, icon,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{Curve, F, block, fade_fill, fcount, grouped, minor_digits, money_with, narrow, trace};
use crate::agents::parts::Latest;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One point of a range's series.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TickerPoint {
    /// The scrubber's label for it ("10:30", "Oct 21").
    pub t: Option<String>,
    /// The price.
    pub v: f64,
}

impl TickerPoint {
    /// `v` labelled `t`.
    #[must_use]
    pub fn new(t: impl Into<String>, v: f64) -> Self {
        Self { t: Some(t.into()), v }
    }

    /// `v` with no label.
    #[must_use]
    pub fn value(v: f64) -> Self {
        Self { t: None, v }
    }
}

/// The market's session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MarketState {
    /// Trading (green).
    Open,
    /// Closed.
    #[default]
    Closed,
    /// Before the open.
    Pre,
    /// After the close.
    Post,
}

/// The market's state and how to say it ("Closed at 16:00 EDT").
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TickerMarket {
    /// The session.
    pub state: MarketState,
    /// Its words; the state's own when not given.
    pub label: Option<String>,
}

/// The whole card, or one watchlist row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TickerLayout {
    /// The card.
    #[default]
    Full,
    /// One row.
    Compact,
}

/// Every string the card shows or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TickerCardLabels {
    /// Range names as written beside the change: ("1D", "Today").
    pub ranges: Vec<(String, String)>,
    /// "up".
    pub up: String,
    /// "down".
    pub down: String,
    /// "unchanged".
    pub unchanged: String,
    /// "No price history for this range."
    pub no_data: String,
    /// "Price chart".
    pub chart: String,
    /// "Open", "Closed", "Pre-market", "After hours".
    pub market: [String; 4],
    /// "Quote unavailable".
    pub unavailable: String,
    /// "Try again".
    pub try_again: String,
}

impl Default for TickerCardLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            ranges: [
                ("1D", "Today"),
                ("24H", "Past 24 hours"),
                ("5D", "Past 5 days"),
                ("7D", "Past 7 days"),
                ("1M", "Past month"),
                ("3M", "Past 3 months"),
                ("1Y", "Past year"),
                ("5Y", "Past 5 years"),
            ]
            .iter()
            .map(|(a, b)| (s(a), s(b)))
            .collect(),
            up: s("up"),
            down: s("down"),
            unchanged: s("unchanged"),
            no_data: s("No price history for this range."),
            chart: s("Price chart"),
            market: [s("Open"), s("Closed"), s("Pre-market"), s("After hours")],
            unavailable: s("Quote unavailable"),
            try_again: s("Try again"),
        }
    }
}

/// A quote.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TickerCardProps {
    /// "FLDN".
    pub symbol: String,
    /// "Fieldnote Systems Inc.".
    pub name: Option<String>,
    /// "NASDAQ".
    pub exchange: Option<String>,
    /// The price; without one the card shows its skeleton.
    pub price: Option<f64>,
    /// Yesterday's close: one day's change is measured from it, drawn as a dotted line.
    pub previous_close: Option<f64>,
    /// ISO code. Default USD.
    pub currency: String,
    /// Decimals; prices under 1 get 4 by default, others 2.
    pub decimals: Option<usize>,
    /// Each range's series, oldest first.
    pub series: Vec<(String, Vec<TickerPoint>)>,
    /// The ranges offered. Default 1D, 5D, 1M, 1Y.
    pub ranges: Vec<String>,
    /// The range shown, controlled.
    pub range: Option<String>,
    /// The range shown first, uncontrolled.
    pub default_range: Option<String>,
    /// Picking a range calls this.
    pub on_range_change: Option<Callback<String>>,
    /// The market's state.
    pub market: Option<TickerMarket>,
    /// Stale data: the amber note ("Delayed 15 min").
    pub stale: Option<String>,
    /// When the data was read, shown when it is fresh.
    pub updated: Option<String>,
    /// Full or one row.
    pub layout: TickerLayout,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// The quote failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Every string.
    pub labels: TickerCardLabels,
}

impl Default for TickerCardProps {
    fn default() -> Self {
        Self {
            symbol: String::new(),
            name: None,
            exchange: None,
            price: None,
            previous_close: None,
            currency: "USD".to_owned(),
            decimals: None,
            series: Vec::new(),
            ranges: ["1D", "5D", "1M", "1Y"].map(str::to_owned).to_vec(),
            range: None,
            default_range: None,
            on_range_change: None,
            market: None,
            stale: None,
            updated: None,
            layout: TickerLayout::Full,
            loading: false,
            error: None,
            on_retry: None,
            labels: TickerCardLabels::default(),
        }
    }
}

impl TickerCardProps {
    /// A quote for `symbol` at `price`.
    #[must_use]
    pub fn new(symbol: impl Into<String>, price: Option<f64>) -> Self {
        Self {
            symbol: symbol.into(),
            price,
            ..Self::default()
        }
    }

    setters!(
        symbol: String,
        name: Option<String>,
        exchange: Option<String>,
        price: Option<f64>,
        previous_close: Option<f64>,
        currency: String,
        decimals: Option<usize>,
        series: Vec<(String, Vec<TickerPoint>)>,
        ranges: Vec<String>,
        range: Option<String>,
        default_range: Option<String>,
        market: Option<TickerMarket>,
        stale: Option<String>,
        updated: Option<String>,
        layout: TickerLayout,
        loading: bool,
        error: Option<String>,
        labels: TickerCardLabels,
    );

    /// Picking a range calls `f`.
    #[must_use]
    pub fn on_range_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_range_change = Some(Callback::new(f));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// A price as written: `$189.84`, `$0.3412`.
    #[must_use]
    pub fn money(&self, v: f64) -> String {
        money_with(v, &self.currency, self.digits_at(v))
    }

    /// A change in price, in the price's own decimals (a $0.38 move on a $189 stock keeps two).
    fn change_money(&self, v: f64) -> String {
        money_with(v, &self.currency, self.digits_at(self.price.unwrap_or(v)))
    }

    /// Decimals for a price near `at`: those given, else the currency's minor unit (ISO 4217), and at least four
    /// below one unit so a sub-unit price keeps its precision.
    fn digits_at(&self, at: f64) -> usize {
        let minor = minor_digits(&self.currency);
        self.decimals
            .unwrap_or(if at.abs() < 1.0 { minor.max(4) } else { minor })
    }

    /// The series of `range`.
    #[must_use]
    pub fn points(&self, range: &str) -> &[TickerPoint] {
        self.series
            .iter()
            .find(|(r, _)| r == range)
            .map_or(&[][..], |(_, p)| p.as_slice())
    }

    /// Whether `range` is one day, measured from the previous close.
    fn one_day(range: &str) -> bool {
        matches!(range.to_ascii_uppercase().as_str(), "1D" | "24H")
    }

    /// What the change in `range` is measured from: the previous close for one day, else the first point.
    #[must_use]
    pub fn reference(&self, range: &str) -> Option<f64> {
        if Self::one_day(range) && self.previous_close.is_some() {
            return self.previous_close;
        }
        self.points(range).first().map(|p| p.v).or(self.previous_close)
    }

    /// The change to `price` in `range`: (amount, fraction).
    #[must_use]
    pub fn change(&self, range: &str, price: f64) -> Option<(f64, f64)> {
        let from = self.reference(range).filter(|r| r.is_finite() && *r != 0.0)?;
        Some((price - from, (price - from) / from))
    }

    /// The change as shown: "+$3.72 (+2.00%)".
    #[must_use]
    pub fn change_text(&self, range: &str, price: f64) -> String {
        self.change(range, price).map_or_else(String::new, |(d, f)| {
            let sign = if d > 0.0 {
                "+"
            } else if d < 0.0 {
                "-"
            } else {
                ""
            };
            format!(
                "{sign}{} ({sign}{}%)",
                self.change_money(d.abs()),
                grouped(f.abs() * 100.0, 2, false)
            )
        })
    }

    /// The change in words: "up $3.72, 2.00%".
    #[must_use]
    pub fn change_words(&self, range: &str, price: f64) -> String {
        self.change(range, price).map_or_else(String::new, |(d, f)| {
            let l = &self.labels;
            if d == 0.0 {
                return l.unchanged.clone();
            }
            let way = if d > 0.0 { &l.up } else { &l.down };
            format!(
                "{way} {}, {}%",
                self.change_money(d.abs()),
                grouped(f.abs() * 100.0, 2, false)
            )
        })
    }

    /// The words for `range` beside the change: "Today".
    #[must_use]
    pub fn range_words(&self, range: &str) -> String {
        self.labels
            .ranges
            .iter()
            .find(|(r, _)| r.eq_ignore_ascii_case(range))
            .map_or_else(|| range.to_owned(), |(_, w)| w.clone())
    }

    fn state(&self) -> u8 {
        if self.error.is_some() {
            2
        } else if self.loading || self.price.is_none() {
            1
        } else {
            0
        }
    }
}

/// A ticker card showing `props` (a value, or a closure).
pub fn ticker_card<M>(props: impl IntoValue<TickerCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        // The range picked here, when the caller does not control it.
        let own: Signal<Option<String>> = Signal::new(gui::untrack(|| data.with(|p| p.default_range.clone())));
        let range = Computed::new(move || {
            data.with(|p| {
                p.range
                    .clone()
                    .or_else(|| own.get())
                    .filter(|r| p.ranges.contains(r))
                    .or_else(|| p.ranges.first().cloned())
                    .unwrap_or_default()
            })
        });
        // The point scrubbed to, by index; none shows the live price.
        let scrub: Signal<Option<usize>> = Signal::new(None);
        // A new range or new data puts the live price back.
        gui::watch(
            move || (range.get(), data.with(|p| p.points(&range.get()).len())),
            move |_, _| scrub.set(None),
        );
        let k = Ticker {
            c,
            data,
            latest,
            range,
            own,
            scrub,
        };
        let compact = move || data.with(|p| p.layout == TickerLayout::Compact);
        div()
            .named("ticker-card")
            .aria_label(move || data.with(|p| Some(p.symbol.clone())))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(move || if compact() { 300.0 } else { 460.0 })
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .padding(move || if compact() { 12.0 } else { 16.0 })
            .child(dynamic_view(
                move || (data.with(TickerCardProps::state), compact()),
                move |s: &(u8, bool)| match *s {
                    (2, _) => failed(k).into_element(),
                    (1, compact) => skeleton(c, compact).into_element(),
                    (_, true) => compact_row(k).into_element(),
                    _ => full(k).into_element(),
                },
            ))
    })
    .into_element()
}

#[derive(Clone, Copy)]
struct Ticker {
    c: ChatcnHandle,
    data: Computed<TickerCardProps>,
    latest: Latest<TickerCardProps>,
    range: Computed<String>,
    own: Signal<Option<String>>,
    scrub: Signal<Option<usize>>,
}

impl Ticker {
    /// The price shown: the scrubbed point's, or the live one.
    fn shown(self) -> f64 {
        let r = self.range.get();
        self.data.with(|p| {
            self.scrub
                .get()
                .and_then(|i| p.points(&r).get(i).map(|pt| pt.v))
                .or(p.price)
                .unwrap_or(0.0)
        })
    }

    fn change(self) -> Option<(f64, f64)> {
        let (r, v) = (self.range.get(), self.shown());
        self.data.with(|p| p.change(&r, v))
    }

    fn pick_range(self, r: String) {
        self.own.set(Some(r.clone()));
        if let Some(cb) = self.latest.now(|p| p.on_range_change.clone()) {
            let _ = cb.call(r);
        }
    }

    fn len(self) -> usize {
        let r = self.range.get();
        self.data.with(|p| p.points(&r).len())
    }
}

fn skeleton(c: ChatcnHandle, compact: bool) -> Div {
    let d = div()
        .named("ticker-card-loading")
        .aria_label("Loading")
        .display(Display::Flex);
    if compact {
        return d
            .align_items(Align::Center)
            .justify_content(Justify::Between)
            .gap(12.0)
            .child(block(c, Some(64.0), 28.0))
            .child(block(c, Some(96.0), 28.0))
            .child(block(c, Some(64.0), 28.0));
    }
    d.flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(block(c, Some(180.0), 12.0))
        .child(block(c, Some(220.0), 30.0))
        .child(block(c, None, 100.0))
        .child(block(c, Some(150.0), 24.0))
}

fn failed(k: Ticker) -> Div {
    let Ticker { c, data, latest, .. } = k;
    div()
        .named("ticker-card-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .align_items(Align::Center)
                .font_weight(500)
                .child(icon(Icon::CircleAlert).size(14.0).aria_hidden(true))
                .child(text_bound(move || {
                    data.with(|p| format!("{} \u{b7} {}", p.symbol, p.labels.unavailable))
                })),
        )
        .child(
            text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                .text_size(13.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || data.with(|p| p.on_retry.is_some()),
            move || {
                div().display(Display::Flex).child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("ticker-card-retry")
                        .on_click(move |_| {
                            if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                let _ = cb.call(());
                            }
                        })
                        .child(icon(Icon::RotateCcw).size(13.0))
                        .child(text_bound(move || data.with(|p| p.labels.try_again.clone())))
                        .into_div(),
                )
            },
        ))
}

/// The change tone: green up, red down, muted flat.
fn tone(c: ChatcnHandle, d: Option<(f64, f64)>) -> Color {
    let t = c.get();
    match d {
        Some((v, _)) if v > 0.0 => t.status.green.fg,
        Some((v, _)) if v < 0.0 => t.status.red.fg,
        _ => t.fg_muted,
    }
}

/// The arrow and the change, with the change in words for readers.
fn change_chip(k: Ticker, compact: bool) -> Div {
    let Ticker { c, data, range, .. } = k;
    div()
        .named("ticker-card-change")
        .role(Role::Label)
        .aria_label(move || {
            let (r, v) = (range.get(), k.shown());
            Some(data.with(|p| p.change_words(&r, v)))
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .tabular_nums(true)
        .text_size(if compact { 12.0 } else { 13.0 })
        .text_color(move || tone(c, k.change()))
        .child(dynamic_view(
            move || {
                k.change()
                    .map(|(d, _)| d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal))
            },
            |o: &Option<std::cmp::Ordering>| match o {
                Some(std::cmp::Ordering::Greater) => icon(glyphs::arrow_up_right()).size(11.0).into_element(),
                Some(std::cmp::Ordering::Less) => icon(glyphs::arrow_down_right()).size(11.0).into_element(),
                _ => Element::Empty,
            },
        ))
        .child(
            text_bound(move || {
                let (r, v) = (range.get(), k.shown());
                data.with(|p| {
                    if compact {
                        p.change(&r, v)
                            .map(|(d, f)| {
                                let sign = if d > 0.0 {
                                    "+"
                                } else if d < 0.0 {
                                    "-"
                                } else {
                                    ""
                                };
                                format!("{sign}{}%", grouped(f.abs() * 100.0, 2, false))
                            })
                            .unwrap_or_default()
                    } else {
                        p.change_text(&r, v)
                    }
                })
            })
            .aria_hidden(true),
        )
}

fn full(k: Ticker) -> Div {
    let Ticker {
        c, data, range, scrub, ..
    } = k;
    let head = div()
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .gap(8.0)
        .text_size(13.0)
        .child(
            text_bound(move || data.with(|p| p.symbol.clone()))
                .named("ticker-card-symbol")
                .font_weight(600),
        )
        .child(
            text_bound(move || data.with(|p| p.name.clone().unwrap_or_default()))
                .flex_grow(1.0)
                .line_clamp(1)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            text_bound(move || data.with(|p| p.exchange.clone().unwrap_or_default()))
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        );
    let price = div()
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .flex_wrap(true)
        .gap(12.0)
        .margin_top(8.0)
        .child(
            text_bound(move || {
                let v = k.shown();
                data.with(|p| p.money(v))
            })
            .named("ticker-card-price")
            .text_size(28.0)
            .font_weight(500)
            .tabular_nums(true),
        )
        .child(change_chip(k, false))
        .child(
            text_bound(move || {
                let r = range.get();
                let label = scrub
                    .get()
                    .and_then(|i| data.with(|p| p.points(&r).get(i).and_then(|pt| pt.t.clone())));
                label.unwrap_or_else(|| data.with(|p| p.range_words(&r)))
            })
            .named("ticker-card-when")
            .text_size(13.0)
            .text_color(move || c.get().fg_muted),
        );
    let foot = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Between)
        .gap(8.0)
        .flex_wrap(true)
        .margin_top(12.0)
        .child(ranges(k))
        .child(status(k));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(head)
        .child(price)
        .child(dynamic_view(
            move || k.len() >= 2,
            move |has: &bool| {
                if *has {
                    plot(k).into_element()
                } else {
                    div()
                        .named("ticker-card-no-data")
                        .role(Role::Status)
                        .height(100.0)
                        .margin_top(12.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .radius(move || c.get().radius.md)
                        .background(move || c.get().inset)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text_bound(move || data.with(|p| p.labels.no_data.clone())))
                        .into_element()
                }
            },
        ))
        .child(foot)
}

/// The range buttons: the picked one is pressed.
fn ranges(k: Ticker) -> Div {
    let Ticker { c, data, range, .. } = k;
    div()
        .named("ticker-card-ranges")
        .role(Role::Group)
        .aria_label("Range")
        .display(Display::Flex)
        .gap(2.0)
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .child(each(
            move || data.with(|p| p.ranges.clone()),
            |r: &String| r.clone(),
            move |row| {
                let on = move || row.with_item(|r| *r == range.get());
                button(ButtonVariant::Ghost, ButtonSize::Xs)
                    .named("ticker-card-range")
                    .on_click(move |_| k.pick_range(row.item_untracked()))
                    .child(text_bound(move || row.item()))
                    .into_div()
                    .aria_pressed(move || Some(gui::Toggled::from(on())))
                    .transition(Properties::COLORS)
                    .duration_ms(150.0)
                    .background(move || on().then(|| c.get().card))
                    .border(1.0)
                    .border_color(move || if on() { c.get().border } else { Color::TRANSPARENT })
                    .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
            },
        ))
}

/// The market's state and the data's age: green open, an amber note when stale.
fn status(k: Ticker) -> Div {
    let Ticker { c, data, .. } = k;
    let open = move || data.with(|p| p.market.as_ref().is_some_and(|m| m.state == MarketState::Open));
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(show(
            move || data.with(|p| p.market.is_some()),
            move || {
                div()
                    .named("ticker-card-market")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .text_color(move || {
                        if open() {
                            c.get().status.green.fg
                        } else {
                            c.get().fg_muted
                        }
                    })
                    .child(div().size(6.0).radius(1.0).aria_hidden(true).background(move || {
                        if open() {
                            c.get().status.green.fg
                        } else {
                            c.get().fg_muted
                        }
                    }))
                    .child(text_bound(move || {
                        data.with(|p| {
                            p.market.as_ref().map_or_else(String::new, |m| {
                                m.label.clone().unwrap_or_else(|| {
                                    let i = match m.state {
                                        MarketState::Open => 0,
                                        MarketState::Closed => 1,
                                        MarketState::Pre => 2,
                                        MarketState::Post => 3,
                                    };
                                    p.labels.market.get(i).cloned().unwrap_or_default()
                                })
                            })
                        })
                    }))
            },
        ))
        .child(dynamic_view(
            move || data.with(|p| p.stale.is_some()),
            move |stale: &bool| {
                if *stale {
                    div()
                        .named("ticker-card-stale")
                        .role(Role::Note)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .text_color(move || c.get().status.amber.fg)
                        .child(icon(Icon::Clock).size(11.0).aria_hidden(true))
                        .child(text_bound(move || data.with(|p| p.stale.clone().unwrap_or_default())))
                        .into_element()
                } else {
                    text_bound(move || {
                        data.with(|p| p.updated.as_ref().map(|u| format!("\u{b7} {u}")).unwrap_or_default())
                    })
                    .into_element()
                }
            },
        ))
}

/// The price line: a slider over the points. The pointer scrubs 1:1; the arrows, Home and End step; Escape goes
/// back to the live price. It always runs left to right.
fn plot(k: Ticker) -> Div {
    let Ticker {
        c, data, range, scrub, ..
    } = k;
    let n = move || k.len();
    let picture = move || {
        let r = range.get();
        let (values, reference) = data.with(|p| {
            let one_day = TickerCardProps::one_day(&r);
            (
                p.points(&r).iter().map(|pt| F(pt.v)).collect::<Vec<_>>(),
                if one_day { p.previous_close.map(F) } else { None },
            )
        });
        gui::chunk::Drawing::new(Line {
            values,
            reference,
            active: scrub.get(),
            color: super::parts::chart_color(c, 0),
            guide: c.get().border_strong,
        })
    };
    let at = move |x: f32, b: Bounds| {
        let n = gui::untrack(n);
        if n < 2 || b.width <= 0.0 {
            return None;
        }
        let last = n.saturating_sub(1);
        let f = ((x - b.x) / b.width).clamp(0.0, 1.0) * fcount(last);
        Some(
            usize::try_from(super::parts::whole(f64::from(f)))
                .unwrap_or(0)
                .min(last),
        )
    };
    div()
        .named("ticker-card-chart")
        .role(Role::Slider)
        .focusable()
        .direction(gui::Direction::Ltr)
        .aria_label(move || {
            let r = range.get();
            data.with(|p| {
                let pts = p.points(&r);
                let lo = pts.iter().map(|x| x.v).fold(f64::INFINITY, f64::min);
                let hi = pts.iter().map(|x| x.v).fold(f64::NEG_INFINITY, f64::max);
                Some(format!("{}, low {}, high {}", p.labels.chart, p.money(lo), p.money(hi)))
            })
        })
        .aria_value_range(move || {
            let r = range.get();
            let len = n();
            let i = scrub.get().unwrap_or(len.saturating_sub(1));
            let text = data.with(|p| {
                p.points(&r).get(i).map(|pt| match &pt.t {
                    Some(t) => format!("{t}, {}", p.money(pt.v)),
                    None => p.money(pt.v),
                })
            });
            ValueRange::default()
                .now(Some(f64::from(fcount(i))))
                .min(0.0)
                .max(f64::from(fcount(len.saturating_sub(1))))
                .text(text)
        })
        .position(Position::Relative)
        .height(100.0)
        .margin_top(12.0)
        .cursor(Cursor::Default)
        .ring(move || None::<Ring>)
        .on_pointer_move(move |ev| {
            let i = at(ev.x, ev.bounds);
            if scrub.get_untracked() != i {
                scrub.set(i);
            }
        })
        .on_hover(move |on| {
            if !on {
                scrub.set(None);
            }
        })
        .on_key_down(move |ev| {
            let len = gui::untrack(n);
            if len == 0 {
                return false;
            }
            let last = len.saturating_sub(1);
            let cur = scrub.get_untracked();
            let to = if ev.is(NamedKey::ArrowLeft) {
                Some(cur.unwrap_or(last).saturating_sub(1))
            } else if ev.is(NamedKey::ArrowRight) {
                Some(cur.map_or(last, |i| i.saturating_add(1).min(last)))
            } else if ev.is(NamedKey::Home) {
                Some(0)
            } else if ev.is(NamedKey::End) {
                Some(last)
            } else if ev.is(NamedKey::Escape) {
                if cur.is_none() {
                    return false;
                }
                scrub.set(None);
                return true;
            } else {
                return false;
            };
            scrub.set(to);
            true
        })
        .child(
            drawing(picture)
                .position(Position::Absolute)
                .inset(0.0)
                .aria_hidden(true),
        )
}

/// The line, its fading area, the previous close dotted, and the scrubbed point.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    values: Vec<F>,
    reference: Option<F>,
    active: Option<usize>,
    color: Color,
    guide: Color,
}

impl gui::chunk::Picture for Line {
    fn draw(&self, area: Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        let o = (area.x, area.y);
        let (w, h) = (area.width, area.height);
        let vals: Vec<f64> = self.values.iter().map(|v| v.0).filter(|v| v.is_finite()).collect();
        if vals.len() < 2 {
            return;
        }
        let refv = self.reference.map(|r| r.0).filter(|r| r.is_finite());
        let lo = vals.iter().copied().chain(refv).fold(f64::INFINITY, f64::min);
        let hi = vals.iter().copied().chain(refv).fold(f64::NEG_INFINITY, f64::max);
        let span = if hi > lo { hi - lo } else { 1.0 };
        let pad = 4.0;
        let y = |v: f64| pad + narrow((hi - v) / span) * (h - 2.0 * pad);
        let step = w / fcount(vals.len().saturating_sub(1));
        let pts: Vec<(f32, f32)> = vals
            .iter()
            .enumerate()
            .map(|(i, v)| (fcount(i) * step, y(*v)))
            .collect();
        let item = |path: gui::PathBuilder, style: gui::PathStyle| gui::scene::Item::Path {
            origin: o,
            path: path.build(),
            style,
        };
        let mut area_path = trace(gui::Path::builder(), &pts, Curve::Linear, true);
        area_path = area_path.line_to(w, h).line_to(0.0, h).close();
        out.push(item(area_path, fade_fill(self.color, 0.18, 0.0, h)));
        if let Some(r) = refv {
            let mut s = gui::Stroke::round(1.0);
            s.dash = Some(gui::Dash::default().array(vec![1.0, 4.0]));
            out.push(item(
                gui::Path::builder().move_to(0.0, y(r)).line_to(w, y(r)),
                gui::PathStyle::stroke(gui::scene::Gradient::Solid(self.guide), s),
            ));
        }
        out.push(item(
            trace(gui::Path::builder(), &pts, Curve::Linear, true),
            gui::PathStyle::stroke(gui::scene::Gradient::Solid(self.color), gui::Stroke::round(1.5)),
        ));
        if let Some(&(x, py)) = self.active.and_then(|i| pts.get(i)) {
            out.push(item(
                gui::Path::builder().move_to(x, 0.0).line_to(x, h),
                gui::PathStyle::stroke(gui::scene::Gradient::Solid(self.guide), gui::Stroke::round(1.0)),
            ));
            out.push(item(
                gui::Path::circle(x, py, 3.5),
                gui::PathStyle::fill(gui::scene::Gradient::Solid(self.color)),
            ));
        }
    }
}

fn compact_row(k: Ticker) -> Div {
    let Ticker { c, data, range, .. } = k;
    let picture = move || {
        let r = range.get();
        let values = data.with(|p| p.points(&r).iter().map(|pt| F(pt.v)).collect::<Vec<_>>());
        gui::chunk::Drawing::new(Line {
            values,
            reference: None,
            active: None,
            color: super::parts::chart_color(c, 0),
            guide: c.get().border_strong,
        })
    };
    div()
        .named("ticker-card-compact")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .width(84.0)
                .flex_shrink(0.0)
                .child(
                    text_bound(move || data.with(|p| p.symbol.clone()))
                        .font_weight(600)
                        .text_size(13.0),
                )
                .child(
                    text_bound(move || data.with(|p| p.name.clone().unwrap_or_default()))
                        .text_size(11.0)
                        .line_clamp(1)
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            drawing(picture)
                .aria_hidden(true)
                .flex_grow(1.0)
                .height(32.0)
                .min_width(40.0),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::End)
                .gap(2.0)
                .flex_shrink(0.0)
                .child(
                    text_bound(move || {
                        let v = k.shown();
                        data.with(|p| p.money(v))
                    })
                    .named("ticker-card-price")
                    .font_weight(600)
                    .text_size(13.0)
                    .tabular_nums(true),
                )
                .child(change_chip(k, true)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_reads_from_the_previous_close_for_a_day_and_from_the_first_point_for_longer() {
        let p = TickerCardProps::new("FLDN", Some(189.84))
            .previous_close(Some(186.12))
            .series(vec![
                (
                    "1D".to_owned(),
                    vec![TickerPoint::value(187.0), TickerPoint::value(189.84)],
                ),
                (
                    "5D".to_owned(),
                    vec![TickerPoint::value(180.0), TickerPoint::value(189.84)],
                ),
            ]);
        assert_eq!(p.change_text("1D", 189.84), "+$3.72 (+2.00%)");
        assert_eq!(p.change_words("1D", 189.84), "up $3.72, 2.00%");
        assert_eq!(p.change_text("5D", 189.84), "+$9.84 (+5.47%)");
        // 0.34125 itself is stored just under the tie, so the case rounds a value clearly above it.
        assert_eq!(p.money(0.34126), "$0.3413");
        assert_eq!(p.money(65_951.0), "$65,951.00");
    }
}
