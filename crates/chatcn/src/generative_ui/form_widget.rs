//! Form widget: a form the agent asks the user to fill in. Each field is checked when it is left and on submit,
//! with messages that say how to fix the value; submit hands the values back once they all pass, then the form
//! becomes a read-only summary of what was sent.
//!
//! Errors appear after a field is left or submit is tried, never while typing; each is tied to its control
//! (invalid, described by the message), and the first invalid field takes focus on submit. Optional fields say so
//! in the label. Enter submits from a single-line field (not while an IME composes). While fields stream, rows are
//! reserved and submit waits. Submitting shows a spinner over the label so the button keeps its width; a failure
//! keeps the form editable and says what went wrong.

use std::collections::{BTreeMap, BTreeSet};

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, Signal, TextField, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, checkbox, input, native_select, native_select_option, textarea};

use crate::Json;
use crate::agents::parts::Latest;
use crate::generative_ui::parts::{ActionReply, Pending, block, card_of, quiet_text, release_on_change, title_text};
use crate::generative_ui::pattern::Pattern;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A field's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FieldType {
    /// One line of text.
    #[default]
    Text,
    /// A phone number.
    Tel,
    /// Several lines.
    Textarea,
    /// An email address.
    Email,
    /// A full address with a protocol.
    Url,
    /// A number, sent as one.
    Number,
    /// A date, `YYYY-MM-DD`.
    Date,
    /// One of `options`, from a list.
    Select,
    /// One of `options`, as radio buttons.
    Radio,
    /// A yes or no; required means checked.
    Checkbox,
}

impl FieldType {
    /// The kind a name gives (`"email"`), for specs.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "text" => Self::Text,
            "tel" => Self::Tel,
            "textarea" => Self::Textarea,
            "email" => Self::Email,
            "url" => Self::Url,
            "number" => Self::Number,
            "date" => Self::Date,
            "select" => Self::Select,
            "radio" => Self::Radio,
            "checkbox" => Self::Checkbox,
            _ => return None,
        })
    }

    fn single_line(self) -> bool {
        matches!(
            self,
            Self::Text | Self::Tel | Self::Email | Self::Url | Self::Number | Self::Date
        )
    }
}

/// One choice of a select or radio field.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct FieldOption {
    /// What is sent.
    pub value: String,
    /// What is shown.
    pub label: String,
    /// A line under it (radio).
    pub description: Option<String>,
}

impl FieldOption {
    /// The choice `value` shown as `label`.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
        }
    }

    setters!(description: Option<String>);
}

/// One field.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FormField {
    /// Its key in the values.
    pub name: String,
    /// Its label.
    pub label: String,
    /// Its kind.
    pub kind: FieldType,
    /// Must have a value (a checkbox: must be checked).
    pub required: bool,
    /// A line under the label.
    pub description: Option<String>,
    /// Shown in an empty field.
    pub placeholder: Option<String>,
    /// The value it starts with.
    pub default_value: Option<String>,
    /// Fewest characters.
    pub min_length: Option<usize>,
    /// Most characters.
    pub max_length: Option<usize>,
    /// The shape the whole value must have.
    pub pattern: Option<String>,
    /// What to say when it does not.
    pub pattern_message: Option<String>,
    /// Smallest number.
    pub min: Option<f64>,
    /// Largest number.
    pub max: Option<f64>,
    /// The step numbers keep.
    pub step: Option<f64>,
    /// Choices of a select or radio.
    pub options: Vec<FieldOption>,
    /// Half width: two such fields share a row.
    pub half: bool,
}

// Bounds come from data and are finite (a spec's numbers are); equality is total for them.
impl Eq for FormField {}

