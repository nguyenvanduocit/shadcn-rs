//! Describe a voice, refine a preview, and save it.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, delayed_pending, field, panel, row, use_chatcn, wave, window};
use super::song_card::AudioTake;
use gui::component::{each, show};
use gui::{Bind, Callback, Live, NamedKey, Role, Signal, div, text_bound};

/// One candidate voice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoiceDesignPreview {
    /// Playable sample.
    pub take: AudioTake,
    /// What sets this voice apart.
    pub notes: String,
}

/// What the designer sends to the generation host.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceDesignRequest {
    /// Desired voice.
    pub description: String,
    /// Text to read aloud.
    pub preview_text: String,
    /// Previous candidate to refine.
    pub base: Option<String>,
}

/// Current design activity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceDesignStatus {
    /// Drafting or reviewing.
    #[default]
    Idle,
    /// Generating previews.
    Generating,
    /// Saving the name and preview.
    Saving,
    /// Ready to use.
    Saved,
}

/// Inputs to [voice_design].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct VoiceDesignProps {
    /// description.
    pub description: Bind<String>,
    /// preview text.
    pub preview_text: Bind<String>,
    /// previews.
    pub previews: Vec<VoiceDesignPreview>,
    /// round.
    pub round: u32,
    /// status.
    pub status: VoiceDesignStatus,
    /// picked.
    pub picked: Bind<Option<String>>,
    /// on generate.
    pub on_generate: Option<Callback<VoiceDesignRequest>>,
    /// on stop.
    pub on_stop: Option<Callback<()>>,
    /// on save.
    pub on_save: Option<Callback<(String, String)>>,
    /// saved name.
    pub saved_name: Option<String>,
    /// on use.
    pub on_use: Option<Callback<()>>,
    /// on reset.
    pub on_reset: Option<Callback<()>>,
    /// error.
    pub error: Option<String>,
    /// on retry.
    pub on_retry: Option<Callback<()>>,
    /// suggestions.
    pub suggestions: Vec<String>,
    /// refinements.
    pub refinements: Vec<String>,
    /// min length.
    pub min_length: usize,
    /// on play.
    pub on_play: Option<Callback<String>>,
}

impl Default for VoiceDesignProps {
    fn default() -> Self {
        Self {
            description: Default::default(),
            preview_text: Default::default(),
            previews: Default::default(),
            round: 1,
            status: Default::default(),
            picked: Default::default(),
            on_generate: Default::default(),
            on_stop: Default::default(),
            on_save: Default::default(),
            saved_name: Default::default(),
            on_use: Default::default(),
            on_reset: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            suggestions: Default::default(),
            refinements: ["warmer", "younger", "older", "slower", "brighter", "more breath"]
                .map(str::to_owned)
                .to_vec(),
            min_length: 20,
            on_play: Default::default(),
        }
    }
}

impl VoiceDesignProps {
    /// Sets description.
    #[must_use]
    pub fn description(mut self, value: Bind<String>) -> Self {
        self.description = value;
        self
    }

    /// Sets preview text.
    #[must_use]
    pub fn preview_text(mut self, value: Bind<String>) -> Self {
        self.preview_text = value;
        self
    }

    /// Sets previews.
    #[must_use]
    pub fn previews(mut self, value: Vec<VoiceDesignPreview>) -> Self {
        self.previews = value;
        self
    }

    /// Sets round.
    #[must_use]
    pub fn round(mut self, value: u32) -> Self {
        self.round = value;
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status(mut self, value: VoiceDesignStatus) -> Self {
        self.status = value;
        self
    }

    /// Sets picked.
    #[must_use]
    pub fn picked(mut self, value: Bind<Option<String>>) -> Self {
        self.picked = value;
        self
    }

    /// Installs the on generate handler.
    #[must_use]
    pub fn on_generate(mut self, handler: impl Fn(VoiceDesignRequest) + 'static) -> Self {
        self.on_generate = Some(Callback::new(handler));
        self
    }

    /// Installs the on stop handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_stop = Some(Callback::new(handler));
        self
    }

    /// Installs the on save handler.
    #[must_use]
    pub fn on_save(mut self, handler: impl Fn((String, String)) + 'static) -> Self {
        self.on_save = Some(Callback::new(handler));
        self
    }

