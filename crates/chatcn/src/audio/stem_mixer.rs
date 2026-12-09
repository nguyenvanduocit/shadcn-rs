//! Balance stems and export the mix.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, delayed_pending, panel, range, row, use_chatcn, window};
use super::level_meter::level_meter_db;
use super::song_card::AudioStatus;
use crate::observability::parts::narrow;
use gui::component::show;
use gui::{Bind, Callback, Key, Role, text_bound};
use std::collections::BTreeMap;

/// One synchronized source track.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stem {
    /// Stable track id.
    pub id: String,
    /// Visible track name.
    pub name: String,
    /// Secondary track description.
    pub detail: String,
    /// Host audio identifier.
    pub source: String,
    /// Post-fader amplitude supplied by the host.
    pub level: f32,
}

/// Controls for a single stem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StemChannel {
    /// Linear gain between zero and one.
    pub volume: f32,
    /// Whether this channel is muted.
    pub muted: bool,
    /// Whether this channel is soloed.
    pub solo: bool,
}
impl Default for StemChannel {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            solo: false,
        }
    }
}

/// Stem controls by id.
pub type StemMix = BTreeMap<String, StemChannel>;

/// Compute a stem's audible gain after solo and mute.
pub fn stem_gain(mix: &StemMix, id: &str) -> f32 {
    let channel = mix.get(id).copied().unwrap_or_default();
    if channel.muted || (!channel.solo && mix.values().any(|c| c.solo)) {
        0.0
    } else {
        super::chapter_waveform::time(channel.volume, 1.0)
    }
}

/// Inputs to [stem_mixer].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct StemMixerProps {
    /// stems.
    pub stems: Vec<Stem>,
    /// mix.
    pub mix: Bind<StemMix>,
    /// looping.
    pub looping: bool,
    /// status.
    pub status: AudioStatus,
    /// error.
    pub error: Option<String>,
    /// on retry.
    pub on_retry: Option<Callback<()>>,
    /// on export.
    pub on_export: Option<Callback<String>>,
    /// on export all.
    pub on_export_all: Option<Callback<StemMix>>,
    /// exports.
    pub exports: std::collections::BTreeMap<String, AudioStatus>,
    /// playing.
    pub playing: bool,
    /// on play.
    pub on_play: Option<Callback<bool>>,
    /// mix level.
    pub mix_level: f32,
}

impl Default for StemMixerProps {
    fn default() -> Self {
        Self {
            stems: Default::default(),
            mix: Default::default(),
            looping: true,
            status: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            on_export: Default::default(),
            on_export_all: Default::default(),
            exports: Default::default(),
            playing: Default::default(),
            on_play: Default::default(),
            mix_level: Default::default(),
        }
    }
}

impl StemMixerProps {
    /// Sets stems.
    #[must_use]
    pub fn stems(mut self, value: Vec<Stem>) -> Self {
        self.stems = value;
        self
    }

    /// Sets mix.
    #[must_use]
    pub fn mix(mut self, value: Bind<StemMix>) -> Self {
        self.mix = value;
        self
    }