impl FormField {
    /// The field `name` labelled `label`, of `kind`.
    #[must_use]
    pub fn new(name: impl Into<String>, label: impl Into<String>, kind: FieldType) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            kind,
            ..Self::default()
        }
    }

    setters!(
        required: bool,
        description: Option<String>,
        placeholder: Option<String>,
        default_value: Option<String>,
        min_length: Option<usize>,
        max_length: Option<usize>,
        pattern: Option<String>,
        pattern_message: Option<String>,
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
        options: Vec<FieldOption>,
        half: bool,
    );

    /// What is wrong with `raw` and how to fix it, or `None` when it passes.
    #[must_use]
    pub fn check(&self, raw: &str) -> Option<String> {
        let v = raw.trim();
        let lower = self.label.to_lowercase();
        if v.is_empty() || (self.kind == FieldType::Checkbox && v != "true") {
            if !self.required {
                return None;
            }
            return Some(match self.kind {
                FieldType::Checkbox => "Check this to continue.".to_owned(),
                FieldType::Select | FieldType::Radio => format!("Choose {lower}."),
                _ => format!("Enter {lower}."),
            });
        }
        let len = v.chars().count();
        if let Some(n) = self.min_length.filter(|n| len < *n) {
            return Some(format!("Use at least {n} characters."));
        }
        if let Some(n) = self.max_length.filter(|n| len > *n) {
            return Some(format!("Use {n} characters or fewer."));
        }
        match self.kind {
            FieldType::Email if !is_email(v) => {
                return Some("Enter an email address like ada@example.com.".to_owned());
            }
            FieldType::Url if !is_url(v) => {
                return Some("Enter a full address that starts with https://.".to_owned());
            }
            FieldType::Date if !is_date(v) => {
                return Some("Enter a date as YYYY-MM-DD.".to_owned());
            }
            FieldType::Number => {
                let Ok(n) = v.parse::<f64>() else {
                    return Some("Enter a number.".to_owned());
                };
                let range = || match (self.min, self.max) {
                    (Some(a), Some(b)) => format!("Enter a number from {a} to {b}."),
                    (Some(a), None) => format!("Enter {a} or more."),
                    (None, Some(b)) => format!("Enter {b} or less."),
                    (None, None) => String::new(),
                };
                if self.min.is_some_and(|m| n < m) || self.max.is_some_and(|m| n > m) || !n.is_finite() {
                    return Some(range());
                }
                if let Some(step) = self.step.filter(|s| *s > 0.0) {
                    let k = (n - self.min.unwrap_or(0.0)) / step;
                    if (k - k.round()).abs() > 1e-9 {
                        return Some(format!("Use a multiple of {step}."));
                    }
                }
            }
            FieldType::Select | FieldType::Radio if !self.options.iter().any(|o| o.value == v) => {
                return Some(format!("Choose {lower}."));
            }
            _ => {}
        }
        if let Some(p) = &self.pattern {
            // A pattern that cannot be read checks nothing, rather than blocking the user.
            if let Some(false) = Pattern::parse(p).and_then(|p| p.matches(v)) {
                return Some(
                    self.pattern_message
                        .clone()
                        .unwrap_or_else(|| "Use the format shown.".to_owned()),
                );
            }
        }
        None
    }

    /// `raw` as the value sent: a number for numbers, a bool for checkboxes, else text.
    #[must_use]
    pub fn to_json(&self, raw: &str) -> Json {
        match self.kind {
            FieldType::Checkbox => Json::Bool(raw == "true"),
            FieldType::Number => raw
                .trim()
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map_or(Json::Null, Json::Number),
            _ => Json::String(raw.trim().to_owned()),
        }
    }
}

fn is_email(v: &str) -> bool {
    let Some((user, host)) = v.split_once('@') else {
        return false;
    };
    let bad = |s: &str| s.is_empty() || s.chars().any(|c| c.is_whitespace() || c == '@');
    !bad(user) && !bad(host) && host.split('.').filter(|p| !p.is_empty()).count() >= 2 && !host.ends_with('.')
}

fn is_url(v: &str) -> bool {
    let Some((scheme, rest)) = v.split_once("://") else {
        return false;
    };
    !scheme.is_empty()
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-')
        && rest
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|h| h.contains('.') || h.starts_with("localhost"))
        && !v.chars().any(char::is_whitespace)
}

fn is_date(v: &str) -> bool {
    let p: Vec<&str> = v.split('-').collect();
    let [y, m, d] = p.as_slice() else {
        return false;
    };
    let (Ok(y), Ok(m), Ok(d)) = (y.parse::<i32>(), m.parse::<u32>(), d.parse::<u32>()) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d) && v.len() == 10
}

