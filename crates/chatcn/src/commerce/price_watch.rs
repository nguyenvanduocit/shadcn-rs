//! Price watch: a price's history drawn as steps (a price holds until it changes), every stretch at or under the
//! alert price redrawn in green, and a line that says how often that alert would have fired and when it last did,
//! so a target that never hits is obvious before it is set. Scrub the chart with a pointer or the arrow keys; once
//! the price is at or under the alert, Buy takes over.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Computed, Div, Element, Icon, Interaction, NamedKey, Role, Signal, ValueRange, div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{
    ActionReply, Latest, Mark, OnePress, Pending, Sketch, col, done_line, error_line, failed, fnum, format_price,
    loading, money, narrow, rise, row, short_day, sketch, whole,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One day of the history.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PricePoint {
    /// The day, an ISO date.
    pub date: String,
    /// The price that day.
    pub price: f64,
}

impl PricePoint {
    /// `price` on `date`.
    #[must_use]
    pub fn new(date: impl Into<String>, price: f64) -> Self {
        Self {
            date: date.into(),
            price,
        }
    }
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PriceWatchLabels {
    /// "Price history".
    pub history: String,
    /// "Alert at".
    pub alert_at: String,
    /// "Lowest seen".
    pub lowest: String,
    /// "Watch".
    pub watch: String,
    /// "Stop watching".
    pub stop: String,
    /// "Watching. We'll tell you when it drops to".
    pub watching: String,
    /// "Buy".
    pub buy: String,
    /// "Bought".
    pub bought: String,
    /// "below the median" / "above the median".
    pub below_median: String,
    /// "above the median".
    pub above_median: String,
    /// "at the median".
    pub at_median: String,
    /// "This alert would have fired on" (… 4 days, last on Tue 3 Nov).
    pub would_fire: String,
    /// "days, last on".
    pub days_last: String,
    /// "This price has not been seen in the history. The alert may never fire."
    pub never: String,
    /// "It is at your alert price now:" (… $12.00 under).
    pub at_price: String,
    /// "under".
    pub under: String,
    /// "That didn't work. Try again."
    pub failed: String,
    /// "Couldn't load the price history".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
    /// "No history yet; the alert starts now."
    pub new_item: String,
}

impl Default for PriceWatchLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            history: s("Price history"),
            alert_at: s("Alert at"),
            lowest: s("Lowest seen"),
            watch: s("Watch"),
            stop: s("Stop watching"),
            watching: s("Watching. We'll tell you when it drops to"),
            buy: s("Buy"),
            bought: s("Bought"),
            below_median: s("below the median"),
            above_median: s("above the median"),
            at_median: s("at the median"),
            would_fire: s("This alert would have fired on"),
            days_last: s("days, last on"),
            never: s("This price has not been seen in the history. The alert may never fire."),
            at_price: s("It is at your alert price now:"),
            under: s("under"),
            failed: s("That didn't work. Try again."),
            error_heading: s("Couldn't load the price history"),
            try_again: s("Try again"),
            new_item: s("No history yet; the alert starts now."),
        }
    }
}

/// A price watch.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PriceWatchProps {
    /// What it is.
    pub title: String,
    /// The store.
    pub merchant: Option<String>,
    /// The history, oldest first.
    pub history: Vec<PricePoint>,
    /// The price now; default the last point.
    pub price: Option<f64>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// The alert price, controlled.
    pub target: Option<f64>,
    /// The alert price to start with; default a tenth under the price.
    pub default_target: Option<f64>,
    /// The alert price changed.
    pub on_target_change: Option<Callback<f64>>,
    /// The stepper's increment; default a round step for the price.
    pub step: Option<f64>,
    /// Watching, controlled.
    pub watching: Option<bool>,
    /// Watching to start with.
    pub default_watching: bool,
    /// Watch: the alert price and the reply.
    pub on_watch: Option<Callback<(f64, ActionReply)>>,
    /// Stop watching: the alert price and the reply.
    pub on_stop: Option<Callback<(f64, ActionReply)>>,
    /// Buy: the alert price and the reply.
    pub on_buy: Option<Callback<(f64, ActionReply)>>,
    /// A skeleton.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Locks the controls.
    pub disabled: bool,
    /// Every string.
    pub labels: PriceWatchLabels,
}

