//! Map selected traces to evaluation cases.

use std::collections::{BTreeSet, HashSet};

use gui::component::{each, once::component};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, Live, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox, native_select, native_select_option};

use super::parts::{col, panel, row};
use crate::theme::use_chatcn;
use crate::{Json, read};

/// A trace available for evaluation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DatasetTrace {
    /// Stable trace identifier.
    pub id: String,
    /// Trace fields available for mapping.
    pub fields: Json,
    /// Additional trace description.
    pub meta: Option<String>,
}

/// Which trace fields supply the evaluation case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DatasetMapping {
    /// Input field or mapped input value.
    pub input: Option<String>,
    /// Optional expected-output field or mapped value.
    pub expected: Option<String>,
}

/// An evaluation case derived from a trace.
#[derive(Clone, Debug, PartialEq)]
pub struct DatasetCase {
    /// Id of the source trace.
    pub trace_id: String,
    /// Input field or mapped input value.
    pub input: Json,
    /// Optional expected-output field or mapped value.
    pub expected: Option<Json>,
}

/// An add request and its completion.
pub struct DatasetAdd {
    /// Target dataset name.
    pub dataset: String,
    /// Cases ready to save.
    pub cases: Vec<DatasetCase>,
    finish: Callback<Result<(), String>>,
}

impl DatasetAdd {
    /// Complete the request with a result.
    pub fn finish(self, result: Result<(), String>) {
        self.finish.call(result);
    }
}

/// Traces, target datasets, and the host's save action.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct TracesToDatasetProps {
    /// Available source traces.
    pub traces: Vec<DatasetTrace>,
    /// Allowed target dataset names.
    pub datasets: Vec<String>,
    /// Initial choice of source fields.
    pub default_mapping: DatasetMapping,
    /// Host handler that saves the cases.
    pub on_add: Option<Callback<DatasetAdd>>,
}

impl TracesToDatasetProps {
    setters!(traces: Vec<DatasetTrace>, datasets: Vec<String>, default_mapping: DatasetMapping);

    #[must_use]
    /// Host handler that saves the cases.
    pub fn on_add(mut self, action: impl Fn(DatasetAdd) + 'static) -> Self {
        self.on_add = Some(Callback::new(action));
        self
    }
}

fn cases(traces: &[DatasetTrace], mapping: &DatasetMapping, selection: &HashSet<String>) -> (Vec<DatasetCase>, usize) {
    let mut result = Vec::new();
    let mut selected = 0_usize;
    for trace in traces.iter().filter(|trace| selection.contains(&trace.id)) {
        selected = selected.saturating_add(1);
        let Some(input) = mapping.input.as_ref().and_then(|key| trace.fields.get(key)) else {
            continue;
        };
        let expected = match &mapping.expected {
            Some(key) => {
                let Some(value) = trace.fields.get(key) else { continue };
                Some(value.clone())
            }
            None => None,
        };
        result.push(DatasetCase {
            trace_id: trace.id.clone(),
            input: input.clone(),
            expected,
        });
    }
    let skipped = selected.saturating_sub(result.len());
    (result, skipped)
}

fn picker(
    name: &'static str,
    choices: impl Fn() -> Vec<String> + 'static,
    selected: impl Fn() -> String + 'static,
    change: impl Fn(String) + 'static,
) -> Element {
    native_select(move || {
        std::iter::once(native_select_option("", "Choose…"))
            .chain(choices().iter().map(|word| native_select_option(word, word)))
            .collect::<Vec<_>>()
    })
    .value(selected)
    .on_change(change)
    .class(move |control, chevron| (control.aria_label(name).width(pct(100.0)), chevron))
    .into_element()
}

