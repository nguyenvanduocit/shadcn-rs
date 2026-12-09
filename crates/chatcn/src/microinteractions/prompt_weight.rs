//! Prompt weight interaction.

use super::run_check::{note, pointer_motion};
use gui::component::each;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Key, NamedKey, Role, Signal, div, text_bound};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
struct PromptToken {
    offset: usize,
    text: String,
    word: Option<usize>,
}
fn tokenize(prompt: &str) -> Vec<PromptToken> {
    let mut result = Vec::new();
    let mut word = 0usize;
    let mut start = 0usize;
    let mut previous = None;
    let mut push = |start, end, kind: Option<bool>| {
        if let Some(text) = prompt.get(start..end).filter(|s| !s.is_empty()) {
            let index = (kind == Some(true)).then(|| {
                let index = word;
                word = word.saturating_add(1);
                index
            });
            result.push(PromptToken {
                offset: start,
                text: text.to_owned(),
                word: index,
            });
        }
    };
    for (offset, ch) in prompt.char_indices() {
        let next = ch.is_alphanumeric() || ch == '_';
        if previous != Some(next) {
            push(start, offset, previous);
            start = offset;
            previous = Some(next);
        }
    }
    push(start, prompt.len(), previous);
    result
}
fn range(min: f64, max: f64) -> (f64, f64) {
    let min = if min.is_finite() && min > 0.0 { min } else { 0.5 };
    let max = if max.is_finite() && max > 0.0 { max } else { 1.6 };
    (min.min(max), min.max(max))
}
fn normalize(value: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        1.0_f64.clamp(min, max)
    }
}

