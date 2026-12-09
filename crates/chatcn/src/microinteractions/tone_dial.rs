//! Tone dial interaction.

use super::length_drag::{numeric, slider_key};
use super::run_check::{column, note, phase, row};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Role, Signal, ValueRange, div};
use std::time::Duration;

/// One authored rewrite, in dial order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToneDialVariant {
    /// Accessible detent name.
    pub label: String,
    /// Full text at the detent.
    pub text: String,
}
impl ToneDialVariant {
    /// Construct one stop.
    pub fn new(label: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            text: text.into(),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ToneDialProps {
    /// variants setting.
    pub variants: Vec<ToneDialVariant>,
    /// value setting.
    pub value: Option<usize>,
    /// default value setting.
    pub default_value: usize,
    /// ends setting.
    pub ends: [String; 2],
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<usize>>,
}
impl Default for ToneDialProps {
    fn default() -> Self {
        Self {
            variants: Default::default(),
            value: Default::default(),
            default_value: Default::default(),
            ends: ["Formal".into(), "Casual".into()],
            on_value_change: None,
        }
    }
}
impl ToneDialProps {
    setters!(variants: Vec<ToneDialVariant>, value: Option<usize>, default_value: usize, ends: [String;2]);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the tone dial.
pub fn tone_dial<M>(props: impl IntoValue<ToneDialProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_value)));
        let max = move || p.with(|p| p.variants.len().saturating_sub(1));
        let value = move || p.with(|p| p.value.unwrap_or_else(|| own.get()).min(max()));
        let selected = move || p.with(|p| p.variants.get(value()).cloned().unwrap_or_default());
        let confirmed = move |next| {
            let next = next.min(max());
            if value() == next {
                return;
            }
            if source.now(|p| p.value.is_none()) {
                own.set(next);
            }
            if let Some(f) = source.now(|p| p.on_value_change.clone()) {
                let _ = f.call(next);
            }
        };
        let (start, tick) = phase(value, Duration::from_millis(280), |a, b| a != b);
        let ease = move || {
            if crate::motion::reduced() {
                1.0
            } else {
                start.get().map_or(1.0, |at| {
                    crate::motion::EASE_OUT.at((tick.get().saturating_sub(at).as_secs_f32() / 0.28).clamp(0.0, 1.0))
                })
            }
        };
        let before = Signal::new(0_usize);
        let _before = gui::watch(value, move |_, old| before.set(*old));
        let revision = Computed::new(move || selected().text);
        let tokens = Computed::new(move || {
            let current = revision.get();
            let old = p.with(|p| {
                p.variants
                    .get(before.get())
                    .map_or_else(String::new, |s| s.text.clone())
            });
            crate::code::diff_words(&old, &current)
                .1
                .into_iter()
                .map(|part| (part.text, part.changed))
                .collect::<Vec<_>>()
        });
        let pos = move || {
            let n = crate::generative_ui::parts::fcount(max().max(1));
            let old = crate::generative_ui::parts::fcount(before.get().min(max()));
            let now = crate::generative_ui::parts::fcount(value());
            (old + (now - old) * ease()) / n
        };
        let pressed = Signal::new(false);
        let down = Signal::new(None::<f32>);
        let last = Signal::new(None::<usize>);
        let choose = move |x: f32, left: f32, width: f32| {
            let pct = ((x - left) / width.max(1.0)).clamp(0.0, 1.0);
            let next = usize::try_from(crate::generative_ui::parts::whole(
                (numeric(max()) * f64::from(pct)).round(),
            ))
            .unwrap_or_default();
            if last.get_untracked() != Some(next) {
                last.set(Some(next));
                confirmed(next);
            }
        };
        column()
            .named("tone-dial")
            .child(div().min_height(34.0).child(gui::component::dynamic_view(
                move || tokens.get(),
                move |parts| {
                    gui::text("")
                        .spans(parts.iter().map(|(word, changed)| {
                            let span = gui::span(word.clone());
                            if *changed {
                                span.text_color(move || c.get().fg.opacity(0.45 + 0.55 * ease()))
                            } else {
                                span
                            }
                        }))
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                },
            )))
            .child(
                row()
                    .justify_content(Justify::Between)
                    .child(note(move || p.with(|p| p.ends.first().cloned().unwrap_or_default())))
                    .child(note(move || selected().label))
                    .child(note(move || p.with(|p| p.ends.last().cloned().unwrap_or_default()))),
            )
            .child(
                div()
                    .named("tone-dial-slider")
                    .role(Role::Slider)
                    .focusable()
                    .aria_label("Tone")
                    .aria_value_range(move || {
                        ValueRange::default()
                            .min(0.0)
                            .max(numeric(max()))
                            .now(Some(numeric(value())))
                            .text(Some(selected().label))
                    })
                    .min_height(24.0)
                    .min_width(220.0)
                    .position(Position::Relative)
                    .background(move || c.get().inset)
                    .radius(12.0)
                    .disabled(move || p.with(|p| p.variants.is_empty()))
                    .on_key_down(move |e| {
                        if let Some(next) = slider_key(&e.key, value(), 0, max(), false) {
                            confirmed(next);
                            true
                        } else {
                            false
                        }
                    })
                    .on_click(move |e| {
                        last.set(None);
                        choose(e.x, e.bounds.x, e.bounds.width);
                        last.set(None);
                    })
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start => {
                            down.set(Some(e.x));
                            pressed.set(false);
                            last.set(None);
                        }
                        DragPhase::Move => {
                            if !pressed.get_untracked() {
                                if down
                                    .get_untracked()
                                    .is_none_or(|x| (e.x - x).abs() <= primitives::carousel::CLICK_SLOP)
                                {
                                    return;
                                }
                                gui::interact::claim_press();
                                pressed.set(true);
                            }
                            choose(e.x, e.bounds.x, e.bounds.width);
                        }
                        DragPhase::End | DragPhase::Cancel => {
                            down.set(None);
                            pressed.set(false);
                            last.set(None);
                        }
                    })
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(3.0)
                            .left(move || pct(pos() * 100.0))
                            .translate_x(move || gui::style::Calc::px(-18.0 * pos()))
                            .size(18.0)
                            .radius(9.0)
                            .background(move || c.get().accent)
                            .aria_hidden(true)
                            .inert(true),
                    ),
            )
            .into_element()
    })
    .into_element()
}
