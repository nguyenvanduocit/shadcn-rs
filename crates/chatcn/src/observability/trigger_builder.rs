//! Edit an event rule and evaluate it against a sample payload.

use gui::component::{
    each,
    once::{component, use_model},
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Effect, Element, Live, Model, Role, Signal, div, text, text_bound};

use super::parts::{col, panel, row};
use crate::theme::use_chatcn;
use crate::{Json, read};

/// A payload field offered to a filter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriggerField {
    /// Dot-separated path into the event payload.
    pub path: String,
    /// Label presented in the editor.
    pub label: String,
}

/// An event with a representative payload.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriggerEventType {
    /// Stable identifier within its list.
    pub id: String,
    /// Label presented in the editor.
    pub label: String,
    /// Source that emits the event, when supplied.
    pub source: Option<String>,
    /// Payload fields available to predicates.
    pub fields: Vec<TriggerField>,
    /// Payload shown before the operator edits the test event.
    pub sample: Json,
}

/// An agent available to the rule.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriggerAgent {
    /// Stable identifier within its list.
    pub id: String,
    /// Display name of the agent.
    pub name: String,
    /// Additional description of the agent.
    pub detail: Option<String>,
}

/// A test applied to the selected field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriggerOperator {
    /// The field equals the operand.
    #[default]
    Is,
    /// The field does not equal the operand.
    IsNot,
    /// The field contains the operand.
    Contains,
    /// The numeric field exceeds the operand.
    GreaterThan,
    /// The numeric field is below the operand.
    LessThan,
    /// The field is present and non-null.
    Exists,
}

impl TriggerOperator {
    const OPTIONS: [(&'static str, &'static str, Self); 6] = [
        ("is", "is", Self::Is),
        ("is-not", "is not", Self::IsNot),
        ("contains", "contains", Self::Contains),
        ("gt", "is greater than", Self::GreaterThan),
        ("lt", "is less than", Self::LessThan),
        ("exists", "exists", Self::Exists),
    ];

    fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(_, _, op)| *op == self)
            .map_or("is", |(key, _, _)| key)
    }
}

/// A predicate on one field. The id preserves the editor across rule changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TriggerFilter {
    /// Stable identifier within its list.
    pub id: u64,
    /// Dot-separated path into the event payload.
    pub path: String,
    /// Comparison to apply.
    pub operator: TriggerOperator,
    /// Right-hand operand as entered.
    pub value: String,
}

/// The rule applied to incoming events.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriggerRule {
    /// Event type that activates the rule.
    pub event_id: String,
    /// Predicates that must all pass.
    pub filters: Vec<TriggerFilter>,
    /// Agent to run when the predicates pass.
    pub agent_id: String,
    /// Template expanded from the event payload.
    pub input: String,
}

fn at_path<'a>(payload: &'a Json, path: &str) -> Option<&'a Json> {
    if path.is_empty() {
        return None;
    }
    path.split('.').try_fold(payload, |value, part| match value {
        Json::Array(items) => items.get(part.parse::<usize>().ok()?),
        Json::Object(fields) => fields.get(part),
        _ => None,
    })
}

fn words(value: &Json) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

/// Test a field against a predicate. A list matches if any of its items match.
#[must_use]
pub fn evaluate_filter(filter: &TriggerFilter, payload: &Json) -> bool {
    let Some(value) = at_path(payload, &filter.path) else {
        return false;
    };
    let matches = |value: &Json| match filter.operator {
        TriggerOperator::Is | TriggerOperator::IsNot => words(value) == filter.value,
        TriggerOperator::Contains => words(value).contains(&filter.value),
        TriggerOperator::GreaterThan | TriggerOperator::LessThan => {
            let left = value.as_f64().or_else(|| value.as_str()?.parse::<f64>().ok());
            left.zip(filter.value.parse::<f64>().ok()).is_some_and(|(left, right)| {
                if filter.operator == TriggerOperator::GreaterThan {
                    left > right
                } else {
                    left < right
                }
            })
        }
        TriggerOperator::Exists => !value.is_null(),
    };
    let matched = match (value, filter.operator) {
        (Json::Array(items), TriggerOperator::Is | TriggerOperator::IsNot | TriggerOperator::Contains) => {
            items.iter().any(matches)
        }
        _ => matches(value),
    };
    if filter.operator == TriggerOperator::IsNot {
        !matched
    } else {
        matched
    }
}

