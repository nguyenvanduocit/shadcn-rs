//! Highlight speech timings without changing the text layout.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::unit;
use crate::theme::use_chatcn;
use gui::component::each;
use gui::{Callback, Role, div, text_bound};

/// One aligned word in seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SyncWord {
    /// Word including punctuation.
    pub text: String,
    /// Start time in seconds.
    pub start: f32,
    /// End time in seconds.
    pub end: f32,
}
/// Caption layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WordSyncVariant {
    /// Wrap all text in a paragraph.
    #[default]
    Paragraph,
    /// Show a page of two lines.
    Captions,
    /// Fill the current word from its start.
    Karaoke,
}

fn lines(words: &[SyncWord], max: usize) -> Vec<std::ops::Range<usize>> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut count = 0_usize;
    for (i, word) in words.iter().enumerate() {
        let length = word.text.chars().count().saturating_add(1);
        if i > start && count.saturating_add(length) > max.max(1) {
            result.push(start..i);
            start = i;
            count = 0;
        }
        count = count.saturating_add(length);
    }
    if start < words.len() {
        result.push(start..words.len());
    }
    result
}

/// Inputs to [word_sync_captions].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct WordSyncCaptionsProps {
    /// words.
    pub words: Vec<SyncWord>,
    /// time.
    pub time: f32,
    /// variant.
    pub variant: WordSyncVariant,
    /// on seek.
    pub on_seek: Option<Callback<f32>>,
    /// max chars.
    pub max_chars: usize,
    /// label.
    pub label: String,
}

impl Default for WordSyncCaptionsProps {
    fn default() -> Self {
        Self {
            words: Default::default(),
            time: Default::default(),
            variant: Default::default(),
            on_seek: Default::default(),
            max_chars: 36,
            label: "Timed captions".into(),
        }
    }
}

impl WordSyncCaptionsProps {
    /// Set words.
    #[must_use]
    pub fn words(mut self, value: Vec<SyncWord>) -> Self {
        self.words = value;
        self
    }

    /// Set time.
    #[must_use]
    pub fn time(mut self, value: f32) -> Self {
        self.time = value;
        self
    }

    /// Set variant.
    #[must_use]
    pub fn variant(mut self, value: WordSyncVariant) -> Self {
        self.variant = value;
        self
    }

    /// Set the on seek callback.
    #[must_use]
    pub fn on_seek(mut self, callback: impl Fn(f32) + 'static) -> Self {
        self.on_seek = Some(Callback::new(callback));
        self
    }

    /// Set max chars.
    #[must_use]
    pub fn max_chars(mut self, value: usize) -> Self {
        self.max_chars = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }
}

/// Highlight speech timings without changing the text layout.
pub fn word_sync_captions<M>(props: impl IntoValue<WordSyncCaptionsProps, M>) -> Element {
    let props: Value<WordSyncCaptionsProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let words = Computed::new(move || data.with(|p| p.words.clone()));
        let full =
            Computed::new(move || words.with(|w| w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")));
        let lines = Computed::new(move || words.with(|w| lines(w, data.with(|p| p.max_chars))));
        let active = Computed::new(move || {
            let at = data.with(|p| p.time);
            words.with(|words| words.iter().rposition(|w| w.start <= at).unwrap_or(0))
        });
        let paragraph = move || data.with(|p| p.variant == WordSyncVariant::Paragraph);
        let shown = Computed::new(move || {
            if paragraph() {
                return vec![(0, 0..words.with(Vec::len))];
            }
            lines.with(|lines| {
                let line = lines.iter().position(|r| r.contains(&active.get())).unwrap_or(0);
                let page = line.checked_div(2).unwrap_or(0).saturating_mul(2);
                lines
                    .iter()
                    .enumerate()
                    .skip(page)
                    .take(2)
                    .map(|(i, line)| (i, line.clone()))
                    .collect()
            })
        });
        div()
            .named("word-sync-captions")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.label.clone())))
            .aria_description(move || full.get())
            .min_height(move || if paragraph() { 20.0 } else { 50.0 })
            .child(each(
                move || shown.get(),
                |(id, _)| *id,
                move |line| {
                    div()
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(3.0)
                        .aria_hidden(true)
                        .child(each(
                            move || line.with_item(|(_, r)| r.clone().collect::<Vec<_>>()),
                            |i| *i,
                            move |item| {
                                let index = item.key();
                                let word = Computed::new(move || {
                                    words.with(|all| all.get(index).cloned().unwrap_or_default())
                                });
                                let at = move || data.with(|p| p.time);
                                let current = move || word.with(|w| (w.start..w.end).contains(&at()));
                                let karaoke = move || data.with(|p| p.variant == WordSyncVariant::Karaoke);
                                div()
                                    .named("word-sync-captions-word")
                                    .position(Position::Relative)
                                    .background(move || {
                                        if current() && !karaoke() {
                                            c.get().fill_hover
                                        } else {
                                            gui::Color::TRANSPARENT
                                        }
                                    })
                                    .transition(Properties::BACKGROUND)
                                    .duration_ms(move || if crate::motion::reduced() { 0.0 } else { 100.0 })
                                    .child(
                                        div()
                                            .position(Position::Absolute)
                                            .left(0.0)
                                            .bottom(0.0)
                                            .height(2.0)
                                            .width(move || {
                                                pct(if karaoke() && current() {
                                                    word.with(|w| unit((at() - w.start) / (w.end - w.start))) * 100.0
                                                } else {
                                                    0.0
                                                })
                                            })
                                            .background(move || c.get().accent)
                                            .pass_through(),
                                    )
                                    .child(text_bound(move || word.with(|w| w.text.clone())).text_color(move || {
                                        if word.with(|w| w.start <= at()) {
                                            c.get().fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    }))
                                    .on_click(move |_| {
                                        source.now(|p| {
                                            if let Some(seek) = &p.on_seek {
                                                seek.call(word.with_untracked(|w| w.start));
                                            }
                                        })
                                    })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
