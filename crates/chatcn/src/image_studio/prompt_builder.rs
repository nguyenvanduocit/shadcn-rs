//! Compose a prompt from named categories, custom terms, and optional weights.

use super::studio_parts::{action, button, card, character, checked, col, finite, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Key, NamedKey, Role, Signal, TextField, text_bound};

/// A category of prompt terms.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PromptBuilderRow {
    /// Stable category id.
    pub id: String,
    /// Label.
    pub label: String,
    /// Suggested terms.
    pub options: Vec<String>,
    /// Custom-field hint.
    pub placeholder: String,
}
/// A weight represented as hundredths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermWeight(u16);
impl Default for TermWeight {
    fn default() -> Self {
        Self(100)
    }
}
impl TermWeight {
    /// Floating-point weight.
    pub fn value(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}
/// A selected prompt term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightedTerm {
    /// Term text.
    pub text: String,
    /// Emphasis.
    pub weight: TermWeight,
}
/// Selected terms by category.
pub type PromptTerms = std::collections::BTreeMap<String, Vec<WeightedTerm>>;
/// Allowed weight range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightRange {
    /// Minimum.
    pub min: f32,
    /// Maximum.
    pub max: f32,
    /// Arrow-key change.
    pub step: f32,
}
impl Default for WeightRange {
    fn default() -> Self {
        Self {
            min: 0.1,
            max: 2.0,
            step: 0.1,
        }
    }
}
impl WeightRange {
    /// Normalize a weight into the range.
    pub fn clamp(self, value: f32) -> TermWeight {
        let min = finite(self.min, 0.01, 10.0, 0.1);
        let max = finite(self.max, min, 10.0, 2.0);
        let scaled = (finite(value, min, max, 1.0) * 100.0).round();
        TermWeight((1..=1000).find(|n| f32::from(*n) >= scaled).unwrap_or(1000))
    }
}
fn parse_term(term: &str, range: WeightRange) -> WeightedTerm {
    if let Some((text, value)) = term
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .and_then(|s| s.rsplit_once(':'))
    {
        if let Ok(weight) = value.parse::<f32>() {
            return WeightedTerm {
                text: text.to_owned(),
                weight: range.clamp(weight),
            };
        }
    }
    WeightedTerm {
        text: term.to_owned(),
        weight: TermWeight::default(),
    }
}
/// Compile categories in declared order, preserving the order within each.
pub fn compile_prompt(rows: &[PromptBuilderRow], terms: &PromptTerms, weights: bool, separator: &str) -> String {
    rows.iter()
        .filter_map(|row| terms.get(&row.id))
        .flatten()
        .map(|term| {
            if weights && term.weight != TermWeight::default() {
                format!("({}:{:.2})", term.text, term.weight.value())
            } else {
                term.text.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(separator)
}
/// Configuration for prompt builder.
#[non_exhaustive]
#[derive(Clone)]
pub struct PromptBuilderProps {
    /// Categories in prompt order.
    pub rows: Value<Vec<PromptBuilderRow>>,
    /// Terms grouped by row id.
    pub value: Bind<PromptTerms>,
    /// Report compiled prompt changes.
    pub on_prompt_change: Option<Callback<String>>,
    /// Enable weighting.
    pub weights: Bind<bool>,
    /// Weight bounds and step.
    pub weight_range: Value<WeightRange>,
    /// Delimiter between terms.
    pub separator: Value<String>,
    /// Lock editing.
    pub disabled: Value<bool>,
}

impl Default for PromptBuilderProps {
    fn default() -> Self {
        Self {
            rows: Value::Fixed(Vec::new()),
            value: Bind::default_value(PromptTerms::new()),
            on_prompt_change: None,
            weights: Bind::default_value(false),
            weight_range: Value::Fixed(WeightRange::default()),
            separator: Value::Fixed(", ".into()),
            disabled: Value::Fixed(false),
        }
    }
}

impl PromptBuilderProps {
    reactive!(rows: Vec<PromptBuilderRow>, weight_range: WeightRange, separator: String, disabled: bool);
    handler!(on_prompt_change: String);
    binding!(value, PromptTerms, value_model, default_value, on_value_change);
    binding!(weights, bool, weights_model, default_weights, on_weights_change);
}

/// Compose a prompt from named categories, custom terms, and optional weights.
pub fn prompt_builder(props: PromptBuilderProps) -> Element {
    component(move || {
        let value = use_model(props.value);
        let weights = use_model(props.weights);
        let rows = Computed::new(move || read(&props.rows));
        let range = Computed::new(move || read(&props.weight_range));
        let disabled = Computed::new(move || read(&props.disabled));
        let separator = Computed::new(move || read(&props.separator));
        let compiled = Computed::new(move || {
            compile_prompt(
                &rows.get(),
                &value.get().unwrap_or_default(),
                weights.get().unwrap_or_default(),
                &separator.get(),
            )
        });
        let report = props.on_prompt_change;
        let _changed = gui::watch(
            move || compiled.get(),
            move |s, _| {
                if let Some(f) = &report {
                    f.call(s.clone());
                }
            },
        );
        let editing = Signal::new(false);
        let raw = TextField::new("");
        let baseline = Signal::new(String::new());
        let message = Signal::new(String::new());
        let c = crate::use_chatcn();
        card()
            .named("prompt-builder")
            .disabled(move || disabled.get())
            .child(
                row(4.0)
                    .child(
                        action("prompt-builder-weights", "Weights", move || {
                            weights.set(!weights.get_untracked().unwrap_or_default())
                        })
                        .aria_pressed(move || checked(weights.get().unwrap_or_default())),
                    )
                    .child(action("prompt-builder-edit", "Edit as text", move || {
                        let text = compiled.get_untracked();
                        raw.set_text(text.clone());
                        baseline.set(text);
                        editing.set(true);
                        raw.focus.focus();
                    })),
            )
            .child(show(
                move || !editing.get(),
                move || {
                    col(6.0).child(each(
                        move || rows.with(|all| all.iter().map(|r| r.id.clone()).collect()),
                        Clone::clone,
                        move |item| {
                            let id = item.key();
                            let selected_id = id.clone();
                            let add_id = id.clone();
                            let remove_id = id.clone();
                            let info = Computed::new(move || {
                                rows.with(|all| all.iter().find(|r| r.id == id).cloned())
                                    .unwrap_or_default()
                            });
                            let text = TextField::new("");
                            let options = Computed::new(move || {
                                info.with(|r| {
                                    let mut options = r.options.clone();
                                    if let Some(chosen) = value.with(|values| values.get(&r.id).cloned()).flatten() {
                                        for term in chosen {
                                            if !options.contains(&term.text) {
                                                options.push(term.text);
                                            }
                                        }
                                    }
                                    options
                                })
                            });
                            col(4.0)
                                .role(Role::Group)
                                .aria_label(move || Some(info.with(|r| r.label.clone())))
                                .child(text_bound(move || info.with(|r| r.label.clone())).font_weight(600))
                                .child(row(4.0).flex_wrap(true).child(each(
                                    move || options.get(),
                                    Clone::clone,
                                    move |option| {
                                        let id = selected_id.clone();
                                        let click = id.clone();
                                        let key = id.clone();
                                        let weight = move || {
                                            value
                                                .with(|all| {
                                                    all.get(&id)
                                                        .and_then(|terms| terms.iter().find(|t| t.text == option.key()))
                                                        .map(|t| t.weight)
                                                })
                                                .flatten()
                                        };
                                        let weight = std::rc::Rc::new(weight);
                                        let label = weight.clone();
                                        let pressed = weight.clone();
                                        let key_weight = weight.clone();
                                        button("prompt-builder-term", move || {
                                            if weights.get().unwrap_or_default() {
                                                label().map_or_else(
                                                    || option.key(),
                                                    |w| format!("{} · {:.1}", option.key(), w.value()),
                                                )
                                            } else {
                                                option.key()
                                            }
                                        })
                                        .aria_pressed(move || checked(pressed().is_some()))
                                        .background(move || weight().is_some().then(|| c.get().fill_active))
                                        .on_click(move |_| {
                                            value.update(|values| {
                                                let list = values.entry(click.clone()).or_default();
                                                let text = option.key();
                                                if list.iter().any(|term| term.text == text) {
                                                    list.retain(|term| term.text != text);
                                                } else {
                                                    list.push(WeightedTerm {
                                                        text,
                                                        weight: TermWeight::default(),
                                                    });
                                                }
                                            })
                                        })
                                        .on_key_down(move |e| {
                                            if !weights.get().unwrap_or_default() {
                                                return false;
                                            }
                                            let step = match e.key {
                                                Key::Named(NamedKey::ArrowUp) => 1.0,
                                                Key::Named(NamedKey::ArrowDown) => -1.0,
                                                _ => return false,
                                            };
                                            if let Some(current) = key_weight() {
                                                value.update(|all| {
                                                    if let Some(term) = all.get_mut(&key).and_then(|terms| {
                                                        terms.iter_mut().find(|t| t.text == option.key())
                                                    }) {
                                                        let range = range.get();
                                                        term.weight = range.clamp(current.value() + step * range.step);
                                                    }
                                                });
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                    },
                                )))
                                .child(
                                    shadcn::input()
                                        .field(text)
                                        .named("prompt-builder-custom")
                                        .placeholder(move || info.with(|r| r.placeholder.clone()))
                                        .map(move |input| {
                                            let add = add_id.clone();
                                            let remove = remove_id.clone();
                                            input.on_key_down(move |e| {
                                                if text.edit.with_untracked(|e| e.preedit().is_some()) {
                                                    return false;
                                                }
                                                if e.key == Key::Named(NamedKey::Backspace) && text.text().is_empty() {
                                                    value.update(|all| {
                                                        if let Some(terms) = all.get_mut(&remove) {
                                                            if let Some(at) = terms.iter().rposition(|t| {
                                                                !info.with(|r| r.options.contains(&t.text))
                                                            }) {
                                                                terms.remove(at);
                                                            }
                                                        }
                                                    });
                                                    return true;
                                                }
                                                if e.key == Key::Named(NamedKey::Enter) || character(e, ",") {
                                                    let name = text.text().trim().to_owned();
                                                    if !name.is_empty() {
                                                        value.update(|all| {
                                                            let terms = all.entry(add.clone()).or_default();
                                                            if !terms.iter().any(|t| t.text == name) {
                                                                terms.push(WeightedTerm {
                                                                    text: name,
                                                                    weight: TermWeight::default(),
                                                                });
                                                            }
                                                        });
                                                        text.set_text("");
                                                    }
                                                    true
                                                } else {
                                                    false
                                                }
                                            })
                                        }),
                                )
                        },
                    ))
                },
            ))
            .child(show(
                move || editing.get(),
                move || {
                    col(6.0)
                        .on_key_down(move |e| {
                            if e.key == Key::Named(NamedKey::Escape) {
                                editing.set(false);
                                return true;
                            }
                            if e.key != Key::Named(NamedKey::Enter)
                                || !e.modifiers.primary()
                                || raw.edit.with_untracked(|e| e.preedit().is_some())
                            {
                                return false;
                            }
                            if compiled.get_untracked() != baseline.get_untracked() {
                                message.set("Prompt changed while editing. Reopen the editor to try again.".into());
                                return true;
                            }
                            let text = raw.text();
                            if let Some(id) = rows.with_untracked(|r| r.first().map(|r| r.id.clone())) {
                                let delimiter = separator.get_untracked();
                                let terms = if delimiter.is_empty() {
                                    vec![text.as_str()]
                                } else {
                                    text.split(&delimiter).collect()
                                };
                                let terms = terms
                                    .into_iter()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(|s| parse_term(s, range.get_untracked()))
                                    .collect();
                                value.set(PromptTerms::from([(id, terms)]));
                                editing.set(false);
                                message.set(String::new());
                            }
                            true
                        })
                        .child(shadcn::textarea().field(raw).named("prompt-builder-raw"))
                        .child(text_bound(move || message.get()).role(Role::Alert))
                },
            ))
            .child(text_bound(move || compiled.get()).named("prompt-builder-compiled"))
    })
    .into_element()
}
