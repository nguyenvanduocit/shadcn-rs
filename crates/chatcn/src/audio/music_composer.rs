//! Describe a song and choose its musical parameters.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::audio_tags::{AudioTagInfo, AudioTagsProps, audio_tags};
use super::chapter_waveform::{action, field, panel, range, row, use_chatcn};
use super::song_card::AudioStatus;
use crate::observability::parts::round_count;
use gui::component::{each, show};
use gui::{Bind, Callback, Live, NamedKey, Signal, TextField, clock};

/// Generation parameters for one song.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MusicParams {
    /// Optional genre.
    pub genre: Option<String>,
    /// Selected moods.
    pub moods: Vec<String>,
    /// Beats per minute, or Auto.
    pub bpm: Option<u16>,
    /// Key, or Auto.
    pub key: Option<String>,
    /// Whether to omit vocals.
    pub instrumental: bool,
    /// Target duration.
    pub seconds: Option<u16>,
    /// Plain lyrics with section cues.
    pub lyrics: String,
}

/// Inputs to [music_composer].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct MusicComposerProps {
    /// value.
    pub value: Bind<String>,
    /// params.
    pub params: Bind<MusicParams>,
    /// genres.
    pub genres: Vec<String>,
    /// moods.
    pub moods: Vec<String>,
    /// lengths.
    pub lengths: Vec<u16>,
    /// max moods.
    pub max_moods: usize,
    /// tempo range.
    pub tempo_range: (u16, u16),
    /// status.
    pub status: AudioStatus,
    /// on compose.
    pub on_compose: Option<Callback<(String, MusicParams)>>,
    /// on stop.
    pub on_stop: Option<Callback<()>>,
    /// sections.
    pub sections: Vec<AudioTagInfo>,
    /// disabled.
    pub disabled: bool,
}

impl Default for MusicComposerProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            params: Default::default(),
            genres: Default::default(),
            moods: Default::default(),
            lengths: vec![30, 60, 120],
            max_moods: 3,
            tempo_range: (40, 240),
            status: Default::default(),
            on_compose: Default::default(),
            on_stop: Default::default(),
            sections: Default::default(),
            disabled: Default::default(),
        }
    }
}

impl MusicComposerProps {
    /// Sets value.
    #[must_use]
    pub fn value(mut self, value: Bind<String>) -> Self {
        self.value = value;
        self
    }

    /// Sets params.
    #[must_use]
    pub fn params(mut self, value: Bind<MusicParams>) -> Self {
        self.params = value;
        self
    }

    /// Sets genres.
    #[must_use]
    pub fn genres(mut self, value: Vec<String>) -> Self {
        self.genres = value;
        self
    }

    /// Sets moods.
    #[must_use]
    pub fn moods(mut self, value: Vec<String>) -> Self {
        self.moods = value;
        self
    }

    /// Sets lengths.
    #[must_use]
    pub fn lengths(mut self, value: Vec<u16>) -> Self {
        self.lengths = value;
        self
    }

    /// Sets max moods.
    #[must_use]
    pub fn max_moods(mut self, value: usize) -> Self {
        self.max_moods = value;
        self
    }

    /// Sets tempo range.
    #[must_use]
    pub fn tempo_range(mut self, value: (u16, u16)) -> Self {
        self.tempo_range = value;
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status(mut self, value: AudioStatus) -> Self {
        self.status = value;
        self
    }

    /// Installs the on compose handler.
    #[must_use]
    pub fn on_compose(mut self, handler: impl Fn((String, MusicParams)) + 'static) -> Self {
        self.on_compose = Some(Callback::new(handler));
        self
    }

    /// Installs the on stop handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_stop = Some(Callback::new(handler));
        self
    }

