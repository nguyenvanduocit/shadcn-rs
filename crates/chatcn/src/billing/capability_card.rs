//! Capability card.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, text_bound};
use std::rc::Rc;

type NumberFormat = Rc<dyn Fn(f64, usize) -> String>;
type MoneyFormat = Rc<dyn Fn(f64, &str) -> String>;
type DateFormat = Rc<dyn Fn(i64) -> Option<String>>;

/// Formatting supplied by the app's active locale. Dates take UTC days since 1970-01-01.
#[derive(Clone, Default)]
pub struct BillingLocale {
    number: Option<NumberFormat>,
    money: Option<MoneyFormat>,
    date: Option<DateFormat>,
}

impl BillingLocale {
    /// Formats a finite number with the requested decimal places.
    #[must_use]
    pub fn number(mut self, format: impl Fn(f64, usize) -> String + 'static) -> Self {
        self.number = Some(Rc::new(format));
        self
    }

    /// Formats a currency amount in major units using its ISO currency code.
    #[must_use]
    pub fn money(mut self, format: impl Fn(f64, &str) -> String + 'static) -> Self {
        self.money = Some(Rc::new(format));
        self
    }

    /// Formats a UTC day, or returns `None` if the locale cannot represent it.
    #[must_use]
    pub fn date(mut self, format: impl Fn(i64) -> Option<String> + 'static) -> Self {
        self.date = Some(Rc::new(format));
        self
    }
}

/// Billing copy overrides. Keys are the default English labels or message templates.
/// Templates may refer to the supplied values by name and reorder them.
#[derive(Clone, Default)]
pub struct BillingLabels(std::collections::BTreeMap<String, String>);

impl BillingLabels {
    /// Replaces one default label or template.
    #[must_use]
    pub fn with(mut self, default: impl Into<String>, translated: impl Into<String>) -> Self {
        self.0.insert(default.into(), translated.into());
        self
    }
}

#[derive(Clone, Default)]
struct LocalizedBilling {
    labels: BillingLabels,
    locale: BillingLocale,
}

/// A small copyable handle so binding closures can share application formatters.
#[derive(Clone, Copy)]
pub(super) struct BillingText(gui::Signal<LocalizedBilling>);

pub(super) fn provide_billing_text(labels: BillingLabels, locale: BillingLocale) -> BillingText {
    let words = BillingText(gui::Signal::new(LocalizedBilling { labels, locale }));
    gui::provide(words);
    words
}

impl BillingText {
    pub(super) fn label(self, key: &str) -> String {
        self.0
            .with(|copy| copy.labels.0.get(key).cloned().unwrap_or_else(|| key.to_owned()))
    }

    pub(super) fn message(self, template: &str, values: &[(&str, String)]) -> String {
        let template = self.label(template);
        let mut output = String::with_capacity(template.len());
        let mut rest = template.as_str();
        while let Some((before, after)) = rest.split_once('{') {
            output.push_str(before);
            let Some((name, tail)) = after.split_once('}') else {
                output.push('{');
                output.push_str(after);
                return output;
            };
            if let Some((_, value)) = values.iter().find(|(field, _)| *field == name) {
                output.push_str(value);
            } else {
                output.push('{');
                output.push_str(name);
                output.push('}');
            }
            rest = tail;
        }
        output.push_str(rest);
        output
    }

    pub(super) fn number(self, amount: f64, decimals: usize) -> String {
        self.0.with(|copy| {
            copy.locale
                .number
                .as_ref()
                .map_or_else(|| format!("{amount:.decimals$}"), |format| format(amount, decimals))
        })
    }

    pub(super) fn decimal(self, amount: f64) -> String {
        let spelling = amount.to_string();
        let decimals = spelling.split_once('.').map_or(0, |(_, fraction)| fraction.len());
        self.0.with(|copy| match &copy.locale.number {
            Some(format) => format(amount, decimals),
            None => spelling,
        })
    }

    pub(super) fn money(self, amount: f64, currency: &str) -> String {
        self.0.with(|copy| {
            copy.locale.money.as_ref().map_or_else(
                || crate::generative_ui::parts::format_money_exact(amount, currency),
                |format| format(amount, currency),
            )
        })
    }

