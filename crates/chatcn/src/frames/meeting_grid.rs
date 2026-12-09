//! A meeting stage, captions and a live notes panel.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{each, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, ListState, Role, Signal, div, text, text_bound};
/// A participant tile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MeetingPerson {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Tile initials.
    pub initials: String,
    /// Color index (1 through 5).
    pub tone: usize,
    /// Whether the participant is muted.
    pub muted: bool,
    /// This view's participant.
    pub viewer: bool,
}
/// A note-taking agent tile.
#[derive(Clone, Default, PartialEq)]
pub struct MeetingAssistant {
    /// Display name.
    pub name: String,
    /// Voice level normalized to 0–1.
    pub level: f32,
    /// State shown below its name.
    pub state: String,
}
/// One turn of captions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MeetingCaption {
    /// Stable caption id.
    pub id: String,
    /// Speaker.
    pub speaker: String,
    /// Words received so far.
    pub text: String,
    /// Whether this line is still updating.
    pub live: bool,
}
/// Meeting note kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeetingNoteKind {
    /// Recorded decision.
    #[default]
    Decision,
    /// Assigned action.
    Action,
}
/// One note, timestamped in the meeting.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MeetingNote {
    /// Stable id.
    pub id: String,
    /// Classification.
    pub kind: MeetingNoteKind,
    /// Note text.
    pub text: String,
    /// Timestamp.
    pub at: String,
    /// Whether more text is expected.
    pub streaming: bool,
}
/// Configuration for MeetingGrid.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct MeetingGridProps {
    /// The people.
    pub people: Vec<MeetingPerson>,
    /// The assistant.
    pub assistant: Option<MeetingAssistant>,
    /// The speaking.
    pub speaking: Option<String>,
    /// The level.
    pub level: f32,
    /// The captions.
    pub captions: Vec<MeetingCaption>,
    /// The notes.
    pub notes: Vec<MeetingNote>,
    /// The title.
    pub title: String,
    /// The elapsed.
    pub elapsed: String,
    /// The default captions.
    pub default_captions: bool,
    /// The on leave.
    pub on_leave: Option<Callback<()>>,
    /// The clearing.
    pub clearing: bool,
    /// The frame.
    pub frame: FrameOptions,
}
impl Default for MeetingGridProps {
    fn default() -> Self {
        Self {
            people: Default::default(),
            assistant: Default::default(),
            speaking: Default::default(),
            level: Default::default(),
            captions: Default::default(),
            notes: Default::default(),
            title: "Meeting".into(),
            elapsed: Default::default(),
            default_captions: true,
            on_leave: Default::default(),
            clearing: Default::default(),
            frame: FrameOptions::desktop(1280.0, 760.0),
        }
    }
}
impl MeetingGridProps {
    setters!(people: Vec<MeetingPerson>, assistant: Option<MeetingAssistant>, speaking: Option<String>, level: f32, captions: Vec<MeetingCaption>, notes: Vec<MeetingNote>, title: String, elapsed: String, default_captions: bool, on_leave: Option<Callback<()>>, clearing: bool, frame: FrameOptions);
}

