//! Sentiment over playback time, with accessible seekable dip annotations.
use crate::observability::parts::{Mark, Sketch, sketch};
use crate::{read, use_chatcn};
use gui::Role;
use gui::component::each;
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

/// One sentiment sample.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SentimentPoint {
    /// Seconds since the call began.
    pub t: f32,
    /// Sentiment from -1 to 1.
    pub value: f32,
}
/// An event that may explain a dip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SentimentEvent {
    /// Seconds since the call began.
    pub t: f32,
    /// What happened at this time.
    pub label: String,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct SentimentTrackProps {
    /// Points.
    pub points: Value<Vec<SentimentPoint>>,
    /// Events.
    pub events: Value<Vec<SentimentEvent>>,
    /// Time.
    pub time: Value<f32>,
    /// On seek.
    pub on_seek: Option<Callback<f32>>,
    /// Dip below.
    pub dip_below: Value<f32>,
    /// Height.
    pub height: Value<f32>,
}

impl Default for SentimentTrackProps {
    fn default() -> Self {
        Self {
            points: Value::Fixed(Vec::new()),
            events: Value::Fixed(Vec::new()),
            time: Value::Fixed(0.0),
            on_seek: None,
            dip_below: Value::Fixed(-0.3),
            height: Value::Fixed(96.0),
        }
    }
}

impl SentimentTrackProps {
    /// Bind points to a value or getter.
    pub fn points<M>(mut self, value: impl IntoValue<Vec<SentimentPoint>, M>) -> Self {
        self.points = value.into_value();
        self
    }

    /// Bind events to a value or getter.
    pub fn events<M>(mut self, value: impl IntoValue<Vec<SentimentEvent>, M>) -> Self {
        self.events = value.into_value();
        self
    }

    /// Bind time to a value or getter.
    pub fn time<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.time = value.into_value();
        self
    }

    /// Register the seek handler.
    pub fn on_seek(mut self, f: impl Fn(f32) + 'static) -> Self {
        self.on_seek = Some(Callback::from(f));
        self
    }

    /// Bind dip below to a value or getter.
    pub fn dip_below<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.dip_below = value.into_value();
        self
    }

    /// Bind height to a value or getter.
    pub fn height<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.height = value.into_value();
        self
    }
}

fn points(p: &SentimentTrackProps) -> Vec<SentimentPoint> {
    let mut data = read(&p.points);
    data.retain(|v| v.t.is_finite() && v.t >= 0.0 && v.value.is_finite());
    data.sort_by(|a, b| a.t.total_cmp(&b.t));
    data
}

fn events(p: &SentimentTrackProps) -> Vec<SentimentEvent> {
    let data = points(p);
    read(&p.events)
        .into_iter()
        .filter(|ev| {
            data.windows(2).any(|pair| {
                let [a, b] = pair else {
                    return false;
                };
                if !(a.t..=b.t).contains(&ev.t) || b.t <= a.t {
                    return false;
                }
                a.value + (b.value - a.value) * (ev.t - a.t) / (b.t - a.t) < read(&p.dip_below)
            })
        })
        .collect()
}

/// Draw the series, highlighting only portions below the configured threshold.
pub fn sentiment_track(p: SentimentTrackProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let (height, dips, click) = (p.height.clone(), p.clone(), p.on_seek.clone());
        div()
            .named("sentiment-track")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(
                div()
                    .position(Position::Relative)
                    .width(360.0)
                    .height(move || read(&height).max(16.0))
                    .role(Role::Image)
                    .aria_label(Some("Caller sentiment over time".into()))
                    .child(sketch(move || {
                        let data = points(&p);
                        let end = data.last().map_or(1.0, |v| v.t.max(0.001));
                        let colors = c.get();
                        let line = |a, b, color, width| Mark::Line {
                            pts: vec![a, b],
                            color,
                            width,
                            dash: None,
                        };
                        let mut marks = vec![line((0.0, 0.5), (1.0, 0.5), colors.border, 1.0)];
                        let cut = read(&p.dip_below);
                        let xy = |v: SentimentPoint| (v.t / end, 0.5 - v.value.clamp(-1.0, 1.0) * 0.44);
                        for pair in data.windows(2) {
                            let [a, b] = pair else {
                                continue;
                            };
                            let ink = |v: f32| if v < cut { colors.status.red.fg } else { colors.fg_muted };
                            if (a.value < cut) != (b.value < cut) {
                                let cross = SentimentPoint {
                                    t: a.t + (b.t - a.t) * (cut - a.value) / (b.value - a.value),
                                    value: cut,
                                };
                                marks.push(line(xy(*a), xy(cross), ink(a.value), 1.5));
                                marks.push(line(xy(cross), xy(*b), ink(b.value), 1.5));
                            } else {
                                marks.push(line(xy(*a), xy(*b), ink(a.value), 1.5));
                            }
                        }
                        let cursor = read(&p.time);
                        if cursor.is_finite() {
                            let x = (cursor / end).clamp(0.0, 1.0);
                            marks.push(line((x, 0.0), (x, 1.0), colors.accent, 1.0));
                        }
                        Sketch { marks, relative: true }
                    })),
            )
            .child(
                div()
                    .role(Role::Table)
                    .aria_label(Some("Sentiment dips".into()))
                    .child(each(
                        // The time as its bits: a row's item is compared whole, and a float is not `Eq`.
                        move || {
                            events(&dips)
                                .into_iter()
                                .enumerate()
                                .map(|(i, ev)| (i, ev.t.to_bits(), ev.label))
                                .collect()
                        },
                        |r| r.0,
                        move |row| {
                            let label = move || {
                                let (_, t, name) = row.item();
                                format!("{:.1}s · {}", f32::from_bits(t), name)
                            };
                            div().role(Role::Row).child(
                                div().role(Role::Cell).text_color(move || c.get().fg_muted).child(
                                    if let Some(f) = click.clone() {
                                        button(ButtonVariant::Ghost, ButtonSize::Xs)
                                            .named("sentiment-track-seek")
                                            .child(text_bound(label))
                                            .on_click(move |_| {
                                                f.call(f32::from_bits(row.item_untracked().1));
                                            })
                                            .into_element()
                                    } else {
                                        text_bound(label).into_element()
                                    },
                                ),
                            )
                        },
                    )),
            )
    })
    .into_element()
}