impl Default for PriceWatchProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            merchant: None,
            history: Vec::new(),
            price: None,
            currency: "USD".to_owned(),
            target: None,
            default_target: None,
            on_target_change: None,
            step: None,
            watching: None,
            default_watching: false,
            on_watch: None,
            on_stop: None,
            on_buy: None,
            loading: false,
            error: None,
            on_retry: None,
            disabled: false,
            labels: PriceWatchLabels::default(),
        }
    }
}

impl PriceWatchProps {
    /// A watch of `title` over `history`.
    #[must_use]
    pub fn new(title: impl Into<String>, history: Vec<PricePoint>) -> Self {
        Self {
            title: title.into(),
            history,
            ..Self::default()
        }
    }

    setters!(
        title: String,
        merchant: Option<String>,
        history: Vec<PricePoint>,
        price: Option<f64>,
        currency: String,
        target: Option<f64>,
        default_target: Option<f64>,
        step: Option<f64>,
        watching: Option<bool>,
        default_watching: bool,
        loading: bool,
        error: Option<String>,
        disabled: bool,
        labels: PriceWatchLabels,
    );

    /// The alert price calls `f` when it changes.
    #[must_use]
    pub fn on_target_change(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.on_target_change = Some(Callback::new(f));
        self
    }

    /// Watch calls `f` with the alert price and the reply.
    #[must_use]
    pub fn on_watch(mut self, f: impl Fn(f64, ActionReply) + 'static) -> Self {
        self.on_watch = Some(Callback::new(move |(t, r)| f(t, r)));
        self
    }

    /// Stop calls `f` with the alert price and the reply.
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn(f64, ActionReply) + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |(t, r)| f(t, r)));
        self
    }

    /// Buy calls `f` with the alert price and the reply.
    #[must_use]
    pub fn on_buy(mut self, f: impl Fn(f64, ActionReply) + 'static) -> Self {
        self.on_buy = Some(Callback::new(move |(t, r)| f(t, r)));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The price now.
    #[must_use]
    pub fn now(&self) -> Option<f64> {
        self.price.or_else(|| self.history.last().map(|p| p.price))
    }

    /// The lowest price in the history.
    #[must_use]
    pub fn lowest(&self) -> Option<f64> {
        self.history
            .iter()
            .map(|p| p.price)
            .filter(|p| p.is_finite())
            .reduce(f64::min)
    }

    /// The median of the history.
    #[must_use]
    pub fn median(&self) -> Option<f64> {
        let mut v: Vec<f64> = self.history.iter().map(|p| p.price).filter(|p| p.is_finite()).collect();
        v.sort_by(f64::total_cmp);
        let n = v.len();
        let mid = n.checked_div(2)?;
        let hi = v.get(mid).copied()?;
        if n.checked_rem(2) == Some(1) {
            Some(hi)
        } else {
            Some((v.get(mid.checked_sub(1)?).copied()? + hi) / 2.0)
        }
    }

    /// The stepper's increment: as given, or a round step for the price (1, 5, 10, 50).
    #[must_use]
    pub fn step_of(&self) -> f64 {
        self.step
            .filter(|s| *s > 0.0)
            .unwrap_or_else(|| match self.now().unwrap_or(100.0) {
                p if p < 50.0 => 1.0,
                p if p < 500.0 => 5.0,
                p if p < 2000.0 => 10.0,
                _ => 50.0,
            })
    }

    /// The days the alert at `target` would have fired, and the last of them.
    #[must_use]
    pub fn hits(&self, target: f64) -> (usize, Option<String>) {
        let hits: Vec<&PricePoint> = self.history.iter().filter(|p| p.price <= target).collect();
        (hits.len(), hits.last().map(|p| p.date.clone()))
    }

    fn state(&self) -> u8 {
        if self.error.is_some() {
            2
        } else if self.loading {
            1
        } else {
            0
        }
    }
}

#[derive(Clone, Copy)]
struct Watch {
    c: ChatcnHandle,
    data: Computed<PriceWatchProps>,
    latest: Latest<PriceWatchProps>,
    local_target: Signal<Option<f64>>,
    local_watching: Signal<bool>,
    scrub: Signal<Option<usize>>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    /// What the pending action is: 0 watch, 1 stop, 2 buy.
    action: Signal<u8>,
    bought: Signal<bool>,
    press: OnePress,
}

impl Watch {
    fn target(self) -> f64 {
        self.data
            .with(|p| p.target)
            .or_else(|| self.local_target.get())
            .or_else(|| {
                self.data
                    .with(|p| p.default_target.or_else(|| p.now().map(|n| (n * 0.9).round())))
            })
            .unwrap_or(0.0)
    }

