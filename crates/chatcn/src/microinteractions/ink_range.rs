//! Ink range interaction.

use super::run_check::{button, column, note, pointer_motion, row, toggled};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Role, Signal, div, text_bound};
use shadcn::{CalendarDate, CalendarLocale, CalendarSystem, MonthWidth, WeekdayFormat};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// A partial or complete range of days in the displayed month.
pub struct InkRangeValue {
    /// First day selected.
    pub start: Option<u8>,
    /// Last day selected.
    pub end: Option<u8>,
}
impl InkRangeValue {
    /// Sort and store two days.
    pub fn between(a: u8, b: u8) -> Self {
        Self {
            start: Some(a.min(b)),
            end: Some(a.max(b)),
        }
    }
    fn normalized(self, min: u8, max: u8) -> Self {
        let fits = |day: &u8| *day >= min && *day <= max;
        let start = self.start.filter(fits);
        let end = self.end.filter(fits);
        match (start, end) {
            (Some(a), Some(b)) => Self::between(a, b),
            (None, Some(b)) => Self {
                start: Some(b),
                end: None,
            },
            _ => Self { start, end },
        }
    }
    fn contains(self, day: u8) -> bool {
        self.start
            .is_some_and(|first| day >= first && day <= self.end.unwrap_or(first))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
/// Names of the dates above the calendar.
pub struct InkRangeLabels {
    /// Name of the beginning date.
    pub start: String,
    /// Name of the ending date.
    pub end: String,
}
impl Default for InkRangeLabels {
    fn default() -> Self {
        Self {
            start: "Check in".into(),
            end: "Check out".into(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct InkDrag {
    anchor: u8,
    to: u8,
    active: bool,
    x: f32,
    y: f32,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct InkRangeProps {
    /// month setting.
    pub month: Option<CalendarDate>,
    /// value setting.
    pub value: Option<InkRangeValue>,
    /// default value setting.
    pub default_value: InkRangeValue,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<InkRangeValue>>,
    /// min day setting.
    pub min_day: u8,
    /// today setting.
    pub today: Option<u8>,
    /// labels setting.
    pub labels: Option<InkRangeLabels>,
    /// footer setting.
    pub footer: Option<MicrointeractionContent>,
    /// locale setting.
    pub locale: CalendarLocale,
}
impl Default for InkRangeProps {
    fn default() -> Self {
        Self {
            month: Default::default(),
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: None,
            min_day: 1,
            today: Default::default(),
            labels: Some(InkRangeLabels::default()),
            footer: Default::default(),
            locale: CalendarLocale::EnUs,
        }
    }
}
impl InkRangeProps {
    setters!(month: Option<CalendarDate>, value: Option<InkRangeValue>, default_value: InkRangeValue, min_day: u8, today: Option<u8>, labels: Option<InkRangeLabels>, footer: Option<MicrointeractionContent>, locale: CalendarLocale);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(InkRangeValue) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the ink range.
pub fn ink_range<M>(props: impl IntoValue<InkRangeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(move || p.with(|p| p.default_value)));
        let month = Computed::new(move || p.with(|p| p.month.unwrap_or_else(CalendarDate::today)));
        let first = move || month.with(|m| CalendarDate::new(m.year(), m.month(), 1).unwrap_or(*m));
        let offset = move || first().weekday();
        let days = move || month.with(|m| CalendarSystem::Gregorian.days_in_month(m.year(), m.month()));
        let minimum = move || p.with(|p| p.min_day.max(1));
        let value = move || {
            p.with(|p| p.value)
                .unwrap_or_else(|| own.get())
                .normalized(minimum(), days())
        };
        let hovered = Signal::new(None::<u8>);
        let drag = Signal::new(None::<InkDrag>);
        let read_only = move || p.with(|p| p.value.is_some() && p.on_value_change.is_none());
        let guard = crate::evals::scores_parts::OnePress::new(value);
        let put = move |next: InkRangeValue| {
            if read_only() {
                return;
            }
            let next = next.normalized(minimum(), days());
            let (controlled, callback) = source.now(|p| (p.value.is_some(), p.on_value_change.clone()));
            guard.run(|| {
                if !controlled {
                    own.set(next);
                }
                if let Some(f) = callback {
                    let _ = f.call(next);
                }
            });
        };
        let click = move |day: u8| {
            if day < minimum() || day > days() {
                return;
            }
            let v = value();
            if let (Some(start), None) = (v.start, v.end) {
                put(InkRangeValue::between(start, day));
            } else {
                put(InkRangeValue {
                    start: Some(day),
                    end: None,
                });
            }
        };
        let visible = move || {
            if let Some(drag) = drag.get().filter(|d| d.active) {
                return InkRangeValue::between(drag.anchor, drag.to);
            }
            let v = value();
            if let (Some(start), None, Some(end)) = (v.start, v.end, hovered.get()) {
                return InkRangeValue::between(start, end);
            }
            v
        };
        let title = move || {
            let date = first();
            p.with(|p| {
                format!(
                    "{} {}",
                    p.locale.month(CalendarSystem::Gregorian, date, MonthWidth::Long),
                    date.year()
                )
            })
        };
        let full_date = move |day: u8| {
            let date = first().add_days(i64::from(day.saturating_sub(1)));
            p.with(|p| {
                format!(
                    "{}, {} {} {}",
                    p.locale.weekday(date.weekday(), WeekdayFormat::Long),
                    date.day(),
                    p.locale.month(CalendarSystem::Gregorian, date, MonthWidth::Long),
                    date.year()
                )
            })
        };
        let summary = move || {
            let v = value();
            p.with(|p| {
                p.labels.as_ref().map(|labels| {
                    let start = v.start.map_or_else(|| "Choose a date".into(), full_date);
                    let end = v.end.map_or_else(|| "Choose a date".into(), full_date);
                    let nights = v.start.zip(v.end).map_or(0, |(a, b)| b.saturating_sub(a));
                    format!(
                        "{} · {start}  /  {} · {end}  /  {nights} nights",
                        labels.start, labels.end
                    )
                })
            })
        };
        let hit = move |x: f32, y: f32, b: gui::Bounds| {
            if x < b.x || x >= b.right() || y < b.y || y >= b.bottom() {
                return None;
            }
            let column = u8::try_from(crate::generative_ui::parts::whole(f64::from(
                ((x - b.x) * 7.0 / b.width.max(1.0)).floor(),
            )))
            .ok()?;
            let row = u8::try_from(crate::generative_ui::parts::whole(f64::from(
                ((y - b.y) / 38.0).floor(),
            )))
            .ok()?;
            row.checked_mul(7)?
                .checked_add(column)?
                .checked_add(1)?
                .checked_sub(offset())
                .filter(|day| *day >= minimum() && *day <= days())
        };
        column()
            .named("ink-range")
            .padding(10.0)
            .border(1.0)
            .radius(move || c.get().radius.lg)
            .border_color(move || c.get().border)
            .child(show(
                move || summary().is_some(),
                move || {
                    note(move || summary().unwrap_or_default())
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                },
            ))
            .child(text_bound(title).font_weight(650))
            .child(row().gap(0.0).child(each(
                || (0_u8..7).collect::<Vec<_>>(),
                |x| *x,
                move |day| {
                    let index = day.key();
                    note(move || p.with(|p| p.locale.weekday(index, WeekdayFormat::Short).to_owned()))
                        .text_size(11.0)
                        .text_align(TextAlign::Center)
                        .width(pct(100.0 / 7.0))
                },
            )))
            .child(
                column()
                    .named("ink-range-grid")
                    .gap(0.0)
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start if !read_only() => {
                            if let Some(day) = hit(e.x, e.y, e.bounds) {
                                drag.set(Some(InkDrag {
                                    anchor: day,
                                    to: day,
                                    active: false,
                                    x: e.x,
                                    y: e.y,
                                }));
                            }
                        }
                        DragPhase::Move => {
                            if let Some(mut d) = drag.get_untracked()
                                && (d.active || (e.x - d.x).hypot(e.y - d.y) > primitives::carousel::CLICK_SLOP)
                            {
                                if !d.active {
                                    gui::interact::claim_press();
                                    d.active = true;
                                }
                                if let Some(next) = hit(e.x, e.y, e.bounds) {
                                    d.to = next;
                                }
                                drag.set(Some(d));
                            }
                        }
                        DragPhase::End | DragPhase::Cancel => {
                            if let Some(d) = drag.get_untracked() {
                                drag.set(None);
                                if d.active && e.phase == DragPhase::End && hit(e.x, e.y, e.bounds).is_some() {
                                    put(InkRangeValue::between(d.anchor, d.to));
                                }
                            }
                        }
                        _ => {}
                    })
                    .child(each(
                        move || (0..(offset().saturating_add(days())).div_ceil(7)).collect::<Vec<_>>(),
                        |n| *n,
                        move |week| {
                            let w = week.key();
                            row().height(38.0).gap(0.0).child(each(
                                move || {
                                    (0_u8..7)
                                        .map(|day| {
                                            w.saturating_mul(7)
                                                .saturating_add(day)
                                                .saturating_add(1)
                                                .checked_sub(offset())
                                                .filter(|day| *day > 0 && *day <= days())
                                        })
                                        .enumerate()
                                        .collect::<Vec<_>>()
                                },
                                |x| *x,
                                move |cell| {
                                    let (i, day) = cell.key();
                                    let Some(day) = day else {
                                        return div().width(pct(100.0 / 7.0)).aria_hidden(true);
                                    };
                                    let is_ink = move || visible().contains(day);
                                    let end = move || {
                                        let v = value();
                                        v.start == Some(day) || v.end == Some(day)
                                    };
                                    let head = move || visible().start == Some(day) || i == 0;
                                    let tail = move || visible().end.or_else(|| visible().start) == Some(day) || i == 6;
                                    button("ink-range-day", move || day.to_string(), move || click(day))
                                        .width(pct(100.0 / 7.0))
                                        .height(38.0)
                                        .padding_x(1.0)
                                        .aria_label(move || full_date(day))
                                        .aria_pressed(move || toggled(value().contains(day)))
                                        .aria_current(move || {
                                            p.with(|p| (p.today == Some(day)).then_some(gui::AriaCurrent::Date))
                                        })
                                        .unavailable(move || read_only() || day < minimum())
                                        .on_hover(move |over| {
                                            if over {
                                                hovered.set((day >= minimum()).then_some(day));
                                            } else if hovered.get_untracked() == Some(day) {
                                                hovered.set(None);
                                            }
                                        })
                                        .border(move || if end() { 1.0 } else { 0.0 })
                                        .border_color(move || c.get().accent)
                                        .radius_left(move || if head() { 12.0 } else { 0.0 })
                                        .radius_right(move || if tail() { 12.0 } else { 0.0 })
                                        .background(move || if is_ink() { c.get().accent } else { c.get().card })
                                        .text_color(move || if is_ink() { c.get().accent_fg } else { c.get().fg })
                                        .transition(move || {
                                            if pointer_motion() {
                                                Properties::COLORS
                                            } else {
                                                Properties::NONE
                                            }
                                        })
                                        .duration_ms(180.0)
                                },
                            ))
                        },
                    )),
            )
            .child(dynamic_view(
                move || p.with(|p| p.footer.clone()),
                |part| div().child(part.map(|part| part.render())),
            ))
            .into_element()
    })
    .into_element()
}
