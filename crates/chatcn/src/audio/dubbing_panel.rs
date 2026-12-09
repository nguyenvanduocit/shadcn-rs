//! Review translations and their recorded takes.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, col, field, panel, range, row, use_chatcn, window};
use super::song_card::AudioTake;
use crate::observability::parts::narrow;
use gui::component::{each, show};
use gui::{Callback, Live, Role, div, text_bound};

/// A source or target language.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DubLanguage {
    /// BCP 47 code.
    pub code: String,
    /// Display name.
    pub label: String,
    /// Whether the text is right to left.
    pub rtl: bool,
}

/// Speaker and assigned voice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DubSpeaker {
    /// Stable speaker id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Optional target voice.
    pub voice: Option<String>,
}

/// A translated turn and its latest take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DubLine {
    /// Stable line id.
    pub id: String,
    /// Speaker id.
    pub speaker: String,
    /// Slot start.
    pub start: f32,
    /// Slot end.
    pub end: f32,
    /// Original text.
    pub source: String,
    /// Translated text.
    pub target: String,
    /// Latest recorded translation.
    pub take: Option<AudioTake>,
    /// Text spoken in that take.
    pub voiced_text: Option<String>,
    /// Approval flag.
    pub approved: bool,
    /// Latest voice error.
    pub error: Option<String>,
}
impl DubLine {
    fn stale(&self) -> bool {
        self.take.is_some() && self.voiced_text.as_ref() != Some(&self.target)
    }
}
/// Which language track to audition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DubTrack {
    /// Original recording.
    Source,
    /// Translated take.
    Dub,
}

/// Inputs to [dubbing_panel].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DubbingPanelProps {
    /// source language.
    pub source_language: DubLanguage,
    /// target language.
    pub target_language: DubLanguage,
    /// target languages.
    pub target_languages: Vec<DubLanguage>,
    /// on target language change.
    pub on_target_language_change: Option<Callback<DubLanguage>>,
    /// speakers.
    pub speakers: Vec<DubSpeaker>,
    /// lines.
    pub lines: Vec<DubLine>,
    /// on lines change.
    pub on_lines_change: Option<Callback<Vec<DubLine>>>,
    /// on play.
    pub on_play: Option<Callback<(DubLine, DubTrack)>>,
    /// on stop.
    pub on_stop: Option<Callback<()>>,
    /// playing.
    pub playing: Option<(String, DubTrack)>,
    /// on revoice.
    pub on_revoice: Option<Callback<DubLine>>,
    /// duration.
    pub duration: f32,
    /// current time.
    pub current_time: f32,
    /// on seek.
    pub on_seek: Option<Callback<f32>>,
    /// translating.
    pub translating: bool,
    /// tolerance.
    pub tolerance: f32,
}

impl Default for DubbingPanelProps {
    fn default() -> Self {
        Self {
            source_language: Default::default(),
            target_language: Default::default(),
            target_languages: Default::default(),
            on_target_language_change: Default::default(),
            speakers: Default::default(),
            lines: Default::default(),
            on_lines_change: Default::default(),
            on_play: Default::default(),
            on_stop: Default::default(),
            playing: Default::default(),
            on_revoice: Default::default(),
            duration: Default::default(),
            current_time: Default::default(),
            on_seek: Default::default(),
            translating: Default::default(),
            tolerance: 0.3,
        }
    }
}

impl DubbingPanelProps {
    /// Sets source language.
    #[must_use]
    pub fn source_language(mut self, value: DubLanguage) -> Self {
        self.source_language = value;
        self
    }

    /// Sets target language.
    #[must_use]
    pub fn target_language(mut self, value: DubLanguage) -> Self {
        self.target_language = value;
        self
    }

    /// Sets target languages.
    #[must_use]
    pub fn target_languages(mut self, value: Vec<DubLanguage>) -> Self {
        self.target_languages = value;
        self
    }

    /// Installs the on target language change handler.
    #[must_use]
    pub fn on_target_language_change(mut self, handler: impl Fn(DubLanguage) + 'static) -> Self {
        self.on_target_language_change = Some(Callback::new(handler));
        self
    }

