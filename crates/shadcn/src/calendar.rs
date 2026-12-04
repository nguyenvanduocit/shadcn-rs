//! Calendar and range-calendar views share the grid, paging and live day look.

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::form::Prop;
use crate::native_select::{NativeSelectEntry, native_select, native_select_option};
use crate::part::{Brand, ScopedPart};
use crate::theme::{ColorRole, use_theme};
use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Computed, Derive, Direction, Div, Element, FocusHandle, Icon, Length, Model, Signal, div, icon, text_bound,
};
pub use primitives::calendar::{CalendarOptions, Day};
pub use primitives::date::{
    CalendarDate, CalendarLocale, CalendarSystem, DatePart, DateStrings, Era, MonthWidth, SystemDate, WeekdayFormat,
};
use primitives::{
    Availability,
    calendar::{Calendar, CalendarGrid},
};
use std::rc::Rc;

/// Controls the dimensions and reading direction of the date grid.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct CalendarLook {
    /// Side length of a day cell in logical pixels.
    pub cell_size: f32,
    /// Lays out the calendar in right-to-left order when true.
    pub rtl: bool,
}

impl CalendarLook {
    setters!(const
        cell_size: f32,
        rtl: bool,
    );
}
impl Default for CalendarLook {
    fn default() -> Self {
        Self {
            cell_size: 32.0,
            rtl: false,
        }
    }
}

/// Chooses between a text heading and month or year selectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CalendarLayout {
    /// Displays a text heading without selectors.
    #[default]
    Heading,
    /// Displays separate month and year selectors.
    MonthAndYear,
    /// Makes the month selectable in the heading.
    MonthOnly,
    /// Makes the year selectable in the heading.
    YearOnly,
}

type HeadingBuilder = Rc<dyn for<'s> Fn(CalendarHeadingCx<'s>) -> Div>;

/// Stores heading and focus options for single-date selection.
#[derive(Clone)]
pub struct SingleCalendar {
    layout: Prop<CalendarLayout>,
    initial_focus: bool,
    heading: Option<HeadingBuilder>,
}

/// Binds the displayed dates and selection to a single-date or range calendar.
#[derive(Clone)]
pub struct CalendarRoot<V: 'static, K> {
    pub(crate) value: Bind<V>,
    pub(crate) shown: Option<Prop<V>>,
    pub(crate) options: Prop<CalendarOptions>,
    explicit_weekdays: bool,
    pub(crate) look: Prop<CalendarLook>,
    pub(crate) kind: K,
    pub(crate) root: Div,
}

/// A calendar configured for single-date selection.
pub type CalendarPicker = CalendarRoot<Option<CalendarDate>, SingleCalendar>;

/// Starts a picker for a single optional date.
pub fn calendar() -> CalendarPicker {
    let design = crate::use_design();
    CalendarRoot::new(
        "calendar",
        SingleCalendar {
            layout: Prop::fixed(CalendarLayout::Heading),
            initial_focus: false,
            heading: None,
        },
    )
    .cell_size(move || design.calendar().cell_size)
}

#[cfg(test)]
mod cell_size_tests {
    use super::*;

    #[test]
    fn preset_cell_size_updates_the_single_calendar_and_preserves_overrides() -> Result<(), gui::ScenarioError> {
        for (kind, node_name, nova, rhea) in [
            ("single", "calendar-cell-trigger", 28.0, 32.0),
            ("explicit", "calendar-cell-trigger", 26.0, 26.0),
            ("range", "range-calendar-trigger", 32.0, 32.0),
        ] {
            let mut scene = gui::Scenario::measuring(
                // Constrain the calendar so the row measures its minimum cell widths.
                move || {
                    div().child(match kind {
                        "single" => calendar().width(160.0).into_element(),
                        "explicit" => calendar().width(160.0).cell_size(26.0).into_element(),
                        _ => crate::range_calendar().width(160.0).into_element(),
                    })
                },
                480,
                420,
                1.0,
            )?;
            let cell = |s: &gui::Scenario| {
                let node = s
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some(node_name))
                    .expect(node_name);
                (node.id, node.bounds(gui::inspect::OUTSIDE).width)
            };
            scene.act("Nova", || crate::use_design().set(crate::design::NOVA));
            scene.settle()?;
            let (id, width) = cell(&scene);
            assert_eq!(width, nova, "{kind}");
            scene.act("Rhea", || crate::use_design().set(crate::design::RHEA));
            scene.settle()?;
            assert_eq!(cell(&scene), (id, rhea), "{kind}");
        }
        Ok(())
    }
}