    fn watching(self) -> bool {
        self.data
            .with(|p| p.watching)
            .unwrap_or_else(|| self.local_watching.get())
    }

    fn at_price(self) -> bool {
        self.data.with(PriceWatchProps::now).is_some_and(|n| n <= self.target())
    }

    fn set_target(self, t: f64) {
        let t = t.max(0.0);
        if self.latest.now(|p| p.disabled) {
            return;
        }
        if self.latest.now(|p| p.target.is_none()) {
            self.local_target.set(Some(t));
        }
        if let Some(cb) = self.latest.now(|p| p.on_target_change.clone()) {
            let _ = cb.call(t);
        }
    }

    fn act(self, which: u8) {
        if self.latest.now(|p| p.disabled) || matches!(self.pending.get_untracked(), Pending::Busy(_)) {
            return;
        }
        let cb = self.latest.now(|p| match which {
            0 => p.on_watch.clone(),
            1 => p.on_stop.clone(),
            _ => p.on_buy.clone(),
        });
        let target = gui::untrack(|| self.target());
        self.action.set(which);
        match cb {
            Some(cb) => self.press.run(|| {
                let reply = ActionReply::start(self.pending, self.attempts);
                let _ = cb.call((target, reply));
            }),
            None => self.apply(which),
        }
    }

    /// The state an answered action leaves.
    fn apply(self, which: u8) {
        match which {
            0 | 1 => {
                if self.latest.now(|p| p.watching.is_none()) {
                    self.local_watching.set(which == 0);
                }
            }
            _ => self.bought.set(true),
        }
    }

    fn move_scrub(self, by: i64, len: usize) {
        if len == 0 {
            return;
        }
        let last = len.saturating_sub(1);
        let at = self.scrub.get_untracked().unwrap_or(last);
        let next = if by < 0 {
            at.saturating_sub(usize::try_from(by.unsigned_abs()).unwrap_or(usize::MAX))
        } else {
            at.saturating_add(usize::try_from(by).unwrap_or(0)).min(last)
        };
        self.scrub.set(Some(next));
    }
}

/// A price watch showing `props` (a value, or a closure).
pub fn price_watch<M>(props: impl IntoValue<PriceWatchProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let k = Watch {
            c,
            data,
            latest,
            local_target: Signal::new(None),
            local_watching: Signal::new(gui::untrack(|| data.with(|p| p.default_watching))),
            scrub: Signal::new(None),
            pending,
            attempts: Signal::new(0),
            action: Signal::new(0),
            bought: Signal::new(false),
            press: OnePress::new(move || pending.get()),
        };
        gui::watch(
            move || k.pending.get(),
            move |p: &Pending, _| {
                if matches!(p, Pending::Done(_)) {
                    k.apply(k.action.get_untracked());
                }
            },
        );
        // A scrub past the end of a shorter history goes.
        gui::watch(
            move || data.with(|p| p.history.len()),
            move |n: &usize, _| {
                if k.scrub.get_untracked().is_some_and(|s| s >= *n) {
                    k.scrub.set(None);
                }
            },
        );
        col(12.0)
            .named("price-watch")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.title.clone())))
            .width(pct(100.0))
            .max_width(480.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(gui::component::dynamic_view(
                move || data.with(PriceWatchProps::state),
                move |s: &u8| match s {
                    2 => failed(
                        c,
                        "price-watch-error",
                        move || data.with(|p| p.labels.error_heading.clone()),
                        move || data.with(|p| p.error.clone().unwrap_or_default()),
                        move || data.with(|p| p.labels.try_again.clone()),
                        move || data.with(|p| p.on_retry.is_some()),
                        move || {
                            if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                let _ = cb.call(());
                            }
                        },
                    )
                    .into_element(),
                    1 => loading(
                        c,
                        "price-watch-loading",
                        &[(Some(200.0), 14.0), (None, 120.0), (None, 34.0)],
                    )
                    .into_element(),
                    _ => col(12.0)
                        .child(head(k))
                        .child(chart(k))
                        .child(controls(k))
                        .child(outcome(k))
                        .into_element(),
                },
            ))
    })
    .into_element()
}

