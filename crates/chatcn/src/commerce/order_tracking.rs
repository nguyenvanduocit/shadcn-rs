//! Order tracking: where a parcel is. The answer first and large (Arriving Thursday, Delivered today at 11:08, or
//! Needs attention in amber), a rail of four stops that fills past Shipped by the progress along the road with a
//! small truck at the front, the carrier row with the tracking number, copy, map and carrier links, and the scan
//! history folded under it, newest first.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    AriaCurrent, Callback, Computed, Div, Element, Icon, ImageSource, Role, Signal, div, icon, image, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Latest, Pic, col, failed, fold_toggle, loading, rise, row, sr_text, windowed};
use crate::hooks::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where the parcel is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TrackingStatus {
    /// Ordered, not shipped.
    #[default]
    Ordered,
    /// Handed to the carrier.
    Shipped,
    /// On the road: `progress` says how far.
    InTransit,
    /// With the driver today.
    OutForDelivery,
    /// Delivered.
    Delivered,
    /// Something went wrong: the rail stops at the exception's step.
    Exception,
}

/// The parcel's contents.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackingItem {
    /// What it is.
    pub title: String,
    /// Its photo.
    pub image: Option<ImageSource>,
    /// A detail: "and 1 more item".
    pub detail: Option<String>,
}

impl TrackingItem {
    /// An item called `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            image: None,
            detail: None,
        }
    }

    setters!(image: Option<ImageSource>, detail: Option<String>);
}

/// One scan in the history.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TrackingEvent {
    /// Its id.
    pub id: String,
    /// When, as written: "Tue 4 Nov, 06:12".
    pub time: String,
    /// What happened.
    pub label: String,
    /// Where.
    pub place: Option<String>,
}

impl TrackingEvent {
    /// Scan `id` at `time`: `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, time: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            time: time.into(),
            label: label.into(),
            place: None,
        }
    }

    setters!(place: Option<String>);
}

/// Every string the card writes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OrderTrackingLabels {
    /// "Arriving".
    pub arriving: String,
    /// "today".
    pub today: String,
    /// "Delivered".
    pub delivered: String,
    /// "Needs attention".
    pub needs_attention: String,
    /// The four stops: "Ordered", "Shipped", "Out for delivery", "Delivered".
    pub stops: [String; 4],
    /// "Copy tracking number".
    pub copy: String,
    /// "Copied".
    pub copied: String,
    /// "Map".
    pub map: String,
    /// "Carrier page".
    pub carrier_page: String,
    /// "updates" (5 updates).
    pub updates: String,
    /// "Hide updates".
    pub hide_updates: String,
    /// "Latest".
    pub latest: String,
    /// "Shipment progress".
    pub progress: String,
    /// "Couldn't load tracking".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
}

impl Default for OrderTrackingLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            arriving: s("Arriving"),
            today: s("today"),
            delivered: s("Delivered"),
            needs_attention: s("Needs attention"),
            stops: [s("Ordered"), s("Shipped"), s("Out for delivery"), s("Delivered")],
            copy: s("Copy tracking number"),
            copied: s("Copied"),
            map: s("Map"),
            carrier_page: s("Carrier page"),
            updates: s("updates"),
            hide_updates: s("Hide updates"),
            latest: s("Latest"),
            progress: s("Shipment progress"),
            error_heading: s("Couldn't load tracking"),
            try_again: s("Try again"),
        }
    }
}

/// A parcel's tracking.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct OrderTrackingProps {
    /// Where it is.
    pub status: TrackingStatus,
    /// The day it arrives, formatted by you: "Thursday".
    pub eta_day: Option<String>,
    /// More about it: "6 Nov, 10:00 to 14:00".
    pub eta_detail: Option<String>,
    /// When it was delivered: "today at 11:08".
    pub delivered_at: Option<String>,
    /// 0 to 1 along the road, for `InTransit`.
    pub progress: f64,
    /// The problem, for `Exception`.
    pub exception: Option<String>,
    /// Where it stopped, for `Exception`: 1 (after Shipped) or 2 (out for delivery).
    pub exception_step: u8,
    /// The carrier.
    pub carrier: Option<String>,
    /// The tracking number; it copies.
    pub tracking_number: Option<String>,
    /// The carrier's page.
    pub carrier_href: Option<String>,
    /// A map of where it is.
    pub map_href: Option<String>,
    /// What is in it.
    pub item: Option<TrackingItem>,
    /// The scans, oldest first; shown newest first.
    pub events: Vec<TrackingEvent>,
    /// The history open to start with.
    pub default_events_open: bool,
    /// Opens a link.
    pub on_open_url: Option<Callback<String>>,
    /// A skeleton.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Every string.
    pub labels: OrderTrackingLabels,
}