impl<V: 'static, K> Fluent for CalendarRoot<V, K> {}
impl<V: 'static, K> Styled for CalendarRoot<V, K> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

pub(crate) fn update<T: Clone + 'static, U: Clone + 'static>(
    base: Prop<T>,
    v: Prop<U>,
    set: impl Fn(&mut T, U) + 'static,
) -> Prop<T> {
    match (base.0, v.0) {
        (Value::Fixed(mut base), Value::Fixed(v)) => {
            set(&mut base, v);
            Prop::fixed(base)
        }
        (base, v) => {
            let (base, v) = (Prop(base), Prop(v));
            Prop(Value::Bound(Rc::new(move || {
                let mut out = base.get();
                set(&mut out, v.get());
                out
            })))
        }
    }
}

impl<V: Clone + Default + PartialEq + 'static, K> CalendarRoot<V, K> {
    pub(crate) fn new(name: &'static str, kind: K) -> Self {
        let design = crate::use_design();
        Self {
            value: Bind::default(),
            shown: None,
            options: Prop::fixed(CalendarOptions::default()),
            explicit_weekdays: false,
            look: Prop::fixed(CalendarLook::default()),
            root: div().named(name).padding(move || design.calendar().padding),
            kind,
        }
    }
    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, v: impl Into<Model<V>>) -> Self {
        self.value = self.value.with_model(v);
        self.shown = None;
        self
    }
    /// Displays the supplied selection and reads it again when its binding changes.
    pub fn value<M>(mut self, v: impl IntoValue<V, M>) -> Self {
        self.shown = Some(Prop(v.into_value()));
        self
    }
    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, v: V) -> Self {
        self.value = self.value.with_default(v);
        self.shown = None;
        self
    }
    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<gui::Callback<V>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
    /// Supplies the navigation, availability and selection rules for the calendar.
    pub fn options<M>(mut self, v: impl IntoValue<CalendarOptions, M>) -> Self {
        self.options = Prop(v.into_value());
        self.explicit_weekdays = true;
        self
    }
    /// Supplies the cell geometry and direction for the calendar.
    pub fn look<M>(mut self, v: impl IntoValue<CalendarLook, M>) -> Self {
        self.look = Prop(v.into_value());
        self
    }
    /// Sets the day cell size in logical pixels.
    pub fn cell_size<M>(mut self, v: impl IntoValue<f32, M>) -> Self {
        self.look = update(self.look, Prop(v.into_value()), |o, v| o.cell_size = v);
        self
    }
    /// Arranges the calendar for right-to-left reading order.
    pub fn rtl<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.look = update(self.look, Prop(value.into_value()), |o, v| o.rtl = v);
        self
    }
    /// Sets the calendar system and locale used to display dates.
    pub fn calendar<S, L>(
        mut self,
        system: impl IntoValue<CalendarSystem, S>,
        locale: impl IntoValue<CalendarLocale, L>,
    ) -> Self {
        self.options = update(self.options, Prop(system.into_value()), |o, v| o.system = v);
        self.options = update(self.options, Prop(locale.into_value()), |o, v| o.locale = v);
        self
    }
    /// Supplies the date the picker treats as today.
    pub fn today<M>(mut self, v: impl IntoValue<CalendarDate, M>) -> Self {
        self.options = update(self.options, Prop(v.into_value()), |o, v| o.today = v);
        self
    }
    /// Sets the number of visible months, with a minimum of one.
    pub fn number_of_months<M>(mut self, v: impl IntoValue<u8, M>) -> Self {
        self.options = update(self.options, Prop(v.into_value()), |o, v| o.months = v.max(1));
        self
    }
    /// Overrides the locale’s first weekday for the month grid.
    pub fn week_starts_on<M>(mut self, v: impl IntoValue<u8, M>) -> Self {
        self.options = update(self.options, Prop(v.into_value()), |o, v| o.first_weekday = Some(v));
        self
    }
    /// Sets the lower bound for the calendar value.
    pub fn min<M>(mut self, v: impl IntoValue<CalendarDate, M>) -> Self {
        self.options = update(self.options, Prop(v.into_value()), |o, v| o.min = Some(v));
        self
    }
    /// Sets the upper bound for the calendar value.
    pub fn max<M>(mut self, v: impl IntoValue<CalendarDate, M>) -> Self {
        self.options = update(self.options, Prop(v.into_value()), |o, v| o.max = Some(v));
        self
    }
    /// Chooses the format of weekday labels above the grid.
    pub fn weekday_format<M>(mut self, v: impl IntoValue<WeekdayFormat, M>) -> Self {
        self.options = update(self.options, Prop(v.into_value()), |o, v| o.weekday_format = v);
        self.explicit_weekdays = true;
        self
    }
    /// Supplies localized labels for the calendar controls.
    pub fn strings<M>(mut self, v: impl IntoValue<DateStrings, M>) -> Self {
        self.options = update(self.options, Prop(v.into_value()), |o, v| o.strings = Some(v));
        self
    }
    /// Controls whether navigation advances a full page of months.
    pub fn paged_navigation<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.options = update(self.options, Prop(value.into_value()), |o, v| o.paged = v);
        self
    }
    /// Keeps each month grid six weeks tall when enabled.
    pub fn fixed_weeks<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.options = update(self.options, Prop(value.into_value()), |o, v| o.fixed_weeks = v);
        self
    }
    /// Prevents the user from editing the selected date when enabled.
    pub fn readonly<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.options = update(self.options, Prop(value.into_value()), |o, v| o.readonly = v);
        self
    }
    /// Disables selection of dates outside the current view.
    pub fn disable_days_outside_current_view<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.options = update(self.options, Prop(value.into_value()), |o, v| {
            o.disable_outside_view = v
        });
        self
    }
    /// Keeps the selection when the user activates the selected date again.
    pub fn prevent_deselect<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.options = update(self.options, Prop(value.into_value()), |o, v| o.prevent_deselect = v);
        self
    }
    /// Controls whether the user can interact with the control.
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.options = update(self.options, Prop(value.into_value()), |o, disabled| {
            o.availability = Availability::from_disabled(disabled)
        });
        self
    }
    /// Tests individual dates to determine which cells are disabled.
    pub fn is_date_disabled(mut self, f: impl Into<Derive<CalendarDate, bool>>) -> Self {
        self.options = update(self.options, Prop::fixed(f.into()), |o, v| o.is_blocked = Some(v));
        self
    }
    /// Tests individual dates to mark them unavailable for selection.
    pub fn is_date_unavailable(mut self, f: impl Into<Derive<CalendarDate, bool>>) -> Self {
        self.options = update(self.options, Prop::fixed(f.into()), |o, v| o.is_unavailable = Some(v));
        self
    }
}

