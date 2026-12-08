//! Availability picker for an app response.

use super::widget_skeletons::{action, card, column, heading, line, move_index, row, toggle};
use crate::agents::parts::Latest;
use crate::observability::parts::{civil_date, civil_days};
use gui::Role;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AvailabilityPickerBooking {
    /// start value.
    pub start: i64,
    /// end value.
    pub end: i64,
}
impl AvailabilityPickerBooking {
    setters!(start: i64, end: i64);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AvailabilityPickerProps {
    /// title setting.
    pub title: String,
    /// meta setting.
    pub meta: Vec<String>,
    /// duration setting.
    pub duration: u32,
    /// slots setting.
    pub slots: Vec<i64>,
    /// days setting.
    pub days: Vec<String>,
    /// time zone setting.
    pub time_zone: crate::composer::ScheduleZone,
    /// other time zone setting.
    pub other_time_zone: Option<crate::composer::ScheduleZone>,
    /// other name setting.
    pub other_name: Option<String>,
    /// value setting.
    pub value: Option<Option<i64>>,
    /// default value setting.
    pub default_value: Option<i64>,
    /// on value change setting.
    pub on_value_change: Option<Callback<Option<i64>, ()>>,
    /// status setting.
    pub status: AvailabilityPickerStatus,
    /// on book setting.
    pub on_book: Option<Callback<AvailabilityPickerBooking, ()>>,
    /// book error setting.
    pub book_error: Option<String>,
    /// booked note setting.
    pub booked_note: Option<String>,
    /// on change time setting.
    pub on_change_time: Option<Callback<(), ()>>,
    /// on previous setting.
    pub on_previous: Option<Callback<(), ()>>,
    /// on next setting.
    pub on_next: Option<Callback<(), ()>>,
    /// range label setting.
    pub range_label: Option<String>,
    /// visible slots setting.
    pub visible_slots: usize,
    /// working hours setting.
    pub working_hours: (u8, u8),
    /// locale setting.
    pub locale: String,
    /// hour12 setting.
    pub hour12: bool,
    /// on retry setting.
    pub on_retry: Option<Callback<(), ()>>,
    /// on expand setting.
    pub on_expand: Option<Callback<(), ()>>,
    /// disabled setting.
    pub disabled: bool,
    /// book label setting.
    pub book_label: String,
}
impl Default for AvailabilityPickerProps {
    fn default() -> Self {
        Self {
            title: "Availability".to_owned(),
            meta: Default::default(),
            duration: 30,
            slots: Default::default(),
            days: Default::default(),
            time_zone: Default::default(),
            other_time_zone: Default::default(),
            other_name: Default::default(),
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: None,
            status: Default::default(),
            on_book: None,
            book_error: Default::default(),
            booked_note: Default::default(),
            on_change_time: None,
            on_previous: None,
            on_next: None,
            range_label: Default::default(),
            visible_slots: 9,
            working_hours: (8, 20),
            locale: "en-GB".to_owned(),
            hour12: Default::default(),
            on_retry: None,
            on_expand: None,
            disabled: Default::default(),
            book_label: "Book".to_owned(),
        }
    }
}
impl AvailabilityPickerProps {
    setters!(title: String, meta: Vec<String>, duration: u32, slots: Vec<i64>, days: Vec<String>, time_zone: crate::composer::ScheduleZone, other_time_zone: Option<crate::composer::ScheduleZone>, other_name: Option<String>, value: Option<Option<i64>>, default_value: Option<i64>, status: AvailabilityPickerStatus, book_error: Option<String>, booked_note: Option<String>, range_label: Option<String>, visible_slots: usize, working_hours: (u8, u8), locale: String, hour12: bool, disabled: bool, book_label: String);
    /// Install the on value change handler.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(Option<i64>) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }
    /// Install the on book handler.
    #[must_use]
    pub fn on_book(mut self, f: impl Fn(AvailabilityPickerBooking) + 'static) -> Self {
        self.on_book = Some(Callback::new(f));
        self
    }
    /// Install the on change time handler.
    #[must_use]
    pub fn on_change_time(mut self, f: impl Fn() + 'static) -> Self {
        self.on_change_time = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on previous handler.
    #[must_use]
    pub fn on_previous(mut self, f: impl Fn() + 'static) -> Self {
        self.on_previous = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on next handler.
    #[must_use]
    pub fn on_next(mut self, f: impl Fn() + 'static) -> Self {
        self.on_next = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on expand handler.
    #[must_use]
    pub fn on_expand(mut self, f: impl Fn() + 'static) -> Self {
        self.on_expand = Some(Callback::new(move |()| f()));
        self
    }
}

/// Booking state supplied by the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvailabilityPickerStatus {
    /// Can select a time.
    #[default]
    Ready,
    /// Fetching open slots.
    Loading,
    /// The schedule could not be fetched.
    Error,
    /// Booking is in progress.
    Booking,
    /// Booking completed.
    Booked,
}

pub(super) fn time_label(local: i64, hour12: bool) -> String {
    let minute = local.rem_euclid(86400) / 60;
    let hour = minute / 60;
    if hour12 {
        let display = (hour.saturating_add(11) % 12).saturating_add(1);
        let suffix = if hour < 12 { "AM" } else { "PM" };
        format!("{display}:{:02} {suffix}", minute % 60)
    } else {
        format!("{hour:02}:{:02}", minute % 60)
    }
}

/// Build the availability picker.
pub fn availability_picker<M>(props: impl IntoValue<AvailabilityPickerProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let value = Signal::new(gui::untrack(|| p.with(|p| p.default_value)));
        let day = Signal::new(None::<i64>);
        let other = Signal::new(false);
        let more = Signal::new(false);
        let sent = crate::evals::scores_parts::OnePress::new(move || {
            p.with(|p| (p.status, p.book_error.clone(), p.slots.clone(), p.value))
        });
        let selected = move || p.with(|p| p.value.unwrap_or_else(|| value.get()).filter(|t| p.slots.contains(t)));
        let zone = move || {
            p.with(|p| {
                if other.get() {
                    p.other_time_zone.as_ref().unwrap_or(&p.time_zone).clone()
                } else {
                    p.time_zone.clone()
                }
            })
        };
        let slots = Computed::new(move || {
            p.with(|p| {
                let mut slots = p.slots.clone();
                slots.sort_unstable();
                slots.dedup();
                slots
            })
        });
        let days = Computed::new(move || {
            let z = zone();
            let mut days = p.with(|p| p.days.iter().filter_map(|d| civil_days(d)).collect::<Vec<_>>());
            days.extend(slots.with(|s| {
                s.iter()
                    .map(|t| z.local_seconds(*t).div_euclid(86400))
                    .collect::<Vec<_>>()
            }));
            days.sort_unstable();
            days.dedup();
            days
        });
        let _follow = gui::watch(selected, move |selected, _| {
            if let Some(start) = selected {
                day.set(Some(zone().local_seconds(*start).div_euclid(86400)));
            }
        });
        let day_selected = move || {
            day.get()
                .filter(|d| days.with(|x| x.contains(d)))
                .or_else(|| selected().map(|t| zone().local_seconds(t).div_euclid(86400)))
                .or_else(|| days.with(|x| x.first().copied()))
        };
        let times = move || {
            slots.with(|s| {
                let z = zone();
                s.iter()
                    .copied()
                    .filter(|t| Some(z.local_seconds(*t).div_euclid(86400)) == day_selected())
                    .collect::<Vec<_>>()
            })
        };
        let enabled = move || p.with(|p| !p.disabled && p.status == AvailabilityPickerStatus::Ready);
        let select = move |next: Option<i64>| {
            if !enabled() {
                return;
            }
            if source.now(|p| p.value.is_none()) {
                value.set(next);
            }
            if let Some(f) = source.now(|p| p.on_value_change.clone()) {
                let _ = f.call(next);
            }
        };
        let select_day = move |d| {
            if enabled() {
                day.set(Some(d));
                more.set(false);
                if selected().is_some_and(|t| zone().local_seconds(t).div_euclid(86400) != d) {
                    select(None);
                }
            }
        };
        let book = move || {
            if !enabled() {
                return;
            }
            let Some(start) = selected() else {
                return;
            };
            let duration = p.with(|p| i64::from(p.duration).saturating_mul(60));
            let Some(end) = start.checked_add(duration).filter(|end| *end > start) else {
                return;
            };
            if let Some(f) = source.now(|p| p.on_book.clone())
                && sent.take()
            {
                let _ = f.call(AvailabilityPickerBooking { start, end });
            }
        };
        let key_delta = |event: &gui::KeyEvent| match event.key {
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => Some(true),
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => Some(false),
            _ => None,
        };
        card("availability-picker")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(line(move || p.with(|p| p.meta.join(" · "))))
            .child(line(move || p.with(|p| format!("{} minutes", p.duration))))
            .child(
                row()
                    .child(show(
                        move || p.with(|p| p.on_previous.is_some()),
                        move || {
                            action(
                                "availability-picker-previous",
                                || "Previous week".into(),
                                move || {
                                    if let Some(f) = source.now(|p| p.on_previous.clone()) {
                                        let _ = f.call(());
                                    }
                                },
                            )
                        },
                    ))
                    .child(line(move || p.with(|p| p.range_label.clone().unwrap_or_default())))
                    .child(show(
                        move || p.with(|p| p.on_next.is_some()),
                        move || {
                            action(
                                "availability-picker-next",
                                || "Next week".into(),
                                move || {
                                    if let Some(f) = source.now(|p| p.on_next.clone()) {
                                        let _ = f.call(());
                                    }
                                },
                            )
                        },
                    ))
                    .child(show(
                        move || p.with(|p| p.on_expand.is_some()),
                        move || {
                            action(
                                "availability-picker-expand",
                                || "Expand".into(),
                                move || {
                                    if let Some(f) = source.now(|p| p.on_expand.clone()) {
                                        let _ = f.call(());
                                    }
                                },
                            )
                        },
                    )),
            )
            .child(
                show(
                    move || p.with(|p| p.status == AvailabilityPickerStatus::Ready),
                    move || {
                        column()
                            .child(show(
                                move || p.with(|p| p.other_time_zone.is_some()),
                                move || {
                                    toggle(
                                        "availability-picker-zone",
                                        move || zone().name,
                                        move || other.get(),
                                        move || {
                                            other.set(!other.get_untracked());
                                            day.set(None);
                                        },
                                    )
                                },
                            ))
                            .child(
                                row()
                                    .role(Role::RadioGroup)
                                    .aria_label("Days")
                                    .on_key_down(move |e| {
                                        let Some(prev) = key_delta(e) else {
                                            return false;
                                        };
                                        let z = zone();
                                        let available = days.with(|days| {
                                            days.iter()
                                                .copied()
                                                .filter(|d| {
                                                    slots.with(|s| {
                                                        s.iter().any(|t| z.local_seconds(*t).div_euclid(86400) == *d)
                                                    })
                                                })
                                                .collect::<Vec<_>>()
                                        });
                                        let i = day_selected()
                                            .and_then(|d| available.iter().position(|a| *a == d))
                                            .map_or(0, |i| move_index(i, available.len(), prev));
                                        if let Some(d) = available.get(i) {
                                            select_day(*d);
                                        }
                                        true
                                    })
                                    .child(each(
                                        move || days.get(),
                                        |d| *d,
                                        move |item| {
                                            let d = item.key();
                                            let count = move || {
                                                slots.with(|s| {
                                                    s.iter()
                                                        .filter(|t| zone().local_seconds(**t).div_euclid(86400) == d)
                                                        .count()
                                                })
                                            };
                                            toggle(
                                                "availability-picker-day",
                                                move || {
                                                    format!("{} · {} times", civil_date(d).unwrap_or_default(), count())
                                                },
                                                move || day_selected() == Some(d),
                                                move || select_day(d),
                                            )
                                            .role(Role::RadioButton)
                                            .disabled(move || !enabled() || count() == 0)
                                        },
                                    )),
                            )
                            .child(
                                row()
                                    .role(Role::RadioGroup)
                                    .aria_label("Times")
                                    .on_key_down(move |e| {
                                        let Some(prev) = key_delta(e) else {
                                            return false;
                                        };
                                        let list = times();
                                        let i = selected()
                                            .and_then(|t| list.iter().position(|a| *a == t))
                                            .map_or(0, |i| move_index(i, list.len(), prev));
                                        if let Some(t) = list.get(i) {
                                            if i >= p.with(|p| p.visible_slots) {
                                                more.set(true);
                                            }
                                            select(Some(*t));
                                        }
                                        true
                                    })
                                    .child(each(
                                        move || {
                                            times()
                                                .into_iter()
                                                .take(if more.get() {
                                                    usize::MAX
                                                } else {
                                                    p.with(|p| p.visible_slots)
                                                })
                                                .collect::<Vec<_>>()
                                        },
                                        |t| *t,
                                        move |item| {
                                            let t = item.key();
                                            toggle(
                                                "availability-picker-time",
                                                move || {
                                                    let z = zone();
                                                    p.with(|p| {
                                                        let local_hour =
                                                            p.time_zone.local_seconds(t).rem_euclid(86400) / 3600;
                                                        let class = if local_hour < i64::from(p.working_hours.0) {
                                                            " · Early"
                                                        } else if local_hour >= i64::from(p.working_hours.1) {
                                                            " · Late"
                                                        } else {
                                                            ""
                                                        };
                                                        format!("{}{class}", time_label(z.local_seconds(t), p.hour12))
                                                    })
                                                },
                                                move || selected() == Some(t),
                                                move || select(Some(t)),
                                            )
                                            .role(Role::RadioButton)
                                            .disabled(move || !enabled())
                                        },
                                    )),
                            )
                            .child(show(
                                move || times().len() > p.with(|p| p.visible_slots),
                                move || {
                                    action(
                                        "availability-picker-more",
                                        move || {
                                            if more.get() {
                                                "Show fewer times".into()
                                            } else {
                                                "Show all times".into()
                                            }
                                        },
                                        move || more.set(!more.get_untracked()),
                                    )
                                },
                            ))
                            .child(super::widget_skeletons::status(
                                "availability-picker-selection",
                                move || {
                                    selected().map(|t| {
                                        p.with(|p| {
                                            let z = p.other_time_zone.as_ref();
                                            z.map_or_else(
                                                || time_label(p.time_zone.local_seconds(t), p.hour12),
                                                |other_zone| {
                                                    format!(
                                                        "{} · {} {}",
                                                        time_label(p.time_zone.local_seconds(t), p.hour12),
                                                        time_label(other_zone.local_seconds(t), p.hour12),
                                                        p.other_name.as_ref().unwrap_or(&other_zone.name)
                                                    )
                                                },
                                            )
                                        })
                                    })
                                },
                            ))
                            .child(
                                action(
                                    "availability-picker-book",
                                    move || {
                                        p.with(|p| {
                                            selected().map_or_else(
                                                || p.book_label.clone(),
                                                |t| {
                                                    let local = zone().local_seconds(t);
                                                    format!(
                                                        "{} {} at {}",
                                                        p.book_label,
                                                        civil_date(local.div_euclid(86400)).unwrap_or_default(),
                                                        time_label(local, p.hour12)
                                                    )
                                                },
                                            )
                                        })
                                    },
                                    book,
                                )
                                .disabled(move || {
                                    !enabled() || selected().is_none() || sent.held() || p.with(|p| p.on_book.is_none())
                                }),
                            )
                    },
                )
                .or_else(move || {
                    column()
                        .child(line(move || {
                            p.with(|p| match p.status {
                                AvailabilityPickerStatus::Ready => String::new(),
                                AvailabilityPickerStatus::Loading => "Loading availability".into(),
                                AvailabilityPickerStatus::Error => "Availability unavailable".into(),
                                AvailabilityPickerStatus::Booking => "Booking…".into(),
                                AvailabilityPickerStatus::Booked => {
                                    p.booked_note.clone().unwrap_or_else(|| "Booked".into())
                                }
                            })
                        }))
                        .child(show(
                            move || {
                                p.with(|p| p.status == AvailabilityPickerStatus::Booked && p.on_change_time.is_some())
                            },
                            move || {
                                action(
                                    "availability-picker-change",
                                    || "Change time".into(),
                                    move || {
                                        if let Some(f) = source.now(|p| p.on_change_time.clone()) {
                                            let _ = f.call(());
                                        }
                                    },
                                )
                            },
                        ))
                        .child(show(
                            move || p.with(|p| p.status == AvailabilityPickerStatus::Error && p.on_retry.is_some()),
                            move || {
                                action(
                                    "availability-picker-retry",
                                    || "Retry".into(),
                                    move || {
                                        if let Some(f) = source.now(|p| p.on_retry.clone()) {
                                            let _ = f.call(());
                                        }
                                    },
                                )
                            },
                        ))
                }),
            )
            .child(super::widget_skeletons::status(
                "availability-picker-error",
                move || p.with(|p| p.book_error.clone()),
            ))
            .into_element()
    })
    .into_element()
}