    /// Sets saved name.
    #[must_use]
    pub fn saved_name(mut self, value: Option<String>) -> Self {
        self.saved_name = value;
        self
    }

    /// Installs the on use handler.
    #[must_use]
    pub fn on_use(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_use = Some(Callback::new(handler));
        self
    }

    /// Installs the on reset handler.
    #[must_use]
    pub fn on_reset(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_reset = Some(Callback::new(handler));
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

    /// Sets suggestions.
    #[must_use]
    pub fn suggestions(mut self, value: Vec<String>) -> Self {
        self.suggestions = value;
        self
    }

    /// Sets refinements.
    #[must_use]
    pub fn refinements(mut self, value: Vec<String>) -> Self {
        self.refinements = value;
        self
    }

    /// Sets min length.
    #[must_use]
    pub fn min_length(mut self, value: usize) -> Self {
        self.min_length = value;
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }
}

/// Describe a voice, refine a preview, and save it.
pub fn voice_design<M>(props: impl IntoValue<VoiceDesignProps, M>) -> Element {
    let props: Value<VoiceDesignProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let description = once::use_model(data.with_untracked(|p| p.description.clone()));
        let preview = once::use_model(data.with_untracked(|p| p.preview_text.clone()));
        let picked = once::use_model(data.with_untracked(|p| p.picked.clone()));
        let name = Signal::new(String::new());
        let busy = move || data.with(|p| matches!(p.status, VoiceDesignStatus::Generating | VoiceDesignStatus::Saving));
        let valid = move || description.get().unwrap_or_default().trim().chars().count() >= data.with(|p| p.min_length);
        let candidates = Computed::new(move || data.with(|p| p.previews.clone()));
        let selected = move || {
            picked
                .get()
                .flatten()
                .filter(|id| candidates.with(|all| all.iter().any(|v| v.take.id == *id)))
        };
        let dispatch = move |stop: bool| {
            source.now(|p| {
                if stop {
                    if p.status == VoiceDesignStatus::Generating
                        && let Some(stop) = &p.on_stop
                    {
                        stop.call(());
                    }
                } else if p.status == VoiceDesignStatus::Idle
                    && gui::untrack(valid)
                    && let Some(generate) = &p.on_generate
                {
                    generate.call(VoiceDesignRequest {
                        description: description.get_untracked().unwrap_or_default(),
                        preview_text: preview.get_untracked().unwrap_or_default(),
                        base: gui::untrack(selected),
                    });
                }
            })
        };
        panel(c, "voice-design")
            .padding(12.0)
            .gap(8.0)
            .aria_busy(busy)
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Escape) && gui::untrack(busy) {
                    dispatch(true);
                    true
                } else {
                    false
                }
            })
            .child(field(
                shadcn::input()
                    .named("voice-design-description")
                    .disabled(busy)
                    .placeholder("Describe a voice".to_owned())
                    .map(move |el| {
                        el.aria_invalid(move || !valid()).on_key_down(move |ev| {
                            if ev.is(NamedKey::Enter) {
                                dispatch(false);
                                true
                            } else {
                                false
                            }
                        })
                    }),
                move || description.get().unwrap_or_default(),
                move |text| description.set(text),
            ))
            .child(field(
                shadcn::textarea()
                    .named("voice-design-preview-text")
                    .placeholder("Words to read".to_owned())
                    .disabled(busy),
                move || preview.get().unwrap_or_default(),
                move |text| preview.set(text),
            ))
            .child(show(
                move || !valid(),
                move || {
                    div().child(text_bound(move || {
                        data.with(|p| format!("Describe the tone and pace in at least {} characters.", p.min_length))
                    }))
                },
            ))
            .child(row(6.0).child(each(
                move || data.with(|p| p.suggestions.iter().chain(&p.refinements).cloned().collect::<Vec<_>>()),
                String::clone,
                move |hint| {
                    action(
                        "voice-design-nudge",
                        move || hint.item(),
                        busy,
                        move || {
                            let current = description.get_untracked().unwrap_or_default();
                            description.set(
                                format!("{} {}", current.trim_end(), hint.item_untracked())
                                    .trim()
                                    .to_owned(),
                            );
                        },
                    )
                },
            )))
            .child(action(
                "voice-design-generate",
                move || {
                    if data.with(|p| p.status == VoiceDesignStatus::Generating) {
                        "Stop"
                    } else if selected().is_some() {
                        "Refine"
                    } else {
                        "Design"
                    }
                    .into()
                },
                move || {
                    data.with(|p| match p.status {
                        VoiceDesignStatus::Generating => p.on_stop.is_none(),
                        VoiceDesignStatus::Idle => p.on_generate.is_none() || !valid(),
                        _ => true,
                    })
                },
                move || dispatch(data.with_untracked(|p| p.status == VoiceDesignStatus::Generating)),
            ))
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                data.with(|p| {
                    if let Some(name) = &p.saved_name {
                        format!("Saved {name}")
                    } else if p.status == VoiceDesignStatus::Generating {
                        String::new()
                    } else if p.round > 1 {
                        format!("Round {}", p.round)
                    } else {
                        String::new()
                    }
                })
            })))
            .child(delayed_pending(
                move || data.with(|p| p.status == VoiceDesignStatus::Generating),
                || "Designing previews…".into(),
            ))
            .child(window(
                candidates,
                |v| v.take.id.clone(),
                220.0,
                move |item| {
                    row(6.0)
                        .child(
                            action(
                                "voice-design-pick",
                                move || item.with(|v| format!("{} · {}", v.take.label, v.notes)),
                                busy,
                                move || picked.set(Some(item.with_untracked(|v| v.take.id.clone()))),
                            )
                            .role(Role::RadioButton)
                            .aria_selected(move || Some(selected() == Some(item.with(|v| v.take.id.clone()))))
                            .on_key_down(move |ev| {
                                let back = ev.is(NamedKey::ArrowLeft);
                                if gui::untrack(busy) || (!back && !ev.is(NamedKey::ArrowRight)) {
                                    return false;
                                }
                                let current = item.with_untracked(|v| v.take.id.clone());
                                let target = candidates.with_untracked(|items| {
                                    let index = items.iter().position(|v| v.take.id == current)?;
                                    let next = if back {
                                        index.checked_sub(1).unwrap_or(items.len().saturating_sub(1))
                                    } else {
                                        index.saturating_add(1).checked_rem(items.len()).unwrap_or(0)
                                    };
                                    items.get(next).map(|v| v.take.id.clone())
                                });
                                if let Some(target) = target {
                                    picked.set(Some(target));
                                }
                                true
                            }),
                        )
                        .child(wave(move || item.with(|v| v.take.peaks.clone()), || 0.0))
                        .child(action(
                            "voice-design-play",
                            || "Play".into(),
                            move || data.with(|p| p.on_play.is_none()),
                            move || {
                                source.now(|p| {
                                    if let Some(play) = &p.on_play {
                                        play.call(item.with_untracked(|v| v.take.id.clone()));
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(show(
                move || selected().is_some() && data.with(|p| p.status != VoiceDesignStatus::Saved),
                move || {
                    row(8.0)
                        .child(
                            shadcn::input()
                                .named("voice-design-name")
                                .model(name)
                                .placeholder("Voice name".to_owned())
                                .disabled(busy),
                        )
                        .child(action(
                            "voice-design-save",
                            || "Save voice".into(),
                            move || busy() || name.with(|v| v.trim().is_empty()),
                            move || {
                                source.now(|p| {
                                    if let (Some(id), Some(save)) = (gui::untrack(selected), &p.on_save) {
                                        save.call((name.get_untracked(), id));
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(show(
                move || data.with(|p| p.status == VoiceDesignStatus::Saved),
                move || {
                    row(6.0)
                        .child(action(
                            "voice-design-use",
                            || "Use voice".into(),
                            move || data.with(|p| p.on_use.is_none()),
                            move || {
                                source.now(|p| {
                                    if let Some(use_voice) = &p.on_use {
                                        use_voice.call(());
                                    }
                                })
                            },
                        ))
                        .child(action(
                            "voice-design-reset",
                            || "Design another".into(),
                            move || data.with(|p| p.on_reset.is_none()),
                            move || {
                                source.now(|p| {
                                    if let Some(reset) = &p.on_reset {
                                        reset.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(show(
                move || data.with(|p| p.error.is_some()),
                move || {
                    row(6.0)
                        .role(Role::Alert)
                        .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                        .child(action(
                            "voice-design-retry",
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
    })
    .into_element()
}
