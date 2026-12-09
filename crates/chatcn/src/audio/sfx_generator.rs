//! Generate and audition variations of a sound.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, delayed_pending, field, panel, row, use_chatcn, wave, window};
use super::song_card::{AudioStatus, AudioTake};
use gui::component::{each, show};
use gui::{Bind, Callback, Live, NamedKey, Role, TextField, div, text_bound};

/// One variation and its generation status.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SfxVariation {
    /// Audio and stable variation id.
    pub take: AudioTake,
    /// Tile status.
    pub status: AudioStatus,
}

/// Inputs to [sfx_generator].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SfxGeneratorProps {
    /// value.
    pub value: Bind<String>,
    /// duration.
    pub duration: Bind<Option<u16>>,
    /// durations.
    pub durations: Vec<Option<u16>>,
    /// variations.
    pub variations: Vec<SfxVariation>,
    /// status.
    pub status: AudioStatus,
    /// on generate.
    pub on_generate: Option<Callback<(String, Option<u16>)>>,
    /// on stop.
    pub on_stop: Option<Callback<()>>,
    /// error.
    pub error: Option<String>,
    /// on retry.
    pub on_retry: Option<Callback<Option<String>>>,
    /// picked.
    pub picked: Bind<Option<String>>,
    /// on download.
    pub on_download: Option<Callback<String>>,
    /// on play.
    pub on_play: Option<Callback<String>>,
    /// suggestions.
    pub suggestions: Vec<String>,
    /// count.
    pub count: usize,
    /// disabled.
    pub disabled: bool,
}

impl Default for SfxGeneratorProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            duration: Default::default(),
            durations: vec![None, Some(2), Some(5), Some(10)],
            variations: Default::default(),
            status: Default::default(),
            on_generate: Default::default(),
            on_stop: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            picked: Default::default(),
            on_download: Default::default(),
            on_play: Default::default(),
            suggestions: Default::default(),
            count: 4,
            disabled: Default::default(),
        }
    }
}

impl SfxGeneratorProps {
    /// Sets value.
    #[must_use]
    pub fn value(mut self, value: Bind<String>) -> Self {
        self.value = value;
        self
    }

    /// Sets duration.
    #[must_use]
    pub fn duration(mut self, value: Bind<Option<u16>>) -> Self {
        self.duration = value;
        self
    }

    /// Sets durations.
    #[must_use]
    pub fn durations(mut self, value: Vec<Option<u16>>) -> Self {
        self.durations = value;
        self
    }

