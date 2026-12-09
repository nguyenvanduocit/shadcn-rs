//! Search and audition voices before choosing one.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, field, panel, quiet, row, use_chatcn, wave, window_in};
use gui::component::{each, show};
use gui::{Bind, Callback, Live, NamedKey, Role, Signal, div, text_bound};

/// Voice metadata and its sample.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeechVoice {
    /// Stable voice id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Description of the voice.
    pub description: String,
    /// Accent filter.
    pub accent: String,
    /// Intended use.
    pub use_case: String,
    /// Pitch register.
    pub register: String,
    /// Searchable tags.
    pub tags: Vec<String>,
    /// Optional plan required to select the voice.
    pub plan: Option<String>,
    /// Optional sample address.
    pub preview_url: Option<String>,
    /// Waveform samples.
    pub peaks: Vec<f32>,
}

/// Current search and filter values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceLibraryFilters {
    /// Free text search.
    pub query: String,
    /// Selected accents.
    pub accents: Vec<String>,
    /// Selected use cases.
    pub use_cases: Vec<String>,
    /// Selected registers.
    pub registers: Vec<String>,
}
impl VoiceLibraryFilters {
    fn includes(&self, voice: &SpeechVoice) -> bool {
        let query = self.query.trim().to_lowercase();
        [
            voice.name.as_str(),
            &voice.description,
            &voice.accent,
            &voice.use_case,
            &voice.register,
        ]
        .into_iter()
        .chain(voice.tags.iter().map(String::as_str))
        .any(|v| v.to_lowercase().contains(&query))
            && (self.accents.is_empty() || self.accents.contains(&voice.accent))
            && (self.use_cases.is_empty() || self.use_cases.contains(&voice.use_case))
            && (self.registers.is_empty() || self.registers.contains(&voice.register))
    }
}

/// Inputs to [voice_library].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct VoiceLibraryProps {
    /// voices.
    pub voices: Vec<SpeechVoice>,
    /// value.
    pub value: Bind<Option<String>>,
    /// filters.
    pub filters: Bind<VoiceLibraryFilters>,
    /// on locked select.
    pub on_locked_select: Option<Callback<SpeechVoice>>,
    /// on play.
    pub on_play: Option<Callback<SpeechVoice>>,
    /// playing.
    pub playing: Option<String>,
    /// loading.
    pub loading: bool,
    /// error.
    pub error: Option<String>,
    /// on retry.
    pub on_retry: Option<Callback<()>>,
    /// hide toolbar.
    pub hide_toolbar: bool,
    /// disabled.
    pub disabled: bool,
}

impl Default for VoiceLibraryProps {
    fn default() -> Self {
        Self {
            voices: Default::default(),
            value: Default::default(),
            filters: Default::default(),
            on_locked_select: Default::default(),
            on_play: Default::default(),
            playing: Default::default(),
            loading: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            hide_toolbar: Default::default(),
            disabled: Default::default(),
        }
    }
}

impl VoiceLibraryProps {
    /// Sets voices.
    #[must_use]
    pub fn voices(mut self, value: Vec<SpeechVoice>) -> Self {
        self.voices = value;
        self
    }

    /// Sets value.
    #[must_use]
    pub fn value(mut self, value: Bind<Option<String>>) -> Self {
        self.value = value;
        self
    }

    /// Sets filters.
    #[must_use]
    pub fn filters(mut self, value: Bind<VoiceLibraryFilters>) -> Self {
        self.filters = value;
        self
    }