/// Where a form stands.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum FormStatus {
    /// Being filled in.
    #[default]
    Editing,
    /// Sent; waiting for the app.
    Submitting,
    /// Sent: a read-only summary.
    Submitted,
    /// Dismissed.
    Cancelled,
}

/// The values a form sends: field name to value.
pub type FormValues = BTreeMap<String, Json>;

/// What a form widget shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FormWidgetProps {
    /// The heading.
    pub title: Option<String>,
    /// A line under it.
    pub description: Option<String>,
    /// The fields.
    pub fields: Vec<FormField>,
    /// The submit verb ("Send to agent" by default).
    pub submit_label: Option<String>,
    /// The cancel verb ("Not now" by default).
    pub cancel_label: Option<String>,
    /// Controlled status, for a form restored from history; the form's own when `None`.
    pub status: Option<FormStatus>,
    /// The values a restored form sent.
    pub values: Option<FormValues>,
    /// Fields still arriving: rows reserved and submit held.
    pub streaming: bool,
    /// Rows reserved while fields stream.
    pub expected_fields: Option<usize>,
    /// An error from the app, shown over the buttons.
    pub error: Option<String>,
    /// Nothing can be edited or sent.
    pub disabled: bool,
    /// Gets the values (only valid ones) and the reply to answer with: `done` turns the form into its summary,
    /// `failed` keeps it editable with the message.
    pub on_submit: Option<Callback<(FormValues, ActionReply)>>,
    /// Dismissed. Shows the cancel button.
    pub on_cancel: Option<Callback<()>>,
}

impl FormWidgetProps {
    /// A form of `fields`.
    #[must_use]
    pub fn new(fields: Vec<FormField>) -> Self {
        Self {
            fields,
            ..Self::default()
        }
    }

    setters!(
        title: Option<String>,
        description: Option<String>,
        fields: Vec<FormField>,
        submit_label: Option<String>,
        cancel_label: Option<String>,
        status: Option<FormStatus>,
        values: Option<FormValues>,
        streaming: bool,
        expected_fields: Option<usize>,
        error: Option<String>,
        disabled: bool,
    );

    /// Set [`on_submit`](Self::on_submit): `f(values, reply)`.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(FormValues, ActionReply) + 'static) -> Self {
        self.on_submit = Some(Callback::new(move |(v, r)| f(v, r)));
        self
    }

    /// Set [`on_cancel`](Self::on_cancel).
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }
}

/// What the form shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum View {
    Form,
    Sent,
    Dismissed,
}