fn head(k: Watch) -> Div {
    let Watch { c, data, .. } = k;
    row(12.0)
        .justify_content(Justify::Between)
        .align_items(Align::Start)
        .child(
            col(2.0)
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .role(Role::Heading)
                        .aria_level(3)
                        .font_weight(500),
                )
                .child(
                    text_bound(move || data.with(|p| p.merchant.clone().unwrap_or_default()))
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            col(2.0)
                .align_items(Align::End)
                .child(
                    money(c, "price-watch-now", 18.0, move || {
                        data.with(|p| (p.now().unwrap_or_default(), p.currency.clone()))
                    })
                    .font_weight(600),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| match (p.now(), p.median()) {
                            (Some(n), Some(m)) if (n - m).abs() < 0.005 => p.labels.at_median.clone(),
                            (Some(n), Some(m)) if n < m => {
                                format!("{} {}", format_price(m - n, &p.currency), p.labels.below_median)
                            }
                            (Some(n), Some(m)) => {
                                format!("{} {}", format_price(n - m, &p.currency), p.labels.above_median)
                            }
                            _ => String::new(),
                        })
                    })
                    .named("price-watch-median")
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted),
                ),
        )
}

/// The step chart: a slider over the days. Steps hold each price to the next day; stretches at or under the
/// alert are green; the alert is a dashed line; the scrubbed day has a rule and reads its date and price.
fn chart(k: Watch) -> Div {
    let Watch { c, data, scrub, .. } = k;
    let i = Interaction::new();
    let len = move || data.with(|p| p.history.len());
    let shown_at = move || scrub.get().or_else(|| len().checked_sub(1));
    let value_text = move || {
        let at = shown_at()?;
        data.with(|p| {
            p.history
                .get(at)
                .map(|pt| format!("{}, {}", short_day(&pt.date), format_price(pt.price, &p.currency)))
        })
    };
    let pick_at = move |x: f32, b: gui::Bounds| {
        let n = gui::untrack(len);
        if n == 0 || b.width <= 0.0 {
            return;
        }
        let share = f64::from(((x - b.x) / b.width).clamp(0.0, 1.0));
        let last = n.saturating_sub(1);
        let at = usize::try_from(whole(share * fnum(last))).unwrap_or(0).min(last);
        scrub.set(Some(at));
    };
    col(4.0)
        .child(
            div()
                .named("price-watch-chart")
                .role(Role::Slider)
                .aria_label(move || Some(data.with(|p| p.labels.history.clone())))
                .aria_value_range(move || {
                    ValueRange::default()
                        .now(shown_at().map(fnum))
                        .min(0.0)
                        .max(fnum(len().saturating_sub(1)))
                        .text(value_text())
                })
                .focusable()
                .interaction(i)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .position(Position::Relative)
                .height(120.0)
                .radius(move || c.get().radius.md)
                .on_pointer_move(move |ev| pick_at(ev.x, ev.bounds))
                .on_click(move |ev| pick_at(ev.x, ev.bounds))
                .on_key_down(move |ev| {
                    let n = gui::untrack(len);
                    let by = if ev.is(NamedKey::ArrowLeft) {
                        -1
                    } else if ev.is(NamedKey::ArrowRight) {
                        1
                    } else if ev.is(NamedKey::PageDown) {
                        -7
                    } else if ev.is(NamedKey::PageUp) {
                        7
                    } else if ev.is(NamedKey::Home) {
                        scrub.set(Some(0));
                        return true;
                    } else if ev.is(NamedKey::End) {
                        scrub.set(n.checked_sub(1));
                        return true;
                    } else {
                        return false;
                    };
                    k.move_scrub(by, n);
                    true
                })
                .child(sketch(move || steps(k)))
                .child(show(
                    move || scrub.get().is_some(),
                    move || {
                        div()
                            .named("price-watch-scrub")
                            .aria_hidden(true)
                            .position(Position::Absolute)
                            .top(0.0)
                            .bottom(0.0)
                            .width(1.0)
                            .left(move || {
                                let n = len().saturating_sub(1).max(1);
                                let at = scrub.get().unwrap_or(0);
                                pct(100.0 * narrow(fnum(at) / fnum(n)))
                            })
                            .background(move || c.get().fg_muted)
                            .animation(crate::motion::fade_in(crate::motion::FAST))
                    },
                )),
        )
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .text_size(11.0)
                .text_color(move || c.get().fg_muted)
                .child(
                    text_bound(move || value_text().unwrap_or_default())
                        .named("price-watch-readout")
                        .tabular_nums(true),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let t = k.target();
                            if p.history.is_empty() {
                                return p.labels.new_item.clone();
                            }
                            match p.hits(t) {
                                (0, _) => p.labels.never.clone(),
                                (n, last) => format!(
                                    "{} {n} {} {}",
                                    p.labels.would_fire,
                                    p.labels.days_last,
                                    last.map(|d| short_day(&d)).unwrap_or_default()
                                ),
                            }
                        })
                    })
                    .named("price-watch-hits")
                    .role(Role::Status)
                    .text_color(move || {
                        let never = data.with(|p| !p.history.is_empty() && p.hits(k.target()).0 == 0);
                        if never {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg_muted
                        }
                    }),
                ),
        )
}