    pub(super) fn date(self, day: i64) -> Option<String> {
        self.0.with(|copy| {
            copy.locale
                .date
                .as_ref()
                .map_or_else(|| crate::observability::parts::civil_date(day), |format| format(day))
        })
    }
}

pub(super) use primitives::radio_group::RadioGroup;

struct ChoiceModel<R, W> {
    read: R,
    write: W,
}

impl<T, R, W> primitives::listbox::Held<Option<T>> for ChoiceModel<R, W>
where
    T: 'static,
    R: Fn() -> Option<T> + 'static,
    W: Fn(T) + 'static,
{
    fn fork_policy(&self) -> primitives::listbox::HeldFork {
        primitives::listbox::HeldFork::Outside("billing selection is written by its input handlers")
    }

    fn get(&self) -> Option<T> {
        (self.read)()
    }

    fn get_untracked(&self) -> Option<T> {
        gui::untrack(&self.read)
    }

    fn set(&self, value: Option<T>) {
        if let Some(value) = value {
            (self.write)(value);
        }
    }
}

pub(super) fn radio_group<T: Clone + PartialEq + 'static>(
    read: impl Fn() -> Option<T> + 'static,
    write: impl Fn(T) + 'static,
) -> RadioGroup<T> {
    RadioGroup::new(ChoiceModel { read, write }, primitives::use_direction(None))
}

pub(super) fn radio_item<T: Clone + PartialEq + 'static>(
    group: RadioGroup<T>,
    item: shadcn::Button,
    id: T,
    disabled: impl Fn() -> bool + 'static,
) -> Div {
    group.item_bound(
        item.into_div(),
        move || id.clone(),
        gui::FocusHandle::new(),
        move || primitives::Availability::from_disabled(disabled()),
    )
}

pub(super) fn choice_card(checked: impl Fn() -> bool + Copy + 'static) -> shadcn::Button {
    let theme = use_chatcn();
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .height(Length::Auto)
        .min_height(44.0)
        .padding(10.0)
        .justify_content(Justify::Start)
        .radius(move || theme.get().radius.md)
        .border_color(move || if checked() { theme.get().fg } else { theme.get().border })
        .background(move || if checked() { theme.get().fill } else { theme.get().card })
}