    /// Sets speakers.
    #[must_use]
    pub fn speakers(mut self, value: Vec<DubSpeaker>) -> Self {
        self.speakers = value;
        self
    }

    /// Sets lines.
    #[must_use]
    pub fn lines(mut self, value: Vec<DubLine>) -> Self {
        self.lines = value;
        self
    }

    /// Installs the on lines change handler.
    #[must_use]
    pub fn on_lines_change(mut self, handler: impl Fn(Vec<DubLine>) + 'static) -> Self {
        self.on_lines_change = Some(Callback::new(handler));
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn((DubLine, DubTrack)) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Installs the on stop handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_stop = Some(Callback::new(handler));
        self
    }

    /// Sets playing.
    #[must_use]
    pub fn playing(mut self, value: Option<(String, DubTrack)>) -> Self {
        self.playing = value;
        self
    }

    /// Installs the on revoice handler.
    #[must_use]
    pub fn on_revoice(mut self, handler: impl Fn(DubLine) + 'static) -> Self {
        self.on_revoice = Some(Callback::new(handler));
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

    /// Sets translating.
    #[must_use]
    pub fn translating(mut self, value: bool) -> Self {
        self.translating = value;
        self
    }

    /// Sets tolerance.
    #[must_use]
    pub fn tolerance(mut self, value: f32) -> Self {
        self.tolerance = value;
        self
    }
}

/// Review translations and their recorded takes.
pub fn dubbing_panel<M>(props: impl IntoValue<DubbingPanelProps, M>) -> Element {
    let props: Value<DubbingPanelProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let lines = Computed::new(move || data.with(|p| p.lines.clone()));
        panel(c, "dubbing-panel")
            .padding(12.0)
            .gap(8.0)
            .child(text_bound(move || {
                data.with(|p| format!("{} → {}", p.source_language.label, p.target_language.label))
            }))
            .child(row(6.0).child(each(
                move || data.with(|p| p.target_languages.clone()),
                |l| l.code.clone(),
                move |item| {
                    action(
                        "dubbing-panel-language",
                        move || item.with_item(|l| l.label.clone()),
                        move || data.with(|p| p.on_target_language_change.is_none()),
                        move || {
                            source.now(|p| {
                                if let Some(change) = &p.on_target_language_change {
                                    change.call(item.item_untracked());
                                }
                            })
                        },
                    )
                },
            )))
            .child(range(
                "dubbing-panel-seek",
                move || f64::from(data.with(|p| p.current_time)),
                || 0.0,
                move || f64::from(data.with(|p| p.duration.max(0.0))),
                0.1,
                move || data.with(|p| p.on_seek.is_none()),
                move |to| {
                    source.now(|p| {
                        if let Some(seek) = &p.on_seek {
                            seek.call(narrow(to));
                        }
                    })
                },
            ))
            .child(show(
                move || lines.with(|lines| lines.iter().any(DubLine::stale)),
                move || {
                    action(
                        "dubbing-panel-revoice-all",
                        || "Re-voice changed lines".into(),
                        move || data.with(|p| p.on_revoice.is_none()),
                        move || {
                            source.now(|p| {
                                if let Some(revoice) = &p.on_revoice {
                                    for line in p.lines.iter().filter(|line| line.stale()) {
                                        revoice.call(line.clone());
                                    }
                                }
                            })
                        },
                    )
                },
            ))
            .child(show(move || lines.with(Vec::is_empty), || div().child("No lines yet")))
            .child(window(
                lines,
                |line| line.id.clone(),
                460.0,
                move |line| {
                    let edit = move |f: &dyn Fn(&mut DubLine)| {
                        source.now(|p| {
                            let id = line.with_untracked(|line| line.id.clone());
                            let mut next = p.lines.clone();
                            if let (Some(change), Some(line)) =
                                (&p.on_lines_change, next.iter_mut().find(|l| l.id == id))
                            {
                                f(line);
                                change.call(next);
                            }
                        })
                    };
                    col(5.0)
                        .child(text_bound(move || {
                            data.with(|p| {
                                line.with(|line| {
                                    format!(
                                        "{:.1} s · {}",
                                        line.start,
                                        p.speakers
                                            .iter()
                                            .find(|s| s.id == line.speaker)
                                            .map_or(line.speaker.as_str(), |s| s.name.as_str())
                                    )
                                })
                            })
                        }))
                        .child(
                            div()
                                .lang(move || Some(data.with(|p| p.source_language.code.clone())))
                                .child(text_bound(move || line.with(|l| l.source.clone()))),
                        )
                        .child(field(
                            shadcn::input()
                                .named("dubbing-panel-target")
                                .read_only(move || data.with(|p| p.on_lines_change.is_none()))
                                .map(move |el| {
                                    el.text_align(move || {
                                        if data.with(|p| p.target_language.rtl) {
                                            TextAlign::Right
                                        } else {
                                            TextAlign::Left
                                        }
                                    })
                                }),
                            move || line.with(|l| l.target.clone()),
                            move |target| {
                                edit(&|line| {
                                    line.target.clone_from(&target);
                                    line.approved = false;
                                })
                            },
                        ))
                        .child(div().aria_live(Live::Polite).child(text_bound(move || {
                            data.with(|p| {
                                line.with(|line| {
                                    if line.target.is_empty() && p.translating {
                                        return "Translating…".into();
                                    }
                                    if line.stale() {
                                        return "Translation changed · re-voice this line".into();
                                    }
                                    if let Some(take) = &line.take {
                                        let extra = take.duration - (line.end - line.start);
                                        if extra > p.tolerance.max(0.0) {
                                            return format!("Take runs {extra:.1} s long · shorten the translation");
                                        }
                                    }
                                    String::new()
                                })
                            })
                        })))
                        .child(
                            row(6.0)
                                .children([DubTrack::Source, DubTrack::Dub].map(|track| {
                                    action(
                                        "dubbing-panel-play",
                                        move || {
                                            data.with(|p| {
                                                line.with(|l| {
                                                    let language = if track == DubTrack::Source {
                                                        &p.source_language
                                                    } else {
                                                        &p.target_language
                                                    };
                                                    format!(
                                                        "{} {} at {:.1} s",
                                                        if p.playing.as_ref() == Some(&(l.id.clone(), track)) {
                                                            "Stop"
                                                        } else {
                                                            "Play"
                                                        },
                                                        language.label,
                                                        l.start
                                                    )
                                                })
                                            })
                                        },
                                        move || {
                                            data.with(|p| {
                                                p.on_play.is_none()
                                                    || (track == DubTrack::Dub && line.with(|l| l.take.is_none()))
                                            })
                                        },
                                        move || {
                                            source.now(|p| {
                                                let l = line.get_untracked();
                                                if p.playing.as_ref() == Some(&(l.id.clone(), track)) {
                                                    if let Some(stop) = &p.on_stop {
                                                        stop.call(());
                                                    }
                                                } else if let Some(play) = &p.on_play {
                                                    play.call((l, track));
                                                }
                                            })
                                        },
                                    )
                                }))
                                .child(action(
                                    "dubbing-panel-approve",
                                    move || {
                                        if line.with(|l| l.approved) {
                                            "Approved"
                                        } else {
                                            "Approve"
                                        }
                                        .into()
                                    },
                                    move || data.with(|p| p.on_lines_change.is_none()),
                                    move || edit(&|l| l.approved = !l.approved),
                                ))
                                .child(action(
                                    "dubbing-panel-revoice",
                                    || "Re-voice".into(),
                                    move || data.with(|p| p.on_revoice.is_none()),
                                    move || {
                                        source.now(|p| {
                                            if let Some(revoice) = &p.on_revoice {
                                                revoice.call(line.get_untracked());
                                            }
                                        })
                                    },
                                )),
                        )
                        .child(
                            div()
                                .role(Role::Alert)
                                .child(text_bound(move || line.with(|l| l.error.clone().unwrap_or_default()))),
                        )
                },
            ))
    })
    .into_element()
}