    /// Sets looping.
    #[must_use]
    pub fn looping(mut self, value: bool) -> Self {
        self.looping = value;
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status(mut self, value: AudioStatus) -> Self {
        self.status = value;
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error(mut self, value: Option<String>) -> Self {
        self.error = value;
        self
    }

    /// Installs the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(Callback::new(handler));
        self
    }

    /// Installs the on export handler.
    #[must_use]
    pub fn on_export(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_export = Some(Callback::new(handler));
        self
    }

    /// Installs the on export all handler.
    #[must_use]
    pub fn on_export_all(mut self, handler: impl Fn(StemMix) + 'static) -> Self {
        self.on_export_all = Some(Callback::new(handler));
        self
    }

    /// Sets exports.
    #[must_use]
    pub fn exports(mut self, value: std::collections::BTreeMap<String, AudioStatus>) -> Self {
        self.exports = value;
        self
    }

    /// Sets playing.
    #[must_use]
    pub fn playing(mut self, value: bool) -> Self {
        self.playing = value;
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Sets mix level.
    #[must_use]
    pub fn mix_level(mut self, value: f32) -> Self {
        self.mix_level = value;
        self
    }
}

/// Balance stems and export the mix.
pub fn stem_mixer<M>(props: impl IntoValue<StemMixerProps, M>) -> Element {
    let props: Value<StemMixerProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let mix = once::use_model(data.with_untracked(|p| p.mix.clone()));
        let stems = Computed::new(move || data.with(|p| p.stems.clone()));
        let off = move || data.with(|p| p.status != AudioStatus::Ready);
        panel(c, "stem-mixer")
            .padding(12.0)
            .gap(8.0)
            .child(
                row(6.0)
                    .child(action(
                        "stem-mixer-play",
                        move || data.with(|p| if p.playing { "Pause mix" } else { "Play mix" }.into()),
                        move || off() || data.with(|p| p.on_play.is_none()),
                        move || {
                            source.now(|p| {
                                if p.status == AudioStatus::Ready
                                    && let Some(play) = &p.on_play
                                {
                                    play.call(!p.playing);
                                }
                            })
                        },
                    ))
                    .child(text_bound(move || {
                        data.with(|p| format!("Mix   {:.1} dB", level_meter_db(p.mix_level, -60.0)))
                    }))
                    .child(action(
                        "stem-mixer-export-all",
                        || "Export mix".into(),
                        move || off() || data.with(|p| p.on_export_all.is_none()),
                        move || {
                            source.now(|p| {
                                if let Some(export) = &p.on_export_all {
                                    export.call(mix.get_untracked().unwrap_or_default());
                                }
                            })
                        },
                    )),
            )
            .child(delayed_pending(
                move || data.with(|p| p.status == AudioStatus::Generating),
                || "Separating stems…".into(),
            ))
            .child(show(
                move || data.with(|p| p.status == AudioStatus::Error),
                move || {
                    row(6.0)
                        .role(Role::Alert)
                        .child(text_bound(move || {
                            data.with(|p| p.error.clone().unwrap_or_else(|| "Could not separate stems".into()))
                        }))
                        .child(action(
                            "stem-mixer-retry",
                            || "Retry".into(),
                            move || data.with(|p| p.on_retry.is_none()),
                            move || {
                                source.now(|p| {
                                    if let Some(retry) = &p.on_retry {
                                        retry.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(window(
                stems,
                |s| s.id.clone(),
                380.0,
                move |stem| {
                    let id = move || stem.with(|s| s.id.clone());
                    let channel = move || {
                        mix.with(|m| m.get(&id()).copied().unwrap_or_default())
                            .unwrap_or_default()
                    };
                    let change = move |f: &dyn Fn(&mut StemChannel)| {
                        if gui::untrack(off) {
                            return;
                        }
                        let mut next = mix.get_untracked().unwrap_or_default();
                        f(next.entry(gui::untrack(id)).or_default());
                        mix.set(next);
                    };
                    let mute = move || change(&|c| c.muted = !c.muted);
                    let solo = move || change(&|c| c.solo = !c.solo);
                    row(8.0)
                        .on_key_down(move |ev| {
                            if ev.repeat || gui::untrack(off) {
                                return false;
                            }
                            if let Key::Character(key) = &ev.key {
                                if key.eq_ignore_ascii_case("m") {
                                    mute();
                                    return true;
                                }
                                if key.eq_ignore_ascii_case("s") {
                                    solo();
                                    return true;
                                }
                            }
                            false
                        })
                        .child(text_bound(move || stem.with(|s| format!("{} · {}", s.name, s.detail))))
                        .child(action(
                            "stem-mixer-mute",
                            move || {
                                format!(
                                    "{} {}",
                                    if channel().muted { "Unmute" } else { "Mute" },
                                    stem.with(|s| s.name.clone())
                                )
                            },
                            off,
                            mute,
                        ))
                        .child(action(
                            "stem-mixer-solo",
                            move || {
                                format!(
                                    "{} {}",
                                    if channel().solo { "Unsolo" } else { "Solo" },
                                    stem.with(|s| s.name.clone())
                                )
                            },
                            off,
                            solo,
                        ))
                        .child(range(
                            "stem-mixer-fader",
                            move || f64::from(channel().volume),
                            || 0.0,
                            || 1.0,
                            0.01,
                            off,
                            move |next| change(&|c| c.volume = narrow(next)),
                        ))
                        .child(text_bound(move || {
                            format!("{:.1} dB", level_meter_db(stem.with(|s| s.level), -60.0))
                        }))
                        .child(action(
                            "stem-mixer-export",
                            move || {
                                data.with(|p| {
                                    match p.exports.get(&id()) {
                                        Some(AudioStatus::Generating) => "Exporting…",
                                        Some(AudioStatus::Error) => "Retry export",
                                        Some(AudioStatus::Ready) => "Export again",
                                        _ => "Export",
                                    }
                                    .into()
                                })
                            },
                            move || {
                                off()
                                    || data.with(|p| {
                                        p.on_export.is_none() || p.exports.get(&id()) == Some(&AudioStatus::Generating)
                                    })
                            },
                            move || {
                                source.now(|p| {
                                    if let Some(export) = &p.on_export {
                                        export.call(gui::untrack(id));
                                    }
                                })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