/// Build cases from currently selected traces with the chosen field mapping.
pub fn traces_to_dataset<M>(props: impl IntoValue<TracesToDatasetProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let c = use_chatcn();
        let live = props.clone();
        let enabled = props.clone();
        let defaults = gui::untrack(|| read(&props).default_mapping);
        let data = Computed::new(move || read(&props));
        let traces = Computed::new(move || {
            data.with(|p| {
                let mut seen = HashSet::new();
                let mut traces = p
                    .traces
                    .iter()
                    .rev()
                    .filter(|trace| seen.insert(trace.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>();
                traces.reverse();
                traces
            })
        });
        let fields = Computed::new(move || {
            traces.with(|traces| {
                traces
                    .iter()
                    .flat_map(|trace| trace.fields.as_object().into_iter().flat_map(|object| object.keys()))
                    .cloned()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect::<Vec<_>>()
            })
        });
        let mapping = Signal::new(defaults);
        let selected = Signal::new(HashSet::<String>::new());
        let dataset = Signal::new(String::new());
        let pending = Signal::new(false);
        let message = Signal::new(String::new());
        let ids = Computed::new(move || {
            traces.with(|traces| traces.iter().map(|trace| trace.id.clone()).collect::<Vec<_>>())
        });
        let _prune = gui::watch(
            move || ids.get(),
            move |ids, _| {
                let ids = ids.iter().collect::<HashSet<_>>();
                selected.update(|selected| selected.retain(|id| ids.contains(id)));
            },
        );
        let mapped = Computed::new(move || {
            traces.with(|traces| mapping.with(|mapping| selected.with(|selected| cases(traces, mapping, selected))))
        });
        let check_all = move || {
            let count =
                ids.with(|ids| selected.with(|selected| ids.iter().filter(|id| selected.contains(*id)).count()));
            if count == 0 {
                CheckedState::Unchecked
            } else if count == ids.with(Vec::len) {
                CheckedState::Checked
            } else {
                CheckedState::Indeterminate
            }
        };
        let target = move || {
            data.with(|p| {
                dataset.with(|current| {
                    if p.datasets.contains(current) {
                        current.clone()
                    } else {
                        p.datasets.first().cloned().unwrap_or_default()
                    }
                })
            })
        };
        panel(c, "traces-to-dataset")
            .padding(16.0)
            .gap(10.0)
            .child(
                row(8.0)
                    .child(
                        checkbox()
                            .checked(check_all)
                            .class(|control| control.named("traces-to-dataset-all").aria_label("Select all traces"))
                            .on_change(move |on: bool| {
                                selected.set(if on {
                                    ids.get().into_iter().collect()
                                } else {
                                    HashSet::new()
                                })
                            }),
                    )
                    .child(text("Select all traces")),
            )
            .child(col(4.0).max_height(180.0).overflow_y(Overflow::Scroll).child(each(
                move || traces.get(),
                |trace: &DatasetTrace| trace.id.clone(),
                move |item| {
                    let id = item.key();
                    let checked = id.clone();
                    let label = item;
                    row(8.0)
                        .named("traces-to-dataset-trace")
                        .child(
                            checkbox()
                                .checked(move || {
                                    if selected.with(|ids| ids.contains(&checked)) {
                                        CheckedState::Checked
                                    } else {
                                        CheckedState::Unchecked
                                    }
                                })
                                .on_change(move |on: bool| {
                                    selected.update(|ids| {
                                        if on {
                                            ids.insert(id.clone());
                                        } else {
                                            ids.remove(&id);
                                        }
                                    })
                                })
                                .class(move |control| {
                                    control.aria_label(move || {
                                        Some(label.with_item(|item| format!("Select trace {}", item.id)))
                                    })
                                }),
                        )
                        .child(text_bound(move || {
                            item.with_item(|item| {
                                item.meta
                                    .as_ref()
                                    .map_or_else(|| item.id.clone(), |meta| format!("{} · {meta}", item.id))
                            })
                        }))
                },
            )))
            .child(picker(
                "Dataset",
                move || data.with(|p| p.datasets.clone()),
                target,
                move |value| dataset.set(value),
            ))
            .child(picker(
                "Input field",
                move || fields.get(),
                move || mapping.with(|value| value.input.clone().unwrap_or_default()),
                move |value| mapping.update(|mapping| mapping.input = (!value.is_empty()).then_some(value)),
            ))
            .child(picker(
                "Expected field",
                move || fields.get(),
                move || mapping.with(|value| value.expected.clone().unwrap_or_default()),
                move |value| mapping.update(|mapping| mapping.expected = (!value.is_empty()).then_some(value)),
            ))
            .child(
                text_bound(move || {
                    mapped.with(|(cases, skipped)| format!("{} ready · {skipped} skipped", cases.len()))
                })
                .named("traces-to-dataset-count"),
            )
            .child(
                text_bound(move || {
                    mapped.with(|(cases, _)| {
                        cases.first().map_or_else(
                            || "Select traces and map the input to preview a case.".to_owned(),
                            |case| {
                                format!(
                                    "Input: {}\nExpected: {}",
                                    case.input,
                                    case.expected
                                        .as_ref()
                                        .map_or_else(|| "—".to_owned(), ToString::to_string)
                                )
                            },
                        )
                    })
                })
                .named("traces-to-dataset-preview")
                .text_color(move || c.get().fg_muted),
            )
            .child(
                button(ButtonVariant::Default, ButtonSize::Sm)
                    .child(text("Add cases"))
                    .into_div()
                    .named("traces-to-dataset-add")
                    .disabled(move || {
                        pending.get()
                            || target().is_empty()
                            || mapped.with(|(cases, _)| cases.is_empty())
                            || read(&enabled).on_add.is_none()
                    })
                    .on_click(move |_| {
                        if pending.get_untracked() {
                            return;
                        }
                        let dataset = gui::untrack(target);
                        let cases = gui::untrack(|| mapped.with(|(cases, _)| cases.clone()));
                        let Some(action) = gui::untrack(|| read(&live).on_add) else {
                            return;
                        };
                        if dataset.is_empty() || cases.is_empty() {
                            return;
                        }
                        pending.set(true);
                        message.set("Adding cases…".to_owned());
                        let count = cases.len();
                        action.call(DatasetAdd {
                            dataset,
                            cases,
                            finish: Callback::new(move |result: Result<(), String>| {
                                if pending.is_alive() && pending.get_untracked() {
                                    pending.set(false);
                                    message.set(result.err().unwrap_or_else(|| format!("Added {count} cases")));
                                }
                            }),
                        });
                    }),
            )
            .child(
                div()
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .child(text_bound(move || message.get())),
            )
    })
    .into_element()
}