    /// Installs the on locked select handler.
    #[must_use]
    pub fn on_locked_select(mut self, handler: impl Fn(SpeechVoice) + 'static) -> Self {
        self.on_locked_select = Some(Callback::new(handler));
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(SpeechVoice) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Sets playing.
    #[must_use]
    pub fn playing(mut self, value: Option<String>) -> Self {
        self.playing = value;
        self
    }

    /// Sets loading.
    #[must_use]
    pub fn loading(mut self, value: bool) -> Self {
        self.loading = value;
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

    /// Sets hide toolbar.
    #[must_use]
    pub fn hide_toolbar(mut self, value: bool) -> Self {
        self.hide_toolbar = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
}

/// Search and audition voices before choosing one.
pub fn voice_library<M>(props: impl IntoValue<VoiceLibraryProps, M>) -> Element {
    let props: Value<VoiceLibraryProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let value = once::use_model(data.with_untracked(|p| p.value.clone()));
        let filters = once::use_model(data.with_untracked(|p| p.filters.clone()));
        let filtered = Computed::new(move || {
            let filters = filters.get().unwrap_or_default();
            data.with(|p| {
                p.voices
                    .iter()
                    .filter(|v| filters.includes(v))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        let off = move || data.with(|p| p.disabled || p.loading);
        let viewport = gui::list::ListState::new(46.0);
        viewport.fit_rows(Some(380.0));
        let focused = Signal::new(None::<String>);
        let refs = Signal::new(std::collections::BTreeMap::<String, gui::access::NodeRef>::new());
        gui::watch(
            move || filtered.with(|voices| voices.iter().map(|voice| voice.id.clone()).collect::<Vec<_>>()),
            move |ids, _| {
                refs.update(|refs| refs.retain(|id, _| ids.contains(id)));
            },
        );
        let active = move || {
            filtered.with(|voices| {
                let known = focused.get().or_else(|| value.get().flatten());
                voices.iter().position(|v| known.as_ref() == Some(&v.id)).unwrap_or(0)
            })
        };
        let pick = move |voice: SpeechVoice| {
            source.now(|p| {
                if p.disabled || p.loading {
                    return;
                }
                focused.set(Some(voice.id.clone()));
                if voice.plan.is_none() {
                    value.set(Some(voice.id));
                } else if let Some(select) = &p.on_locked_select {
                    select.call(voice);
                }
            })
        };
        let play = move |voice: SpeechVoice| {
            source.now(|p| {
                if !p.disabled
                    && !p.loading
                    && let Some(play) = &p.on_play
                {
                    play.call(voice);
                }
            })
        };
        let keys = move |ev: &gui::KeyEvent| {
            if gui::untrack(off) {
                return false;
            }
            let at = gui::untrack(active);
            let voices = filtered.get_untracked();
            if ev.is(NamedKey::Enter) {
                if let Some(voice) = voices.get(at) {
                    pick(voice.clone());
                }
            } else if ev.is(NamedKey::Space) {
                if let Some(voice) = voices.get(at) {
                    play(voice.clone());
                }
            } else {
                let next = if ev.is(NamedKey::Home) {
                    0
                } else if ev.is(NamedKey::End) {
                    voices.len().saturating_sub(1)
                } else if ev.is(NamedKey::ArrowUp) || ev.is(NamedKey::ArrowLeft) {
                    at.saturating_sub(1)
                } else if ev.is(NamedKey::ArrowDown) || ev.is(NamedKey::ArrowRight) {
                    at.saturating_add(1).min(voices.len().saturating_sub(1))
                } else {
                    return false;
                };
                if let Some(voice) = voices.get(next) {
                    focused.set(Some(voice.id.clone()));
                    if let Ok(index) = u64::try_from(next) {
                        viewport.scroll_to_row(index);
                    }
                }
            }
            true
        };
        type Filters = (
            fn(&SpeechVoice) -> &String,
            fn(&mut VoiceLibraryFilters) -> &mut Vec<String>,
        );
        let facets: [Filters; 3] = [
            (|v| &v.accent, |f| &mut f.accents),
            (|v| &v.use_case, |f| &mut f.use_cases),
            (|v| &v.register, |f| &mut f.registers),
        ];
        panel(c, "voice-library")
            .padding(12.0)
            .gap(8.0)
            .child(show(
                move || data.with(|p| !p.hide_toolbar),
                move || {
                    div()
                        .child(field(
                            shadcn::input()
                                .named("voice-library-search")
                                .disabled(off)
                                .placeholder("Search voices".to_owned()),
                            move || filters.get().unwrap_or_default().query,
                            move |query| {
                                let mut f = filters.get_untracked().unwrap_or_default();
                                f.query = query;
                                filters.set(f);
                            },
                        ))
                        .children(facets.map(|(facet, get)| {
                            row(5.0).child(each(
                                move || {
                                    data.with(|p| {
                                        p.voices
                                            .iter()
                                            .map(facet)
                                            .filter(|label| !label.is_empty())
                                            .cloned()
                                            .collect::<std::collections::BTreeSet<_>>()
                                            .into_iter()
                                            .collect::<Vec<_>>()
                                    })
                                },
                                String::clone,
                                move |item| {
                                    let label = item.key();
                                    let press = label.clone();
                                    action(
                                        "voice-library-filter",
                                        move || label.clone(),
                                        off,
                                        move || {
                                            let mut f = filters.get_untracked().unwrap_or_default();
                                            let selected = get(&mut f);
                                            if selected.contains(&press) {
                                                selected.retain(|label| label != &press);
                                            } else {
                                                selected.push(press.clone());
                                            }
                                            filters.set(f);
                                        },
                                    )
                                },
                            ))
                        }))
                },
            ))
            .child(div().aria_live(Live::Polite).child(quiet(c, move || {
                if data.with(|p| p.loading) {
                    "Loading voices…".into()
                } else if filtered.with(Vec::is_empty) {
                    "No matching voices".into()
                } else {
                    format!("{} voices", filtered.with(Vec::len))
                }
            })))
            .child(show(
                move || data.with(|p| p.error.is_some()),
                move || {
                    row(6.0)
                        .role(Role::Alert)
                        .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                        .child(action(
                            "voice-library-retry",
                            || "Retry".into(),
                            off,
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
            .child(
                window_in(
                    viewport,
                    filtered,
                    |v| v.id.clone(),
                    move |voice| {
                        let reference = gui::access::NodeRef::new();
                        gui::component::on_mounted(move || {
                            let id = voice.with_untracked(|v| v.id.clone());
                            refs.update(|refs| {
                                refs.insert(id, reference);
                            });
                        });
                        row(8.0)
                            .role(Role::ListBoxOption)
                            .node_ref(Some(reference))
                            .aria_selected(move || Some(value.get().flatten() == Some(voice.with(|v| v.id.clone()))))
                            .aria_label(move || {
                                voice
                                    .with(|v| format!("{} · {} · {} · {}", v.name, v.accent, v.use_case, v.description))
                            })
                            .background(move || {
                                if filtered.with(|voices| {
                                    voices
                                        .get(active())
                                        .is_some_and(|v| v.id == voice.with(|v| v.id.clone()))
                                }) {
                                    c.get().fill_hover
                                } else {
                                    c.get().card
                                }
                            })
                            .child(div().pass_through().child(text_bound(move || {
                                voice.with(|v| {
                                    let plan = v
                                        .plan
                                        .as_ref()
                                        .map_or_else(String::new, |plan| format!(" · Requires {plan}"));
                                    format!("{} · {} · {}{}", v.name, v.accent, v.description, plan)
                                })
                            })))
                            .child(wave(move || voice.with(|v| v.peaks.clone()), || 0.0))
                            .child(
                                div()
                                    .on_click(move |_| play(voice.get_untracked()))
                                    .child(text_bound(move || {
                                        data.with(|p| {
                                            voice.with(|v| {
                                                format!(
                                                    "{} {}",
                                                    if p.playing.as_ref() == Some(&v.id) {
                                                        "Stop"
                                                    } else {
                                                        "Play"
                                                    },
                                                    v.name
                                                )
                                            })
                                        })
                                    })),
                            )
                            .on_click(move |_| pick(voice.get_untracked()))
                    },
                )
                .named("voice-library-results")
                .role(Role::ListBox)
                .focusable()
                .tab_stop(move || !off())
                .aria_label(Some("Voices".into()))
                .active_descendant(move || {
                    filtered.with(|voices| {
                        voices
                            .get(active())
                            .and_then(|v| refs.with(|refs| refs.get(&v.id).copied()))
                    })
                })
                .on_key_down(keys),
            )
    })
    .into_element()
}
