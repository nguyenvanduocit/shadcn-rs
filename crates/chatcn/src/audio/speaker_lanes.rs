//! Review diarized segments by speaker.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, field, fraction, keyed, panel, row, use_chatcn, window};
use gui::component::{each, show};
use gui::{Callback, Live, div, text_bound};

/// One speaker lane.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeakerLane {
    /// Stable speaker id.
    pub id: String,
    /// Visible speaker name.
    pub name: String,
}

/// One diarized interval.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeakerLaneSegment {
    /// Stable segment id.
    pub id: String,
    /// Speaker id.
    pub speaker: String,
    /// Start in seconds.
    pub start: f32,
    /// End in seconds.
    pub end: f32,
    /// Optional transcript.
    pub text: Option<String>,
}

/// Inputs to [speaker_lanes].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SpeakerLanesProps {
    /// speakers.
    pub speakers: Vec<SpeakerLane>,
    /// segments.
    pub segments: Vec<SpeakerLaneSegment>,
    /// duration.
    pub duration: f32,
    /// current time.
    pub current_time: f32,
    /// on seek.
    pub on_seek: Option<Callback<f32>>,
    /// on rename.
    pub on_rename: Option<Callback<(String, String)>>,
    /// on merge.
    pub on_merge: Option<Callback<(String, String)>>,
}

impl Default for SpeakerLanesProps {
    fn default() -> Self {
        Self {
            speakers: Default::default(),
            segments: Default::default(),
            duration: Default::default(),
            current_time: Default::default(),
            on_seek: Default::default(),
            on_rename: Default::default(),
            on_merge: Default::default(),
        }
    }
}

impl SpeakerLanesProps {
    /// Sets speakers.
    #[must_use]
    pub fn speakers(mut self, value: Vec<SpeakerLane>) -> Self {
        self.speakers = value;
        self
    }

    /// Sets segments.
    #[must_use]
    pub fn segments(mut self, value: Vec<SpeakerLaneSegment>) -> Self {
        self.segments = value;
        self
    }

    /// Sets duration.
    #[must_use]
    pub fn duration(mut self, value: f32) -> Self {
        self.duration = value;
        self
    }

    /// Sets current time.
    #[must_use]
    pub fn current_time(mut self, value: f32) -> Self {
        self.current_time = value;
        self
    }

    /// Installs the on seek handler.
    #[must_use]
    pub fn on_seek(mut self, handler: impl Fn(f32) + 'static) -> Self {
        self.on_seek = Some(Callback::new(handler));
        self
    }

    /// Installs the on rename handler.
    #[must_use]
    pub fn on_rename(mut self, handler: impl Fn((String, String)) + 'static) -> Self {
        self.on_rename = Some(Callback::new(handler));
        self
    }

    /// Installs the on merge handler.
    #[must_use]
    pub fn on_merge(mut self, handler: impl Fn((String, String)) + 'static) -> Self {
        self.on_merge = Some(Callback::new(handler));
        self
    }
}

/// Review diarized segments by speaker.
pub fn speaker_lanes<M>(props: impl IntoValue<SpeakerLanesProps, M>) -> Element {
    let props: Value<SpeakerLanesProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let speakers = Computed::new(move || data.with(|p| p.speakers.clone()));
        panel(c, "speaker-lanes")
            .padding(12.0)
            .gap(8.0)
            .child(show(
                move || speakers.with(Vec::is_empty),
                || div().child("No speaker lanes yet"),
            ))
            .child(window(
                speakers,
                |speaker| speaker.id.clone(),
                400.0,
                move |speaker| {
                    let segments = move || {
                        data.with(|p| {
                            speaker.with(|s| {
                                p.segments
                                    .iter()
                                    .filter(|segment| segment.speaker == s.id)
                                    .cloned()
                                    .collect::<Vec<_>>()
                            })
                        })
                    };
                    let talk_time = move || segments().iter().map(|s| (s.end - s.start).max(0.0)).sum::<f32>();
                    row(8.0)
                        .child(text_bound(move || {
                            speaker.with(|s| {
                                format!(
                                    "{}  {:.1} s  {:.0}%",
                                    s.name,
                                    talk_time(),
                                    data.with(|p| fraction(talk_time(), p.duration)) * 100.0
                                )
                            })
                        }))
                        .child(show(
                            move || data.with(|p| p.on_rename.is_some()),
                            move || {
                                field(
                                    shadcn::input()
                                        .named("speaker-lanes-rename")
                                        .width(120.0)
                                        .map(|el| el.aria_label(Some("Speaker name".into()))),
                                    move || speaker.with(|s| s.name.clone()),
                                    move |name| {
                                        source.now(|p| {
                                            if let Some(rename) = &p.on_rename {
                                                rename.call((speaker.with_untracked(|s| s.id.clone()), name));
                                            }
                                        })
                                    },
                                )
                            },
                        ))
                        .child(row(3.0).child(keyed(
                            segments,
                            |s| s.id.clone(),
                            move |_, segment| {
                                action(
                                    "speaker-lanes-segment",
                                    move || {
                                        segment.with(|s| {
                                            format!("{:.1}–{:.1} s {}", s.start, s.end, s.text.as_deref().unwrap_or(""))
                                        })
                                    },
                                    move || data.with(|p| p.on_seek.is_none()),
                                    move || {
                                        source.now(|p| {
                                            if let Some(seek) = &p.on_seek {
                                                seek.call(segment.with_untracked(|s| s.start));
                                            }
                                        })
                                    },
                                )
                            },
                        )))
                        .child(show(
                            move || data.with(|p| p.on_merge.is_some()),
                            move || {
                                row(4.0).child(each(
                                    move || {
                                        speakers.with(|all| {
                                            speaker.with(|s| {
                                                all.iter().filter(|other| other.id != s.id).cloned().collect::<Vec<_>>()
                                            })
                                        })
                                    },
                                    |s| s.id.clone(),
                                    move |target| {
                                        action(
                                            "speaker-lanes-merge",
                                            move || target.with_item(|s| format!("Merge into {}", s.name)),
                                            || false,
                                            move || {
                                                source.now(|p| {
                                                    if let Some(merge) = &p.on_merge {
                                                        merge.call((
                                                            speaker.with_untracked(|s| s.id.clone()),
                                                            target.key(),
                                                        ));
                                                    }
                                                })
                                            },
                                        )
                                    },
                                ))
                            },
                        ))
                },
            ))
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                data.with(|p| {
                    p.segments
                        .iter()
                        .find(|s| (s.start..s.end).contains(&p.current_time))
                        .and_then(|s| s.text.clone())
                        .unwrap_or_default()
                })
            })))
    })
    .into_element()
}