pub(super) fn radio_dot(checked: impl Fn() -> bool + 'static) -> Div {
    let theme = use_chatcn();
    let checked = Rc::new(checked);
    let shown = checked.clone();
    div()
        .aria_hidden(true)
        .size(13.0)
        .flex_shrink(0.0)
        .radius(999.0)
        .border(1.0)
        .border_color(move || {
            if checked() {
                theme.get().fg
            } else {
                theme.get().border_strong
            }
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .child(show(
            move || shown(),
            move || div().size(6.0).radius(999.0).background(move || theme.get().fg),
        ))
}

pub(super) fn muted(value: impl Fn() -> String + 'static) -> gui::Text {
    let theme = use_chatcn();
    reading(value).text_color(move || theme.get().fg_muted)
}

pub(super) fn billing_error(value: impl Fn() -> String + 'static) -> Div {
    let theme = use_chatcn();
    crate::observability::parts::row(8.0)
        .role(gui::Role::Alert)
        .padding(8.0)
        .border(1.0)
        .radius(move || theme.get().radius.md)
        .border_color(move || theme.get().status.red.fg.opacity(0.4))
        .background(move || theme.get().status.red.bg)
        .child(
            gui::icon(gui::Icon::CircleAlert)
                .size(14.0)
                .aria_hidden(true)
                .text_color(move || theme.get().status.red.fg),
        )
        .child(reading(value))
}
/// A capability shown in the capability card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Capability {
    /// Capability identifier.
    pub id: String,
    /// Heading shown for the capability.
    pub title: String,
    /// Description of the capability.
    pub detail: String,
    /// Optional example the user can try.
    pub example: Option<String>,
}

use crate::observability::parts::col;
use crate::theme::use_chatcn;
use gui::{Div, div};

pub(super) fn card(name: &'static str) -> Div {
    let theme = use_chatcn();
    col(10.0)
        .named(name)
        .padding(16.0)
        .radius(move || theme.get().radius.lg)
        .border(1.0)
        .border_color(move || theme.get().border)
        .background(move || theme.get().card)
        .text_color(move || theme.get().fg)
}

pub(super) fn reading(value: impl Fn() -> String + 'static) -> gui::Text {
    let words = gui::use_context::<BillingText>();
    text_bound(move || {
        let value = value();
        match words {
            Some(words) => words.label(&value),
            None => value,
        }
    })
    .text_size(13.0)
}

pub(super) fn status_line(value: impl Fn() -> String + 'static) -> gui::Text {
    reading(value).role(gui::Role::Status).aria_live(gui::Live::Polite)
}

pub(super) fn action(
    name: &'static str,
    label: &'static str,
    handler: Option<std::rc::Rc<dyn Fn()>>,
    enabled: impl Fn() -> bool + 'static,
) -> Div {
    let exists = handler.is_some();
    let enabled = Computed::new(enabled);
    let guard = crate::evals::scores_parts::OnePress::new(move || enabled.get());
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .disabled(move || !exists || !enabled.get())
        .on_click(move |_| {
            if enabled.get()
                && let Some(handler) = &handler
            {
                guard.run(|| handler());
            }
        })
        .child(reading(move || label.to_owned()))
        .into_div()
}

pub(super) fn meter(value: impl Fn() -> Option<f64> + 'static) -> Div {
    meter_timed(value, 0.0)
}

pub(super) fn meter_timed(value: impl Fn() -> Option<f64> + 'static, ms: f32) -> Div {
    let theme = use_chatcn();
    div()
        .height(5.0)
        .radius(999.0)
        .overflow(Overflow::Hidden)
        .background(move || theme.get().inset)
        .child(
            div()
                .height(5.0)
                .radius(999.0)
                .width(pct(100.0))
                .translate_x(move || {
                    let fraction = value().filter(|value| value.is_finite()).unwrap_or_default();
                    Calc::fraction(crate::generative_ui::parts::narrow(fraction.clamp(0.0, 1.0)).mul_add(1.0, -1.0))
                })
                .transition(Properties::TRANSFORM)
                .duration_ms(move || if crate::motion::reduced() { 0.0 } else { ms })
                .ease(crate::motion::EASE_OUT)
                .background(move || theme.get().primary),
        )
}

pub(super) fn billing_rows<E: IntoElement>(
    ids: impl Fn() -> Vec<String> + 'static,
    view: impl Fn(String) -> E + 'static,
) -> Div {
    let list = gui::list::ListState::new(36.0);
    billing_rows_with(&list, ids, view)
}

pub(super) fn billing_rows_with<E: IntoElement>(
    list: &gui::list::ListState,
    ids: impl Fn() -> Vec<String> + 'static,
    view: impl Fn(String) -> E + 'static,
) -> Div {
    let ids = Computed::new(ids);
    list.fit_rows(Some(280.0));
    gui::list::virtual_each(
        list,
        move || u64::try_from(ids.with(Vec::len)).unwrap_or(u64::MAX),
        move |index| {
            ids.with(|ids| {
                usize::try_from(index)
                    .ok()
                    .and_then(|index| ids.get(index))
                    .map_or(0, |id| gui::key_of(id))
            })
        },
        move |row| {
            let index = usize::try_from(row.index_untracked()).unwrap_or(usize::MAX);
            let id = ids.with_untracked(|ids| ids.get(index).cloned()).unwrap_or_default();
            view(id)
        },
    )
}

pub(super) fn ordered_ids(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    ids.into_iter().filter(|id| seen.insert(id.clone())).collect()
}

/// Inputs and application actions for capability card.
#[non_exhaustive]
#[derive(Clone)]
pub struct CapabilityCardProps {
    labels: BillingLabels,
    locale: BillingLocale,
    title: Value<String>,
    subtitle: Value<String>,
    note: Value<String>,
    mark: Option<Element>,
    can: Value<Vec<Capability>>,
    cannot: Value<Vec<Capability>>,
    can_label: Value<String>,
    cannot_label: Value<String>,
    on_try: Option<Rc<dyn Fn(String)>>,
}

impl Default for CapabilityCardProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            title: Value::Fixed("What I can do".to_owned()),
            subtitle: Value::Fixed("".to_owned()),
            note: Value::Fixed("".to_owned()),
            mark: None,
            can: Value::Fixed(Vec::new()),
            cannot: Value::Fixed(Vec::new()),
            can_label: Value::Fixed("Can help with".to_owned()),
            cannot_label: Value::Fixed("Cannot help with".to_owned()),
            on_try: None,
        }
    }
}