pub(crate) struct DateValue<V: 'static> {
    model: once::UseModel<V>,
    shown: Option<Prop<V>>,
    bind: Bind<V>,
}
impl<V: Clone + PartialEq + Default + 'static> DateValue<V> {
    pub(crate) fn mount(bind: Bind<V>, shown: Option<Prop<V>>) -> Self {
        Self {
            model: once::use_model(bind.clone()),
            shown,
            bind,
        }
    }
}
impl<V: Clone + PartialEq + Default + 'static> primitives::listbox::Held<V> for DateValue<V> {
    fn fork_policy(&self) -> primitives::listbox::HeldFork {
        primitives::listbox::HeldFork::Signals
    }
    fn get(&self) -> V {
        self.shown
            .as_ref()
            .map_or_else(|| self.model.get().unwrap_or_default(), Prop::get)
    }
    fn get_untracked(&self) -> V {
        gui::untracked(|| self.get())
    }
    fn set(&self, v: V) {
        if self.shown.is_some() {
            if self.get_untracked() != v {
                self.bind.emit(v);
            }
        } else {
            self.model.set(v);
        }
    }
}

impl CalendarPicker {
    /// Selects the heading layout used to navigate between months.
    pub fn layout<M>(mut self, v: impl IntoValue<CalendarLayout, M>) -> Self {
        self.kind.layout = Prop(v.into_value());
        self
    }
    /// Requests focus on the calendar when mounted.
    pub fn initial_focus(mut self) -> Self {
        self.kind.initial_focus = true;
        self
    }
    /// Replaces the standard calendar heading with scoped controls.
    pub fn heading(mut self, f: impl for<'s> Fn(CalendarHeadingCx<'s>) -> Div + 'static) -> Self {
        self.kind.heading = Some(Rc::new(f));
        self
    }
}