/// Replace payload paths in double braces. Unresolved placeholders stay visible.
#[must_use]
pub fn render_input(input: &str, payload: &Json) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some((before, placeholder)) = rest.split_once("{{") {
        let Some((path, after)) = placeholder.split_once("}}") else {
            break;
        };
        out.push_str(before);
        if let Some(value) = at_path(payload, path.trim()) {
            out.push_str(&words(value));
        } else {
            out.push_str("{{");
            out.push_str(path);
            out.push_str("}}");
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Inputs to a trigger editor.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct TriggerBuilderProps {
    /// Available event types.
    pub events: Vec<TriggerEventType>,
    /// Agents available to run.
    pub agents: Vec<TriggerAgent>,
    /// Lock rule editing while keeping the test event editable.
    pub read_only: bool,
}

impl TriggerBuilderProps {
    setters!(events: Vec<TriggerEventType>, agents: Vec<TriggerAgent>, read_only: bool);
}

/// A trigger editor being built.
#[must_use]
pub struct TriggerBuilder {
    props: Value<TriggerBuilderProps>,
    rule: Bind<TriggerRule>,
    payload: Bind<Option<String>>,
}

/// Show a trigger editor.
pub fn trigger_builder<M>(props: impl IntoValue<TriggerBuilderProps, M>) -> TriggerBuilder {
    TriggerBuilder {
        props: props.into_value(),
        rule: Bind::default(),
        payload: Bind::default(),
    }
}

impl TriggerBuilder {
    bind_setters!(rule: TriggerRule, model, value, default_value, on_value_change);
    bind_setters!(payload: Option<String>, test_payload_model, test_payload, default_test_payload, on_test_payload_change);
}

fn editor(
    multiline: bool,
    name: &'static str,
    label: impl Fn() -> String + Clone + 'static,
    read: impl Fn() -> String + Copy + 'static,
    write: impl Fn(String) -> String + 'static,
    locked: impl Fn() -> bool + 'static,
) -> Element {
    let local = Signal::new(String::new());
    let _sync = Effect::new(move || local.set(read()));
    let model = Model::bind(local).on_change(move |value| local.set(write(value)));
    let input = if multiline { shadcn::textarea() } else { shadcn::input() };
    input
        .named(name)
        .model(model)
        .read_only(locked)
        .map(move |field| {
            let label = label.clone();
            field.aria_label(move || Some(label()))
        })
        .into_element()
}

fn select(
    options: impl Fn() -> Vec<(String, String)> + 'static,
    value: impl Fn() -> String + Copy + 'static,
    change: impl Fn(String) + Copy + 'static,
    label: impl Fn() -> String + Clone + 'static,
    locked: impl Fn() -> bool + Copy + 'static,
) -> Element {
    shadcn::native_select(move || {
        std::iter::once(shadcn::native_select_option("", "Choose…"))
            .chain(
                options()
                    .into_iter()
                    .map(|(id, name)| shadcn::native_select_option(&id, &name)),
            )
            .collect::<Vec<_>>()
    })
    .value(value)
    .on_change(change)
    .disabled(locked)
    .class(move |control, chevron| {
        let label = label.clone();
        (control.aria_label(move || Some(label())).width(pct(100.0)), chevron)
    })
    .into_element()
}

impl IntoElement for TriggerBuilder {
    fn into_element(self) -> Element {
        let Self { props, rule, payload } = self;
        component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || read(&props));
            let rule = use_model(rule);
            let payload = use_model(payload);
            let locked = move || data.with(|p| p.read_only);
            let event = Computed::new(move || {
                let id = rule.with(|r| r.event_id.clone()).unwrap_or_default();
                data.with(|p| p.events.iter().find(|e| e.id == id).cloned())
            });
            let payload_text = move || {
                payload.get().flatten().unwrap_or_else(|| {
                    event.with(|e| {
                        e.as_ref()
                            .and_then(|e| serde_json::to_string_pretty(&e.sample).ok())
                            .unwrap_or_default()
                    })
                })
            };
            let parsed = Computed::new(move || serde_json::from_str::<Json>(&payload_text()).ok());
            let verdict = Computed::new(move || {
                let current = rule.get().unwrap_or_default();
                let Some(payload) = parsed.get() else {
                    return (false, "Enter a valid JSON event.".to_owned());
                };
                if event.with(Option::is_none) {
                    return (false, "Choose an event.".to_owned());
                }
                let agent = data.with(|p| {
                    p.agents
                        .iter()
                        .find(|a| a.id == current.agent_id)
                        .map(|a| a.name.clone())
                });
                let Some(agent) = agent else {
                    return (false, "Choose an agent.".to_owned());
                };
                let failed = current
                    .filters
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| !evaluate_filter(f, &payload))
                    .map(|(index, _)| index.saturating_add(1).to_string())
                    .collect::<Vec<_>>();
                if failed.is_empty() {
                    (
                        true,
                        format!("Would run {agent}\n{}", render_input(&current.input, &payload)),
                    )
                } else {
                    (false, format!("Blocked by filters {}", failed.join(", ")))
                }
            });
            let editor_rule = col(8.0)
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(0.0)
                .child(select(
                    move || data.with(|p| p.events.iter().map(|e| (e.id.clone(), e.label.clone())).collect()),
                    move || rule.with(|r| r.event_id.clone()).unwrap_or_default(),
                    move |id| {
                        if !gui::untrack(locked) {
                            rule.update(|r| {
                                if r.event_id != id {
                                    r.event_id = id;
                                    r.filters.clear();
                                }
                            });
                        }
                    },
                    || "When".to_owned(),
                    locked,
                ))
                .child(each(
                    move || rule.with(|r| r.filters.clone()).unwrap_or_default(),
                    |filter: &TriggerFilter| filter.id,
                    move |item| {
                        let id = item.key();
                        let filter = move || item.with_item(Clone::clone);
                        let number = move || {
                            rule.with(|r| r.filters.iter().position(|f| f.id == id))
                                .flatten()
                                .unwrap_or_default()
                                .saturating_add(1)
                        };
                        let edit = move |apply: &dyn Fn(&mut TriggerFilter)| {
                            if !gui::untrack(locked) {
                                rule.update(|r| {
                                    if let Some(f) = r.filters.iter_mut().find(|f| f.id == id) {
                                        apply(f);
                                    }
                                });
                            }
                        };
                        col(4.0)
                            .named("trigger-builder-filter")
                            .child(
                                row(4.0)
                                    .child(select(
                                        move || {
                                            event.with(|e| {
                                                e.as_ref()
                                                    .map(|e| {
                                                        e.fields
                                                            .iter()
                                                            .map(|f| (f.path.clone(), f.label.clone()))
                                                            .collect()
                                                    })
                                                    .unwrap_or_default()
                                            })
                                        },
                                        move || filter().path,
                                        move |path| edit(&|f| f.path.clone_from(&path)),
                                        move || format!("Filter {} field", number()),
                                        locked,
                                    ))
                                    .child(select(
                                        || {
                                            TriggerOperator::OPTIONS
                                                .iter()
                                                .map(|(key, words, _)| ((*key).to_owned(), (*words).to_owned()))
                                                .collect()
                                        },
                                        move || filter().operator.key().to_owned(),
                                        move |key| {
                                            if let Some((_, _, operator)) =
                                                TriggerOperator::OPTIONS.iter().find(|(k, _, _)| *k == key)
                                            {
                                                edit(&|f| f.operator = *operator);
                                            }
                                        },
                                        move || format!("Filter {} operator", number()),
                                        locked,
                                    ))
                                    .child(editor(
                                        false,
                                        "trigger-builder-filter-value",
                                        move || format!("Filter {} value", number()),
                                        move || filter().value,
                                        move |value| {
                                            edit(&|f| f.value.clone_from(&value));
                                            gui::untrack(|| {
                                                rule.with(|rule| {
                                                    rule.filters
                                                        .iter()
                                                        .find(|filter| filter.id == id)
                                                        .map(|filter| filter.value.clone())
                                                })
                                                .flatten()
                                                .unwrap_or_default()
                                            })
                                        },
                                        locked,
                                    ))
                                    .child(
                                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                            .child(text("Remove"))
                                            .into_div()
                                            .disabled(locked)
                                            .on_click(move |_| {
                                                if !gui::untrack(locked) {
                                                    rule.update(|r| r.filters.retain(|f| f.id != id));
                                                }
                                            }),
                                    ),
                            )
                            .child(
                                text_bound(move || {
                                    parsed.with(|payload| {
                                        let f = filter();
                                        let Some(payload) = payload else {
                                            return "Invalid JSON".to_owned();
                                        };
                                        let value =
                                            at_path(payload, &f.path).map_or_else(|| "missing".to_owned(), words);
                                        if evaluate_filter(&f, payload) {
                                            format!("Pass · {value}")
                                        } else {
                                            format!("Fail · {value}")
                                        }
                                    })
                                })
                                .text_color(move || c.get().fg_muted)
                                .text_size(12.0),
                            )
                    },
                ))
                .child(
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .child(text("Add filter"))
                        .into_div()
                        .named("trigger-builder-add-filter")
                        .disabled(locked)
                        .on_click(move |_| {
                            if !gui::untrack(locked) {
                                rule.update(|r| {
                                    if let Some(id) = (0..=u64::try_from(r.filters.len()).unwrap_or(u64::MAX))
                                        .find(|id| !r.filters.iter().any(|filter| filter.id == *id))
                                    {
                                        r.filters.push(TriggerFilter {
                                            id,
                                            ..TriggerFilter::default()
                                        });
                                    }
                                });
                            }
                        }),
                )
                .child(select(
                    move || data.with(|p| p.agents.iter().map(|a| (a.id.clone(), a.name.clone())).collect()),
                    move || rule.with(|r| r.agent_id.clone()).unwrap_or_default(),
                    move |id| {
                        if !gui::untrack(locked) {
                            rule.update(|r| r.agent_id = id);
                        }
                    },
                    || "Run agent".to_owned(),
                    locked,
                ))
                .child(editor(
                    true,
                    "trigger-builder-input",
                    || "Agent input".to_owned(),
                    move || rule.with(|r| r.input.clone()).unwrap_or_default(),
                    move |input| {
                        if !gui::untrack(locked) {
                            rule.update(|r| r.input = input);
                        }
                        gui::untrack(|| rule.with(|r| r.input.clone()).unwrap_or_default())
                    },
                    locked,
                ));
            panel(c, "trigger-builder").child(
                row(24.0).align_items(Align::Start).child(editor_rule).child(
                    col(12.0)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .min_width(0.0)
                        .child(
                            div()
                                .named("trigger-builder-verdict")
                                .role(Role::Status)
                                .aria_live(Live::Polite)
                                .padding(12.0)
                                .radius(move || c.get().radius.lg)
                                .background(move || {
                                    if verdict.with(|v| v.0) {
                                        c.get().status.green.bg
                                    } else {
                                        c.get().inset
                                    }
                                })
                                .child(text_bound(move || verdict.with(|v| v.1.clone()))),
                        )
                        .child(text("Test event"))
                        .child(editor(
                            true,
                            "trigger-builder-payload",
                            || "Test event JSON".to_owned(),
                            payload_text,
                            move |value| {
                                payload.set(Some(value));
                                gui::untrack(payload_text)
                            },
                            || false,
                        )),
                ),
            )
        })
        .into_element()
    }
}
