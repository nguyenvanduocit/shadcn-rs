//! Compare two takes at the same playback position.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, fraction, panel, range, row, use_chatcn, wave};
use crate::observability::parts::narrow;
use gui::{Bind, Callback, Key, Live, NamedKey, Role, div, text_bound};

/// One comparison take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioAbTake {
    /// Visible take name.
    pub label: String,
    /// Description of the mix.
    pub note: String,
    /// Host audio source.
    pub source: String,
    /// Duration in seconds.
    pub duration: f32,
    /// Waveform samples.
    pub peaks: Vec<f32>,
}

/// The take to hear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioAbChoice {
    /// First take.
    #[default]
    A,
    /// Second take.
    B,
}
impl AudioAbChoice {
    fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
    fn take(self, p: &AudioAbSwitchProps) -> &AudioAbTake {
        match self {
            Self::A => &p.a,
            Self::B => &p.b,
        }
    }
}

/// Inputs to [audio_ab_switch].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AudioAbSwitchProps {
    /// a.
    pub a: AudioAbTake,
    /// b.
    pub b: AudioAbTake,
    /// value.
    pub value: Bind<AudioAbChoice>,
    /// kept.
    pub kept: Option<AudioAbChoice>,
    /// on keep.
    pub on_keep: Option<Callback<AudioAbChoice>>,
    /// on switch.
    pub on_switch: Option<Callback<(AudioAbChoice, u16)>>,
    /// on seek.
    pub on_seek: Option<Callback<f32>>,
    /// on play.
    pub on_play: Option<Callback<bool>>,
    /// position.
    pub position: f32,
    /// playing.
    pub playing: bool,
    /// disabled.
    pub disabled: bool,
    /// toggle key.
    pub toggle_key: Option<String>,
}

impl Default for AudioAbSwitchProps {
    fn default() -> Self {
        Self {
            a: Default::default(),
            b: Default::default(),
            value: Default::default(),
            kept: Default::default(),
            on_keep: Default::default(),
            on_switch: Default::default(),
            on_seek: Default::default(),
            on_play: Default::default(),
            position: Default::default(),
            playing: Default::default(),
            disabled: Default::default(),
            toggle_key: Some("x".into()),
        }
    }
}

impl AudioAbSwitchProps {
    /// Sets a.
    #[must_use]
    pub fn a(mut self, value: AudioAbTake) -> Self {
        self.a = value;
        self
    }

    /// Sets b.
    #[must_use]
    pub fn b(mut self, value: AudioAbTake) -> Self {
        self.b = value;
        self
    }

    /// Sets value.
    #[must_use]
    pub fn value(mut self, value: Bind<AudioAbChoice>) -> Self {
        self.value = value;
        self
    }

    /// Sets kept.
    #[must_use]
    pub fn kept(mut self, value: Option<AudioAbChoice>) -> Self {
        self.kept = value;
        self
    }

    /// Installs the on keep handler.
    #[must_use]
    pub fn on_keep(mut self, handler: impl Fn(AudioAbChoice) + 'static) -> Self {
        self.on_keep = Some(Callback::new(handler));
        self
    }

    /// Installs the on switch handler.
    #[must_use]
    pub fn on_switch(mut self, handler: impl Fn((AudioAbChoice, u16)) + 'static) -> Self {
        self.on_switch = Some(Callback::new(handler));
        self
    }

