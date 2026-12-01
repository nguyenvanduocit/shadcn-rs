//! Form (`ui/form`): the parts shadcn lays a validated field out with: an
//! item holding a label, the control, a description and the message.
//!
//! The state behind them is `primitives::form` (ADR-0025): a [`FormField`]
//! holds one control's state, its rule and the errors last found; [`Checks`]
//! says which events check it; [`form_submit`] checks every field as a
//! submit does, [`form_reset`] puts every value back and [`form_data`] is
//! what the form sends. They are re-exported here, as every shadcn module
//! re-exports the primitive types its parts take, so an application depends
//! on `shadcn` alone.

use gui::element::Node;
use gui::prelude::*;
use gui::{Div, div, text};

pub use primitives::form::{
    Checks, FormData, FormEntry, FormField, FormValue, OnChange, Submit, Unset, form_data, form_reset, form_submit,
};

use crate::label::label;

pub(crate) fn bind_field(field: gui::TextField, value: gui::component::once::UseModel<String>) {
    gui::watch(move || field.text(), move |text, _| value.set(text.clone()));
    gui::watch(
        move || value.get(),
        move |text, _| {
            if let Some(text) = text
                && field.edit.with_untracked(|edit| edit.text() != *text)
            {
                field.set_text(text.clone());
            }
        },
    );
}

/// Apply the builder's styling to its mounted typed layout.
pub(crate) fn with_style_from(mut node: Div, mut builder: Div) -> Div {
    let (style, bindings) = node.style_and_bindings();
    let (given, given_bindings) = builder.style_and_bindings();
    *style = std::mem::take(given);
    if let (Some(bindings), Some(given)) = (bindings, given_bindings) {
        *bindings = std::mem::take(given);
    }
    node
}

/// A property retained by a form-control builder until its node is built.
#[derive(Clone)]
pub(crate) struct Prop<T>(pub gui::value::Value<T>);

impl<T> Prop<T> {
    pub(crate) fn fixed(value: T) -> Self {
        Self(gui::value::Value::Fixed(value))
    }
}

impl<T: 'static> Prop<T> {
    pub(crate) fn map<U>(&self, f: impl Fn(&T) -> U + 'static) -> Prop<U> {
        match &self.0 {
            gui::value::Value::Fixed(value) => Prop::fixed(f(value)),
            gui::value::Value::Bound(read) => {
                let read = read.clone();
                Prop(gui::value::Value::Bound(std::rc::Rc::new(move || f(&read()))))
            }
        }
    }
}
impl<T: Clone> Prop<T> {
    pub(crate) fn get(&self) -> T {
        match &self.0 {
            gui::value::Value::Fixed(v) => v.clone(),
            gui::value::Value::Bound(f) => f(),
        }
    }
}

/// Read the displayed value and deliver edit requests through the owner's bind.
pub(crate) fn control_model<T, V>(
    bind: gui::Bind<T>,
    supplied: Option<Prop<V>>,
    display: impl Fn(Option<T>) -> V + 'static,
) -> (gui::Computed<V>, gui::Callback<T>)
where
    T: Clone + PartialEq + 'static,
    V: Clone + PartialEq + 'static,
{
    if let Some(prop) = supplied {
        let shown = gui::Computed::new(move || prop.get());
        let request = gui::Callback::new(move |next: T| {
            if gui::untracked(|| shown.get()) != display(Some(next.clone())) {
                bind.emit(next);
            }
        });
        (shown, request)
    } else {
        let model = gui::component::once::use_model(bind);
        (
            gui::Computed::new(move || display(model.get())),
            gui::Callback::new(move |next| model.set(next)),
        )
    }
}

impl Prop<String> {
    pub(crate) fn text(self) -> gui::Text {
        match self.0 {
            gui::value::Value::Fixed(value) => text(value),
            gui::value::Value::Bound(read) => gui::text_bound(move || read()),
        }
    }
}

impl<T> gui::value::IntoValue<T, Prop<T>> for Prop<T> {
    fn into_value(self) -> gui::value::Value<T> {
        self.0
    }
}