/// The step chart's marks in the box's fractions: the steps, green where at or under the alert, and the alert
/// line dashed.
fn steps(k: Watch) -> Sketch {
    let t = k.c.get();
    let target = k.target();
    k.data.with(|p| {
        let pts: Vec<f64> = p.history.iter().map(|x| x.price).collect();
        let n = pts.len();
        let lo = pts
            .iter()
            .copied()
            .chain([target])
            .filter(|v| v.is_finite())
            .reduce(f64::min)
            .unwrap_or(0.0);
        let hi = pts
            .iter()
            .copied()
            .chain([target])
            .filter(|v| v.is_finite())
            .reduce(f64::max)
            .unwrap_or(1.0);
        let span = (hi - lo).max(1e-9);
        let y = |v: f64| narrow(0.92 - (v - lo) / span * 0.84);
        let x = |i: usize| {
            narrow(if n <= 1 {
                0.0
            } else {
                fnum(i) / fnum(n.saturating_sub(1))
            })
        };
        let mut marks = Vec::new();
        for (i, w) in pts.windows(2).enumerate() {
            if let [a, b] = w {
                let hit = *a <= target;
                let color = if hit { t.status.green.fg } else { t.fg };
                marks.push(Mark::Line {
                    pts: vec![
                        (x(i), y(*a)),
                        (x(i.saturating_add(1)), y(*a)),
                        (x(i.saturating_add(1)), y(*b)),
                    ],
                    color,
                    width: if hit { 2.0 } else { 1.5 },
                    dash: None,
                });
            }
        }
        marks.push(Mark::Line {
            pts: vec![(0.0, y(target)), (1.0, y(target))],
            color: t.status.green.fg,
            width: 1.0,
            dash: Some((4.0, 3.0)),
        });
        Sketch { marks, relative: true }
    })
}