/// Serialize the weighted words and preserve the rest of the prompt verbatim.
pub fn weighted_prompt(prompt: &str, weights: &BTreeMap<usize, f64>) -> String {
    let mut out = String::with_capacity(prompt.len());
    for token in tokenize(prompt) {
        if let Some(weight) = token
            .word
            .and_then(|i| weights.get(&i))
            .filter(|v| v.is_finite() && **v > 0.0 && (**v - 1.0).abs() > f64::EPSILON)
        {
            use std::fmt::Write;
            let _ = write!(&mut out, "({}:{})", token.text, weight);
        } else {
            out.push_str(&token.text);
        }
    }
    out
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PromptWeightProps {
    /// prompt setting.
    pub prompt: String,
    /// weights setting.
    pub weights: Option<BTreeMap<usize, f64>>,
    /// default weights setting.
    pub default_weights: BTreeMap<usize, f64>,
    /// on weights change setting.
    pub on_weights_change: Option<gui::Callback<BTreeMap<usize, f64>>>,
    /// min setting.
    pub min: f64,
    /// max setting.
    pub max: f64,
}
impl Default for PromptWeightProps {
    fn default() -> Self {
        Self {
            prompt: "".into(),
            weights: Default::default(),
            default_weights: Default::default(),
            on_weights_change: None,
            min: 0.5,
            max: 1.6,
        }
    }
}
impl PromptWeightProps {
    setters!(prompt: String, weights: Option<BTreeMap<usize,f64>>, default_weights: BTreeMap<usize,f64>, min: f64, max: f64);
    /// Install the on weights change callback.
    #[must_use]
    pub fn on_weights_change(mut self, f: impl Fn(BTreeMap<usize, f64>) + 'static) -> Self {
        self.on_weights_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the prompt weight.
pub fn prompt_weight<M>(props: impl IntoValue<PromptWeightProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = once::use_model(gui::Bind::default_value(gui::untrack(move || {
            p.with(|x| x.default_weights.clone())
        })));
        let weights = Computed::new(move || {
            p.with(|x| x.weights.clone())
                .unwrap_or_else(|| local.get().unwrap_or_default())
        });
        let tokens = Computed::new(move || p.with(|p| tokenize(&p.prompt)));
        let limits = move || p.with(|x| range(x.min, x.max));
        let value = move |index| {
            let (min, max) = limits();
            normalize(weights.with(|m| m.get(&index).copied().unwrap_or(1.0)), min, max)
        };
        let can_edit = move || p.with(|x| x.weights.is_none() || x.on_weights_change.is_some());
        let lock = crate::evals::scores_parts::OnePress::new(move || weights.get());
        let apply = move |index, next: f64| {
            if !can_edit() {
                return;
            }
            let (controlled, on_change, min, max) =
                source.now(|x| (x.weights.clone(), x.on_weights_change.clone(), x.min, x.max));
            let (min, max) = range(min, max);
            let next = normalize((next * 10.0).round() / 10.0, min, max);
            if (value(index) - next).abs() <= f64::EPSILON {
                return;
            }
            let mut map = controlled
                .clone()
                .unwrap_or_else(|| local.get_untracked().unwrap_or_default());
            if (next - 1.0).abs() <= f64::EPSILON {
                map.remove(&index);
            } else {
                map.insert(index, next);
            }
            lock.run(|| {
                if controlled.is_none() {
                    local.set(map.clone());
                }
                if let Some(f) = on_change {
                    let _ = f.call(map);
                }
            });
        };
        div()
            .named("prompt-weight")
            .display(Display::Flex)
            .flex_wrap(true)
            .align_items(Align::End)
            .child(each(
                move || tokens.get(),
                |token| (token.offset, token.word, token.text.clone()),
                move |item| {
                    let (_, word, _) = item.key();
                    let draw = move || text_bound(move || item.with_item(|token| token.text.clone()));
                    let Some(index) = word else {
                        return div().child(draw());
                    };
                    let begin = Signal::new(None::<(f32, f64)>);
                    let apply_drag = apply;
                    let apply_wheel = apply;
                    let apply_key = apply;
                    let balance = move || value(index);
                    div()
                        .named("prompt-weight-word")
                        .role(Role::Slider)
                        .focusable()
                        .tab_stop(can_edit)
                        .unavailable(move || !can_edit())
                        .aria_label(move || item.with_item(|token| token.text.clone()))
                        .aria_value_range(move || {
                            let (min, max) = limits();
                            gui::ValueRange::default()
                                .min(min)
                                .max(max)
                                .now(Some(balance()))
                                .text(Some(format!("{:.1}", balance())))
                        })
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Center)
                        .gap(1.0)
                        .padding_x(2.0)
                        .radius(move || c.get().radius.sm)
                        .on_wheel(move |e| {
                            if !can_edit() || e.dy == 0.0 {
                                return false;
                            }
                            apply_wheel(index, balance() + if e.dy < 0.0 { 0.1 } else { -0.1 });
                            true
                        })
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start if can_edit() => begin.set(Some((e.y, balance()))),
                            DragPhase::Move => {
                                if let Some((y, was)) = begin.get_untracked()
                                    && (e.y - y).abs() > primitives::carousel::CLICK_SLOP
                                {
                                    gui::interact::claim_press();
                                    let dy = f64::from(y - e.y);
                                    apply_drag(index, was + (dy / 12.0).round() * 0.1);
                                }
                            }
                            DragPhase::End | DragPhase::Cancel => begin.set(None),
                            _ => {}
                        })
                        .on_key_down(move |e| {
                            if !can_edit() {
                                return false;
                            }
                            let target = match e.key {
                                Key::Named(NamedKey::ArrowUp) => balance() + 0.1,
                                Key::Named(NamedKey::ArrowDown) => balance() - 0.1,
                                Key::Named(NamedKey::Home) => 1.0,
                                Key::Character(ref key) if key.eq_ignore_ascii_case("0") => 1.0,
                                _ => return false,
                            };
                            apply_key(index, target);
                            true
                        })
                        .child(
                            note(move || {
                                if (balance() - 1.0).abs() > f64::EPSILON {
                                    format!("{:.1}", balance())
                                } else {
                                    String::new()
                                }
                            })
                            .text_size(10.0)
                            .height(14.0)
                            .aria_hidden(true),
                        )
                        .child(
                            draw()
                                .text_color(move || {
                                    if balance() > 1.0 {
                                        c.get().status.purple.fg
                                    } else if balance() < 1.0 {
                                        c.get().fg_muted
                                    } else {
                                        c.get().fg
                                    }
                                })
                                .text_size(move || {
                                    crate::generative_ui::parts::narrow((14.0 * balance().sqrt()).clamp(10.0, 22.0))
                                })
                                .font_weight(move || {
                                    crate::generative_ui::parts::whole((500.0 * balance()).clamp(350.0, 800.0))
                                        .try_into()
                                        .unwrap_or(500)
                                })
                                .transition(move || {
                                    if pointer_motion() {
                                        Properties::COLOR
                                    } else {
                                        Properties::NONE
                                    }
                                })
                                .duration_ms(200.0),
                        )
                },
            ))
            .into_element()
    })
    .into_element()
}