/// A date field whose full-width trigger opens a calendar and shows the selected day.
#[must_use]
pub fn date_picker(model: impl Into<gui::Model<Option<crate::CalendarDate>>>) -> DatePicker {
    DatePicker {
        model: model.into(),
        today: None,
    }
}

/// Configures a calendar presented from a date-entry trigger.
pub struct DatePicker {
    model: gui::Model<Option<crate::CalendarDate>>,
    today: Option<Prop<crate::CalendarDate>>,
}

impl DatePicker {
    /// Supplies the date the picker treats as today.
    #[must_use]
    pub fn today<M>(mut self, today: impl gui::value::IntoValue<crate::CalendarDate, M>) -> Self {
        self.today = Some(Prop(today.into_value()));
        self
    }
}

impl IntoElement for DatePicker {
    fn into_element(self) -> gui::Element {
        let model = self.model;
        gui::component::once::component(move || {
            let open = gui::Signal::new(false);
            let calendar = crate::calendar()
                .model(model.clone())
                .on_change(move |_| open.set(false));
            let calendar = match self.today {
                Some(today) => calendar.today(today),
                None => calendar,
            };
            crate::popover(
                crate::button(crate::ButtonVariant::Outline, crate::ButtonSize::Default)
                    .width(pct(100.0))
                    .justify_content(Justify::Between)
                    .font_weight(400)
                    .child(gui::text_bound(move || {
                        model.get().map_or_else(
                            || "Pick a date".to_owned(),
                            |day| format!("{} {}, {}", day.month_name(), day.day(), day.year()),
                        )
                    }))
                    .child(gui::icon(gui::Icon::Calendar)),
                |panel| {
                    panel
                        .side(gui::Side::Bottom)
                        .align(gui::SideAlign::Start)
                        .width(Length::Auto)
                        .overflow(Overflow::Hidden)
                        .padding(0.0)
                        .child(calendar)
                },
            )
            .width(pct(100.0))
            .open(open)
        })
        .into_element()
    }
}

/// One field of a form: its parts stacked.
#[must_use]
pub fn form_item() -> Div {
    div().named("form-item").display(Display::Grid).gap(8.0)
}

/// The field's name, destructive while it is `invalid`.
#[must_use]
pub fn form_label<N, M>(
    name: impl gui::value::IntoValue<String, N>,
    invalid: impl gui::value::IntoValue<bool, M>,
) -> Div {
    let t = crate::use_theme();
    let invalid = Prop(invalid.into_value());
    label(name)
        .named("form-label")
        .text_color(move || invalid.get().then(|| t.color(crate::theme::ColorRole::Destructive)))
}

/// A control a form marks `invalid` (`FormControl`'s `aria-invalid`).
pub trait FormControl: Sized {
    /// Marked as `aria-invalid` marks it: a destructive border, and a
    /// destructive ring while focused.
    #[must_use]
    fn invalid<M>(self, invalid: impl gui::value::IntoValue<bool, M>) -> Self;
}

impl<K> FormControl for Node<K> {
    fn invalid<M>(self, invalid: impl gui::value::IntoValue<bool, M>) -> Self {
        let invalid = Prop(invalid.into_value());
        if matches!(invalid.0, gui::value::Value::Fixed(false)) {
            return self.aria_invalid(false);
        }
        let theme = crate::use_theme();
        self.aria_invalid(invalid.clone()).with_interaction(move |mut node, i| {
            let (style, bindings) = node.style_and_bindings();
            let style = style.clone();
            let bindings = bindings.cloned().unwrap_or_default();
            let original = gui::Computed::new(move || {
                let mut style = style.clone();
                bindings.apply_to(&mut style);
                (style.border_color, style.ring)
            });
            let border = invalid.clone();
            node.border_color(move || {
                if border.get() {
                    Some(theme.color(crate::theme::ColorRole::Destructive))
                } else {
                    original.get().0
                }
            })
            .ring(move || {
                if invalid.get() && i.focus_visible() {
                    let t = theme.colors();
                    Some(Ring::new(3.0, t.destructive.opacity(if t.dark { 0.4 } else { 0.2 })))
                } else {
                    original.get().1
                }
            })
        })
    }
}

