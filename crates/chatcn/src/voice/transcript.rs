//! A windowed transcript with optional timestamp seeking.
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, div, text_bound};
use gui::{Computed, Role};
use shadcn::{ButtonSize, ButtonVariant, button};
use shadcn::{MessageScrollerDefaultScrollPosition, MessageScrollerProps, message_scroller, message_scroller_provider};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TranscriptRole {
    /// User.
    #[default]
    User,
    /// Assistant.
    Assistant,
    /// System.
    System,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TranscriptChannel {
    /// Voice.
    #[default]
    Voice,
    /// Text.
    Text,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TranscriptLayout {
    /// Stacked.
    #[default]
    Stacked,
    /// Inline.
    Inline,
}

/// One turn, with stable identity across interim and final updates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranscriptSegment {
    /// Stable utterance id.
    pub id: String,
    /// Speaker role.
    pub role: TranscriptRole,
    /// Optional name overriding the role.
    pub speaker: Option<String>,
    /// Settled text.
    pub text: String,
    /// Provisional text.
    pub interim: String,
    /// Time in milliseconds from session start.
    pub at: u64,
    /// Spoken or typed.
    pub channel: TranscriptChannel,
    /// True if speech was cut off.
    pub interrupted: bool,
    /// Text the speaker did not finish saying.
    pub unspoken: String,
    /// True during a live turn.
    pub live: bool,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct TranscriptProps {
    /// Segments.
    pub segments: Value<Vec<TranscriptSegment>>,
    /// User label.
    pub user_label: Value<String>,
    /// Assistant label.
    pub assistant_label: Value<String>,
    /// Follow.
    pub follow: Value<bool>,
    /// On seek.
    pub on_seek: Option<Callback<u64>>,
    /// Active id.
    pub active_id: Value<Option<String>>,
    /// Show timestamps.
    pub show_timestamps: Value<bool>,
    /// Layout.
    pub layout: Value<TranscriptLayout>,
    /// Empty.
    pub empty: Value<String>,
    /// Label.
    pub label: Value<String>,
    /// Announce.
    pub announce: Value<bool>,
}

impl Default for TranscriptProps {
    fn default() -> Self {
        Self {
            segments: Value::Fixed(Vec::new()),
            user_label: Value::Fixed("You".into()),
            assistant_label: Value::Fixed("Assistant".into()),
            follow: Value::Fixed(true),
            on_seek: None,
            active_id: Value::Fixed(None),
            show_timestamps: Value::Fixed(true),
            layout: Value::Fixed(TranscriptLayout::Stacked),
            empty: Value::Fixed("No transcript yet".into()),
            label: Value::Fixed("Transcript".into()),
            announce: Value::Fixed(true),
        }
    }
}

impl TranscriptProps {
    /// Bind segments to a value or getter.
    pub fn segments<M>(mut self, value: impl IntoValue<Vec<TranscriptSegment>, M>) -> Self {
        self.segments = value.into_value();
        self
    }

    /// Bind user label to a value or getter.
    pub fn user_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.user_label = value.into_value();
        self
    }

    /// Bind assistant label to a value or getter.
    pub fn assistant_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.assistant_label = value.into_value();
        self
    }

    /// Bind follow to a value or getter.
    pub fn follow<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.follow = value.into_value();
        self
    }

    /// Register the seek handler.
    pub fn on_seek(mut self, f: impl Fn(u64) + 'static) -> Self {
        self.on_seek = Some(Callback::from(f));
        self
    }

    /// Bind active id to a value or getter.
    pub fn active_id<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.active_id = value.into_value();
        self
    }

    /// Bind show timestamps to a value or getter.
    pub fn show_timestamps<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.show_timestamps = value.into_value();
        self
    }

    /// Bind layout to a value or getter.
    pub fn layout<M>(mut self, value: impl IntoValue<TranscriptLayout, M>) -> Self {
        self.layout = value.into_value();
        self
    }

    /// Bind empty to a value or getter.
    pub fn empty<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.empty = value.into_value();
        self
    }

    /// Bind label to a value or getter.
    pub fn label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.label = value.into_value();
        self
    }

    /// Bind announce to a value or getter.
    pub fn announce<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.announce = value.into_value();
        self
    }
}

