//! Produce paragraph takes, review alternatives, and budget spoken characters across scripts.
use super::credits::{Ledger, purchase_dialog};
use super::parts::Source;
use super::parts::{
    TemplateAccount, TemplateLayout, Timer, action, alert, button_label, choice, col, heading, pane, quiet, rail, row,
    selected, shell, status, view_links, windowed,
};
use crate::audio::*;
use crate::billing::{CreditBalanceProps, CreditPack, CreditRenewal, CreditSpend, credit_balance};
use crate::settings::{RateLimitBannerProps, RateLimitState, rate_limit_banner};
use gui::Element;
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, FocusHandle, Signal};
/// Studio views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpeechStudioView {
    /// The script case.
    #[default]
    Script,
    /// The voices case.
    Voices,
}
/// Voice workspace tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpeechVoicesTab {
    /// The library case.
    #[default]
    Library,
    /// The design case.
    Design,
    /// The clone case.
    Clone,
}
/// One script and its takes.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpeechProject {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The detail for this record.
    pub detail: String,
    /// The paragraphs for this record.
    pub paragraphs: Vec<StudioParagraph>,
}
impl Default for SpeechProject {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            detail: Default::default(),
            paragraphs: Default::default(),
        }
    }
}
impl SpeechProject {
    setters!(id: String, name: String, detail: String, paragraphs: Vec<StudioParagraph>);
}
/// The fixture upgrade unlocks voices and adds a character allowance.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpeechUpgrade {
    /// The name for this record.
    pub name: String,
    /// The price for this record.
    pub price: String,
    /// The period for this record.
    pub period: String,
    /// The features for this record.
    pub features: Vec<String>,
    /// The characters for this record.
    pub characters: u64,
}
impl Default for SpeechUpgrade {
    fn default() -> Self {
        Self {
            name: Default::default(),
            price: Default::default(),
            period: Default::default(),
            features: Default::default(),
            characters: Default::default(),
        }
    }
}
impl SpeechUpgrade {
    setters!(name: String, price: String, period: String, features: Vec<String>, characters: u64);
}
/// A snapshot for host-side WAV encoding.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpeechExportRequest {
    /// The project id for this record.
    pub project_id: String,
    /// The takes for this record.
    pub takes: Vec<AudioTake>,
    /// The sample rate for this record.
    pub sample_rate: u32,
    /// The bit depth for this record.
    pub bit_depth: u16,
    /// The normalize for this record.
    pub normalize: bool,
    /// The separate for this record.
    pub separate: bool,
}
impl Default for SpeechExportRequest {
    fn default() -> Self {
        Self {
            project_id: Default::default(),
            takes: Default::default(),
            sample_rate: 48000,
            bit_depth: 24,
            normalize: Default::default(),
            separate: Default::default(),
        }
    }
}
impl SpeechExportRequest {
    setters!(project_id: String, takes: Vec<AudioTake>, sample_rate: u32, bit_depth: u16, normalize: bool, separate: bool);
}
/// Inputs for [`tts_studio_app`].
#[derive(Clone)]
#[non_exhaustive]
pub struct TtsStudioAppProps {
    /// The projects for this configuration.
    pub projects: Vec<SpeechProject>,
    /// The voices for this configuration.
    pub voices: Vec<SpeechVoice>,
    /// The characters for this configuration.
    pub characters: u64,
    /// The renewal for this configuration.
    pub renewal: Option<CreditRenewal>,
    /// The spend for this configuration.
    pub spend: Vec<CreditSpend>,
    /// The low at for this configuration.
    pub low_at: u64,
    /// The upgrade for this configuration.
    pub upgrade: Option<SpeechUpgrade>,
    /// The packs for this configuration.
    pub packs: Vec<CreditPack>,
    /// The account for this configuration.
    pub account: TemplateAccount,
    /// Initial project id when uncontrolled.
    pub default_project_id: Option<String>,
    /// Initial view when uncontrolled.
    pub default_view: SpeechStudioView,
    /// Initial voices tab when uncontrolled.
    pub default_voices_tab: SpeechVoicesTab,
    /// Initial design when uncontrolled.
    pub default_design: VoiceDesignProps,
    /// The clone samples for this configuration.
    pub clone_samples: Vec<CloneSample>,
    /// The clone flow for this configuration.
    pub clone_flow: VoiceCloneFlowProps,
    /// Initial exporting when uncontrolled.
    pub default_exporting: bool,
    /// Initial panel open when uncontrolled.
    pub default_panel_open: bool,
    /// The tags for this configuration.
    pub tags: Vec<AudioTagInfo>,
    /// The region editor for this configuration.
    pub region_editor: Option<WaveformRegionEditorProps>,
    /// Callback invoked for generate.
    pub on_generate: Option<gui::Callback<(String, StudioRequest), Result<StudioTake, String>>>,
    /// Callback invoked for export.
    pub on_export: Option<gui::Callback<SpeechExportRequest>>,
    /// Callback invoked for play.
    pub on_play: Option<gui::Callback<String>>,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
}
impl Default for TtsStudioAppProps {
    fn default() -> Self {
        Self {
            projects: Default::default(),
            voices: Default::default(),
            characters: 2400,
            renewal: Default::default(),
            spend: Default::default(),
            low_at: 1000,
            upgrade: Default::default(),
            packs: Default::default(),
            account: Default::default(),
            default_project_id: Default::default(),
            default_view: Default::default(),
            default_voices_tab: Default::default(),
            default_design: Default::default(),
            clone_samples: Default::default(),
            clone_flow: Default::default(),
            default_exporting: Default::default(),
            default_panel_open: true,
            tags: Default::default(),
            region_editor: Default::default(),
            on_generate: Default::default(),
            on_export: Default::default(),
            on_play: Default::default(),
            layout: Default::default(),
        }
    }
}
impl TtsStudioAppProps {
    setters!(projects: Vec<SpeechProject>, voices: Vec<SpeechVoice>, characters: u64, renewal: Option<CreditRenewal>, spend: Vec<CreditSpend>, low_at: u64, upgrade: Option<SpeechUpgrade>, packs: Vec<CreditPack>, account: TemplateAccount, default_project_id: Option<String>, default_view: SpeechStudioView, default_voices_tab: SpeechVoicesTab, default_design: VoiceDesignProps, clone_samples: Vec<CloneSample>, clone_flow: VoiceCloneFlowProps, default_exporting: bool, default_panel_open: bool, tags: Vec<AudioTagInfo>, region_editor: Option<WaveformRegionEditorProps>, on_generate: Option<gui::Callback<(String,StudioRequest),Result<StudioTake,String>>>, layout: TemplateLayout);
    /// Set the handler.
    #[must_use]
    pub fn on_export(mut self, handler: impl Fn(SpeechExportRequest) + 'static) -> Self {
        self.on_export = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_play = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the tts studio app.
pub fn tts_studio_app<M>(props: impl IntoValue<TtsStudioAppProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);

        let c = crate::use_chatcn();
        let ledger = Ledger::new(
            crate::observability::parts::fd64(source.now(|p| p.characters)),
            source.now(|p| p.spend.clone()),
        );
        let view = Signal::new(source.now(|p| p.default_view));
        let voices_tab = Signal::new(source.now(|p| p.default_voices_tab));
        let project_id = Signal::new(source.now(|p| p.default_project_id.clone()));
        let side_open = Signal::new(source.now(|p| p.default_panel_open));
        let export = Signal::new(source.now(|p| p.default_exporting));
        let buy = Signal::new(false);
        let upgrade = Signal::new(false);
        let upgraded = Signal::new(false);
        let focused = Signal::new(None::<String>);
        let voice = Signal::new(None::<String>);
        let error = Signal::new(None::<String>);
        let news = Signal::new(String::new());
        let drafts = Signal::new(std::collections::BTreeMap::<String, Vec<StudioParagraph>>::new());
        let revisions = Signal::new(std::collections::BTreeMap::<(String, String), u64>::new());
        let speech = Signal::new(std::collections::BTreeMap::<(String, String), SpeechValues>::new());
        let inflight = Signal::new(false);
        let attempts = Signal::new(0_u64);
        let timer = Timer::scoped();
        let focus = FocusHandle::new();
        let projects = Computed::new(move || source.read(|p| p.projects.clone()));
        let project = Computed::new(move || projects.with(|p| choice(p, project_id.get().as_deref(), |p| &p.id)));
        let paras = Computed::new(move || {
            project.with(|p| {
                drafts
                    .with(|v| v.get(&p.id).cloned())
                    .unwrap_or_else(|| p.paragraphs.clone())
            })
        });
        let paragraph = Computed::new(move || paras.with(|v| choice(v, focused.get().as_deref(), |v| &v.id)));
        let voices = Computed::new(move || {
            source.read(|p| {
                let mut v = p.voices.clone();
                if upgraded.get() {
                    for voice in &mut v {
                        voice.plan = None;
                    }
                }
                v
            })
        });
        let store = move |id: String, list: Vec<StudioParagraph>| {
            drafts.update(|v| {
                v.insert(id, list);
            });
        };
        let update_script = move |list: Vec<StudioParagraph>| {
            let id = project.with_untracked(|p| p.id.clone());
            let old = paras.get_untracked();
            revisions.update(|revs| {
                for row in &list {
                    if !old
                        .iter()
                        .any(|p| p.id == row.id && p.text == row.text && p.voice_id == row.voice_id)
                    {
                        let slot = revs.entry((id.clone(), row.id.clone())).or_default();
                        *slot = slot.saturating_add(1);
                    }
                }
                for row in &old {
                    if !list.iter().any(|p| p.id == row.id) {
                        let slot = revs.entry((id.clone(), row.id.clone())).or_default();
                        *slot = slot.saturating_add(1);
                    }
                }
            });
            store(id, list);
        };
        let generate = {
            let timer = timer.clone();
            move |request: StudioRequest| {
                if inflight.get_untracked() {
                    return;
                }
                let id = project.with_untracked(|p| p.id.clone());
                let mut rows = paras.get_untracked();
                let Some(paragraph) = rows
                    .iter_mut()
                    .find(|p| p.id == request.paragraph_id && p.text == request.text && p.voice_id == request.voice_id)
                else {
                    return;
                };
                let Some(chosen) = voices.with_untracked(|v| v.iter().find(|v| v.id == request.voice_id).cloned())
                else {
                    error.set(Some("Choose a voice before generating.".into()));
                    return;
                };
                if chosen.plan.is_some() {
                    upgrade.set(true);
                    return;
                }
                let text = if let Some(range) = &request.sentence {
                    request.text.get(range.clone())
                } else {
                    Some(request.text.as_str())
                };
                let Some(text) = text else {
                    error.set(Some("That sentence changed. Select it again.".into()));
                    return;
                };
                let tags = source.now(|p| p.tags.clone());
                if let Some(tag) = parse_script(text).into_iter().find_map(|p| match p {
                    AudioScriptPart::Tag(tag) if !tags.iter().any(|known| known.tag.eq_ignore_ascii_case(&tag)) => {
                        Some(tag)
                    }
                    _ => None,
                }) {
                    error.set(Some(format!("Unknown audio cue [{tag}]. Remove or replace the cue.")));
                    return;
                }
                let count = strip_tags(text).chars().count();
                let cost = crate::observability::parts::fd(count);
                if count == 0 {
                    return;
                }
                let seq = attempts.get_untracked().saturating_add(1);
                let token = format!("speech-{seq}");
                if !ledger.charge(&token, "Speech take", cost) {
                    error.set(Some(format!(
                        "This take needs {count} characters. Buy characters or shorten the script."
                    )));
                    return;
                }
                attempts.set(seq);
                inflight.set(true);
                error.set(None);
                let key = (id.clone(), request.paragraph_id.clone());
                let revision = revisions.with_untracked(|r| r.get(&key).copied().unwrap_or_default());
                paragraph.status = AudioStatus::Generating;
                focused.set(Some(request.paragraph_id.clone()));
                store(id.clone(), rows);
                timer.start(std::time::Duration::from_millis(380), {
                    let source = source;
                    move || {
                        let current_revision =
                            || revisions.with_untracked(|r| r.get(&key).copied().unwrap_or_default());
                        let ready = revision == current_revision()
                            && drafts.with_untracked(|v| {
                                v.get(&id)
                                    .is_some_and(|rows| rows.iter().any(|r| r.id == request.paragraph_id))
                            });
                        let output = ready.then(|| {
                            source
                                .now(|p| {
                                    p.on_generate
                                        .as_ref()
                                        .and_then(|f| f.call((id.clone(), request.clone())))
                                })
                                .unwrap_or_else(|| {
                                    Ok(StudioTake {
                                        audio: AudioTake {
                                            id: token.clone(),
                                            label: "Scripted take".into(),
                                            duration: crate::observability::parts::narrow(cost / 14.0),
                                            peaks: vec![0.12, 0.6, 0.38, 0.25, 0.42],
                                            source: String::new(),
                                        },
                                        sentence: request.sentence.clone(),
                                    })
                                })
                        });
                        let mut rows = drafts.with_untracked(|v| v.get(&id).cloned()).unwrap_or_default();
                        let present = rows.iter_mut().find(|r| r.id == request.paragraph_id);
                        match (present, output.filter(|_| revision == current_revision())) {
                            (Some(r), Some(output)) => match output {
                                Ok(mut take) => {
                                    if take.audio.id.is_empty() || r.takes.iter().any(|t| t.audio.id == take.audio.id) {
                                        let id = (1..=r.takes.len().saturating_add(1))
                                            .map(|n| format!("{token}-{n}"))
                                            .find(|id| !r.takes.iter().any(|t| &t.audio.id == id))
                                            .unwrap_or_else(|| token.clone());
                                        take.audio.id = id;
                                    }
                                    r.active_take = Some(take.audio.id.clone());
                                    r.takes.push(take);
                                    r.generated_text = Some(request.text.clone());
                                    r.status = AudioStatus::Ready;
                                    news.set("Speech take ready".into());
                                }
                                Err(message) => {
                                    r.status = AudioStatus::Error;
                                    ledger.credit(&token, "Failed take refund", cost);
                                    error.set(Some(message));
                                }
                            },
                            (paragraph, _) => {
                                if let Some(r) = paragraph
                                    && r.status == AudioStatus::Generating
                                {
                                    r.status = if r.takes.is_empty() {
                                        AudioStatus::Idle
                                    } else {
                                        AudioStatus::Ready
                                    };
                                }
                                ledger.credit(&token, "Stale take refund", cost);
                            }
                        }
                        store(id.clone(), rows);
                        inflight.set(false);
                    }
                });
            }
        };
        let generate = std::rc::Rc::new(generate);
        let begin_library = move || {
            voice.set(paragraph.with_untracked(|v| (!v.voice_id.is_empty()).then(|| v.voice_id.clone())));
            view.set(SpeechStudioView::Voices);
            voices_tab.set(SpeechVoicesTab::Library);
        };
        let apply_voice = move |id: Option<String>| {
            let Some(id) = id else {
                return;
            };
            if !voices.with_untracked(|v| v.iter().any(|v| v.id == id && v.plan.is_none())) {
                return;
            }
            let target = paragraph.with_untracked(|v| v.id.clone());
            let mut rows = paras.get_untracked();
            if let Some(p) = rows.iter_mut().find(|r| r.id == target) {
                p.voice_id = id;
                update_script(rows);
                news.set("Voice applied to paragraph".into());
                view.set(SpeechStudioView::Script);
            }
        };
        let sidebar = rail(
            "tts-app-rail",
            || "Speech studio".into(),
            move || project.with(|p| p.name.clone()),
            move || source.read(|p| p.account.clone()),
        )
        .child(view_links(&TTS_TABS, view, move |v| view.set(v)))
        .child(windowed(
            36.0,
            200.0,
            projects,
            |p| p.id.clone(),
            move |p| {
                selected(
                    button_label(
                        "tts-app-project",
                        move || p.with(|p| p.name.clone()),
                        move || {
                            project_id.set(Some(p.with_untracked(|p| p.id.clone())));
                            focused.set(None);
                            view.set(SpeechStudioView::Script);
                        },
                    ),
                    move || p.with(|p| project.with(|r| r.id == p.id)),
                )
            },
        ))
        .child(
            action("tts-app-panel-toggle", "Paragraph panel", move || {
                side_open.set(!side_open.get_untracked())
            })
            .aria_expanded(move || Some(side_open.get())),
        );
        let body = pane("tts-studio-app")
            .on_window_key(move |e| {
                if (e.modifiers.command || e.modifiers.control) && matches!(e.key,gui::Key::Character(ref s) if s==".")
                {
                    side_open.set(!side_open.get_untracked());
                    true
                } else {
                    false
                }
            })
            .child(
                heading(1, move || {
                    if view.get() == SpeechStudioView::Voices {
                        "Voices".into()
                    } else {
                        project.with(|p| {
                            if p.name.is_empty() {
                                "Script".into()
                            } else {
                                p.name.clone()
                            }
                        })
                    }
                })
                .focusable()
                .track_focus(focus),
            )
            .child(credit_balance(
                CreditBalanceProps::default()
                    .unit("characters")
                    .balance(move || ledger.balance.get())
                    .spend(move || ledger.spend.get())
                    .renewal(move || source.read(|p| p.renewal.clone()))
                    .low_at(move || crate::observability::parts::fd64(source.read(|p| p.low_at)))
                    .on_top_up(move || buy.set(true)),
            ))
            .child(show(
                move || ledger.balance.get() <= crate::observability::parts::fd64(source.read(|p| p.low_at)),
                move || {
                    row(6.0)
                        .child(rate_limit_banner(move || {
                            RateLimitBannerProps::default()
                                .state(if ledger.balance.get() == 0.0 {
                                    RateLimitState::Reached
                                } else {
                                    RateLimitState::Approaching
                                })
                                .unit("characters".into())
                                .remaining(crate::observability::parts::round_count(ledger.balance.get()))
                        }))
                        .child(action("tts-app-buy", "Buy characters", move || buy.set(true)))
                        .child(show(
                            move || source.read(|p| p.upgrade.is_some()) && !upgraded.get(),
                            move || action("tts-app-upgrade", "Upgrade", move || upgrade.set(true)),
                        ))
                },
            ))
            .child(purchase_dialog(
                ledger,
                "characters",
                buy,
                move || source.read(|p| p.packs.clone()),
                None,
            ))
            .child(status(move || news.get()))
            .child(show(
                move || error.with(Option::is_some),
                move || alert(move || error.get().unwrap_or_default()),
            ))
            .child(dynamic_view(move || view.get(), {
                let generate = generate.clone();
                move |v| match v {
                    SpeechStudioView::Script => {
                        let generate = generate.clone();
                        col(8.0)
                            .child(show(
                                move || project.with(|p| p.id.is_empty()),
                                move || status(|| "Add a script to begin".into()),
                            ))
                            .child(show(
                                move || !project.with(|p| p.id.is_empty()),
                                move || {
                                    let generate = generate.clone();
                                    tts_studio(move || {
                                        let generate = generate.clone();
                                        TtsStudioProps::default()
                                            .paragraphs(
                                                gui::Bind::default_value(Vec::new())
                                                    .with_value(move || paras.get())
                                                    .on_change(update_script),
                                            )
                                            .voices(voices.get())
                                            .tags(source.read(|p| p.tags.clone()))
                                            .on_generate(move |r| generate(r))
                                            .on_export(move |()| export.set(true))
                                            .on_play(move |id| {
                                                if let Some(f) = source.now(|p| p.on_play.clone()) {
                                                    f.call(id);
                                                }
                                            })
                                    })
                                },
                            ))
                            .into_element()
                    }
                    SpeechStudioView::Voices => col(7.0)
                        .child(crate::observability::parts::segmented(
                            c,
                            "tts-app-voice-tabs",
                            "Voice tools",
                            vec![
                                ("Library", SpeechVoicesTab::Library),
                                ("Design", SpeechVoicesTab::Design),
                                ("Clone", SpeechVoicesTab::Clone),
                            ],
                            move || voices_tab.get(),
                            move |v| voices_tab.set(v),
                        ))
                        .child(dynamic_view(
                            move || voices_tab.get(),
                            move |v| match v {
                                SpeechVoicesTab::Library => voice_library(move || {
                                    VoiceLibraryProps::default()
                                        .voices(voices.get())
                                        .value(gui::Bind::from(voice).on_change(apply_voice))
                                        .on_locked_select(move |_| upgrade.set(true))
                                        .on_play(move |v| {
                                            if let Some(f) = source.now(|p| p.on_play.clone()) {
                                                f.call(v.id);
                                            }
                                        })
                                }),
                                SpeechVoicesTab::Design => {
                                    voice_design(move || source.read(|p| p.default_design.clone()))
                                }
                                SpeechVoicesTab::Clone => voice_clone_flow(move || {
                                    source
                                        .read(|p| p.clone_flow.clone())
                                        .samples(gui::Bind::default_value(source.read(|p| p.clone_samples.clone())))
                                }),
                            },
                        ))
                        .into_element(),
                }
            }))
            .child(
                crate::primitives::dialog::dialog(
                    crate::primitives::dialog::DialogSize::Md,
                    "Unlock voices",
                    move |panel| {
                        panel.child(
                            col(7.0)
                                .child(heading(2, move || {
                                    source.read(|p| p.upgrade.as_ref().map(|v| v.name.clone()).unwrap_or_default())
                                }))
                                .child(quiet(c, move || {
                                    source.read(|p| {
                                        p.upgrade
                                            .as_ref()
                                            .map(|v| format!("{} {}", v.price, v.period))
                                            .unwrap_or_default()
                                    })
                                }))
                                .child(quiet(c, move || {
                                    source.read(|p| {
                                        p.upgrade.as_ref().map(|v| v.features.join(" · ")).unwrap_or_default()
                                    })
                                }))
                                .child(action("tts-app-confirm-upgrade", "Confirm upgrade", move || {
                                    if !upgraded.get_untracked()
                                        && let Some(p) = source.now(|p| p.upgrade.clone())
                                    {
                                        upgraded.set(true);
                                        ledger.credit(
                                            "speech-upgrade",
                                            "Plan upgrade",
                                            crate::observability::parts::fd64(p.characters),
                                        );
                                        news.set("Voices unlocked".into());
                                    }
                                    upgrade.set(false);
                                })),
                        )
                    },
                )
                .open(upgrade),
            )
            .child(export_dialog(source, project, paras, export, news));
        let panel = pane("tts-app-paragraph-panel")
            .child(heading(2, || "Paragraph voice and takes".into()))
            .child(windowed(
                34.0,
                133.0,
                paras,
                |r| r.id.clone(),
                move |r| {
                    button_label(
                        "tts-app-inspect-paragraph",
                        move || r.with(|r| r.text.chars().take(32).collect()),
                        move || focused.set(Some(r.with_untracked(|r| r.id.clone()))),
                    )
                },
            ))
            .child(quiet(c, move || {
                voices.with(|r| {
                    r.iter()
                        .find(|v| paragraph.with(|p| p.voice_id == v.id))
                        .map_or_else(|| "Choose a voice".into(), |v| v.name.clone())
                })
            }))
            .child(action("tts-app-change-voice", "Change voice", begin_library))
            .child(speech_settings(move || {
                let lookup = move || (project.with(|p| p.id.clone()), paragraph.with(|p| p.id.clone()));
                SpeechSettingsProps::default().value(
                    gui::Bind::default_value(SpeechValues::default())
                        .with_value(move || speech.with(|v| v.get(&lookup()).cloned().unwrap_or_default()))
                        .on_change(move |v: SpeechValues| {
                            speech.update(|r| {
                                r.insert(gui::untrack(lookup), v);
                            });
                        }),
                )
            }))
            .child(show(
                move || paragraph.with(|p| p.takes.len() >= 2),
                move || {
                    audio_ab_switch(move || {
                        let a = paragraph.with(|p| p.takes.iter().rev().nth(1).map(ab_take).unwrap_or_default());
                        let b = paragraph.with(|p| p.takes.last().map(ab_take).unwrap_or_default());
                        AudioAbSwitchProps::default().a(a).b(b).on_keep(move |choice| {
                            let id = paragraph.with_untracked(|p| p.id.clone());
                            let mut rows = paras.get_untracked();
                            if let Some(p) = rows.iter_mut().find(|p| p.id == id) {
                                p.active_take = p
                                    .takes
                                    .iter()
                                    .rev()
                                    .nth(if choice == AudioAbChoice::A { 1 } else { 0 })
                                    .map(|t| t.audio.id.clone());
                                update_script(rows);
                                news.set("Take kept".into());
                            }
                        })
                    })
                },
            ))
            .child(show(
                move || source.read(|p| p.region_editor.is_some()),
                move || waveform_region_editor(move || source.read(|p| p.region_editor.clone()).unwrap_or_default()),
            ));
        shell(
            move || source.read(|p| p.layout),
            focus,
            sidebar,
            body,
            Some(("Paragraph panel", side_open, panel)),
            &[
                ("Generate paragraph", "Mod+Enter", "Script"),
                ("Generate sentence", "Alt+Enter", "Script"),
                ("Toggle paragraph panel", "Mod+.", "Script"),
            ],
        )
    })
    .into_element()
}