pub(crate) fn direction(look: Computed<CalendarLook>) -> primitives::direction::ReadDirection {
    let read = move || if look.get().rtl { Direction::Rtl } else { Direction::Ltr };
    let dir = Signal::new(gui::untracked(read));
    gui::watch(read, move |v, _| dir.set(*v));
    primitives::direction::provide_direction(dir);
    primitives::use_direction(None)
}

// RTL can change on the mounted calendar. Flex reverses the existing
// children as a layout property and keeps the focused date in place.
fn calendar_row(look: Computed<CalendarLook>) -> Div {
    div().display(Display::Flex).flex_direction(move || {
        if look.get().rtl {
            FlexDirection::RowReverse
        } else {
            FlexDirection::Row
        }
    })
}

pub(crate) fn months(
    grid: CalendarGrid,
    look: Computed<CalendarLook>,
    month: impl Fn(CalendarDate) -> Div + 'static,
) -> Div {
    calendar_row(look)
        .margin_top(16.0)
        .column_gap(16.0)
        .child(gui::component::each(
            move || grid.months(),
            |date| *date,
            move |row| month(row.key()),
        ))
}

pub(crate) fn month_grid(
    grid: CalendarGrid,
    look: Computed<CalendarLook>,
    month: CalendarDate,
    range: bool,
    cell: impl Fn(CalendarDate, usize) -> Element + 'static,
) -> Div {
    let names = Computed::new(move || grid.weekdays());
    let head = calendar_row(look).named("calendar-grid-row").children((0..7).map(|n| {
        let theme = use_theme();
        let name = text_bound(move || names.with(|week| week.get(n).copied().unwrap_or_default().to_owned()));
        let d = div()
            .named(if range {
                "range-calendar-head-cell"
            } else {
                "calendar-head-cell"
            })
            .display(Display::Flex)
            .justify_content(Justify::Center)
            .radius(8.0)
            .font_weight(400)
            .text_size(12.8)
            .line_height(19.2)
            .text_color(move || theme.color(ColorRole::MutedForeground))
            .child(name);
        if range { d.width(32.0) } else { d.flex(Flex::grow(1.0)) }
    }));
    let rows = gui::column(|rows| {
        rows.hug(grid.head(head));
        rows.each(
            move || grid.weeks(month),
            |week| *week,
            move |rows, week| {
                let days = week.key();
                let row = calendar_row(look)
                    .named("calendar-grid-row")
                    .margin_top(8.0)
                    .width(pct(100.0))
                    .children(days.into_iter().enumerate().map(|(n, date)| cell(date, n)));
                rows.hug(grid.row(row));
            },
        );
    });
    grid.grid(rows.named("calendar-grid").width(pct(100.0)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DaySelection {
    Unselected,
    Between,
    Picked,
}
pub(crate) fn day_trigger(
    grid: CalendarGrid,
    look: Computed<CalendarLook>,
    day: Computed<Day>,
    selection: Computed<DaySelection>,
) -> Div {
    let theme = use_theme();
    let cell = button(ButtonVariant::Ghost, ButtonSize::IconSm);
    let i = cell.interaction();
    cell.named("calendar-cell-trigger")
        .size(move || look.get().cell_size)
        .padding(0.0)
        .font_weight(400)
        .cursor(Cursor::Default)
        .background(move || {
            let t = theme.colors();
            let selected = selection.get();
            if selected == DaySelection::Picked {
                Some(t.primary)
            } else if i.hovered() {
                Some(if t.dark { t.accent.opacity(0.5) } else { t.accent })
            } else if day.get().today && selected == DaySelection::Unselected {
                Some(t.accent)
            } else {
                None
            }
        })
        .text_color(move || {
            let t = theme.colors();
            let d = day.get();
            let selected = selection.get();
            if d.blocked {
                Some(t.muted_foreground)
            } else if selected == DaySelection::Picked {
                Some(t.primary_foreground)
            } else if i.hovered() {
                Some(t.accent_foreground)
            } else if d.outside_month {
                Some(t.muted_foreground)
            } else if d.today && selected == DaySelection::Unselected {
                Some(t.accent_foreground)
            } else {
                None
            }
        })
        .child(text_bound(move || grid.number(day.get().date)))
        .into_div()
}

pub(crate) fn page_button(grid: CalendarGrid, look: Computed<CalendarLook>, step: i64) -> Div {
    let t = use_theme();
    let arrow = button(ButtonVariant::Outline, ButtonSize::Default);
    let i = arrow.interaction();
    let d = arrow
        .named(if step < 0 {
            "calendar-prev-button"
        } else {
            "calendar-next-button"
        })
        .size(28.0)
        .padding(0.0)
        .background(move || {
            let t = t.colors();
            if t.dark {
                if i.hovered() {
                    t.input.opacity(0.5)
                } else {
                    t.input.opacity(0.3)
                }
            } else if i.hovered() {
                t.accent
            } else {
                gui::Color::TRANSPARENT
            }
        })
        .opacity(move || if i.hovered() { 1.0 } else { 0.5 })
        .child(
            icon(if step < 0 {
                Icon::ChevronLeft
            } else {
                Icon::ChevronRight
            })
            .rotate(move || if look.get().rtl { 180.0 } else { 0.0 }),
        )
        .into_div();
    grid.page_button(step, d)
}

impl IntoElement for CalendarPicker {
    fn into_element(self) -> Element {
        once::component(move || {
            let look = Computed::new(move || self.look.get());
            let custom_heading = self.kind.heading.is_some();
            let builtin_weekdays = !custom_heading && !self.explicit_weekdays;
            let calendar = Calendar::new(
                DateValue::mount(self.value, self.shown),
                move || {
                    let mut options = self.options.get();
                    if builtin_weekdays {
                        // The Persian DayPicker uses the narrow weekday in a Farsi locale.
                        options.weekday_format = match (options.system, options.locale) {
                            (CalendarSystem::Persian, CalendarLocale::FaIr) => WeekdayFormat::Narrow,
                            _ => WeekdayFormat::ShortStandalone,
                        };
                    }
                    options
                },
                None,
                direction(look),
            );
            if self.kind.initial_focus {
                gui::on_mounted(move || calendar.focus_initial());
            }
            let grid = calendar.grid;
            let heading = match self.kind.heading {
                Some(f) => f(CalendarHeadingCx {
                    grid,
                    look,
                    caption: false,
                    brand: Default::default(),
                })
                .into_element(),
                None => dynamic_view(
                    move || self.kind.layout.get(),
                    move |layout| {
                        let cx = CalendarHeadingCx {
                            grid,
                            look,
                            caption: true,
                            brand: Default::default(),
                        };
                        match layout {
                            CalendarLayout::Heading => cx.row([cx.label()]),
                            CalendarLayout::MonthAndYear => cx.row([cx.month_select(), cx.year_select()]),
                            CalendarLayout::MonthOnly => cx.row([
                                cx.month_select(),
                                cx.child(text_bound(move || {
                                    let o = grid.options();
                                    o.locale.year(o.system, grid.first_month())
                                })),
                            ]),
                            CalendarLayout::YearOnly => cx.row([
                                cx.child(text_bound(move || {
                                    let o = grid.options();
                                    o.locale
                                        .month(o.system, grid.first_month(), MonthWidth::Short)
                                        .to_owned()
                                })),
                                cx.year_select(),
                            ]),
                        }
                    },
                )
                .into_element(),
            };
            let navigate = |step| {
                if custom_heading {
                    return page_button(grid, look, step);
                }
                let nav = button(ButtonVariant::Ghost, ButtonSize::Default)
                    .named(if step < 0 {
                        "calendar-prev-button"
                    } else {
                        "calendar-next-button"
                    })
                    .size(move || look.get().cell_size)
                    .padding(0.0)
                    .child(
                        icon(if step < 0 {
                            Icon::ChevronLeft
                        } else {
                            Icon::ChevronRight
                        })
                        .size(16.0)
                        .rotate(move || if look.get().rtl { 180.0 } else { 0.0 }),
                    )
                    .into_div();
                grid.page_button(step, nav)
            };
            let arrows = div()
                .display(Display::Flex)
                .flex_direction(move || {
                    if look.get().rtl {
                        FlexDirection::RowReverse
                    } else {
                        FlexDirection::Row
                    }
                })
                .align_items(Align::Center)
                .gap(4.0)
                .position(Position::Absolute)
                .top(0.0)
                .left(0.0)
                .right(0.0)
                .justify_content(Justify::Between)
                .pass_through()
                .child(navigate(-1))
                .child(navigate(1));
            let grids = months(grid, look, move |month| {
                month_grid(grid, look, month, false, move |date, _| {
                    once::component(move || {
                        let day = Computed::new(move || grid.day(date, month));
                        let selected = Computed::new(move || calendar.has(date));
                        let selection = Computed::new(move || {
                            if selected.get() {
                                DaySelection::Picked
                            } else {
                                DaySelection::Unselected
                            }
                        });
                        let d = gui::untracked(|| day.get());
                        let cell = calendar_cell(move || selected.get())
                            .min_width(move || look.get().cell_size)
                            .aspect_ratio(1.0);
                        let trigger = day_trigger(grid, look, day, selection).size(pct(100.0));
                        calendar.cell(d, cell).child(calendar.trigger(d, trigger))
                    })
                    .into_element()
                })
            });
            grid.root(
                self.root
                    .child(
                        calendar_header()
                            .padding_top(0.0)
                            .when(!custom_heading, |d| {
                                d.height(move || look.get().cell_size)
                                    .padding_x(move || look.get().cell_size)
                            })
                            .child(heading)
                            .child(arrows),
                    )
                    .child(grids),
            )
        })
        .into_element()
    }
}

/// Brands children accepted by the calendar heading scope.
pub enum CalendarHeadingParent {}
/// A child accepted only by the matching calendar heading scope.
pub type CalendarHeadingPart<'s> = ScopedPart<'s, CalendarHeadingParent>;
/// Creates parts tied to one calendar heading instance.
pub struct CalendarHeadingCx<'s> {
    grid: CalendarGrid,
    look: Computed<CalendarLook>,
    caption: bool,
    brand: Brand<'s>,
}
impl<'s> CalendarHeadingCx<'s> {
    /// Adds the supplied child at this position in the component.
    pub fn child(&self, node: impl IntoElement) -> CalendarHeadingPart<'s> {
        ScopedPart::new(node)
    }
    /// Arranges the supplied scoped heading parts in one row.
    pub fn row(&self, parts: impl IntoIterator<Item = CalendarHeadingPart<'s>>) -> Div {
        calendar_row(self.look)
            .children(parts.into_iter().map(ScopedPart::take))
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .gap(if self.caption { 6.0 } else { 4.0 })
    }
    /// Displays the current month and year using the grid's calendar and locale.
    pub fn label(&self) -> CalendarHeadingPart<'s> {
        let grid = self.grid;
        self.child(calendar_heading(move || grid.heading()))
    }
    /// Builds a month selector bound to the displayed grid.
    pub fn month_select(&self) -> CalendarHeadingPart<'s> {
        self.child(heading_select(self.grid, self.look, true, self.caption))
    }
    /// Builds a year selector bound to the displayed grid.
    pub fn year_select(&self) -> CalendarHeadingPart<'s> {
        self.child(heading_select(self.grid, self.look, false, self.caption))
    }
}