/// A form widget showing `props` (a value, or a closure).
pub fn form_widget<M>(props: impl IntoValue<FormWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let values: Signal<BTreeMap<String, String>> = Signal::new(BTreeMap::new());
        let touched: Signal<BTreeSet<String>> = Signal::new(BTreeSet::new());
        let attempted = Signal::new(false);
        // The field submit asks to take focus; that field's row moves focus there and clears it.
        let focus_to: Signal<Option<String>> = Signal::new(None);
        let pending = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let own: Signal<FormStatus> = Signal::new(FormStatus::Editing);
        let sent: Signal<FormValues> = Signal::new(FormValues::new());
        // Values and touches of fields that left the spec are dropped.
        let _prune = gui::watch(
            move || data.with(|p| p.fields.iter().map(|f| f.name.clone()).collect::<Vec<_>>()),
            move |names: &Vec<String>, _| {
                if values.with_untracked(|v| v.keys().any(|k| !names.contains(k))) {
                    values.update(|v| v.retain(|k, _| names.contains(k)));
                }
                if touched.with_untracked(|t| t.iter().any(|k| !names.contains(k))) {
                    touched.update(|t| t.retain(|k| names.contains(k)));
                }
            },
        );
        // The app's answer moves the form on: done to its summary, failed back to editing with the message.
        let _answer = gui::watch(
            move || pending.get(),
            move |p: &Pending, _| match p {
                Pending::Done(_) => own.set(FormStatus::Submitted),
                Pending::Failed(_) => own.set(FormStatus::Editing),
                Pending::Busy(_) => own.set(FormStatus::Submitting),
                // A request let go (the controlled status changed): editable again.
                Pending::Idle => own.set(FormStatus::Editing),
            },
        );
        release_on_change(move || data.with(|p| p.status.clone()), pending);
        let status = move || data.with(|p| p.status.clone()).unwrap_or_else(|| own.get());
        // An unanswered submit holds the form even when the caller controls its status.
        let busy = move || status() == FormStatus::Submitting || matches!(pending.get(), Pending::Busy(_));
        let locked = move || data.with(|p| p.disabled || p.streaming) || busy();
        let raw = move |f: &FormField| {
            values
                .with(|v| v.get(&f.name).cloned())
                .or_else(|| f.default_value.clone())
                .unwrap_or_default()
        };
        let submit = move || {
            if gui::untrack(locked) || gui::untrack(|| status() != FormStatus::Editing) {
                return;
            }
            attempted.set(true);
            let fields = gui::untrack(|| data.with(|p| p.fields.clone()));
            let first_bad = gui::untrack(|| fields.iter().find(|f| f.check(&raw(f)).is_some()).cloned());
            if let Some(bad) = first_bad {
                focus_to.set(Some(bad.name));
                return;
            }
            let out: FormValues =
                gui::untrack(|| fields.iter().map(|f| (f.name.clone(), f.to_json(&raw(f)))).collect());
            sent.set(out.clone());
            match latest.now(|p| p.on_submit.clone()) {
                Some(cb) => {
                    let reply = ActionReply::start(pending, attempts);
                    let _ = cb.call((out, reply));
                }
                None => own.set(FormStatus::Submitted),
            }
        };
        let cancel = move || {
            if gui::untrack(busy) {
                return;
            }
            own.set(FormStatus::Cancelled);
            if let Some(cb) = latest.now(|p| p.on_cancel.clone()) {
                let _ = cb.call(());
            }
        };
        let view = move || match status() {
            FormStatus::Editing | FormStatus::Submitting => View::Form,
            FormStatus::Submitted => View::Sent,
            FormStatus::Cancelled => View::Dismissed,
        };
        let shown_error = move || {
            data.with(|p| p.error.clone()).or_else(|| match pending.get() {
                Pending::Failed(m) => Some(m),
                _ => None,
            })
        };
        let form = move || {
            let rows = each(
                move || data.with(|p| p.fields.clone()),
                |f: &FormField| f.name.clone(),
                move |row| field_row(c, row, values, touched, attempted, focus_to, locked, submit),
            );
            div()
                .named("form-widget-form")
                .role(Role::Form)
                .aria_label(move || data.with(|p| p.title.clone()))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(14.0)
                .child(
                    div()
                        .named("form-widget-fields")
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(14.0)
                        .child(rows)
                        .child(each(
                            move || {
                                data.with(|p| {
                                    let want = p.expected_fields.unwrap_or(0);
                                    if p.streaming {
                                        (p.fields.len()..want).collect::<Vec<_>>()
                                    } else {
                                        Vec::new()
                                    }
                                })
                            },
                            |i| *i,
                            move |_| {
                                div()
                                    .named("form-widget-reserved")
                                    .width(pct(100.0))
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(8.0)
                                    .child(block(c, Some(120.0), 12.0))
                                    .child(block(c, None, 36.0))
                            },
                        )),
                )
                .child(show(
                    move || shown_error().is_some(),
                    move || {
                        div()
                            .named("form-widget-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .gap(8.0)
                            .align_items(Align::Center)
                            .text_size(13.0)
                            .text_color(move || c.get().status.red.fg)
                            .child(icon(gui::Icon::CircleAlert).size(14.0).aria_hidden(true))
                            .child(text_bound(move || shown_error().unwrap_or_default()))
                    },
                ))
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .justify_content(Justify::End)
                        .child(show(
                            move || data.with(|p| p.on_cancel.is_some()),
                            move || {
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .named("form-widget-cancel")
                                    .into_div()
                                    .disabled(busy)
                                    .child(text_bound(move || {
                                        data.with(|p| p.cancel_label.clone().unwrap_or_else(|| "Not now".to_owned()))
                                    }))
                                    .on_click(move |_| cancel())
                            },
                        ))
                        .child(
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("form-widget-submit")
                                .into_div()
                                .position(Position::Relative)
                                .aria_label(move || {
                                    Some(
                                        data.with(|p| {
                                            p.submit_label.clone().unwrap_or_else(|| "Send to agent".to_owned())
                                        }),
                                    )
                                })
                                .unavailable(locked)
                                .child(
                                    text_bound(move || {
                                        data.with(|p| {
                                            p.submit_label.clone().unwrap_or_else(|| "Send to agent".to_owned())
                                        })
                                    })
                                    .opacity(move || if busy() { 0.0 } else { 1.0 }),
                                )
                                .child(show(busy, move || {
                                    div()
                                        .position(Position::Absolute)
                                        .inset(0.0)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .justify_content(Justify::Center)
                                        .child(shadcn::spinner().size(14.0))
                                }))
                                .on_click(move |_| submit()),
                        ),
                )
        };
        card_of(c, "form-widget", || false, 16.0)
            // Its fields still streaming in (`aria-busy`).
            .aria_busy(move || data.with(|p| p.streaming))
            .gap(14.0)
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(2.0)
                    .child(show(
                        move || data.with(|p| p.title.is_some()),
                        move || {
                            title_text(c, "form-widget-title", move || {
                                data.with(|p| p.title.clone().unwrap_or_default())
                            })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.description.is_some()),
                        move || {
                            quiet_text(c, "form-widget-description", move || {
                                data.with(|p| p.description.clone().unwrap_or_default())
                            })
                        },
                    )),
            )
            .child(dynamic_view(view, move |v: &View| match v {
                View::Form => form().into_element(),
                View::Sent => summary(c, data, sent).into_element(),
                View::Dismissed => div()
                    .named("form-widget-dismissed")
                    .role(Role::Status)
                    .display(Display::Flex)
                    .gap(8.0)
                    .align_items(Align::Center)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
                    .child(icon(gui::Icon::X).size(14.0).aria_hidden(true))
                    .child(gui::text("Dismissed. Nothing was sent."))
                    .into_element(),
            }))
    })
    .into_element()
}

