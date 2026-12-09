//! Length drag interaction.

use super::run_check::{column, icon_mark, note, phase, pointer_motion, row};
use super::swipe_reply::pixels;
use gui::component::each;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Icon, Key, NamedKey, Role, Signal, ValueRange, div, text_bound};
use std::time::Duration;

/// One sentence and its relative importance.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LengthDragSentence {
    /// Sentence in its original reading order.
    pub text: String,
    /// Lower ranks stay visible longer.
    pub rank: u32,
}
impl LengthDragSentence {
    /// Add one sentence with its rank.
    pub fn new(text: impl Into<String>, rank: u32) -> Self {
        Self {
            text: text.into(),
            rank,
        }
    }
}
/// Provide numeric handling for length drag sentence.
pub(super) fn numeric(i: usize) -> f64 {
    f64::from(u32::try_from(i).unwrap_or(u32::MAX))
}
/// Provide slider key handling for length drag sentence.
pub(super) fn slider_key(key: &Key, current: usize, min: usize, max: usize, vertical: bool) -> Option<usize> {
    if max < min {
        return None;
    }
    match key {
        Key::Named(NamedKey::Home) => Some(min),
        Key::Named(NamedKey::End) => Some(max),
        Key::Named(NamedKey::ArrowRight) => Some(current.saturating_add(1).min(max)),
        Key::Named(NamedKey::ArrowLeft) => Some(current.saturating_sub(1).max(min)),
        Key::Named(NamedKey::ArrowDown) if vertical => Some(current.saturating_add(1).min(max)),
        Key::Named(NamedKey::ArrowUp) if vertical => Some(current.saturating_sub(1).max(min)),
        Key::Named(NamedKey::ArrowUp) => Some(current.saturating_add(1).min(max)),
        Key::Named(NamedKey::ArrowDown) => Some(current.saturating_sub(1).max(min)),
        _ => None,
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct LengthDragProps {
    /// sentences setting.
    pub sentences: Vec<LengthDragSentence>,
    /// value setting.
    pub value: Option<usize>,
    /// default value setting.
    pub default_value: usize,
    /// step setting.
    pub step: f32,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<usize>>,
}
impl Default for LengthDragProps {
    fn default() -> Self {
        Self {
            sentences: Default::default(),
            value: Default::default(),
            default_value: 1,
            step: 22.0,
            on_value_change: None,
        }
    }
}
impl LengthDragProps {
    setters!(sentences: Vec<LengthDragSentence>, value: Option<usize>, default_value: usize, step: f32);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the length drag.
pub fn length_drag<M>(props: impl IntoValue<LengthDragProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_value)));
        let ranks = Computed::new(move || {
            p.with(|p| {
                let mut ranks = p.sentences.iter().map(|s| s.rank).collect::<Vec<_>>();
                ranks.sort_unstable();
                ranks.dedup();
                ranks
            })
        });
        let len = move || ranks.with(Vec::len);
        let value = move || {
            p.with(|p| {
                p.value
                    .unwrap_or_else(|| own.get())
                    .clamp(usize::from(u8::from(len() > 0)), len())
            })
        };
        let max_rank = move || ranks.with(|r| r.get(value().saturating_sub(1)).copied());
        let visible = move || {
            p.with(|p| {
                p.sentences
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| max_rank().is_some_and(|max| s.rank <= max))
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>()
            })
        };
        let previous = Signal::new(0_usize);
        let _before = gui::watch(value, move |_, old| previous.set(*old));
        let (at, tick) = phase(value, Duration::from_millis(1100), |a, b| b > a);
        let glow = move || {
            if crate::motion::reduced() {
                0.0
            } else {
                at.get().map_or(0.0, |at| {
                    (1.0 - tick.get().saturating_sub(at).as_secs_f32() / 1.1).clamp(0.0, 1.0)
                })
            }
        };
        let report = move |next| {
            let next = next.clamp(usize::from(u8::from(len() > 0)), len());
            if next == value() {
                return;
            }
            if source.now(|p| p.value.is_none()) {
                own.set(next);
            }
            if let Some(f) = source.now(|p| p.on_value_change.clone()) {
                let _ = f.call(next);
            }
        };
        let drag = Signal::new(None::<(f32, usize)>);
        let last = Signal::new(None::<usize>);
        let reading = Computed::new(visible);
        let spoken = move || p.with(|p| format!("{} of {} sentences", reading.with(Vec::len), p.sentences.len()));
        column()
            .named("length-drag")
            .child(column().gap(4.0).child(each(
                move || reading.get(),
                |i| *i,
                move |item| {
                    let index = item.key();
                    div()
                        .padding_x(5.0)
                        .radius(3.0)
                        .exit_animation(move || pointer_motion().then(|| crate::motion::exit(0.20)))
                        .background(move || {
                            let new = p.with(|p| {
                                p.sentences.get(index).is_some_and(|s| {
                                    ranks.with(|r| {
                                        r.get(previous.get().saturating_sub(1))
                                            .is_none_or(|rank| s.rank > *rank)
                                    })
                                })
                            });
                            c.get().accent.opacity(if new { 0.22 * glow() } else { 0.0 })
                        })
                        .child(text_bound(move || {
                            p.with(|p| p.sentences.get(index).map_or_else(String::new, |s| s.text.clone()))
                        }))
                },
            )))
            .child(
                row()
                    .named("length-drag-handle")
                    .role(Role::Slider)
                    .aria_label("Answer length")
                    .focusable()
                    .disabled(move || len() == 0)
                    .aria_value_range(move || {
                        ValueRange::default()
                            .min(1.0)
                            .max(numeric(len()))
                            .now(Some(numeric(value())))
                            .text(Some(spoken()))
                    })
                    .on_key_down(move |e| {
                        if let Some(next) = slider_key(&e.key, value(), 1, len(), true) {
                            report(next);
                            true
                        } else {
                            false
                        }
                    })
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start => {
                            drag.set(Some((e.y, value())));
                            last.set(None);
                        }
                        DragPhase::Move => {
                            if let Some((y, original)) = drag.get_untracked() {
                                let dy = e.y - y;
                                if dy.abs() <= primitives::carousel::CLICK_SLOP && last.get_untracked().is_none() {
                                    return;
                                }
                                gui::interact::claim_press();
                                let steps = crate::generative_ui::parts::whole(
                                    f64::from(dy / p.with(|p| pixels(p.step, 22.0))).round(),
                                );
                                let next = usize::try_from(
                                    i64::try_from(original).unwrap_or(i64::MAX).saturating_add(steps).max(1),
                                )
                                .unwrap_or(usize::MAX)
                                .min(len());
                                if last.get_untracked() != Some(next) {
                                    last.set(Some(next));
                                    report(next);
                                }
                            }
                        }
                        DragPhase::Cancel | DragPhase::End => {
                            drag.set(None);
                            last.set(None);
                        }
                    })
                    .padding(6.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.sm)
                    .child(icon_mark(Icon::GripVertical, 15.0))
                    .child(note(spoken)),
            )
            .into_element()
    })
    .into_element()
}