impl Default for OrderTrackingProps {
    fn default() -> Self {
        Self {
            status: TrackingStatus::Ordered,
            eta_day: None,
            eta_detail: None,
            delivered_at: None,
            progress: 0.0,
            exception: None,
            exception_step: 1,
            carrier: None,
            tracking_number: None,
            carrier_href: None,
            map_href: None,
            item: None,
            events: Vec::new(),
            default_events_open: false,
            on_open_url: None,
            loading: false,
            error: None,
            on_retry: None,
            labels: OrderTrackingLabels::default(),
        }
    }
}

impl OrderTrackingProps {
    /// A parcel at `status`.
    #[must_use]
    pub fn new(status: TrackingStatus) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }

    setters!(
        status: TrackingStatus,
        eta_day: Option<String>,
        eta_detail: Option<String>,
        delivered_at: Option<String>,
        progress: f64,
        exception: Option<String>,
        exception_step: u8,
        carrier: Option<String>,
        tracking_number: Option<String>,
        carrier_href: Option<String>,
        map_href: Option<String>,
        item: Option<TrackingItem>,
        events: Vec<TrackingEvent>,
        default_events_open: bool,
        loading: bool,
        error: Option<String>,
        labels: OrderTrackingLabels,
    );

    /// Links open through `f`.
    #[must_use]
    pub fn on_open_url(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_url = Some(Callback::new(f));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The answer, first and large.
    #[must_use]
    pub fn headline(&self) -> String {
        let l = &self.labels;
        match self.status {
            TrackingStatus::Delivered => match &self.delivered_at {
                Some(at) => format!("{} {at}", l.delivered),
                None => l.delivered.clone(),
            },
            TrackingStatus::Exception => l.needs_attention.clone(),
            TrackingStatus::OutForDelivery => format!("{} {}", l.arriving, l.today),
            _ => match &self.eta_day {
                Some(d) => format!("{} {d}", l.arriving),
                None => l.stops.first().cloned().unwrap_or_default(),
            },
        }
    }

    /// The stop the parcel is at (0 to 3).
    #[must_use]
    pub fn current_stop(&self) -> usize {
        match self.status {
            TrackingStatus::Ordered => 0,
            TrackingStatus::Shipped | TrackingStatus::InTransit => 1,
            TrackingStatus::OutForDelivery => 2,
            TrackingStatus::Delivered => 3,
            TrackingStatus::Exception => usize::from(self.exception_step.clamp(1, 2)),
        }
    }

    /// How far the rail fills, 0 to 1: a stop is a third; in transit adds the progress between Shipped and Out
    /// for delivery.
    #[must_use]
    pub fn fill(&self) -> f64 {
        let base = f64::from(u8::try_from(self.current_stop()).unwrap_or(0)) / 3.0;
        if self.status == TrackingStatus::InTransit {
            base + self.progress.clamp(0.0, 1.0) / 3.0
        } else {
            base
        }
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
struct Tracking {
    c: ChatcnHandle,
    data: Computed<OrderTrackingProps>,
    latest: Latest<OrderTrackingProps>,
    open: Signal<bool>,
}

impl Tracking {
    fn open_url(self, f: fn(&OrderTrackingProps) -> Option<String>) {
        if let (Some(url), Some(cb)) = (self.latest.now(f), self.latest.now(|p| p.on_open_url.clone())) {
            let _ = cb.call(url);
        }
    }
}

/// An order tracking card showing `props` (a value, or a closure).
pub fn order_tracking<M>(props: impl IntoValue<OrderTrackingProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Tracking {
            c,
            data,
            latest,
            open: Signal::new(gui::untrack(|| data.with(|p| p.default_events_open))),
        };
        div()
            .named("order-tracking")
            .role(Role::Article)
            .aria_label(move || {
                data.with(|p| {
                    Some(match &p.item {
                        Some(i) => format!("{}, {}", p.headline(), i.title),
                        None => p.headline(),
                    })
                })
            })
            .width(pct(100.0))
            .max_width(450.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(dynamic_view(
                move || data.with(OrderTrackingProps::state),
                move |s: &u8| match s {
                    2 => failed(
                        c,
                        "order-tracking-error",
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
                        "order-tracking-loading",
                        &[(Some(180.0), 20.0), (Some(120.0), 12.0), (None, 30.0), (None, 14.0)],
                    )
                    .into_element(),
                    _ => col(0.0).child(head(k)).child(rail(k)).child(carrier(k)).into_element(),
                },
            ))
    })
    .into_element()
}

fn head(k: Tracking) -> Div {
    let Tracking { c, data, .. } = k;
    let exception = move || data.with(|p| p.status == TrackingStatus::Exception);
    row(12.0)
        .align_items(Align::Start)
        .justify_content(Justify::Between)
        .padding(16.0)
        .padding_bottom(8.0)
        .child(
            col(4.0)
                .child(
                    row(6.0)
                        .text_color(move || {
                            if exception() {
                                c.get().status.amber.fg
                            } else {
                                c.get().fg
                            }
                        })
                        .child(show(exception, || {
                            icon(Icon::TriangleAlert).size(16.0).aria_hidden(true)
                        }))
                        .child(
                            text_bound(move || data.with(OrderTrackingProps::headline))
                                .named("order-tracking-headline")
                                .role(Role::Heading)
                                .aria_level(3)
                                .text_size(19.0)
                                .font_weight(500),
                        ),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| match p.status {
                            TrackingStatus::Exception => p.exception.clone().unwrap_or_default(),
                            TrackingStatus::Delivered => String::new(),
                            _ => p.eta_detail.clone().unwrap_or_default(),
                        })
                    })
                    .named("order-tracking-detail")
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(show(
            move || data.with(|p| p.item.as_ref().is_some_and(|i| i.image.is_some())),
            move || {
                div()
                    .aria_hidden(true)
                    .size(48.0)
                    .flex_shrink(0.0)
                    .radius(move || c.get().radius.md)
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().fill)
                    .child(dynamic_view(
                        move || Pic(data.with(|p| p.item.as_ref().and_then(|i| i.image.clone()))),
                        |pic: &Pic| match &pic.0 {
                            Some(src) => image(src.clone()).size(48.0).into_element(),
                            None => div().into_element(),
                        },
                    ))
            },
        ))
}