/// Render a meeting with local microphone and captions controls.
pub fn meeting_grid<M>(props: impl IntoValue<MeetingGridProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let captions = Signal::new(gui::untrack(|| data.with(|p| p.default_captions)));
        let muted_me = Signal::new(false);
        let notes = Computed::new(move || data.with(|p| p.notes.clone()));
        let narrow = move || data.with(|p| p.frame.viewport.width < 760.0);
        let c = use_chatcn();
        frame_viewport(
            move || data.with(|p| p.frame),
            row(0.0)
                .named("meeting-grid")
                .height(pct(100.0))
                .flex_direction(move || {
                    if narrow() {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    }
                })
                .align_items(Align::Stretch)
                .child(
                    col(12.0)
                        .padding(14.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .background(move || c.get().inset)
                        .child(
                            row(8.0)
                                .justify_content(Justify::Between)
                                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                                .child(muted(move || data.with(|p| p.elapsed.clone())).tabular_nums(true)),
                        )
                        .child(
                            row(8.0)
                                .flex_grow(1.0)
                                .flex_wrap(true)
                                .align_content(Justify::Center)
                                .child(each(
                                    move || data.with(|p| p.people.clone()),
                                    |p| p.id.clone(),
                                    move |person| {
                                        let talking = move || {
                                            person.with_item(|p| data.with(|cfg| cfg.speaking.as_ref() == Some(&p.id)))
                                        };
                                        panel(6.0)
                                            .named("meeting-grid-person")
                                            .min_width(132.0)
                                            .min_height(122.0)
                                            .flex_grow(1.0)
                                            .justify_content(Justify::Center)
                                            .align_items(Align::Center)
                                            .ring(move || {
                                                talking().then(|| {
                                                    Ring::new(
                                                        2.0,
                                                        c.get()
                                                            .accent
                                                            .opacity(0.4 + 0.6 * unit(data.with(|p| p.level))),
                                                    )
                                                })
                                            })
                                            .child(
                                                row(0.0)
                                                    .size(46.0)
                                                    .radius(23.0)
                                                    .justify_content(Justify::Center)
                                                    .background(move || {
                                                        person.with_item(|p| {
                                                            let palette = c.shadcn().colors();
                                                            palette
                                                                .chart
                                                                .get(p.tone.saturating_sub(1) % 5)
                                                                .copied()
                                                                .unwrap_or_else(|| c.get().accent)
                                                                .opacity(0.24)
                                                        })
                                                    })
                                                    .child(
                                                        text_bound(move || person.with_item(|p| p.initials.clone()))
                                                            .font_weight(650),
                                                    ),
                                            )
                                            .child(muted(move || {
                                                person.with_item(|p| {
                                                    let name = if p.viewer { "You" } else { &p.name };
                                                    format!(
                                                        "{name}{}",
                                                        if if p.viewer { muted_me.get() } else { p.muted } {
                                                            " · Muted"
                                                        } else {
                                                            ""
                                                        }
                                                    )
                                                })
                                            }))
                                    },
                                ))
                                .child(show(
                                    move || data.with(|p| p.assistant.is_some()),
                                    move || {
                                        panel(6.0)
                                            .min_width(132.0)
                                            .min_height(122.0)
                                            .flex_grow(1.0)
                                            .align_items(Align::Center)
                                            .child(
                                                div()
                                                    .size(44.0)
                                                    .radius(22.0)
                                                    .background(move || c.get().accent)
                                                    .opacity(move || {
                                                        0.4 + 0.6
                                                            * unit(data.with(|p| {
                                                                p.assistant.as_ref().map_or(0.0, |p| p.level)
                                                            }))
                                                    }),
                                            )
                                            .child(text_bound(move || {
                                                data.with(|p| {
                                                    p.assistant.as_ref().map_or_else(String::new, |p| p.name.clone())
                                                })
                                            }))
                                            .child(muted(move || {
                                                data.with(|p| {
                                                    p.assistant.as_ref().map_or_else(String::new, |p| p.state.clone())
                                                })
                                            }))
                                    },
                                )),
                        )
                        .child(show(
                            move || captions.get() && !data.with(|p| p.clearing),
                            move || {
                                panel(4.0)
                                    .named("meeting-grid-captions")
                                    .role(Role::Log)
                                    .aria_label("Captions")
                                    .min_height(54.0)
                                    .child(
                                        text_bound(move || {
                                            data.with(|p| {
                                                p.captions
                                                    .last()
                                                    .map_or_else(String::new, |c| format!("{}: {}", c.speaker, c.text))
                                            })
                                        })
                                        .line_clamp(2),
                                    )
                                    .child(crate::agents::parts::announcer("meeting-caption-final", move || {
                                        data.with(|p| {
                                            p.captions
                                                .iter()
                                                .rev()
                                                .find(|c| !c.live)
                                                .map(|c| format!("{}: {}", c.speaker, c.text))
                                        })
                                    }))
                            },
                        ))
                        .child(
                            row(8.0)
                                .role(Role::Toolbar)
                                .justify_content(Justify::Center)
                                .child(button(
                                    "meeting-grid-mic",
                                    move || if muted_me.get() { "Unmute" } else { "Mute" }.into(),
                                    || false,
                                    move || muted_me.set(!muted_me.get_untracked()),
                                ))
                                .child(button(
                                    "meeting-grid-toggle-captions",
                                    move || {
                                        if captions.get() {
                                            "Hide captions"
                                        } else {
                                            "Show captions"
                                        }
                                        .into()
                                    },
                                    || false,
                                    move || captions.set(!captions.get_untracked()),
                                ))
                                .child(button(
                                    "meeting-grid-leave",
                                    || "Leave".into(),
                                    move || data.with(|p| p.on_leave.is_none()),
                                    move || {
                                        if let Some(cb) = latest.now(|p| p.on_leave.clone()) {
                                            cb.call(());
                                        }
                                    },
                                )),
                        ),
                )
                .child(
                    col(7.0)
                        .named("meeting-grid-notes")
                        .min_height(0.0)
                        .padding(10.0)
                        .width(move || {
                            if narrow() {
                                Length::Fraction(1.0)
                            } else {
                                Length::Px(310.0)
                            }
                        })
                        .height(move || {
                            if narrow() {
                                Length::Px(200.0)
                            } else {
                                Length::Fraction(1.0)
                            }
                        })
                        .child(text("Meeting notes").font_weight(600))
                        .child(show(
                            move || notes.with(Vec::is_empty),
                            || muted(|| "No notes yet".into()),
                        ))
                        .child(
                            windowed(
                                ListState::new(68.0),
                                notes,
                                |n| &n.id,
                                move |n| {
                                    let visible = reveal_words(
                                        move || n.with(|n| (n.text.clone(), n.streaming)),
                                        std::time::Duration::from_millis(40),
                                    );
                                    panel(4.0)
                                        .animation(crate::motion::fade_in(0.2))
                                        .child(muted(move || {
                                            n.with(|n| {
                                                format!(
                                                    "{} · {}",
                                                    if n.kind == MeetingNoteKind::Decision {
                                                        "Decision"
                                                    } else {
                                                        "Action"
                                                    },
                                                    n.at
                                                )
                                            })
                                        }))
                                        .child(gui::text_spans(move || {
                                            n.with(|n| reveal_spans(&n.text, visible.get(), c.get().fg))
                                        }))
                                },
                            )
                            .flex_grow(1.0)
                            .min_height(0.0),
                        )
                        .child(crate::agents::parts::announcer("meeting-note-final", move || {
                            notes.with(|v| v.iter().rev().find(|n| !n.streaming).map(|n| n.text.clone()))
                        })),
                ),
        )
    })
    .into_element()
}
