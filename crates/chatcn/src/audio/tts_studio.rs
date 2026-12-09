//! Write a multivoice script and audition its generated takes.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::audio_tags::AudioTagInfo;
use super::chapter_waveform::{action, col, field, keyed, panel, row, use_chatcn, wave, window};
use super::song_card::{AudioStatus, AudioTake};
use super::voice_library::SpeechVoice;
use gui::component::each;
use gui::{Bind, Callback, NamedKey, Signal, TextField, text_bound};
use std::ops::Range;

/// A take and the range of script it replaced, if partial.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudioTake {
    /// Audio and metadata.
    pub audio: AudioTake,
    /// Byte range in the request's text.
    pub sentence: Option<Range<usize>>,
}
/// One paragraph and its generation state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudioParagraph {
    /// Stable paragraph id.
    pub id: String,
    /// Assigned voice.
    pub voice_id: String,
    /// Plain script with cues.
    pub text: String,
    /// Existing recordings.
    pub takes: Vec<StudioTake>,
    /// Active take id.
    pub active_take: Option<String>,
    /// Current request status.
    pub status: AudioStatus,
    /// Text used for the active recording.
    pub generated_text: Option<String>,
}
impl StudioParagraph {
    fn active(&self) -> Option<&StudioTake> {
        self.takes
            .iter()
            .find(|t| Some(&t.audio.id) == self.active_take.as_ref())
            .or_else(|| self.takes.first())
    }
    fn fresh(&self) -> bool {
        self.status == AudioStatus::Ready && self.generated_text.as_ref() == Some(&self.text) && self.active().is_some()
    }
    fn state(&self) -> &'static str {
        if self.status == AudioStatus::Generating {
            "Generating"
        } else if self.status == AudioStatus::Error {
            "Generation failed"
        } else if self.active().is_none() {
            "Not generated"
        } else if !self.fresh() {
            "Out of date"
        } else {
            "Ready"
        }
    }
}
/// Snapshot sent to the speech backend.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StudioRequest {
    /// Paragraph being rendered.
    pub paragraph_id: String,
    /// Text as of the request.
    pub text: String,
    /// Selected voice.
    pub voice_id: String,
    /// Sentence byte range, or the whole paragraph.
    pub sentence: Option<Range<usize>>,
}
/// Find the sentence containing a byte caret, including its terminal punctuation.
pub fn studio_sentence_at(text: &str, cursor: usize) -> Option<Range<usize>> {
    if !text.is_char_boundary(cursor) {
        return None;
    }
    let mut start = 0;
    for (i, ch) in text.char_indices().chain(std::iter::once((text.len(), '\n'))) {
        if matches!(ch, '.' | '!' | '?' | '\n') {
            let end = i.saturating_add(ch.len_utf8()).min(text.len());
            let raw = text.get(start..end)?;
            let trimmed = raw.trim();
            if cursor <= end && !trimmed.is_empty() {
                let left = start.saturating_add(raw.len().saturating_sub(raw.trim_start().len()));
                return Some(left..left.saturating_add(trimmed.len()));
            }
            start = end;
        }
    }
    None
}

/// Inputs to [tts_studio].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TtsStudioProps {
    /// paragraphs.
    pub paragraphs: Bind<Vec<StudioParagraph>>,
    /// voices.
    pub voices: Vec<SpeechVoice>,
    /// on generate.
    pub on_generate: Option<Callback<StudioRequest>>,
    /// on export.
    pub on_export: Option<Callback<()>>,
    /// title.
    pub title: String,
    /// tags.
    pub tags: Vec<AudioTagInfo>,
    /// disabled.
    pub disabled: bool,
    /// locale.
    pub locale: String,
    /// on play.
    pub on_play: Option<Callback<String>>,
    /// on play all.
    pub on_play_all: Option<Callback<Vec<String>>>,
}

impl Default for TtsStudioProps {
    fn default() -> Self {
        Self {
            paragraphs: Default::default(),
            voices: Default::default(),
            on_generate: Default::default(),
            on_export: Default::default(),
            title: "Script".into(),
            tags: Default::default(),
            disabled: Default::default(),
            locale: Default::default(),
            on_play: Default::default(),
            on_play_all: Default::default(),
        }
    }
}

impl TtsStudioProps {
    /// Sets paragraphs.
    #[must_use]
    pub fn paragraphs(mut self, value: Bind<Vec<StudioParagraph>>) -> Self {
        self.paragraphs = value;
        self
    }

    /// Sets voices.
    #[must_use]
    pub fn voices(mut self, value: Vec<SpeechVoice>) -> Self {
        self.voices = value;
        self
    }