/// The rail: an ordered list of four stops over a track that fills to where the parcel is.
fn rail(k: Tracking) -> Div {
    let Tracking { c, data, .. } = k;
    let fill = move || data.with(OrderTrackingProps::fill);
    let exception = move || data.with(|p| p.status == TrackingStatus::Exception);
    let track_fill = div()
        .named("order-tracking-fill")
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .height(2.0)
        .radius(999.0)
        .background(move || {
            if exception() {
                c.get().status.amber.fg
            } else {
                c.get().fg
            }
        })
        .width(move || pct(100.0 * super::parts::narrow(fill())));
    let track_fill = if motion::reduced() {
        track_fill
    } else {
        track_fill
            .transition(Properties::WIDTH)
            .duration_ms(300.0)
            .ease(motion::EASE_OUT)
    };
    let stop = move |i: usize| {
        let current = move || data.with(OrderTrackingProps::current_stop) == i;
        let passed = move || {
            data.with(OrderTrackingProps::current_stop) > i || data.with(|p| p.status == TrackingStatus::Delivered)
        };
        let warn = move || current() && exception();
        col(6.0)
            .named("order-tracking-stop")
            .role(Role::ListItem)
            .aria_current(move || current().then_some(AriaCurrent::Step))
            .align_items(Align::Center)
            .flex_grow(1.0)
            .flex_basis(0.0)
            .child(
                div()
                    .aria_hidden(true)
                    .size(16.0)
                    .radius(999.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .border(1.5)
                    .border_color(move || {
                        if warn() {
                            c.get().status.amber.fg
                        } else if passed() || current() {
                            c.get().fg
                        } else {
                            c.get().border_strong
                        }
                    })
                    .background(move || {
                        if warn() {
                            c.get().status.amber.fg
                        } else if passed() {
                            c.get().fg
                        } else {
                            c.get().card
                        }
                    })
                    .text_color(move || c.get().card)
                    .child(dynamic_view(
                        move || (passed(), warn()),
                        |s: &(bool, bool)| match s {
                            (_, true) => icon(Icon::TriangleAlert).size(9.0).into_element(),
                            (true, _) => icon(Icon::Check).size(9.0).into_element(),
                            _ => div().into_element(),
                        },
                    )),
            )
            .child(
                text_bound(move || data.with(|p| p.labels.stops.get(i).cloned().unwrap_or_default()))
                    .text_size(11.0)
                    .font_weight(move || if current() { 600 } else { 400 })
                    .text_color(move || if current() { c.get().fg } else { c.get().fg_muted }),
            )
            .child(show(warn, move || {
                sr_text(move || data.with(|p| p.labels.needs_attention.clone()))
            }))
    };
    let inner = div()
        .named("order-tracking-rail")
        .position(Position::Relative)
        .child(
            // The track runs between the first and the last stop's centres (each stop is a quarter wide).
            div()
                .aria_hidden(true)
                .position(Position::Absolute)
                .top(7.0)
                .left(pct(12.5))
                .right(pct(12.5))
                .height(2.0)
                .radius(999.0)
                .background(move || c.get().fill_active)
                .child(track_fill)
                .child(show(
                    move || data.with(|p| p.status == TrackingStatus::InTransit),
                    move || {
                        div()
                            .named("order-tracking-truck")
                            .position(Position::Absolute)
                            .top(-9.0)
                            .left(move || pct(100.0 * super::parts::narrow(fill())))
                            .translate_x(Calc::px(-10.0))
                            .size(20.0)
                            .radius(999.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .border(1.0)
                            .border_color(move || c.get().fg)
                            .background(move || c.get().card)
                            .child(icon(Icon::Truck).size(11.0))
                    },
                )),
        )
        .child(
            row(0.0)
                .role(Role::List)
                .aria_label(move || Some(data.with(|p| p.labels.progress.clone())))
                .align_items(Align::Start)
                .children((0..4).map(stop)),
        );
    div().padding_x(16.0).padding_y(8.0).child(inner)
}

use gui::style::Calc;

/// The carrier row: the carrier, the tracking number with copy, Map and Carrier page, and the history fold.
fn carrier(k: Tracking) -> Div {
    let Tracking { c, data, open, .. } = k;
    let copier = use_copy();
    let count = move || data.with(|p| p.events.len());
    col(8.0)
        .named("order-tracking-carrier")
        .padding_x(16.0)
        .padding_y(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            row(6.0)
                .flex_wrap(true)
                .text_size(12.0)
                .child(text_bound(move || data.with(|p| p.carrier.clone().unwrap_or_default())).font_weight(500))
                .child(show(
                    move || data.with(|p| p.tracking_number.is_some()),
                    move || {
                        row(4.0)
                            .child(
                                text_bound(move || data.with(|p| p.tracking_number.clone().unwrap_or_default()))
                                    .named("order-tracking-number")
                                    .font_family(move || c.mono())
                                    .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::IconXs)
                                    .named("order-tracking-copy")
                                    .aria_label(move || {
                                        Some(data.with(|p| {
                                            if copier.copied() {
                                                p.labels.copied.clone()
                                            } else {
                                                p.labels.copy.clone()
                                            }
                                        }))
                                    })
                                    .on_click(move |_| {
                                        if let Some(n) = data.with_untracked(|p| p.tracking_number.clone()) {
                                            copier.copy(n);
                                        }
                                    })
                                    .child(dynamic_view(
                                        move || copier.copied(),
                                        |done: &bool| {
                                            icon(if *done { Icon::Check } else { Icon::Copy })
                                                .size(12.0)
                                                .animation(motion::swap_in(0.8))
                                                .into_element()
                                        },
                                    ))
                                    .into_div(),
                            )
                    },
                )),
        )
        .child(
            row(4.0)
                .flex_wrap(true)
                .child(show(
                    move || data.with(|p| p.map_href.is_some()),
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Xs)
                            .named("order-tracking-map")
                            .on_click(move |_| k.open_url(|p| p.map_href.clone()))
                            .child(icon(crate::generative_ui::glyphs::map_pin()).size(12.0))
                            .child(text_bound(move || data.with(|p| p.labels.map.clone())))
                            .into_div()
                    },
                ))
                .child(show(
                    move || data.with(|p| p.carrier_href.is_some()),
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Xs)
                            .named("order-tracking-carrier-link")
                            .on_click(move |_| k.open_url(|p| p.carrier_href.clone()))
                            .child(text_bound(move || data.with(|p| p.labels.carrier_page.clone())))
                            .child(icon(Icon::ExternalLink).size(12.0))
                            .into_div()
                    },
                ))
                .child(show(
                    move || count() > 0,
                    move || {
                        div().padding_x(6.0).child(fold_toggle(
                            c,
                            "order-tracking-history-toggle",
                            move || {
                                if open.get() {
                                    data.with(|p| p.labels.hide_updates.clone())
                                } else {
                                    data.with(|p| format!("{} {}", count(), p.labels.updates))
                                }
                            },
                            move || open.get(),
                            move || open.update(|o| *o = !*o),
                        ))
                    },
                )),
        )
        .child(show(move || open.get() && count() > 0, move || history(k)))
}