fn heading_select(grid: CalendarGrid, look: Computed<CalendarLook>, month: bool, caption: bool) -> Div {
    let design = crate::use_design();
    let shown = move || {
        let o = grid.options();
        let at = grid.first_month();
        if month {
            o.locale.month(o.system, at, MonthWidth::Short).to_owned()
        } else {
            o.locale.year(o.system, at)
        }
    };
    let key = move || {
        let o = grid.options();
        let fields = o.system.fields(grid.first_month());
        if month {
            fields.month().to_string()
        } else {
            fields.year().to_string()
        }
    };
    let value = Signal::new(gui::untracked(key));
    gui::watch(key, move |new, _| value.set(new.clone()));
    let entries = move || {
        let o = grid.options();
        let shown = grid.first_month();
        let year = |d| o.system.fields(d).year();
        if month {
            (1..=o.system.months_in_year(year(shown)))
                .map(|m| {
                    native_select_option(
                        &m.to_string(),
                        o.locale
                            .month(o.system, o.system.date(year(shown), m, 1), MonthWidth::Short),
                    )
                })
                .collect::<Vec<NativeSelectEntry>>()
        } else {
            let first = o.min.map_or(year(o.today).saturating_sub(100), year);
            let last = o.max.map_or(year(o.today).saturating_add(10), year);
            (first..=last)
                .map(|y| native_select_option(&y.to_string(), &o.locale.year(o.system, o.system.with_year(shown, y))))
                .collect()
        }
    };
    let select = native_select(entries)
        .model(value)
        .on_change(move |key: String| {
            if month {
                if let Ok(m) = key.parse() {
                    grid.set_month(m);
                }
            } else if let Ok(y) = key.parse() {
                grid.set_year(y);
            }
        })
        .focus(FocusHandle::new())
        .class(move |field, chevron| {
            let field = if caption {
                field.height(pct(100.0))
            } else {
                div().child(field.text_color(gui::Color::TRANSPARENT))
            }
            .padding_left(8.0)
            .padding_right(24.0)
            .text_color(gui::Color::TRANSPARENT);
            let chevron = chevron
                .right(move || {
                    if look.get().rtl {
                        Length::Auto
                    } else if caption {
                        gui::px(design.calendar().caption_padding[1] + 1.0)
                    } else {
                        gui::px(4.0)
                    }
                })
                .left(move || if look.get().rtl { gui::px(14.0) } else { Length::Auto });
            (field, chevron)
        });
    let root = div().position(Position::Relative).height(32.0);
    let label = div()
        .height(pct(100.0))
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(move || if look.get().rtl { Justify::End } else { Justify::Start })
        .text_size(14.0)
        .line_height(20.0)
        .padding_left(8.0)
        .pass_through_all(true)
        .child(text_bound(shown));
    if !caption {
        return root.child(label.position(Position::Absolute).inset(0.0)).child(select);
    }
    root.height(move || design.calendar().caption_height + 2.0)
        // The selected caption sizes the control. The option list overlays it
        // for focus and keyboard navigation without contributing its widest label.
        .child(
            select
                .into_element()
                .restyle(|s| s.position(Position::Absolute).inset(0.0)),
        )
        .child(
            label
                .font_weight(500)
                .padding_left(move || 1.0 + design.calendar().caption_padding[0])
                .padding_right(move || 1.0 + design.calendar().caption_padding[1] + 14.0 + 4.0),
        )
}
/// Creates the flex container for month navigation and the heading.
pub fn calendar_header() -> Div {
    div()
        .named("calendar-header")
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .position(Position::Relative)
        .align_items(Align::Center)
        .width(pct(100.0))
        .padding_top(4.0)
        .padding_x(32.0)
}
/// Displays heading text that follows the supplied value.
pub fn calendar_heading<M>(heading: impl IntoValue<String, M>) -> impl IntoElement {
    let heading = Prop(heading.into_value());
    text_bound(move || heading.get())
        .named("calendar-heading")
        .text_size(14.0)
        .line_height(20.0)
        .font_weight(500)
}
/// Highlights a selected day with a rounded accent background.
pub fn calendar_cell<M>(selected: impl IntoValue<bool, M>) -> Div {
    let active = Prop(selected.into_value());
    let radius = active.clone();
    let t = use_theme();
    div()
        .named("calendar-cell")
        .position(Position::Relative)
        .padding(0.0)
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .text_size(14.0)
        .line_height(20.0)
        .flex(Flex::grow(1.0))
        .radius(move || if radius.get() { 8.0 } else { 0.0 })
        .background(move || active.get().then(|| t.color(ColorRole::Accent)))
}