    /// Installs the on generate handler.
    #[must_use]
    pub fn on_generate(mut self, handler: impl Fn(StudioRequest) + 'static) -> Self {
        self.on_generate = Some(Callback::new(handler));
        self
    }

    /// Installs the on export handler.
    #[must_use]
    pub fn on_export(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_export = Some(Callback::new(handler));
        self
    }

    /// Sets title.
    #[must_use]
    pub fn title(mut self, value: String) -> Self {
        self.title = value;
        self
    }

    /// Sets tags.
    #[must_use]
    pub fn tags(mut self, value: Vec<AudioTagInfo>) -> Self {
        self.tags = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }

    /// Sets locale.
    #[must_use]
    pub fn locale(mut self, value: String) -> Self {
        self.locale = value;
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Installs the on play all handler.
    #[must_use]
    pub fn on_play_all(mut self, handler: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_play_all = Some(Callback::new(handler));
        self
    }
}

/// Write a multivoice script and audition its generated takes.
pub fn tts_studio<M>(props: impl IntoValue<TtsStudioProps, M>) -> Element {
    let props: Value<TtsStudioProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paragraphs = once::use_model(data.with_untracked(|p| p.paragraphs.clone()));
        let list = Computed::new(move || paragraphs.get().unwrap_or_default());
        let off = move || data.with(|p| p.disabled);
        let can_export = move || !off() && list.with(|all| !all.is_empty() && all.iter().all(StudioParagraph::fresh));
        let send = move |paragraph: StudioParagraph, sentence| {
            source.now(|p| {
                if !p.disabled
                    && paragraph.status != AudioStatus::Generating
                    && !paragraph.text.trim().is_empty()
                    && !paragraph.voice_id.is_empty()
                    && let Some(send) = &p.on_generate
                {
                    send.call(StudioRequest {
                        paragraph_id: paragraph.id,
                        text: paragraph.text,
                        voice_id: paragraph.voice_id,
                        sentence,
                    });
                }
            })
        };
        let update = move |id: &str, edit: &dyn Fn(&mut StudioParagraph)| {
            if gui::untrack(off) {
                return;
            }
            let mut next = paragraphs.get_untracked().unwrap_or_default();
            if let Some(item) = next.iter_mut().find(|item| item.id == id) {
                edit(item);
                paragraphs.set(next);
            }
        };
        panel(c, "tts-studio")
            .padding(12.0)
            .gap(8.0)
            .child(
                row(6.0)
                    .child(text_bound(move || data.with(|p| p.title.clone())))
                    .child(action(
                        "tts-studio-generate-all",
                        || "Generate all".into(),
                        move || off() || data.with(|p| p.on_generate.is_none()),
                        move || {
                            for item in list.get_untracked().into_iter().filter(|p| !p.fresh()) {
                                send(item, None);
                            }
                        },
                    ))
                    .child(action(
                        "tts-studio-play-all",
                        || "Play all".into(),
                        move || off() || data.with(|p| p.on_play_all.is_none()),
                        move || {
                            source.now(|p| {
                                if !p.disabled
                                    && let Some(play) = &p.on_play_all
                                {
                                    play.call(list.with_untracked(|items| {
                                        items
                                            .iter()
                                            .filter_map(|p| p.active().map(|t| t.audio.id.clone()))
                                            .collect()
                                    }));
                                }
                            })
                        },
                    ))
                    .child(action(
                        "tts-studio-export",
                        || "Export".into(),
                        move || !can_export() || data.with(|p| p.on_export.is_none()),
                        move || {
                            source.now(|p| {
                                if gui::untrack(can_export)
                                    && let Some(export) = &p.on_export
                                {
                                    export.call(());
                                }
                            })
                        },
                    )),
            )
            .child(window(
                list,
                |p| p.id.clone(),
                510.0,
                move |paragraph| {
                    let editor = TextField::new("");
                    let tag_menu = Signal::new(false);
                    let undo_tag_menu = move || tag_menu.set(false);
                    let edit =
                        move |f: &dyn Fn(&mut StudioParagraph)| update(&paragraph.with_untracked(|p| p.id.clone()), f);
                    let request = move |partial: bool| {
                        let item = paragraph.get_untracked();
                        if editor.edit.with_untracked(|e| e.preedit().is_some()) {
                            return;
                        }
                        if partial {
                            if let Some(sentence) =
                                editor.edit.with_untracked(|e| studio_sentence_at(&item.text, e.caret))
                            {
                                send(item, Some(sentence));
                            }
                        } else {
                            send(item, None);
                        }
                    };
                    let play = move || {
                        source.now(|p| {
                            if !p.disabled
                                && let (Some(play), Some(id)) = (
                                    &p.on_play,
                                    paragraph.with_untracked(|item| item.active().map(|take| take.audio.id.clone())),
                                )
                            {
                                play.call(id);
                            }
                        })
                    };
                    col(5.0)
                        .child(row(6.0).child(keyed(
                            move || data.with(|p| p.voices.clone()),
                            |v| v.id.clone(),
                            move |_, voice| {
                                action(
                                    "tts-studio-voice",
                                    move || voice.with(|v| v.name.clone()),
                                    off,
                                    move || {
                                        let id = voice.with_untracked(|v| v.id.clone());
                                        edit(&|p| {
                                            if p.voice_id != id {
                                                p.voice_id.clone_from(&id);
                                                p.generated_text = None;
                                            }
                                        });
                                    },
                                )
                                .aria_selected(move || {
                                    Some(paragraph.with(|p| p.voice_id == voice.with(|v| v.id.clone())))
                                })
                            },
                        )))
                        .child(field(
                            shadcn::textarea()
                                .named("tts-studio-paragraph")
                                .field(editor)
                                .disabled(off)
                                .map(move |el| {
                                    el.aria_label(move || {
                                        Some(paragraph.with(|p| format!("Paragraph {} · {}", p.id, p.voice_id)))
                                    })
                                    .on_key_down(move |ev| {
                                        if ev.is(NamedKey::Enter)
                                            && (ev.modifiers.alt || ev.modifiers.command || ev.modifiers.control)
                                        {
                                            request(ev.modifiers.alt);
                                            return true;
                                        }
                                        if ev.is(NamedKey::Escape) && tag_menu.get_untracked() {
                                            undo_tag_menu();
                                            return true;
                                        }
                                        if ev.text.as_deref() == Some("[") {
                                            tag_menu.set(true);
                                        }
                                        false
                                    })
                                }),
                            move || paragraph.with(|p| p.text.clone()),
                            move |text| edit(&|p| p.text.clone_from(&text)),
                        ))
                        .child(gui::component::show(
                            move || tag_menu.get(),
                            move || {
                                row(5.0).child(each(
                                    move || data.with(|p| p.tags.clone()),
                                    |tag| tag.tag.clone(),
                                    move |tag| {
                                        action(
                                            "tts-studio-tag",
                                            move || format!("[{}]", tag.key()),
                                            off,
                                            move || {
                                                let mut text = gui::untrack(|| editor.text());
                                                let caret = editor.edit.with_untracked(|e| e.caret);
                                                if let Some((at, _)) = super::audio_tags::tag_query_at(&text, caret) {
                                                    text.replace_range(at..caret, &format!("[{}] ", tag.key()));
                                                    editor.set_text(text.clone());
                                                    edit(&|p| p.text.clone_from(&text));
                                                }
                                                undo_tag_menu();
                                            },
                                        )
                                    },
                                ))
                            },
                        ))
                        .child(
                            text_bound(move || paragraph.with(|p| p.state().to_owned())).text_color(move || {
                                if paragraph.with(|p| p.state() == "Out of date") {
                                    c.get().status.amber.fg
                                } else {
                                    c.get().fg_muted
                                }
                            }),
                        )
                        .child(
                            row(6.0)
                                .child(action(
                                    "tts-studio-play",
                                    || "Play".into(),
                                    move || off() || paragraph.with(|p| p.active().is_none()),
                                    play,
                                ))
                                .child(action(
                                    "tts-studio-generate",
                                    || "Generate paragraph".into(),
                                    move || {
                                        off()
                                            || paragraph.with(|p| {
                                                p.status == AudioStatus::Generating
                                                    || p.text.trim().is_empty()
                                                    || p.voice_id.is_empty()
                                            })
                                    },
                                    move || request(false),
                                )),
                        )
                        .child(wave(
                            move || paragraph.with(|p| p.active().map(|t| t.audio.peaks.clone()).unwrap_or_default()),
                            || 0.0,
                        ))
                        .child(row(6.0).child(keyed(
                            move || paragraph.with(|p| p.takes.clone()),
                            |t| t.audio.id.clone(),
                            move |_, take| {
                                action(
                                    "tts-studio-take",
                                    move || take.with(|t| format!("{} · {:.1} s", t.audio.label, t.audio.duration)),
                                    off,
                                    move || {
                                        let id = take.with_untracked(|t| t.audio.id.clone());
                                        edit(&|p| p.active_take = Some(id.clone()));
                                    },
                                )
                            },
                        )))
                },
            ))
    })
    .into_element()
}
