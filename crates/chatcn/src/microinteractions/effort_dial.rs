//! Effort dial interaction.

use super::run_check::{column, note, phase};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Key, NamedKey, Role, Signal, ValueRange, div, text_bound};
use std::time::Duration;

/// A detent of the dial.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffortDialOption {
    /// Stable value sent to the host.
    pub value: String,
    /// Visible level.
    pub label: String,
    /// Optional explanation.
    pub description: Option<String>,
}
impl EffortDialOption {
    /// A named detent.
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
        }
    }
}
fn levels() -> Vec<EffortDialOption> {
    [("low", "Low"), ("medium", "Medium"), ("high", "High"), ("max", "Max")]
        .map(|(value, label)| EffortDialOption::new(value, label))
        .to_vec()
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct EffortDialProps {
    /// options setting.
    pub options: Vec<EffortDialOption>,
    /// value setting.
    pub value: Option<String>,
    /// default value setting.
    pub default_value: String,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<String>>,
    /// label setting.
    pub label: String,
    /// disabled setting.
    pub disabled: bool,
}
impl Default for EffortDialProps {
    fn default() -> Self {
        Self {
            options: levels(),
            value: Default::default(),
            default_value: "medium".into(),
            on_value_change: None,
            label: "Effort".into(),
            disabled: Default::default(),
        }
    }
}
impl EffortDialProps {
    setters!(options: Vec<EffortDialOption>, value: Option<String>, default_value: String, label: String, disabled: bool);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the effort dial.
pub fn effort_dial<M>(props: impl IntoValue<EffortDialProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_value.clone())));
        let drag = Signal::new(None::<(f32, usize)>);
        let last = Signal::new(None::<usize>);
        let index = move || {
            p.with(|p| {
                let key = p.value.clone().unwrap_or_else(|| own.get());
                p.options.iter().position(|o| o.value == key).unwrap_or_default()
            })
        };
        let change = move |index| {
            let (off, controlled, option, handler) = source.now(|p| {
                (
                    p.disabled,
                    p.value.is_some(),
                    p.options.get(index).cloned(),
                    p.on_value_change.clone(),
                )
            });
            if off {
                return;
            }
            if let Some(level) = option {
                if !controlled {
                    own.set(level.value.clone());
                }
                if let Some(f) = handler {
                    let _ = f.call(level.value);
                }
            }
        };
        let count = move || p.with(|p| p.options.len());
        let number = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
        let fraction = move |i| number(i) / number(count().saturating_sub(1).max(1));
        let release = Signal::new(None::<f32>);
        let (settling, tick) = phase(
            move || release.get(),
            Duration::from_millis(290),
            |_, next| next.is_some(),
        );
        let angle = move || {
            if let Some((turn, _)) = drag.get() {
                return turn;
            }
            let goal = fraction(index());
            if let (Some(from), Some(at)) = (release.get(), settling.get()) {
                let t = tick.get().saturating_sub(at).as_secs_f32() * 30.0;
                let remaining = (1.0 + t) * (-t).exp();
                goal + (from - goal) * remaining
            } else {
                goal
            }
        };
        let name = move || p.with(|p| p.options.get(index()).map_or_else(String::new, |o| o.label.clone()));
        let value_text = move || {
            p.with(|p| {
                p.options.get(index()).map_or_else(String::new, |o| {
                    o.description
                        .as_ref()
                        .map_or_else(|| o.label.clone(), |d| format!("{} · {d}", o.label))
                })
            })
        };
        let step = move |key: NamedKey| {
            let i = index();
            let edge = count().saturating_sub(1);
            match key {
                NamedKey::ArrowRight | NamedKey::ArrowUp => Some(i.saturating_add(1).min(edge)),
                NamedKey::ArrowLeft | NamedKey::ArrowDown => Some(i.saturating_sub(1)),
                NamedKey::Home => Some(0),
                NamedKey::End => Some(edge),
                _ => None,
            }
        };
        column()
            .named("effort-dial")
            .child(note(move || p.with(|p| p.label.clone())))
            .child(
                div()
                    .named("effort-dial-knob")
                    .size(56.0)
                    .radius(28.0)
                    .focusable()
                    .role(Role::Slider)
                    .aria_label(move || p.with(|p| p.label.clone()))
                    .aria_value_range(move || {
                        ValueRange::default()
                            .min(0.0)
                            .max(f64::from(number(count().saturating_sub(1))))
                            .now((count() > 0).then(|| f64::from(number(index()))))
                            .text(Some(value_text()))
                    })
                    .disabled(move || p.with(|p| p.disabled || p.options.is_empty()))
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || c.get().inset)
                    .on_key_down(move |event| {
                        if let Key::Named(key) = event.key
                            && let Some(next) = step(key)
                        {
                            release.set(None);
                            if next != index() {
                                change(next);
                            }
                            return true;
                        }
                        false
                    })
                    .on_drag(move |event| match event.phase {
                        DragPhase::Start | DragPhase::Move => {
                            if count() == 0 || source.now(|p| p.disabled) {
                                return;
                            }
                            let dx = event.x - event.bounds.x - event.bounds.width / 2.0;
                            let dy = event.y - event.bounds.y - event.bounds.height / 2.0;
                            if dx.hypot(dy) < 3.0 {
                                return;
                            }
                            let degrees = dx.atan2(-dy).to_degrees();
                            let turn = if degrees.abs() > 135.0 {
                                last.get_untracked().map_or(fraction(index()), fraction)
                            } else {
                                ((degrees + 135.0) / 270.0).clamp(0.0, 1.0)
                            };
                            let detent = (0..count())
                                .min_by(|&a, &b| (fraction(a) - turn).abs().total_cmp(&(fraction(b) - turn).abs()))
                                .unwrap_or_default();
                            if event.phase == DragPhase::Move {
                                gui::interact::claim_press();
                            }
                            let prior = last.get_untracked().unwrap_or_else(index);
                            release.set(None);
                            drag.set(Some((turn, detent)));
                            last.set(Some(detent));
                            if detent != prior {
                                change(detent);
                            }
                        }
                        DragPhase::End => {
                            release.set(drag.get_untracked().map(|(turn, _)| turn));
                            drag.set(None);
                            last.set(None);
                        }
                        DragPhase::Cancel => {
                            release.set(None);
                            drag.set(None);
                            last.set(None);
                        }
                    })
                    .child(
                        crate::data::parts::canvas(move || {
                            let ink = c.get();
                            let first = 0.625;
                            let amount = if crate::motion::reduced() {
                                fraction(drag.get().map_or_else(index, |(_, i)| i))
                            } else {
                                angle()
                            };
                            let end = first + amount * 0.75;
                            let mut marks = vec![
                                crate::agents::parts::arc(28.0, 28.0, 21.0, first, 1.0).stroke(ink.border, 2.0),
                                crate::agents::parts::arc(28.0, 28.0, 21.0, 0.0, 0.375).stroke(ink.border, 2.0),
                                crate::agents::parts::arc(28.0, 28.0, 21.0, first, end.min(1.0))
                                    .stroke(ink.accent, 2.0),
                            ];
                            if end > 1.0 {
                                marks.push(
                                    crate::agents::parts::arc(28.0, 28.0, 21.0, 0.0, end - 1.0).stroke(ink.accent, 2.0),
                                );
                            }
                            let t = end * std::f32::consts::TAU;
                            marks.push(
                                gui::Path::circle(28.0 + t.sin() * 14.0, 28.0 - t.cos() * 14.0, 2.8).fill(ink.accent),
                            );
                            marks
                        })
                        .size(56.0)
                        .aria_hidden(true),
                    ),
            )
            .child(text_bound(name).named("effort-dial-value"))
            .child(show(
                move || p.with(|p| p.options.get(index()).is_some_and(|o| o.description.is_some())),
                move || {
                    note(move || {
                        p.with(|p| {
                            p.options
                                .get(index())
                                .and_then(|o| o.description.clone())
                                .unwrap_or_default()
                        })
                    })
                },
            ))
            .into_element()
    })
    .into_element()
}
