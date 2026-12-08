//! Live captions.

use super::transcript::{TranscriptRole, TranscriptSegment};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Text size for live captions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CaptionSize {
    /// Use medium caption text.
    #[default]
    Md,
    /// Use small caption text.
    Sm,
    /// Use large caption text.
    Lg,
    /// Use extra-large caption text.
    Xl,
}
/// Presentation style for live captions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CaptionVariant {
    /// Show captions in the plain style.
    #[default]
    Plain,
    /// Show captions in the overlay style.
    Overlay,
}
/// Horizontal alignment of the caption text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CaptionAlign {
    /// Align text to the start.
    #[default]
    Start,
    /// Center the text.
    Center,
}
/// Availability of live captions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CaptionStatus {
    /// Captions are updating live.
    #[default]
    Live,
    /// Caption updates are paused.
    Paused,
    /// Live captions are unavailable.
    Unavailable,
}

pub(super) fn panel(name: &'static str) -> gui::Div {
    let theme = crate::theme::use_chatcn();
    crate::observability::parts::col(10.0)
        .named(name)
        .padding(16.0)
        .radius(move || theme.get().radius.lg)
        .background(move || theme.get().card)
        .border(1.0)
        .border_color(move || theme.get().border)
        .text_color(move || theme.get().fg)
}

pub(super) fn status_text(read: impl Fn() -> String + 'static) -> gui::Text {
    gui::text_bound(read)
        .role(gui::Role::Status)
        .aria_live(gui::Live::Polite)
        .text_size(13.0)
}

pub(super) fn hint(read: impl Fn() -> String + 'static) -> gui::Text {
    let theme = crate::theme::use_chatcn();
    gui::text_bound(read)
        .text_size(13.0)
        .text_color(move || theme.get().fg_muted)
}

pub(super) fn ordered_ids(ids: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    ids.into_iter().filter(|id| seen.insert(id.clone())).collect()
}

pub(super) fn voice_action(
    name: &'static str,
    label: impl Fn() -> String + 'static,
    enabled: impl Fn() -> bool + Copy + 'static,
    run: impl Fn() + 'static,
) -> shadcn::Button {
    let guard = crate::evals::scores_parts::OnePress::new(enabled);
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .disabled(move || !enabled())
        .child(gui::text_bound(label))
        .on_click(move |_| {
            if enabled() {
                guard.run(&run);
            }
        })
}

/// Inputs and callbacks for live captions.
#[derive(Clone)]
#[non_exhaustive]
pub struct LiveCaptionsProps {
    segments: Value<Vec<TranscriptSegment>>,
    lines: Value<u8>,
    size: Value<CaptionSize>,
    variant: Value<CaptionVariant>,
    align: Value<CaptionAlign>,
    speakers: Value<bool>,
    agent_label: Value<String>,
    user_label: Value<String>,
    status: Value<CaptionStatus>,
    message: Value<String>,
    placeholder: Value<String>,
    announce: Value<bool>,
    label: Value<String>,
}

impl Default for LiveCaptionsProps {
    fn default() -> Self {
        Self {
            segments: Value::Fixed(Vec::new()),
            lines: Value::Fixed(2),
            size: Value::Fixed(CaptionSize::Md),
            variant: Value::Fixed(CaptionVariant::Plain),
            align: Value::Fixed(CaptionAlign::Start),
            speakers: Value::Fixed(true),
            agent_label: Value::Fixed("Assistant".to_owned()),
            user_label: Value::Fixed("You".to_owned()),
            status: Value::Fixed(CaptionStatus::Live),
            message: Value::Fixed("Enable captions to see speech here.".to_owned()),
            placeholder: Value::Fixed("Captions will appear here".to_owned()),
            announce: Value::Fixed(true),
            label: Value::Fixed("Live captions".to_owned()),
        }
    }
}

impl LiveCaptionsProps {
    /// Sets segments.
    #[must_use]
    pub fn segments<M>(mut self, value: impl IntoValue<Vec<TranscriptSegment>, M>) -> Self {
        self.segments = value.into_value();
        self
    }

    /// Sets lines.
    #[must_use]
    pub fn lines<M>(mut self, value: impl IntoValue<u8, M>) -> Self {
        self.lines = value.into_value();
        self
    }

    /// Sets size.
    #[must_use]
    pub fn size<M>(mut self, value: impl IntoValue<CaptionSize, M>) -> Self {
        self.size = value.into_value();
        self
    }

    /// Sets variant.
    #[must_use]
    pub fn variant<M>(mut self, value: impl IntoValue<CaptionVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Sets align.
    #[must_use]
    pub fn align<M>(mut self, value: impl IntoValue<CaptionAlign, M>) -> Self {
        self.align = value.into_value();
        self
    }

    /// Sets speakers.
    #[must_use]
    pub fn speakers<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.speakers = value.into_value();
        self
    }

    /// Sets agent label.
    #[must_use]
    pub fn agent_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.agent_label = value.into_value();
        self
    }

    /// Sets user label.
    #[must_use]
    pub fn user_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.user_label = value.into_value();
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<CaptionStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets message.
    #[must_use]
    pub fn message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.message = value.into_value();
        self
    }

    /// Sets placeholder.
    #[must_use]
    pub fn placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.placeholder = value.into_value();
        self
    }

    /// Sets announce.
    #[must_use]
    pub fn announce<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.announce = value.into_value();
        self
    }

    /// Sets label.
    #[must_use]
    pub fn label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.label = value.into_value();
        self
    }
}

