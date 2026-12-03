//! Range Calendar (`ui/range-calendar`): one or more months to pick a start
//! and an end day from. How presses build the range, the preview, the
//! keys, Escape and what assistive technology is told are
//! `primitives::range_calendar`'s; this file draws it, with the day look,
//! arrows and dates of `calendar`.

use crate::calendar::{
    CalendarRoot, DateValue, DaySelection, day_trigger, direction, month_grid, months, page_button, update,
};
use crate::form::Prop;
use crate::theme::{ColorRole, use_theme};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Div, Element, div, text_bound};
use primitives::range_calendar::RangeCalendar;
pub use primitives::range_calendar::{DateRange, RangeDay, RangeEnd, RangeOptions};

/// Carries the selection rules specific to date ranges.
#[derive(Clone)]
pub struct RangeCalendarSettings(Prop<RangeOptions>);
/// A calendar configured for range selection.
pub type RangeCalendarPicker = CalendarRoot<DateRange, RangeCalendarSettings>;

/// Starts a date picker whose selection consists of two range endpoints.
pub fn range_calendar() -> RangeCalendarPicker {
    CalendarRoot::new(
        "range-calendar",
        RangeCalendarSettings(Prop::fixed(RangeOptions::default())),
    )
    .padding(12.0) // RangeCalendar.vue sets p-3 in the base component.
}
impl RangeCalendarPicker {
    /// Configures how the picker accepts range endpoints.
    pub fn range_options<M>(mut self, v: impl IntoValue<RangeOptions, M>) -> Self {
        self.kind.0 = Prop(v.into_value());
        self
    }
    /// Controls whether a range may span unavailable dates.
    pub fn allow_non_contiguous_ranges<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.kind.0 = update(self.kind.0, Prop(value.into_value()), |o, v| o.non_contiguous = v);
        self
    }
    /// Limits the number of days in a selected range.
    pub fn maximum_days<M>(mut self, v: impl IntoValue<u32, M>) -> Self {
        self.kind.0 = update(self.kind.0, Prop(v.into_value()), |o, v| o.maximum_days = Some(v));
        self
    }
    /// Chooses which endpoint stays fixed when editing a range.
    pub fn fixed_date<M>(mut self, v: impl IntoValue<RangeEnd, M>) -> Self {
        self.kind.0 = update(self.kind.0, Prop(v.into_value()), |o, v| o.fixed = Some(v));
        self
    }
}
impl IntoElement for RangeCalendarPicker {
    fn into_element(self) -> Element {
        once::component(move || {
            let look = Computed::new(move || self.look.get());
            let calendar = RangeCalendar::new(
                DateValue::mount(self.value, self.shown),
                move || self.options.get(),
                move || self.kind.0.get(),
                None,
                direction(look),
            );
            let grid = calendar.grid;
            let header = range_calendar_header()
                .child(range_calendar_heading(move || grid.heading()))
                .child(page_button(grid, look, -1).position(Position::Absolute).left(4.0))
                .child(page_button(grid, look, 1).position(Position::Absolute).right(4.0));
            let grids = months(grid, look, move |month| {
                calendar.grid(month_grid(grid, look, month, true, move |date, col| {
                    once::component(move || {
                        let day = Computed::new(move || grid.day(date, month));
                        let range = Computed::new(move || calendar.day(date));
                        let shown = Computed::new(move || !day.get().outside_month && range.get().selected);
                        let selection = Computed::new(move || {
                            if !shown.get() {
                                DaySelection::Unselected
                            } else if range.get().start || range.get().end {
                                DaySelection::Picked
                            } else {
                                DaySelection::Between
                            }
                        });
                        let cell = range_calendar_cell(
                            move || shown.get(),
                            move || col == 0 || range.get().start,
                            move || col == 6 || range.get().end,
                        );
                        let d = gui::untracked(|| day.get());
                        calendar.cell(d, cell).child(calendar.trigger(
                            d,
                            day_trigger(grid, look, day, selection).named("range-calendar-trigger"),
                        ))
                    })
                    .into_element()
                }))
            });
            calendar.root(self.root.child(header).child(grids))
        })
        .into_element()
    }
}

/// Creates the navigation header for a date-range grid.
pub fn range_calendar_header() -> Div {
    div()
        .named("range-calendar-header")
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .padding_top(4.0)
        .position(Position::Relative)
        .align_items(Align::Center)
        .width(pct(100.0))
}

/// Displays the supplied month heading above a date-range grid.
#[must_use]
pub fn range_calendar_heading<M>(heading: impl IntoValue<String, M>) -> impl IntoElement {
    let heading = Prop(heading.into_value());
    text_bound(move || heading.get())
        .named("range-calendar-heading")
        .text_size(14.0)
        .line_height(20.0)
        .font_weight(500)
}

/// Fills selected dates with the accent colour and rounds the supplied range edges.
pub fn range_calendar_cell<S, L, R>(
    selected: impl IntoValue<bool, S>,
    left: impl IntoValue<bool, L>,
    right: impl IntoValue<bool, R>,
) -> Div {
    let selected = Prop(selected.into_value());
    let left = Prop(left.into_value());
    let right = Prop(right.into_value());
    let l = selected.clone();
    let r = selected.clone();
    let t = use_theme();
    div()
        .named("range-calendar-cell")
        .position(Position::Relative)
        .padding(0.0)
        .text_size(14.0)
        .line_height(20.0)
        .background(move || selected.get().then(|| t.color(ColorRole::Accent)))
        .radius_left(move || if l.get() && left.get() { 8.0 } else { 0.0 })
        .radius_right(move || if r.get() && right.get() { 8.0 } else { 0.0 })
}
