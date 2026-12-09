//! Slot drop interaction.

use super::run_check::{column, note, phase, pointer_motion, row};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div, text_bound};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Colour treatment of a booking.
pub enum SlotDropTone {
    /// Neutral calendar event.
    #[default]
    Default,
    /// Highlighted event.
    Accent,
    /// Confirmed event.
    Success,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// Event identified independently of its time.
pub struct SlotDropEvent {
    /// Stable event id.
    pub id: String,
    /// Event name.
    pub title: String,
    /// Minutes after the view's first hour.
    pub start: u32,
    /// Event duration in minutes.
    pub duration: u32,
    /// Colour treatment.
    pub tone: SlotDropTone,
}
impl SlotDropEvent {
    /// Create a calendar event.
    pub fn new(id: impl Into<String>, title: impl Into<String>, start: u32, duration: u32) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            start,
            duration,
            tone: SlotDropTone::Default,
        }
    }
}
fn clock_label(start: u32, minute: u32) -> String {
    let total = u64::from(start) * 60 + u64::from(minute);
    let day = total / 1440;
    let hour = (total / 60) % 24;
    let minute = total % 60;
    if day == 0 {
        format!("{hour}:{minute:02}")
    } else {
        format!("{hour}:{minute:02} (+{day}d)")
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SlotDropProps {
    /// events setting.
    pub events: Vec<SlotDropEvent>,
    /// arriving setting.
    pub arriving: Option<String>,
    /// start hour setting.
    pub start_hour: u32,
    /// hours setting.
    pub hours: u32,
    /// hour height setting.
    pub hour_height: f32,
}
impl Default for SlotDropProps {
    fn default() -> Self {
        Self {
            events: Default::default(),
            arriving: Default::default(),
            start_hour: 9,
            hours: 4,
            hour_height: 56.0,
        }
    }
}
impl SlotDropProps {
    setters!(events: Vec<SlotDropEvent>, arriving: Option<String>, start_hour: u32, hours: u32, hour_height: f32);
}

/// Build the slot drop.
pub fn slot_drop<M>(props: impl IntoValue<SlotDropProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let events = Computed::new(move || {
            p.with(|x| {
                let mut seen = HashSet::new();
                let mut events = x
                    .events
                    .iter()
                    .rev()
                    .filter(|e| seen.insert(e.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>();
                events.sort_by(|a, b| (a.start, &a.id).cmp(&(b.start, &b.id)));
                events
            })
        });
        let start_hour = move || p.with(|x| x.start_hour);
        let hours = move || p.with(|x| x.hours.min(24));
        let height = move || p.with(|x| super::swipe_reply::pixels(x.hour_height, 56.0));
        let visible = Computed::new(move || {
            events.with(|list| {
                list.iter()
                    .filter(|e| e.duration != 0 && e.start < hours().saturating_mul(60))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        let minute_y = move |minute| {
            crate::generative_ui::parts::fcount(usize::try_from(minute).unwrap_or_default()) * height() / 60.0
        };
        let moves = Signal::new(HashMap::<String, u32>::new());
        let timer = crate::generative_ui::parts::Timer::scoped();
        let _shift = gui::watch(
            move || events.get(),
            move |next, old| {
                let previous = old.iter().map(|x| (x.id.as_str(), x.start)).collect::<HashMap<_, _>>();
                let moves_now = next
                    .iter()
                    .filter_map(|item| {
                        previous
                            .get(item.id.as_str())
                            .filter(|old| **old != item.start)
                            .map(|old| (item.id.clone(), *old))
                    })
                    .collect::<HashMap<_, _>>();
                moves.set(moves_now);
                timer.stop();
                if moves.with_untracked(|m| !m.is_empty()) {
                    timer.start(Duration::from_millis(420), move || moves.set(HashMap::new()));
                }
            },
        );
        let (shift_at, shift_tick) = phase(
            move || moves.get(),
            Duration::from_millis(420),
            |_, next| !next.is_empty(),
        );
        let (arrival_at, arrival_tick) = phase(
            move || p.with(|x| x.arriving.clone()),
            Duration::from_millis(680),
            |_, next| next.is_some(),
        );
        let arriving = move || p.with(|x| x.arriving.clone());
        column()
            .named("slot-drop")
            .child(
                div()
                    .role(Role::List)
                    .aria_label("Calendar events")
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .height(move || minute_y(hours().saturating_mul(60)))
                    .border(1.0)
                    .radius(move || c.get().radius.md)
                    .border_color(move || c.get().border)
                    .child(each(
                        move || (0..hours()).collect::<Vec<_>>(),
                        |hour| *hour,
                        move |hour| {
                            let index = hour.key();
                            row()
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .top(move || minute_y(index.saturating_mul(60)))
                                .left(0.0)
                                .right(0.0)
                                .height(20.0)
                                .padding_x(6.0)
                                .child(note(move || clock_label(start_hour(), index.saturating_mul(60))).width(50.0))
                                .child(div().height(1.0).flex_grow(1.0).background(move || c.get().border))
                        },
                    ))
                    .child(each(
                        move || visible.get(),
                        |item| item.id.clone(),
                        move |item| {
                            let arrival = move || arriving() == Some(item.key());
                            let tint = move || match item.with_item(|x| x.tone) {
                                SlotDropTone::Default => c.get().inset,
                                SlotDropTone::Accent => c.get().status.blue.bg,
                                SlotDropTone::Success => c.get().status.green.bg,
                            };
                            let time = move || {
                                item.with_item(|e| {
                                    format!(
                                        "{} to {}",
                                        clock_label(start_hour(), e.start),
                                        clock_label(start_hour(), e.start.saturating_add(e.duration))
                                    )
                                })
                            };
                            let arrive = move || {
                                if arrival() && !crate::motion::reduced() {
                                    arrival_at.get().map_or(1.0, |at| {
                                        (arrival_tick.get().saturating_sub(at).as_secs_f32() / 0.68).clamp(0.0, 1.0)
                                    })
                                } else {
                                    1.0
                                }
                            };
                            let shift = move || {
                                shift_at
                                    .get()
                                    .filter(|_| !crate::motion::reduced())
                                    .and_then(|at| {
                                        moves.with(|v| v.get(&item.key()).copied()).map(|old| {
                                            (minute_y(old) - minute_y(item.with_item(|e| e.start)))
                                                * (1.0
                                                    - crate::motion::EASE_OUT.at((shift_tick
                                                        .get()
                                                        .saturating_sub(at)
                                                        .as_secs_f32()
                                                        / 0.42)
                                                        .clamp(0.0, 1.0)))
                                        })
                                    })
                                    .unwrap_or(0.0)
                            };
                            column()
                                .named("slot-drop-event")
                                .role(Role::ListItem)
                                .position(Position::Absolute)
                                .left(60.0)
                                .right(8.0)
                                .top(move || minute_y(item.with_item(|e| e.start)))
                                .height(move || {
                                    minute_y(item.with_item(|e| {
                                        e.duration.min(hours().saturating_mul(60).saturating_sub(e.start))
                                    }))
                                    .max(16.0)
                                })
                                .background(tint)
                                .padding_x(8.0)
                                .gap(0.0)
                                .overflow(Overflow::Hidden)
                                .radius(move || c.get().radius.sm)
                                .border(move || if arrival() { 1.0 } else { 0.0 })
                                .border_color(move || c.get().accent.opacity(1.0 - arrive() * 0.7))
                                .translate_y(move || gui::style::Calc::px(-38.0 * (1.0 - arrive().powi(2)) + shift()))
                                .rotate(move || -7.0 * (1.0 - arrive()))
                                .scale(move || {
                                    if arrive() < 0.8 {
                                        0.92 + 0.1 * arrive()
                                    } else {
                                        1.0 - (1.0 - arrive()) * 0.25
                                    }
                                })
                                .aria_label(move || item.with_item(|e| format!("{} · {}", e.title, time())))
                                .child(
                                    text_bound(move || item.with_item(|e| e.title.clone()))
                                        .text_size(13.0)
                                        .font_weight(600)
                                        .truncate(true),
                                )
                                .child(note(time).text_size(11.0).aria_hidden(true))
                        },
                    )),
            )
            .child(show(
                move || arriving().is_some(),
                move || {
                    note(move || {
                        visible.with(|rs| {
                            arriving()
                                .and_then(|id| rs.iter().find(|e| e.id == id))
                                .map_or_else(String::new, |e| {
                                    format!("Booked {} at {}", e.title, clock_label(start_hour(), e.start))
                                })
                        })
                    })
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite)
                    .animation(move || pointer_motion().then(|| crate::motion::fade_in(0.18)))
                },
            ))
            .into_element()
    })
    .into_element()
}