    /// Sets sections.
    #[must_use]
    pub fn sections(mut self, value: Vec<AudioTagInfo>) -> Self {
        self.sections = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
}

/// Describe a song and choose its musical parameters.
pub fn music_composer<M>(props: impl IntoValue<MusicComposerProps, M>) -> Element {
    let props: Value<MusicComposerProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let prompt = once::use_model(data.with_untracked(|p| p.value.clone()));
        let params = once::use_model(data.with_untracked(|p| p.params.clone()));
        let editor = TextField::new("");
        let tempo_open = Signal::new(false);
        let lyrics_open = Signal::new(false);
        let taps = Signal::new(Vec::<f32>::new());
        let current = move || params.get().unwrap_or_default();
        let busy = move || data.with(|p| p.status == AudioStatus::Generating);
        let off = move || data.with(|p| p.disabled) || busy();
        let change = move |edit: &dyn Fn(&mut MusicParams)| {
            if !gui::untrack(off) {
                let mut next = gui::untrack(current);
                edit(&mut next);
                params.set(next);
            }
        };
        let compose = move || {
            source.now(|p| {
                if p.disabled {
                    return;
                }
                if p.status == AudioStatus::Generating {
                    if let Some(stop) = &p.on_stop {
                        stop.call(());
                    }
                } else if let Some(send) = &p.on_compose {
                    let prompt = prompt.get_untracked().unwrap_or_default();
                    if prompt.trim().is_empty() || editor.edit.with_untracked(|e| e.preedit().is_some()) {
                        return;
                    }
                    let mut params = gui::untrack(current);
                    let (min, max) = p.tempo_range;
                    params.bpm = params.bpm.map(|bpm| bpm.clamp(min.min(max), min.max(max)));
                    if params.instrumental {
                        params.lyrics.clear();
                    }
                    send.call((prompt, params));
                }
            })
        };
        panel(c, "music-composer")
            .padding(12.0)
            .gap(8.0)
            .aria_busy(busy)
            .child(field(
                shadcn::textarea()
                    .field(editor)
                    .named("music-composer-prompt")
                    .disabled(off)
                    .placeholder("Describe your song".to_owned())
                    .map(move |el| {
                        el.on_key_down(move |ev| {
                            if ev.is(NamedKey::Escape) {
                                if tempo_open.get_untracked() {
                                    tempo_open.set(false);
                                    return true;
                                }
                                if gui::untrack(busy) {
                                    compose();
                                    return true;
                                }
                            }
                            if ev.is(NamedKey::Enter)
                                && !ev.modifiers.shift
                                && editor.edit.with_untracked(|e| e.preedit().is_none())
                            {
                                compose();
                                return true;
                            }
                            false
                        })
                    }),
                move || prompt.get().unwrap_or_default(),
                move |text| prompt.set(text),
            ))
            .child(row(6.0).child(each(
                move || data.with(|p| p.genres.clone()),
                String::clone,
                move |item| {
                    action(
                        "music-composer-genre",
                        move || format!("Genre: {}", item.item()),
                        off,
                        move || {
                            let genre = item.item_untracked();
                            change(&|p| p.genre = (p.genre.as_ref() != Some(&genre)).then(|| genre.clone()));
                        },
                    )
                },
            )))
            .child(row(6.0).child(each(
                move || data.with(|p| p.moods.clone()),
                String::clone,
                move |item| {
                    action(
                        "music-composer-mood",
                        move || item.item(),
                        off,
                        move || {
                            let mood = item.item_untracked();
                            let cap = data.with_untracked(|p| p.max_moods);
                            change(&|p| {
                                if p.moods.contains(&mood) {
                                    p.moods.retain(|m| m != &mood);
                                } else if p.moods.len() < cap {
                                    p.moods.push(mood.clone());
                                }
                            });
                        },
                    )
                },
            )))
            .child(
                row(6.0)
                    .child(action(
                        "music-composer-tempo",
                        move || {
                            current()
                                .bpm
                                .map_or_else(|| "Tempo: Auto".into(), |bpm| format!("Tempo: {bpm} bpm"))
                        },
                        off,
                        move || tempo_open.set(!tempo_open.get_untracked()),
                    ))
                    .child(field(
                        shadcn::input()
                            .named("music-composer-key")
                            .width(104.0)
                            .placeholder("Key: Auto".to_owned())
                            .disabled(off),
                        move || current().key.unwrap_or_default(),
                        move |key| change(&|p| p.key = (!key.trim().is_empty()).then(|| key.clone())),
                    ))
                    .child(action(
                        "music-composer-instrumental",
                        move || {
                            if current().instrumental {
                                "Instrumental on"
                            } else {
                                "Instrumental off"
                            }
                            .into()
                        },
                        off,
                        move || change(&|p| p.instrumental = !p.instrumental),
                    ))
                    .child(action(
                        "music-composer-lyrics",
                        || "Lyrics".into(),
                        move || off() || current().instrumental,
                        move || lyrics_open.set(!lyrics_open.get_untracked()),
                    )),
            )
            .child(row(6.0).child(each(
                move || data.with(|p| p.lengths.clone()),
                |s| *s,
                move |item| {
                    let seconds = item.key();
                    action(
                        "music-composer-length",
                        move || format!("{seconds} s"),
                        off,
                        move || change(&|p| p.seconds = (p.seconds != Some(seconds)).then_some(seconds)),
                    )
                },
            )))
            .child(show(
                move || tempo_open.get(),
                move || {
                    row(6.0)
                        .aria_live(Live::Polite)
                        .child(range(
                            "music-composer-tempo-step",
                            move || f64::from(current().bpm.unwrap_or(120)),
                            move || data.with(|p| f64::from(p.tempo_range.0.min(p.tempo_range.1))),
                            move || data.with(|p| f64::from(p.tempo_range.0.max(p.tempo_range.1))),
                            1.0,
                            off,
                            move |bpm| change(&|p| p.bpm = u16::try_from(round_count(bpm)).ok()),
                        ))
                        .child(action(
                            "music-composer-tap",
                            || "Tap tempo".into(),
                            off,
                            move || {
                                let now = clock::current_seconds();
                                let mut next = taps.get_untracked();
                                next.retain(|t| now - t <= 8.0);
                                next.push(now);
                                if next.len() > 7 {
                                    next.remove(0);
                                }
                                let mut intervals = next
                                    .windows(2)
                                    .filter_map(|pair| match pair {
                                        [a, b] if *b - *a > 0.05 => Some(*b - *a),
                                        _ => None,
                                    })
                                    .collect::<Vec<_>>();
                                intervals.sort_by(f32::total_cmp);
                                if let Some(median) = intervals.get(intervals.len() / 2) {
                                    let (min, max) = data.with_untracked(|p| p.tempo_range);
                                    let bpm = u16::try_from(round_count(f64::from(60.0 / *median)))
                                        .unwrap_or(u16::MAX)
                                        .clamp(min.min(max), min.max(max));
                                    change(&|p| p.bpm = Some(bpm));
                                }
                                taps.set(next);
                            },
                        ))
                        .child(action(
                            "music-composer-tempo-auto",
                            || "Auto".into(),
                            off,
                            move || change(&|p| p.bpm = None),
                        ))
                },
            ))
            .child(show(
                move || lyrics_open.get() && !current().instrumental,
                move || {
                    audio_tags(move || {
                        AudioTagsProps::default()
                            .value(
                                Bind::value(move || current().lyrics)
                                    .on_change(move |lyrics: String| change(&|p| p.lyrics.clone_from(&lyrics))),
                            )
                            .tags(data.with(|p| p.sections.clone()))
                            .disabled(off())
                    })
                },
            ))
            .child(action(
                "music-composer-compose",
                move || if busy() { "Stop" } else { "Compose" }.into(),
                move || {
                    data.with(|p| {
                        p.disabled
                            || if busy() {
                                p.on_stop.is_none()
                            } else {
                                p.on_compose.is_none() || prompt.get().is_none_or(|s| s.trim().is_empty())
                            }
                    })
                },
                compose,
            ))
    })
    .into_element()
}