/// One field: its label (with Optional), the control, and the error once it is left or submit was tried.
#[expect(
    clippy::too_many_arguments,
    reason = "the form's shared state, passed down as signals"
)]
fn field_row(
    c: ChatcnHandle,
    row: gui::component::Row<FormField, String>,
    values: Signal<BTreeMap<String, String>>,
    touched: Signal<BTreeSet<String>>,
    attempted: Signal<bool>,
    focus_to: Signal<Option<String>>,
    locked: impl Fn() -> bool + Copy + 'static,
    submit: impl Fn() + Copy + 'static,
) -> Div {
    let name = row.key();
    let start = row.with_item(|f| {
        values
            .with_untracked(|v| v.get(&f.name).cloned())
            .or_else(|| f.default_value.clone())
            .unwrap_or_default()
    });
    let value = Signal::new(start.clone());
    let field = TextField::new(start);
    // Submit asked this field to take focus: it does, and the ask is spent.
    let _focus = {
        let name = name.clone();
        gui::watch(
            move || focus_to.with(|f| f.as_deref() == Some(name.as_str())),
            move |mine: &bool, _| {
                if *mine {
                    field.focus.focus();
                    focus_to.set(None);
                }
            },
        )
    };
    // The value lands in the form's map; a text box's text flows into `value`.
    let _store = {
        let name = name.clone();
        gui::watch(
            move || value.get(),
            move |v: &String, _| {
                values.update(|m| {
                    m.insert(name.clone(), v.clone());
                })
            },
        )
    };
    let _typed = gui::watch(move || field.text(), move |t: &String, _| value.set(t.clone()));
    // Left: from here on its error shows.
    let _left = gui::watch(
        move || field.focus.is_focused(),
        move |on: &bool, _| {
            if !*on {
                touched.update(|t| {
                    t.insert(name.clone());
                });
            }
        },
    );
    let error = move || {
        let shown = attempted.get() || touched.with(|t| row.with_item(|f| t.contains(&f.name)));
        if !shown {
            return None;
        }
        let v = value.get();
        row.with_item(|f| f.check(&v))
    };
    let label = move || {
        row.with_item(|f| {
            if f.required || f.kind == FieldType::Checkbox {
                f.label.clone()
            } else {
                format!("{} (optional)", f.label)
            }
        })
    };
    let control = dynamic_view(
        move || row.with_item(|f| (f.kind, f.options.clone())),
        move |(kind, options): &(FieldType, Vec<FieldOption>)| {
            let invalid = move || error().is_some();
            let described = move || error().unwrap_or_default();
            match kind {
                FieldType::Checkbox => div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(
                        checkbox()
                            .checked(move || {
                                if value.get() == "true" {
                                    shadcn::CheckedState::Checked
                                } else {
                                    shadcn::CheckedState::Unchecked
                                }
                            })
                            .on_change(move |on: bool| {
                                value.set(if on { "true".to_owned() } else { String::new() });
                            })
                            .disabled(locked)
                            .class(move |d| {
                                d.named("form-widget-checkbox")
                                    .aria_label(Some(label()))
                                    .aria_invalid(invalid)
                            }),
                    )
                    .child(text_bound(label).text_size(13.0))
                    .into_element(),
                FieldType::Select => {
                    let mut entries = vec![native_select_option("", "Choose\u{2026}")];
                    entries.extend(options.iter().map(|o| native_select_option(&o.value, &o.label)));
                    native_select(entries)
                        .value(move || value.get())
                        .on_change(move |v: String| value.set(v))
                        .class(move |d, chevron| {
                            (
                                d.named("form-widget-select")
                                    .aria_label(Some(label()))
                                    .aria_invalid(invalid)
                                    .width(pct(100.0)),
                                chevron,
                            )
                        })
                        .into_element()
                }
                FieldType::Radio => {
                    let now = value.get_untracked();
                    let mut group = shadcn::radio_group()
                        .named("form-widget-radio")
                        .on_change(move |v: Option<String>| value.set(v.unwrap_or_default()))
                        .disabled(locked);
                    if !now.is_empty() {
                        group = group.default_value(now);
                    }
                    for o in options {
                        let (l, d) = (o.label.clone(), o.description.clone());
                        group = group.item(o.value.clone(), move |control, _| {
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Start)
                                .gap(8.0)
                                .child(control)
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .child(gui::text(l.clone()).text_size(13.0))
                                        .children(d.clone().map(|d| {
                                            gui::text(d).text_size(12.0).text_color(move || c.get().fg_muted)
                                        })),
                                )
                        });
                    }
                    div()
                        .role(Role::RadioGroup)
                        .aria_label(Some(label()))
                        .aria_invalid(invalid)
                        .child(group)
                        .into_element()
                }
                FieldType::Textarea => textarea()
                    .named("form-widget-textarea")
                    .field(field)
                    .disabled(locked)
                    .placeholder(move || row.with_item(|f| f.placeholder.clone().unwrap_or_default()))
                    .map(move |t| t.aria_label(label()).aria_invalid(invalid).aria_description(described))
                    .into_element(),
                _ => input()
                    .named("form-widget-input")
                    .field(field)
                    .disabled(locked)
                    .placeholder(move || row.with_item(|f| f.placeholder.clone().unwrap_or_default()))
                    .map(move |t| {
                        t.aria_label(label())
                            .aria_invalid(invalid)
                            .aria_description(described)
                            .on_key_down(move |ev| {
                                let composing = field.edit.with_untracked(|e| e.preedit().is_some());
                                if ev.is(gui::NamedKey::Enter) && !composing && row.with_item(|f| f.kind.single_line())
                                {
                                    submit();
                                    true
                                } else {
                                    false
                                }
                            })
                    })
                    .into_element(),
            }
        },
    );
    div()
        .named("form-widget-field")
        .flex_grow(1.0)
        .min_width(180.0)
        .flex_basis(move || {
            if row.with_item(|f| f.half) {
                pct(40.0)
            } else {
                pct(100.0)
            }
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(show(
            move || row.with_item(|f| f.kind != FieldType::Checkbox),
            move || {
                text_bound(label)
                    .named("form-widget-label")
                    .aria_hidden(true)
                    .text_size(13.0)
                    .font_weight(500)
            },
        ))
        .child(show(
            move || row.with_item(|f| f.description.is_some()),
            move || {
                text_bound(move || row.with_item(|f| f.description.clone().unwrap_or_default()))
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(control)
        .child(show(
            move || error().is_some(),
            move || {
                text_bound(move || error().unwrap_or_default())
                    .named("form-widget-field-error")
                    .text_size(12.0)
                    .text_color(move || c.get().status.red.fg)
            },
        ))
}

/// What was sent, read-only: one line per field.
fn summary(c: ChatcnHandle, data: Computed<FormWidgetProps>, sent: Signal<FormValues>) -> Div {
    let shown = move || data.with(|p| p.values.clone()).unwrap_or_else(|| sent.get());
    div()
        .named("form-widget-summary")
        .role(Role::Status)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .align_items(Align::Center)
                .text_size(13.0)
                .text_color(move || c.get().status.green.fg)
                .child(icon(gui::Icon::CircleCheck).size(14.0).aria_hidden(true))
                .child(gui::text("Sent to the agent")),
        )
        .child(each(
            move || data.with(|p| p.fields.clone()),
            |f: &FormField| f.name.clone(),
            move |row| {
                div()
                    .named("form-widget-summary-row")
                    .display(Display::Flex)
                    .gap(12.0)
                    .text_size(13.0)
                    .child(
                        text_bound(move || row.with_item(|f| f.label.clone()))
                            .width(160.0)
                            .flex_shrink(0.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(text_bound(move || {
                        let v = row.with_item(|f| shown().get(&f.name).cloned());
                        row.with_item(|f| shown_value(f, v.as_ref()))
                    }))
            },
        ))
}

/// A sent value as the summary writes it.
fn shown_value(f: &FormField, v: Option<&Json>) -> String {
    match (f.kind, v) {
        (_, None | Some(Json::Null)) => "\u{2014}".to_owned(),
        (FieldType::Checkbox, Some(Json::Bool(b))) => if *b { "Yes" } else { "No" }.to_owned(),
        (FieldType::Select | FieldType::Radio, Some(Json::String(s))) => f
            .options
            .iter()
            .find(|o| &o.value == s)
            .map_or_else(|| s.clone(), |o| o.label.clone()),
        (_, Some(Json::String(s))) if s.is_empty() => "\u{2014}".to_owned(),
        (_, Some(Json::String(s))) => s.clone(),
        (_, Some(other)) => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_say_how_to_fix_the_value() {
        let email = FormField::new("owner", "Owner email", FieldType::Email).required(true);
        assert_eq!(email.check("").as_deref(), Some("Enter owner email."));
        assert_eq!(
            email.check("ada@").as_deref(),
            Some("Enter an email address like ada@example.com.")
        );
        assert_eq!(email.check("ada@example.com"), None);
        let project = FormField::new("p", "Project", FieldType::Text)
            .pattern(Some("[a-z0-9-]{3,40}".to_owned()))
            .pattern_message(Some("Use 3 to 40 lowercase letters, digits or dashes.".to_owned()));
        assert!(project.check("Bad Name").is_some());
        assert_eq!(project.check(""), None, "optional and empty passes");
        let n = FormField::new("n", "Seats", FieldType::Number)
            .min(Some(1.0))
            .max(Some(10.0))
            .step(Some(1.0));
        assert_eq!(n.check("12").as_deref(), Some("Enter a number from 1 to 10."));
        assert_eq!(n.check("2.5").as_deref(), Some("Use a multiple of 1."));
        assert_eq!(n.to_json("3"), serde_json::json!(3.0));
        let d = FormField::new("d", "Date", FieldType::Date);
        assert!(d.check("2026-02-30").is_some());
        assert_eq!(d.check("2028-02-29"), None);
        let agree = FormField::new("a", "Agree", FieldType::Checkbox).required(true);
        assert_eq!(agree.check("").as_deref(), Some("Check this to continue."));
        let u = FormField::new("u", "Site", FieldType::Url);
        assert!(u.check("example.com").is_some());
        assert_eq!(u.check("https://example.com/x"), None);
    }
}