/// The scans, newest first, windowed; the newest is read with Latest.
fn history(k: Tracking) -> Div {
    let Tracking { c, data, .. } = k;
    let newest_first = Computed::new(move || data.with(|p| p.events.iter().rev().cloned().collect::<Vec<_>>()));
    let newest = move || data.with(|p| p.events.last().map(|e| e.id.clone()));
    col(0.0)
        .named("order-tracking-history")
        .animation(rise())
        .child(windowed(
            40.0,
            240.0,
            newest_first,
            |e: &TrackingEvent| e.id.clone(),
            move |ev| {
                let is_newest = move || newest() == Some(ev.with(|e| e.id.clone()));
                row(10.0)
                    .named("order-tracking-event")
                    .align_items(Align::Start)
                    .padding_y(5.0)
                    .aria_label(move || {
                        ev.with(|e| {
                            let place = e.place.as_ref().map(|p| format!(", {p}")).unwrap_or_default();
                            let lead = if is_newest() {
                                data.with(|p| format!("{}: ", p.labels.latest))
                            } else {
                                String::new()
                            };
                            Some(format!("{lead}{}, {}{place}", e.time, e.label))
                        })
                    })
                    .child(
                        div()
                            .aria_hidden(true)
                            .margin_top(Length::Px(5.0))
                            .size(6.0)
                            .flex_shrink(0.0)
                            .radius(999.0)
                            .background(move || if is_newest() { c.get().fg } else { c.get().border_strong }),
                    )
                    .child(
                        col(1.0)
                            .aria_hidden(true)
                            .child(text_bound(move || ev.with(|e| e.label.clone())).text_size(12.0))
                            .child(
                                text_bound(move || {
                                    ev.with(|e| match &e.place {
                                        Some(p) => format!("{} \u{b7} {p}", e.time),
                                        None => e.time.clone(),
                                    })
                                })
                                .text_size(11.0)
                                .text_color(move || c.get().fg_subtle),
                            ),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rail_fills_by_stop_and_progress() {
        let p = OrderTrackingProps::new(TrackingStatus::InTransit)
            .progress(0.6)
            .eta_day(Some("Thursday".to_owned()));
        assert_eq!(p.headline(), "Arriving Thursday");
        assert!((p.fill() - (1.0 / 3.0 + 0.2)).abs() < 1e-9);
        assert_eq!(p.current_stop(), 1);
        let x = OrderTrackingProps::new(TrackingStatus::Exception).exception_step(2);
        assert_eq!(x.headline(), "Needs attention");
        assert_eq!(x.current_stop(), 2);
        let d = OrderTrackingProps::new(TrackingStatus::Delivered).delivered_at(Some("today at 11:08".to_owned()));
        assert_eq!(d.headline(), "Delivered today at 11:08");
        assert!((d.fill() - 1.0).abs() < 1e-9);
    }
}