impl FormControl for crate::input::Input {
    fn invalid<M>(self, invalid: impl gui::value::IntoValue<bool, M>) -> Self {
        let invalid = Prop(invalid.into_value());
        self.map(move |el| el.invalid(invalid.clone()))
    }
}

impl FormControl for crate::checkbox::Checkbox {
    fn invalid<M>(self, invalid: impl gui::value::IntoValue<bool, M>) -> Self {
        let invalid = Prop(invalid.into_value());
        self.class(move |el| el.invalid(invalid.clone()))
    }
}

/// `control` (an input, a textarea, a select trigger, a checkbox) marked
/// `invalid` as `aria-invalid` marks it.
#[must_use]
pub fn form_control<C: FormControl, M>(control: C, invalid: impl gui::value::IntoValue<bool, M>) -> C {
    control.invalid(invalid)
}

/// Help text under the control.
#[must_use]
pub fn form_description<M>(description: impl gui::value::IntoValue<String, M>) -> Div {
    let t = crate::use_theme();
    div()
        .named("form-description")
        .text_color(move || t.colors().muted_foreground)
        .text_size(14.0)
        .line_height(20.0)
        .child(Prop(description.into_value()).text())
}

/// The field's error, when it has one.
#[must_use]
pub fn form_message<M>(error: impl gui::value::IntoValue<Option<String>, M>) -> gui::Element {
    match error.into_value() {
        gui::value::Value::Fixed(error) => message(error.as_deref()).into_element(),
        gui::value::Value::Bound(read) => {
            gui::component::dynamic_view(move || read(), |e| message(e.as_deref())).into_element()
        }
    }
}

fn message(error: Option<&str>) -> Option<Div> {
    let t = crate::use_theme();
    error.map(|e| {
        div()
            .named("form-message")
            .text_color(move || t.color(crate::theme::ColorRole::Destructive))
            .text_size(14.0)
            .line_height(20.0)
            .child(text(e))
    })
}

/// The messages of the checks that fail.
pub fn failing(checks: &[(bool, &str)]) -> Vec<String> {
    checks
        .iter()
        .filter(|(ok, _)| !ok)
        .map(|(_, message)| (*message).to_owned())
        .collect()
}

/// Report a missing text value, ignoring surrounding whitespace.
#[must_use]
pub fn required(value: &str, message: &str) -> Vec<String> {
    min_len(value.trim(), 1, message)
}

/// Report text shorter than `minimum` Unicode scalar values.
#[must_use]
pub fn min_len(value: &str, minimum: usize, message: &str) -> Vec<String> {
    if value.chars().count() < minimum {
        vec![message.to_owned()]
    } else {
        Vec::new()
    }
}

/// Validate an email address using the form demos' email rule.
#[must_use]
pub fn email(value: &str, message: &str) -> Vec<String> {
    if is_email(value) {
        Vec::new()
    } else {
        vec![message.to_owned()]
    }
}

/// An address zod's and valibot's `email()` accept: a dot-free-edged local
/// part, `@`, and dotted labels ending in a TLD of two letters or more.
#[must_use]
pub fn is_email(v: &str) -> bool {
    let Some((local, domain)) = v.rsplit_once('@') else {
        return false;
    };
    let local_ok = !local.is_empty()
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local.chars().all(|c| c.is_ascii_alphanumeric() || "_'+-.".contains(c));
    let labels: Vec<&str> = domain.split('.').collect();
    let domain_ok = labels.len() >= 2
        && labels.iter().all(|l| {
            l.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        && labels
            .last()
            .is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()));
    local_ok && domain_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validators_return_the_field_messages() {
        assert_eq!(required("  ", "required"), ["required"]);
        assert!(required("  x ", "required").is_empty());
        assert_eq!(min_len("é", 2, "short"), ["short"]);
        assert!(min_len("éx", 2, "short").is_empty());
        assert!(email("ada@example.com", "email").is_empty());
        for address in ["ada", "ada@example", "a..b@example.com", "@example.com"] {
            assert_eq!(email(address, "email"), ["email"]);
        }
    }
}