const TTS_TABS: [(SpeechStudioView, &str, &str); 2] = [
    (SpeechStudioView::Script, "tts-app-script", "Script"),
    (SpeechStudioView::Voices, "tts-app-voices", "Voices"),
];
fn ab_take(t: &StudioTake) -> AudioAbTake {
    AudioAbTake {
        label: t.audio.label.clone(),
        note: String::new(),
        source: t.audio.source.clone(),
        duration: t.audio.duration,
        peaks: t.audio.peaks.clone(),
    }
}
fn export_dialog(
    source: Source<TtsStudioAppProps>,
    project: Computed<SpeechProject>,
    paragraphs: Computed<Vec<StudioParagraph>>,
    open: Signal<bool>,
    news: Signal<String>,
) -> Element {
    let c = crate::use_chatcn();
    let rate = Signal::new(48_000_u32);
    let depth = Signal::new(24_u16);
    let norm = Signal::new(true);
    let separate = Signal::new(false);
    let tracks = Computed::new(move || {
        paragraphs.with(|v| {
            v.iter()
                .filter(|p| p.generated_text.as_ref() == Some(&p.text))
                .filter_map(|p| {
                    p.takes
                        .iter()
                        .find(|t| p.active_take.as_ref() == Some(&t.audio.id))
                        .map(|t| t.audio.clone())
                })
                .collect::<Vec<_>>()
        })
    });
    crate::primitives::dialog::dialog(crate::primitives::dialog::DialogSize::Lg, "Export speech", move |p| {
        p.child(
            col(8.0)
                .child(crate::observability::parts::segmented(
                    c,
                    "tts-app-rate",
                    "Sample rate",
                    vec![("44.1 kHz", 44_100_u32), ("48 kHz", 48_000)],
                    move || rate.get(),
                    move |v| rate.set(v),
                ))
                .child(crate::observability::parts::segmented(
                    c,
                    "tts-app-depth",
                    "Bit depth",
                    vec![("16 bit", 16_u16), ("24 bit", 24)],
                    move || depth.get(),
                    move |v| depth.set(v),
                ))
                .child(
                    shadcn::switch()
                        .model(norm)
                        .class(|d| d.aria_label("Normalize loudness")),
                )
                .child(
                    shadcn::switch()
                        .model(separate)
                        .class(|d| d.aria_label("One file per paragraph")),
                )
                .child(quiet(c, move || {
                    tracks.with(|v| {
                        let seconds = v.iter().map(|t| f64::from(t.duration)).sum::<f64>();
                        let size = seconds * f64::from(rate.get()) * f64::from(depth.get()) / 8.0 / 1024.0;
                        format!("{} ready takes · about {size:.0} KiB of mono PCM", v.len())
                    })
                }))
                .child(
                    action("tts-app-export", "Export WAV", move || {
                        if let Some(f) = source.now(|p| p.on_export.clone()) {
                            let ready = tracks.get_untracked();
                            if ready.is_empty() {
                                return;
                            }
                            f.call(
                                SpeechExportRequest::default()
                                    .project_id(project.with_untracked(|p| p.id.clone()))
                                    .takes(ready)
                                    .sample_rate(rate.get_untracked())
                                    .bit_depth(depth.get_untracked())
                                    .normalize(norm.get_untracked())
                                    .separate(separate.get_untracked()),
                            );
                            open.set(false);
                            news.set("WAV export requested".into());
                        }
                    })
                    .disabled(move || source.read(|p| p.on_export.is_none()) || tracks.with(Vec::is_empty)),
                ),
        )
    })
    .open(open)
    .into_element()
}