    /// Installs the on seek handler.
    #[must_use]
    pub fn on_seek(mut self, handler: impl Fn(f32) + 'static) -> Self {
        self.on_seek = Some(Callback::new(handler));
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Sets position.
    #[must_use]
    pub fn position(mut self, value: f32) -> Self {
        self.position = value;
        self
    }

    /// Sets playing.
    #[must_use]
    pub fn playing(mut self, value: bool) -> Self {
        self.playing = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }

    /// Sets toggle key.
    #[must_use]
    pub fn toggle_key(mut self, value: Option<String>) -> Self {
        self.toggle_key = value;
        self
    }
}

/// Compare two takes at the same playback position.
pub fn audio_ab_switch<M>(props: impl IntoValue<AudioAbSwitchProps, M>) -> Element {
    let props: Value<AudioAbSwitchProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let value = once::use_model(data.with_untracked(|p| p.value.clone()));
        let picked = move || value.get().unwrap_or_default();
        let off = move || data.with(|p| p.disabled);
        let select = move |next| {
            source.now(|p| {
                if p.disabled || value.get_untracked() == Some(next) {
                    return;
                }
                value.set(next);
                if let Some(switch) = &p.on_switch {
                    switch.call((next, 30));
                }
            })
        };
        let duration = move || data.with(|p| p.a.duration.min(p.b.duration).max(0.0));
        let take = move |choice: AudioAbChoice| {
            action(
                "audio-ab-switch-take",
                move || data.with(|p| choice.take(p).label.clone()),
                off,
                move || select(choice),
            )
            .role(Role::RadioButton)
            .aria_selected(move || Some(picked() == choice))
            .on_key_down(move |ev| {
                if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowRight) {
                    select(choice.other());
                    true
                } else {
                    false
                }
            })
        };
        panel(c, "audio-ab-switch")
            .padding(12.0)
            .gap(8.0)
            .on_key_down(move |ev| {
                if ev.repeat || ev.modifiers.control || ev.modifiers.command || ev.modifiers.alt || gui::untrack(off) {
                    return false;
                }
                let matches = match &ev.key {
                    Key::Character(key) => data.with_untracked(|p| {
                        p.toggle_key
                            .as_ref()
                            .is_some_and(|toggle| toggle.eq_ignore_ascii_case(key))
                    }),
                    _ => false,
                };
                if matches {
                    select(gui::untrack(picked).other());
                }
                matches
            })
            .child(
                row(6.0)
                    .role(Role::RadioGroup)
                    .aria_label(Some("Comparison takes".into()))
                    .child(take(AudioAbChoice::A))
                    .child(take(AudioAbChoice::B)),
            )
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                data.with(|p| {
                    let take = picked().take(p);
                    format!("Hearing {}  {}", take.label, take.note)
                })
            })))
            .child(wave(
                move || data.with(|p| picked().take(p).peaks.clone()),
                move || fraction(data.with(|p| p.position), duration()),
            ))
            .child(range(
                "audio-ab-switch-position",
                move || f64::from(data.with(|p| p.position)),
                || 0.0,
                move || f64::from(duration()),
                1.0,
                move || off() || data.with(|p| p.on_seek.is_none()),
                move |v| {
                    source.now(|p| {
                        if !p.disabled
                            && let Some(seek) = &p.on_seek
                        {
                            seek.call(narrow(v));
                        }
                    })
                },
            ))
            .child(
                row(6.0)
                    .child(action(
                        "audio-ab-switch-play",
                        move || data.with(|p| if p.playing { "Pause" } else { "Play" }.into()),
                        move || off() || data.with(|p| p.on_play.is_none()),
                        move || {
                            source.now(|p| {
                                if !p.disabled
                                    && let Some(play) = &p.on_play
                                {
                                    play.call(!p.playing);
                                }
                            })
                        },
                    ))
                    .child(action(
                        "audio-ab-switch-keep",
                        move || {
                            data.with(|p| {
                                if p.kept == Some(picked()) {
                                    "Kept".into()
                                } else {
                                    format!("Keep {}", picked().take(p).label)
                                }
                            })
                        },
                        move || off() || data.with(|p| p.on_keep.is_none() || p.kept == Some(picked())),
                        move || {
                            source.now(|p| {
                                if !p.disabled
                                    && let Some(keep) = &p.on_keep
                                {
                                    keep.call(gui::untrack(picked));
                                }
                            })
                        },
                    )),
            )
    })
    .into_element()
}