pub(crate) fn timestamp(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn turn(row: Computed<TranscriptSegment>, p: TranscriptProps) -> gui::Div {
    let c = use_chatcn();
    let title = p.clone();
    let date = p.show_timestamps.clone();
    let seek = p.on_seek;
    div()
        .named("transcript-segment")
        .display(Display::Flex)
        .flex_direction(move || {
            if read(&p.layout) == TranscriptLayout::Inline {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            }
        })
        .gap(4.0)
        .padding(6.0)
        .background(move || {
            read(&p.active_id)
                .filter(|id| row.with(|r| r.id == *id))
                .map(|_| c.get().inset)
        })
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .align_items(Align::Center)
                .child(
                    text_bound(move || {
                        row.with(|r| {
                            let name = r.speaker.clone().unwrap_or_else(|| match r.role {
                                TranscriptRole::User => read(&title.user_label),
                                TranscriptRole::Assistant => read(&title.assistant_label),
                                TranscriptRole::System => "System".into(),
                            });
                            if r.channel == TranscriptChannel::Text {
                                format!("{name} · Typed")
                            } else {
                                name
                            }
                        })
                    })
                    .text_size(12.0)
                    .font_weight(600),
                )
                .child(show(
                    move || read(&date),
                    move || {
                        let stamp = text_bound(move || row.with(|r| timestamp(r.at)))
                            .text_size(11.0)
                            .text_color(move || c.get().fg_muted);
                        if let Some(f) = seek.clone() {
                            button(ButtonVariant::Ghost, ButtonSize::Xs)
                                .named("transcript-seek")
                                .child(stamp)
                                .on_click(move |_| {
                                    f.call(row.with_untracked(|r| r.at));
                                })
                                .into_element()
                        } else {
                            stamp.into_element()
                        }
                    },
                )),
        )
        .child(text_bound(move || {
            row.with(|r| {
                if r.live {
                    format!("{} ▏", r.text)
                } else {
                    r.text.clone()
                }
            })
        }))
        .child(text_bound(move || row.with(|r| r.interim.clone())).text_color(move || c.get().fg_muted))
        .child(show(
            move || row.with(|r| r.interrupted),
            move || {
                text_bound(move || {
                    row.with(|r| {
                        if r.unspoken.is_empty() {
                            "Interrupted".into()
                        } else {
                            format!("Interrupted · {}", r.unspoken)
                        }
                    })
                })
                .text_color(move || c.get().fg_muted)
            },
        ))
}

/// Show a virtualized, focusable log.
pub fn transcript(p: TranscriptProps) -> Element {
    component(move || {
        let empty = p.segments.clone();
        let empty_text = p.empty.clone();
        let announce = p.clone();
        let follow = p.follow.clone();
        div()
            .named("transcript")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .height(220.0)
            .child(show(
                move || read(&empty).is_empty(),
                move || {
                    let v = empty_text.clone();
                    text_bound(move || read(&v))
                },
            ))
            .child(message_scroller_provider(
                move || {
                    MessageScrollerProps::default()
                        .auto_scroll(read(&follow))
                        .default_scroll_position(MessageScrollerDefaultScrollPosition::End)
                },
                move |scroller| {
                    let data = p.segments.clone();
                    let label = p.label.clone();
                    message_scroller().flex_grow(1.0).min_height(0.0).child(
                        scroller
                            .viewport(
                                move || read(&data),
                                |r: &TranscriptSegment| (r.id.as_str(), false),
                                move |_, row| turn(row, p.clone()),
                            )
                            .viewport(move |v| {
                                let label = label.clone();
                                v.named("transcript-log")
                                    .role(Role::Log)
                                    .aria_label(move || Some(read(&label)))
                                    .focusable()
                            }),
                    )
                },
            ))
            .child(crate::conversation::parts::announcer(
                "transcript-announcement",
                move || {
                    if read(&announce.announce) {
                        read(&announce.segments)
                            .into_iter()
                            .rev()
                            .find(|r| r.role == TranscriptRole::Assistant && !r.live)
                            .map(|r| r.text)
                            .unwrap_or_default()
                    } else {
                        String::new()
                    }
                },
            ))
    })
    .into_element()
}