/// Mounts live captions.
#[must_use]
pub fn live_captions(props: LiveCaptionsProps) -> Element {
    gui::once::component(move || {
        let segments = gui::Computed::new(super::parts::live(&props.segments));
        let lines = gui::Computed::new(super::parts::live(&props.lines));
        let size = gui::Computed::new(super::parts::live(&props.size));
        let variant = gui::Computed::new(super::parts::live(&props.variant));
        let align = gui::Computed::new(super::parts::live(&props.align));
        let speakers = gui::Computed::new(super::parts::live(&props.speakers));
        let agent_label = gui::Computed::new(super::parts::live(&props.agent_label));
        let user_label = gui::Computed::new(super::parts::live(&props.user_label));
        let status = gui::Computed::new(super::parts::live(&props.status));
        let message = gui::Computed::new(super::parts::live(&props.message));
        let placeholder = gui::Computed::new(super::parts::live(&props.placeholder));
        let announce = gui::Computed::new(super::parts::live(&props.announce));
        let label = gui::Computed::new(super::parts::live(&props.label));
        let theme = crate::theme::use_chatcn();
        let typography = move || match size.get() {
            CaptionSize::Sm => (13.0, 20.0),
            CaptionSize::Md => (15.0, 24.0),
            CaptionSize::Lg => (18.0, 28.0),
            CaptionSize::Xl => (24.0, 32.0),
        };
        let visible = gui::Computed::new(move || {
            segments.with(|items| {
                let mut rows = items
                    .iter()
                    .rev()
                    .filter(|segment| !segment.text.is_empty() || !segment.interim.is_empty())
                    .take(usize::from(lines.get().clamp(1, 6)))
                    .cloned()
                    .collect::<Vec<_>>();
                rows.reverse();
                rows
            })
        });
        let completed = move || {
            segments.with(|items| {
                items
                    .iter()
                    .filter(|s| {
                        s.role == TranscriptRole::Assistant && !s.live && s.interim.is_empty() && !s.text.is_empty()
                    })
                    .map(|s| (s.id.clone(), s.text.clone()))
                    .collect::<Vec<_>>()
            })
        };
        let heard = gui::Signal::new(gui::untrack(|| {
            completed()
                .into_iter()
                .map(|(id, _)| id)
                .collect::<std::collections::BTreeSet<_>>()
        }));
        let _announcement = gui::watch(completed, move |current, _| {
            let mut previous = heard.get_untracked();
            previous.retain(|id| segments.with(|items| items.iter().any(|s| &s.id == id)));
            for (id, text) in current {
                if previous.insert(id.clone()) && announce.get() && status.get() == CaptionStatus::Live {
                    let _speech = gui::access::announce(text.clone(), gui::access::Live::Polite);
                }
            }
            heard.set(previous);
        });
        panel("live-captions")
            .role(gui::Role::Region)
            .aria_label(move || Some(label.get()))
            .background(move || {
                if variant.get() == CaptionVariant::Overlay {
                    theme.get().scrim
                } else {
                    theme.get().card
                }
            })
            .child(gui::component::show(
                move || status.get() != CaptionStatus::Live,
                move || {
                    status_text(move || match status.get() {
                        CaptionStatus::Paused => "Captions paused".to_owned(),
                        CaptionStatus::Unavailable => message.get(),
                        CaptionStatus::Live => String::new(),
                    })
                },
            ))
            .child(gui::component::show(
                move || visible.with(Vec::is_empty),
                move || hint(move || placeholder.get()),
            ))
            .child(
                gui::div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .opacity(move || if status.get() == CaptionStatus::Live { 1.0 } else { 0.65 })
                    .overflow(Overflow::Hidden)
                    .height(move || {
                        let line: f32 = typography().1;
                        line * f32::from(lines.get().clamp(1, 6))
                    })
                    .justify_content(Justify::End)
                    .child(gui::component::each(
                        move || ordered_ids(visible.with(|items| items.iter().map(|s| s.id.clone()).collect())),
                        Clone::clone,
                        move |row| {
                            let id = row.key();
                            let segment = gui::Computed::new(move || {
                                visible.with(|items| items.iter().find(|s| s.id == id).cloned().unwrap_or_default())
                            });
                            let text_align = move || {
                                if align.get() == CaptionAlign::Center {
                                    TextAlign::Center
                                } else {
                                    TextAlign::Left
                                }
                            };
                            gui::div()
                                .align_items(move || {
                                    if align.get() == CaptionAlign::Center {
                                        Align::Center
                                    } else {
                                        Align::Start
                                    }
                                })
                                .child(
                                    gui::text_bound(move || {
                                        segment.with(|s| {
                                            let name = if !speakers.get() {
                                                String::new()
                                            } else {
                                                let name = s.speaker.clone().unwrap_or_else(|| {
                                                    if s.role == TranscriptRole::Assistant {
                                                        agent_label.get()
                                                    } else {
                                                        user_label.get()
                                                    }
                                                });
                                                format!("{name} · ")
                                            };
                                            let interruption = if s.interrupted { " — interrupted" } else { "" };
                                            format!("{name}{}{interruption}", s.text)
                                        })
                                    })
                                    .text_align(text_align)
                                    .text_size(move || typography().0)
                                    .line_height(move || typography().1),
                                )
                                .child(gui::component::show(
                                    move || segment.with(|s| !s.interim.is_empty()),
                                    move || {
                                        hint(move || segment.with(|s| s.interim.clone()))
                                            .text_align(text_align)
                                            .text_size(move || typography().0)
                                            .line_height(move || typography().1)
                                            .aria_hidden(true)
                                    },
                                ))
                        },
                    )),
            )
    })
    .into_element()
}