fn controls(k: Watch) -> Div {
    let Watch { c, data, .. } = k;
    let step = move || data.with(PriceWatchProps::step_of);
    row(10.0)
        .flex_wrap(true)
        .child(
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .named("price-watch-lowest")
                .disabled(move || data.with(|p| p.disabled || p.history.is_empty()))
                .on_click(move |_| {
                    if let Some(l) = data.with_untracked(PriceWatchProps::lowest) {
                        k.set_target(l);
                    }
                })
                .child(text_bound(move || data.with(|p| p.labels.lowest.clone())))
                .into_div(),
        )
        .child(
            row(6.0)
                .child(
                    text_bound(move || data.with(|p| p.labels.alert_at.clone()))
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(target_stepper(k, step)),
        )
        .child(div().flex_grow(1.0))
        .child(action(k))
}

/// The alert price as a spin button: Lower and Higher step it to the next round step, the arrow keys too.
fn target_stepper(k: Watch, step: impl Fn() -> f64 + Copy + 'static) -> Div {
    let Watch { c, data, .. } = k;
    let nudge = move |dir: i8| {
        let s = gui::untrack(step);
        let t = gui::untrack(|| k.target());
        let next = if dir < 0 {
            ((t - s) / s).ceil() * s
        } else {
            ((t + s) / s).floor() * s
        };
        k.set_target(next);
    };
    let off = move || data.with(|p| p.disabled);
    let side = move |dir: i8, name: &'static str, label: &'static str, glyph: Icon| {
        button(ButtonVariant::Ghost, ButtonSize::IconSm)
            .named(name)
            .aria_label(Some(label.to_owned()))
            .disabled(move || off() || (dir < 0 && k.target() <= 0.0))
            .on_click(move |_| nudge(dir))
            .child(icon(glyph).size(14.0))
            .into_div()
    };
    row(2.0)
        .named("price-watch-target")
        .role(Role::SpinButton)
        .aria_label(move || Some(data.with(|p| p.labels.alert_at.clone())))
        .aria_value_range(move || {
            ValueRange::default()
                .now(Some(k.target()))
                .min(0.0)
                .max(data.with(|p| p.history.iter().map(|x| x.price).fold(p.now().unwrap_or(0.0), f64::max) * 2.0))
                .text(Some(data.with(|p| format_price(k.target(), &p.currency))))
        })
        .focusable()
        .on_key_down(move |ev| {
            if ev.is(NamedKey::ArrowUp) {
                nudge(1);
                true
            } else if ev.is(NamedKey::ArrowDown) {
                nudge(-1);
                true
            } else {
                false
            }
        })
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .child(side(-1, "price-watch-lower", "Lower", Icon::Minus))
        .child(
            text_bound(move || data.with(|p| format_price(k.target(), &p.currency)))
                .named("price-watch-target-value")
                .min_width(64.0)
                .text_align(TextAlign::Center)
                .tabular_nums(true),
        )
        .child(side(1, "price-watch-higher", "Higher", Icon::Plus))
}

fn action(k: Watch) -> impl IntoElement {
    let Watch { data, .. } = k;
    let busy = move || matches!(k.pending.get(), Pending::Busy(_));
    gui::component::dynamic_view(
        move || (k.at_price() && data.with(|p| p.on_buy.is_some()), k.watching()),
        move |s: &(bool, bool)| {
            let (buy, watching) = *s;
            let which: u8 = if buy {
                2
            } else if watching {
                1
            } else {
                0
            };
            let words = move || {
                data.with(|p| match which {
                    2 if k.bought.get() => p.labels.bought.clone(),
                    2 => format!(
                        "{} {}",
                        p.labels.buy,
                        p.now().map(|n| format_price(n, &p.currency)).unwrap_or_default()
                    ),
                    1 => p.labels.stop.clone(),
                    _ => p.labels.watch.clone(),
                })
            };
            button(
                if which == 1 {
                    ButtonVariant::Outline
                } else {
                    ButtonVariant::Default
                },
                ButtonSize::Sm,
            )
            .named("price-watch-action")
            .disabled(move || busy() || data.with(|p| p.disabled) || (which == 2 && k.bought.get()))
            .on_click(move |_| k.act(which))
            .child(show(busy, || shadcn::spinner().size(13.0)))
            .child(show(move || which == 0, || icon(glyphs::bell_ring()).size(13.0)))
            .child(text_bound(words))
            .into_div()
            .into_element()
        },
    )
}

fn outcome(k: Watch) -> Div {
    let Watch { c, data, .. } = k;
    col(6.0)
        .child(show(
            move || k.at_price(),
            move || {
                row(6.0)
                    .named("price-watch-at-price")
                    .role(Role::Status)
                    .text_color(move || c.get().status.green.fg)
                    .animation(rise())
                    .child(icon(Icon::Check).size(13.0).aria_hidden(true))
                    .child(text_bound(move || {
                        data.with(|p| {
                            let under = k.target() - p.now().unwrap_or_default();
                            format!(
                                "{} {} {}",
                                p.labels.at_price,
                                format_price(under.max(0.0), &p.currency),
                                p.labels.under
                            )
                        })
                    }))
            },
        ))
        .child(show(
            move || k.watching() && !k.at_price(),
            move || {
                done_line(c, "price-watch-watching", move || {
                    data.with(|p| format!("{} {}", p.labels.watching, format_price(k.target(), &p.currency)))
                })
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Failed(_)),
            move || {
                error_line(c, "price-watch-error-line", move || match k.pending.get() {
                    Pending::Failed(m) if !m.is_empty() => m,
                    _ => data.with(|p| p.labels.failed.clone()),
                })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_median_and_step_follow_the_history() {
        let p = PriceWatchProps::new(
            "Halcyon H2",
            vec![
                PricePoint::new("2026-10-01", 249.0),
                PricePoint::new("2026-10-02", 199.0),
                PricePoint::new("2026-10-03", 229.0),
            ],
        );
        assert_eq!(p.now(), Some(229.0));
        assert_eq!(p.lowest(), Some(199.0));
        assert_eq!(p.median(), Some(229.0));
        assert_eq!(p.hits(200.0), (1, Some("2026-10-02".to_owned())));
        assert_eq!(p.hits(150.0).0, 0);
        assert!((p.step_of() - 5.0).abs() < f64::EPSILON);
    }
}