impl CapabilityCardProps {
    /// Overrides the default Billing copy.
    #[must_use]
    pub fn labels(mut self, labels: BillingLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Supplies the application's locale formatters.
    #[must_use]
    pub fn locale(mut self, locale: BillingLocale) -> Self {
        self.locale = locale;
        self
    }

    /// Sets the title.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Sets the subtitle.
    #[must_use]
    pub fn subtitle<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.subtitle = value.into_value();
        self
    }

    /// Sets the note.
    #[must_use]
    pub fn note<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.note = value.into_value();
        self
    }

    /// Sets the mark.
    #[must_use]
    pub fn mark(mut self, value: Option<Element>) -> Self {
        self.mark = value;
        self
    }

    /// Sets the can.
    #[must_use]
    pub fn can<M>(mut self, value: impl IntoValue<Vec<Capability>, M>) -> Self {
        self.can = value.into_value();
        self
    }

    /// Sets the cannot.
    #[must_use]
    pub fn cannot<M>(mut self, value: impl IntoValue<Vec<Capability>, M>) -> Self {
        self.cannot = value.into_value();
        self
    }

    /// Sets the can label.
    #[must_use]
    pub fn can_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.can_label = value.into_value();
        self
    }

    /// Sets the cannot label.
    #[must_use]
    pub fn cannot_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.cannot_label = value.into_value();
        self
    }

    /// Registers the on try handler.
    #[must_use]
    pub fn on_try(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_try = Some(Rc::new(handler));
        self
    }
}

/// Mounts capability card.
#[must_use]
pub fn capability_card(props: CapabilityCardProps) -> Element {
    once::component(move || {
        let _words = provide_billing_text(props.labels, props.locale);
        let title = Computed::new(move || crate::read(&props.title));
        let subtitle = Computed::new(move || crate::read(&props.subtitle));
        let note = Computed::new(move || crate::read(&props.note));
        let mark = props.mark;
        let can = Computed::new(move || crate::read(&props.can));
        let cannot = Computed::new(move || crate::read(&props.cannot));
        let can_label = Computed::new(move || crate::read(&props.can_label));
        let cannot_label = Computed::new(move || crate::read(&props.cannot_label));
        let on_try = props.on_try;
        let try_example = on_try;
        let group = move |label: Computed<String>, items: Computed<Vec<Capability>>| {
            let try_example = try_example.clone();
            col(6.0)
                .role(gui::Role::List)
                .aria_label(move || Some(label.get()))
                .child(reading(move || label.get()).font_weight(600))
                .child(billing_rows(
                    move || ordered_ids(items.get().into_iter().map(|item| item.id)),
                    move |id| {
                        let entry = Computed::new(move || {
                            items.with(|items| items.iter().find(|item| item.id == id).cloned().unwrap_or_default())
                        });
                        let try_example = try_example.clone();
                        let has_try = try_example.is_some();
                        col(2.0)
                            .role(gui::Role::ListItem)
                            .child(reading(move || entry.with(|item| item.title.clone())).font_weight(600))
                            .child(reading(move || entry.with(|item| item.detail.clone())))
                            .child(show(move || has_try && entry.with(|item| item.example.is_some()), {
                                let try_example = try_example.clone();
                                move || {
                                    let try_example = try_example.clone();
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("capability-card-try")
                                        .on_click(move |_| {
                                            if let (Some(handler), Some(example)) =
                                                (&try_example, entry.with(|item| item.example.clone()))
                                            {
                                                handler(example);
                                            }
                                        })
                                        .child(text_bound(move || {
                                            entry.with(|item| item.example.clone().unwrap_or_default())
                                        }))
                                }
                            }))
                    },
                ))
        };
        card("capability-card")
            .max_width(620.0)
            .child(mark)
            .child(reading(move || title.get()).text_size(20.0).font_weight(600))
            .child(reading(move || subtitle.get()))
            .child(group(can_label, can))
            .child(group(cannot_label, cannot))
            .child(reading(move || note.get()))
    })
    .into_element()
}