    /// Sets variations.
    #[must_use]
    pub fn variations(mut self, value: Vec<SfxVariation>) -> Self {
        self.variations = value;
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status(mut self, value: AudioStatus) -> Self {
        self.status = value;
        self
    }

    /// Installs the on generate handler.
    #[must_use]
    pub fn on_generate(mut self, handler: impl Fn((String, Option<u16>)) + 'static) -> Self {
        self.on_generate = Some(Callback::new(handler));
        self
    }

    /// Installs the on stop handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_stop = Some(Callback::new(handler));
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
    pub fn on_retry(mut self, handler: impl Fn(Option<String>) + 'static) -> Self {
        self.on_retry = Some(Callback::new(handler));
        self
    }

    /// Sets picked.
    #[must_use]
    pub fn picked(mut self, value: Bind<Option<String>>) -> Self {
        self.picked = value;
        self
    }

    /// Installs the on download handler.
    #[must_use]
    pub fn on_download(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_download = Some(Callback::new(handler));
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Sets suggestions.
    #[must_use]
    pub fn suggestions(mut self, value: Vec<String>) -> Self {
        self.suggestions = value;
        self
    }

    /// Sets count.
    #[must_use]
    pub fn count(mut self, value: usize) -> Self {
        self.count = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
}

/// Generate and audition variations of a sound.
pub fn sfx_generator<M>(props: impl IntoValue<SfxGeneratorProps, M>) -> Element {
    let props: Value<SfxGeneratorProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let prompt = once::use_model(data.with_untracked(|p| p.value.clone()));
        let duration = once::use_model(data.with_untracked(|p| p.duration.clone()));
        let picked = once::use_model(data.with_untracked(|p| p.picked.clone()));
        let editor = TextField::new("");
        let pending = move || data.with(|p| p.status == AudioStatus::Generating);
        let off = move || data.with(|p| p.disabled);
        let request = move || {
            source.now(|p| {
                if p.disabled {
                    return;
                }
                if p.status == AudioStatus::Generating {
                    if let Some(stop) = &p.on_stop {
                        stop.call(());
                    }
                } else if let Some(generate) = &p.on_generate {
                    let text = prompt.get_untracked().unwrap_or_default();
                    if !text.trim().is_empty() && editor.edit.with_untracked(|e| e.preedit().is_none()) {
                        generate.call((text, duration.get_untracked().flatten()));
                    }
                }
            })
        };
        let variations = Computed::new(move || data.with(|p| p.variations.clone()));
        panel(c, "sfx-generator")
            .padding(12.0)
            .gap(8.0)
            .aria_busy(pending)
            .child(field(
                shadcn::input()
                    .named("sfx-generator-prompt")
                    .field(editor)
                    .disabled(off)
                    .placeholder("Describe a sound".to_owned())
                    .map(move |el| {
                        el.on_key_down(move |ev| {
                            if ev.is(NamedKey::Escape) && gui::untrack(pending)
                                || ev.is(NamedKey::Enter) && !gui::untrack(pending)
                            {
                                request();
                                true
                            } else {
                                false
                            }
                        })
                    }),
                move || prompt.get().unwrap_or_default(),
                move |text| prompt.set(text),
            ))
            .child(row(6.0).child(each(
                move || data.with(|p| p.durations.clone()),
                |s| *s,
                move |item| {
                    let seconds = item.key();
                    action(
                        "sfx-generator-duration",
                        move || seconds.map_or_else(|| "Auto".into(), |s| format!("{s} s")),
                        move || off() || pending(),
                        move || duration.set(seconds),
                    )
                    .aria_selected(move || Some(duration.get().flatten() == seconds))
                },
            )))
            .child(row(6.0).child(each(
                move || data.with(|p| p.suggestions.clone()),
                String::clone,
                move |item| {
                    action(
                        "sfx-generator-suggestion",
                        move || item.item(),
                        off,
                        move || prompt.set(item.item_untracked()),
                    )
                },
            )))
            .child(action(
                "sfx-generator-submit",
                move || if pending() { "Stop" } else { "Generate" }.into(),
                move || {
                    off()
                        || if pending() {
                            data.with(|p| p.on_stop.is_none())
                        } else {
                            data.with(|p| p.on_generate.is_none()) || prompt.get().is_none_or(|s| s.trim().is_empty())
                        }
                },
                request,
            ))
            .child(delayed_pending(pending, || "Rendering sound effects…".into()))
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                if pending() {
                    format!("Generating {} sounds…", data.with(|p| p.count))
                } else {
                    format!("{} variations", variations.with(Vec::len))
                }
            })))
            .child(show(
                move || data.with(|p| p.error.is_some()),
                move || {
                    row(6.0)
                        .role(Role::Alert)
                        .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                        .child(action(
                            "sfx-generator-retry",
                            || "Retry".into(),
                            off,
                            move || {
                                source.now(|p| {
                                    if let Some(retry) = &p.on_retry {
                                        retry.call(None);
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(window(
                variations,
                |v| v.take.id.clone(),
                400.0,
                move |variation| {
                    let id = move || variation.with(|v| v.take.id.clone());
                    let settings: [(_, _, fn(&SfxGeneratorProps) -> &Option<Callback<String>>); 2] = [
                        ("sfx-generator-play", "Play", |p| &p.on_play),
                        ("sfx-generator-download", "Download", |p| &p.on_download),
                    ];
                    row(8.0)
                        .role(Role::ListItem)
                        .child(text_bound(move || {
                            variation.with(|v| format!("{} · {:.0} s", v.take.label, v.take.duration))
                        }))
                        .child(wave(move || variation.with(|v| v.take.peaks.clone()), || 0.0))
                        .child(action(
                            "sfx-generator-pick",
                            move || {
                                if picked.get().flatten() == Some(id()) {
                                    "In use"
                                } else {
                                    "Pick"
                                }
                                .into()
                            },
                            move || off() || variation.with(|v| v.status != AudioStatus::Ready),
                            move || picked.set(Some(gui::untrack(id))),
                        ))
                        .children(settings.map(|(name, label, get)| {
                            action(
                                name,
                                move || label.into(),
                                move || {
                                    off()
                                        || variation.with(|v| v.status != AudioStatus::Ready)
                                        || data.with(|p| get(p).is_none())
                                },
                                move || {
                                    source.now(|p| {
                                        if let Some(call) = get(p) {
                                            call.call(gui::untrack(id));
                                        }
                                    })
                                },
                            )
                        }))
                        .child(show(
                            move || variation.with(|v| v.status == AudioStatus::Error),
                            move || {
                                action(
                                    "sfx-generator-retry-variation",
                                    || "Retry variation".into(),
                                    off,
                                    move || {
                                        source.now(|p| {
                                            if let Some(retry) = &p.on_retry {
                                                retry.call(Some(gui::untrack(id)));
                                            }
                                        })
                                    },
                                )
                            },
                        ))
                },
            ))
    })
    .into_element()
}
