//! Glide shared letters inside a reserved label slot.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{count_length, size, tween};
use crate::theme::use_chatcn;
use gui::component::each;
use gui::{Signal, div, text_bound};

/// Alignment of a label inside its reserve.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextMorphAlign {
    /// Start edge.
    Start,
    /// Centered.
    #[default]
    Center,
    /// End edge.
    End,
}

fn occurrences(text: &str) -> Vec<(char, u16)> {
    let mut counts = std::collections::BTreeMap::<char, u16>::new();
    text.chars()
        .map(|ch| {
            let count = counts.entry(ch).or_default();
            let key = (ch, *count);
            *count = count.saturating_add(1);
            key
        })
        .collect()
}

/// Inputs to [text_morph].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TextMorphProps {
    /// text.
    pub text: String,
    /// reserve.
    pub reserve: Vec<String>,
    /// align.
    pub align: TextMorphAlign,
    /// duration ms.
    pub duration_ms: u16,
    /// font size.
    pub font_size: f32,
}

impl Default for TextMorphProps {
    fn default() -> Self {
        Self {
            text: Default::default(),
            reserve: Default::default(),
            align: Default::default(),
            duration_ms: 260,
            font_size: 16.0,
        }
    }
}

impl TextMorphProps {
    /// Set text.
    #[must_use]
    pub fn text(mut self, value: String) -> Self {
        self.text = value;
        self
    }

    /// Set reserve.
    #[must_use]
    pub fn reserve(mut self, value: Vec<String>) -> Self {
        self.reserve = value;
        self
    }

    /// Set align.
    #[must_use]
    pub fn align(mut self, value: TextMorphAlign) -> Self {
        self.align = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set font size.
    #[must_use]
    pub fn font_size(mut self, value: f32) -> Self {
        self.font_size = value;
        self
    }
}

/// Glide shared letters inside a reserved label slot.
pub fn text_morph<M>(props: impl IntoValue<TextMorphProps, M>) -> Element {
    let props: Value<TextMorphProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let text = move || data.with(|p| p.text.clone());
        let plain = move || crate::motion::reduced() || data.with(|p| !p.text.is_ascii());
        let font = move || size(data.with(|p| p.font_size), 16.0);
        let cell = move || font() * 0.62;
        let before = Signal::new(Vec::<(char, u16)>::new());
        let current = Computed::new(move || occurrences(&text()));
        let count = move || {
            data.with(|p| {
                p.reserve
                    .iter()
                    .map(|s| s.chars().count())
                    .max()
                    .unwrap_or(0)
                    .max(p.text.chars().count())
            })
        };
        let width = move || count_length(count()) * cell();
        let time = tween(text, move || f32::from(data.with(|p| p.duration_ms)) / 1_000.0, false);
        gui::watch(text, move |_, old| before.set(occurrences(old)));
        let origin = move |n| {
            data.with(|p| {
                let spare = (width() - count_length(n) * cell()).max(0.0);
                match p.align {
                    TextMorphAlign::Start => 0.0,
                    TextMorphAlign::Center => spare * 0.5,
                    TextMorphAlign::End => spare,
                }
            })
        };
        let letters = Computed::new(move || {
            let mut keys = current.get();
            if time() < 1.0 {
                let old = before.get();
                keys.extend(old.into_iter().filter(|key| !current.with(|v| v.contains(key))));
            }
            keys
        });
        div()
            .named("text-morph")
            .position(Position::Relative)
            .min_width(width)
            .min_height(move || font() * 1.3)
            .child(
                text_bound(text)
                    .text_size(font)
                    .text_color(move || if plain() { c.get().fg } else { gui::Color::TRANSPARENT })
                    .text_align(move || {
                        data.with(|p| match p.align {
                            TextMorphAlign::Start => TextAlign::Left,
                            TextMorphAlign::Center => TextAlign::Center,
                            TextMorphAlign::End => TextAlign::Right,
                        })
                    }),
            )
            .child(gui::component::show(
                move || !plain(),
                move || {
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .width(width)
                        .aria_hidden(true)
                        .child(each(
                            move || letters.get(),
                            |key| *key,
                            move |item| {
                                let key = item.key();
                                let pos = move || {
                                    current.with(|v| {
                                        v.iter()
                                            .position(|x| *x == key)
                                            .map(|i| origin(v.len()) + count_length(i) * cell())
                                    })
                                };
                                let old = move || {
                                    before.with(|v| {
                                        v.iter()
                                            .position(|x| *x == key)
                                            .map(|i| origin(v.len()) + count_length(i) * cell())
                                    })
                                };
                                text_bound(move || key.0.to_string())
                                    .font_family(move || c.mono())
                                    .text_size(font)
                                    .position(Position::Absolute)
                                    .left(0.0)
                                    .top(0.0)
                                    .translate_x(move || {
                                        let ease = 1.0 - (1.0 - time()).powi(3);
                                        let x = pos().unwrap_or_else(|| old().unwrap_or(0.0));
                                        let a = old().unwrap_or(x);
                                        Calc::px((x - a).mul_add(ease, a))
                                    })
                                    .opacity(move || match (old(), pos()) {
                                        (Some(_), Some(_)) => 1.0,
                                        (Some(_), None) => (1.0 - time() / 0.62).max(0.0),
                                        (None, Some(_)) => super::line_draw_reveal::unit((time() - 0.15) / 0.85),
                                        _ => 0.0,
                                    })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
