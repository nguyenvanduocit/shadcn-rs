//! Edit a draft agent, run a timed scripted call, and open the recording transcript for review.
use super::parts::Source;
use super::parts::{
    OnePress, TemplateAccount, TemplateLayout, Timer, action, alert, button_label, choice, col, duration_ms, heading,
    pane, quiet, rail, row, selected, shell, status, view_links, windowed,
};
use crate::audio::{SpeechSettingsProps, SpeechVoice, VoiceLibraryProps, speech_settings, voice_library};
use crate::composer::{ModelOption, ModelPickerProps, model_picker};
use crate::voice::*;
use gui::Element;
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, FocusHandle, NamedKey, Signal};
/// Console views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ConsoleView {
    /// The configure case.
    #[default]
    Configure,
    /// The calls case.
    Calls,
}
/// Configuration sections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ConsoleTab {
    /// The agent case.
    #[default]
    Agent,
    /// The voice case.
    Voice,
}
/// The full editable voice agent revision.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ConsoleDraft {
    /// The settings for this record.
    pub settings: VoiceAgentSettings,
    /// The model id for this record.
    pub model_id: String,
    /// The response delay ms for this record.
    pub response_delay_ms: u64,
    /// The speech for this record.
    pub speech: crate::audio::SpeechValues,
}
impl Default for ConsoleDraft {
    fn default() -> Self {
        Self {
            settings: Default::default(),
            model_id: Default::default(),
            response_delay_ms: Default::default(),
            speech: Default::default(),
        }
    }
}
impl ConsoleDraft {
    setters!(settings: VoiceAgentSettings, model_id: String, response_delay_ms: u64, speech: crate::audio::SpeechValues);
}
/// An agent, its current draft and its published revisions.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ConsoleAgent {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The draft for this record.
    pub draft: ConsoleDraft,
    /// The versions for this record.
    pub versions: Vec<ConsoleDraft>,
    /// The tools for this record.
    pub tools: Vec<VoiceAgentTool>,
}
impl Default for ConsoleAgent {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            draft: Default::default(),
            versions: Default::default(),
            tools: Default::default(),
        }
    }
}
impl ConsoleAgent {
    setters!(id: String, name: String, draft: ConsoleDraft, versions: Vec<ConsoleDraft>, tools: Vec<VoiceAgentTool>);
}
/// Model entry with timing and price for fixture calls.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ConsoleModel {
    /// The option for this record.
    pub option: Option<ModelOption>,
    /// The latency for this record.
    pub latency: u64,
    /// The per minute for this record.
    pub per_minute: f64,
}
impl Default for ConsoleModel {
    fn default() -> Self {
        Self {
            option: Default::default(),
            latency: 650,
            per_minute: Default::default(),
        }
    }
}
impl ConsoleModel {
    setters!(option: Option<ModelOption>, latency: u64, per_minute: f64);
}
/// An ordered scripted conversation.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ConsoleScenario {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// The turns for this record.
    pub turns: Vec<SimTurn>,
}
impl Default for ConsoleScenario {
    fn default() -> Self {
        Self {
            id: Default::default(),
            label: Default::default(),
            turns: Default::default(),
        }
    }
}
impl ConsoleScenario {
    setters!(id: String, label: String, turns: Vec<SimTurn>);
}
/// A saved call ready to review.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ConsoleCall {
    /// The entry for this record.
    pub entry: CallLogEntry,
    /// The turns for this record.
    pub turns: Vec<TranscriptSegment>,
    /// The recording for this record.
    pub recording: Option<String>,
    /// The peaks for this record.
    pub peaks: Vec<f32>,
    /// The test for this record.
    pub test: bool,
}
impl Default for ConsoleCall {
    fn default() -> Self {
        Self {
            entry: Default::default(),
            turns: Default::default(),
            recording: Default::default(),
            peaks: Default::default(),
            test: Default::default(),
        }
    }
}
impl ConsoleCall {
    setters!(entry: CallLogEntry, turns: Vec<TranscriptSegment>, recording: Option<String>, peaks: Vec<f32>, test: bool);
}
#[derive(Clone, Debug, PartialEq)]
struct TestCall {
    id: String,
    name: String,
    started: std::time::Duration,
    latency: u64,
    per_minute: f64,
    todo: std::collections::VecDeque<SimTurn>,
    lines: Vec<TranscriptSegment>,
}

/// Inputs for [`voice_agent_console`].
#[derive(Clone)]
#[non_exhaustive]
pub struct VoiceAgentConsoleProps {
    /// The workspace for this configuration.
    pub workspace: String,
    /// The agents for this configuration.
    pub agents: Vec<ConsoleAgent>,
    /// The calls for this configuration.
    pub calls: Vec<ConsoleCall>,
    /// The models for this configuration.
    pub models: Vec<ConsoleModel>,
    /// The providers for this configuration.
    pub providers: Vec<crate::composer::ModelProvider>,
    /// The voices for this configuration.
    pub voices: Vec<SpeechVoice>,
    /// The scenarios for this configuration.
    pub scenarios: std::collections::BTreeMap<String, Vec<ConsoleScenario>>,
    /// Initial scenarios when uncontrolled.
    pub default_scenarios: Vec<ConsoleScenario>,
    /// The variables for this configuration.
    pub variables: Vec<String>,
    /// Callback invoked for publish.
    pub on_publish: Option<gui::Callback<ConsoleAgent, Result<(), String>>>,
    /// Callback invoked for test saved.
    pub on_test_saved: Option<gui::Callback<ConsoleCall>>,
    /// Initial view when uncontrolled.
    pub default_view: ConsoleView,
    /// Initial tab when uncontrolled.
    pub default_tab: ConsoleTab,
    /// Initial call id when uncontrolled.
    pub default_call_id: Option<String>,
    /// Initial test open when uncontrolled.
    pub default_test_open: bool,
    /// The budget for this configuration.
    pub budget: u64,
    /// The minutes for this configuration.
    pub minutes: (u64, u64),
    /// The account for this configuration.
    pub account: TemplateAccount,
    /// The now for this configuration.
    pub now: Option<u64>,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
}
impl Default for VoiceAgentConsoleProps {
    fn default() -> Self {
        Self {
            workspace: "Voice agents".into(),
            agents: Default::default(),
            calls: Default::default(),
            models: Default::default(),
            providers: Default::default(),
            voices: Default::default(),
            scenarios: Default::default(),
            default_scenarios: Default::default(),
            variables: Default::default(),
            on_publish: Default::default(),
            on_test_saved: Default::default(),
            default_view: Default::default(),
            default_tab: Default::default(),
            default_call_id: Default::default(),
            default_test_open: Default::default(),
            budget: 1000,
            minutes: Default::default(),
            account: Default::default(),
            now: Default::default(),
            layout: Default::default(),
        }
    }
}
impl VoiceAgentConsoleProps {
    setters!(workspace: String, agents: Vec<ConsoleAgent>, calls: Vec<ConsoleCall>, models: Vec<ConsoleModel>, providers: Vec<crate::composer::ModelProvider>, voices: Vec<SpeechVoice>, scenarios: std::collections::BTreeMap<String,Vec<ConsoleScenario>>, default_scenarios: Vec<ConsoleScenario>, variables: Vec<String>, on_publish: Option<gui::Callback<ConsoleAgent,Result<(),String>>>, default_view: ConsoleView, default_tab: ConsoleTab, default_call_id: Option<String>, default_test_open: bool, budget: u64, minutes: (u64,u64), account: TemplateAccount, now: Option<u64>, layout: TemplateLayout);
    /// Set the handler.
    #[must_use]
    pub fn on_test_saved(mut self, handler: impl Fn(ConsoleCall) + 'static) -> Self {
        self.on_test_saved = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the voice agent console.
pub fn voice_agent_console<M>(props: impl IntoValue<VoiceAgentConsoleProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);

        let c = crate::use_chatcn();
        let view = Signal::new(source.now(|p| p.default_view));
        let tab = Signal::new(source.now(|p| p.default_tab));
        let selected_agent = Signal::new(None::<String>);
        let active_call = Signal::new(source.now(|p| p.default_call_id.clone()));
        let test_open = Signal::new(source.now(|p| p.default_test_open));
        let draft_map = Signal::new(std::collections::BTreeMap::<String, ConsoleDraft>::new());
        let published = Signal::new(std::collections::BTreeMap::<String, ConsoleDraft>::new());
        let scenario = Signal::new(None::<String>);
        let voice_pick = Signal::new(None::<String>);
        let test = Signal::new(None::<TestCall>);
        let saved = Signal::new(Vec::<ConsoleCall>::new());
        let serial = Signal::new(0_u64);
        let announce = Signal::new(String::new());
        let error = Signal::new(None::<String>);
        let muted = Signal::new(false);
        let words = Signal::new(String::new());
        let search = Signal::new(String::new());
        let outcomes = Signal::new(None::<String>);
        let playback = Signal::new(0.0_f64);
        let focus = FocusHandle::new();
        let timer = Timer::scoped();
        let agents = Computed::new(move || source.read(|p| p.agents.clone()));
        let agent = Computed::new(move || agents.with(|p| choice(p, selected_agent.get().as_deref(), |p| &p.id)));
        let draft = Computed::new(move || {
            agent.with(|a| {
                draft_map
                    .with(|r| r.get(&a.id).cloned())
                    .unwrap_or_else(|| a.draft.clone())
            })
        });
        let live = Computed::new(move || {
            agent.with(|a| {
                published
                    .with(|r| r.get(&a.id).cloned())
                    .or_else(|| a.versions.first().cloned())
            })
        });
        let dirty = move || draft.with(|d| live.with(|l| l.as_ref() != Some(d)));
        let set = move |next: ConsoleDraft| {
            let id = agent.with_untracked(|a| a.id.clone());
            if !id.is_empty() {
                draft_map.update(|v| {
                    v.insert(id, next);
                });
            }
        };
        let publish = OnePress::new(move || draft.get());
        let publish_now = move || {
            if !gui::untrack(dirty) {
                return;
            }
            let mut a = agent.get_untracked();
            if a.id.is_empty() {
                return;
            }
            a.draft = draft.get_untracked();
            publish.run(|| {
                let result = source
                    .now(|p| p.on_publish.as_ref().and_then(|f| f.call(a.clone())))
                    .unwrap_or(Ok(()));
                match result {
                    Ok(()) => {
                        published.update(|v| {
                            v.insert(a.id, a.draft);
                        });
                        error.set(None);
                        announce.set("Draft published".into());
                    }
                    Err(problem) => error.set(Some(problem)),
                }
            });
        };
        let scripts = Computed::new(move || {
            source.read(|p| agent.with(|a| p.scenarios.get(&a.id).unwrap_or(&p.default_scenarios).clone()))
        });
        let model = Computed::new(move || {
            source.read(|p| {
                let id = draft.with(|r| r.model_id.clone());
                p.models
                    .iter()
                    .find(|m| m.option.as_ref().is_some_and(|m| m.id == id))
                    .or_else(|| p.models.first())
                    .cloned()
                    .unwrap_or_default()
            })
        });
        let all = Computed::new(move || {
            source.read(|p| {
                let mut list = saved.get();
                list.extend(p.calls.clone());
                list
            })
        });
        let calls = Computed::new(move || {
            all.with(|r| {
                let search = search.get().to_lowercase();
                r.iter()
                    .filter(|c| {
                        outcomes.with(|v| v.as_ref().is_none_or(|v| v == &c.entry.outcome))
                            && (search.is_empty()
                                || [&c.entry.caller, &c.entry.agent, &c.entry.id]
                                    .iter()
                                    .any(|w| w.to_lowercase().contains(&search)))
                    })
                    .map(|c| c.entry.clone())
                    .collect::<Vec<_>>()
            })
        });
        let reviewing = Computed::new(move || {
            active_call.with(|id| all.with(|r| r.iter().find(|r| id.as_ref() == Some(&r.entry.id)).cloned()))
        });
        let begin = {
            let timer = timer.clone();
            move || {
                if test.with_untracked(Option::is_some) {
                    return;
                }
                let k = agent.get_untracked();
                let Some(scenario) = scripts.with_untracked(|r| {
                    scenario.with_untracked(|id| {
                        r.iter()
                            .find(|r| id.as_ref() == Some(&r.id))
                            .or_else(|| r.first())
                            .cloned()
                    })
                }) else {
                    return;
                };
                if k.id.is_empty() {
                    return;
                }
                let model = model.get_untracked();
                let draft_now = draft.get_untracked();
                let old = serial.get_untracked();
                let Some(id) = (1..=all.with_untracked(Vec::len).saturating_add(1))
                    .map(|i| format!("test-{}", old.saturating_add(u64::try_from(i).unwrap_or(u64::MAX))))
                    .find(|s| !all.with_untracked(|r| r.iter().any(|r| &r.entry.id == s)))
                else {
                    return;
                };
                serial.set(old.saturating_add(1));
                let mut todo = std::collections::VecDeque::from(scenario.turns);
                if !draft_now.settings.caller_first && !draft_now.settings.greeting.is_empty() {
                    todo.push_front(SimTurn {
                        id: "greeting".into(),
                        speaker: "Agent".into(),
                        text: draft_now.settings.greeting,
                    });
                }
                test.set(Some(TestCall {
                    id,
                    name: k.name,
                    started: gui::clock::current_time(),
                    latency: model.latency.saturating_add(draft_now.response_delay_ms),
                    per_minute: model.per_minute,
                    todo,
                    lines: Vec::new(),
                }));
                test_open.set(true);
                muted.set(false);
                advance_call(test, timer.clone());
            }
        };
        let finish = {
            let timer = timer.clone();
            move || {
                let Some(call) = test.get_untracked() else {
                    return;
                };
                test.set(None);
                timer.stop();
                let elapsed = gui::clock::current_time().saturating_sub(call.started);
                let seconds = elapsed.as_secs();
                let now = source.now(|p| p.now).unwrap_or_else(|| {
                    duration_ms(
                        gui::clock::wall_time()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default(),
                    )
                });
                let entry = CallLogEntry {
                    id: call.id.clone(),
                    caller: "Test caller".into(),
                    agent: call.name,
                    started_at: now.to_string(),
                    duration_s: seconds,
                    outcome: "Test completed".into(),
                    cost: elapsed.as_secs_f64() / 60.0 * call.per_minute.max(0.0),
                    sentiment: None,
                    latency_ms: Some(call.latency),
                };
                let record = ConsoleCall::default().entry(entry).turns(call.lines).test(true);
                saved.update(|v| v.insert(0, record.clone()));
                if let Some(f) = source.now(|p| p.on_test_saved.clone()) {
                    f.call(record);
                }
                active_call.set(Some(call.id));
                view.set(ConsoleView::Calls);
                test_open.set(false);
                playback.set(0.0);
                announce.set("Test call saved".into());
            }
        };
        let finish = std::rc::Rc::new(finish);
        let open = move |id: String| {
            active_call.set(Some(id));
            playback.set(0.0);
            view.set(ConsoleView::Calls);
        };
        let side = rail(
            "voice-console-rail",
            move || source.read(|p| p.workspace.clone()),
            || "Voice operations".into(),
            move || source.read(|p| p.account.clone()),
        )
        .child(view_links(&VOICE_TABS, view, move |v| view.set(v)))
        .child(windowed(
            32.0,
            182.0,
            agents,
            |a| a.id.clone(),
            move |a| {
                selected(
                    button_label(
                        "voice-console-agent",
                        move || a.with(|a| a.name.clone()),
                        move || {
                            selected_agent.set(Some(a.with_untracked(|a| a.id.clone())));
                            scenario.set(None);
                            view.set(ConsoleView::Configure);
                        },
                    ),
                    move || agent.with(|v| a.with(|a| v.id == a.id)),
                )
            },
        ))
        .child(quiet(c, move || {
            source.read(|p| format!("{} / {} minutes used", p.minutes.0, p.minutes.1))
        }))
        .child(
            action("voice-console-test", "Test call", move || {
                test_open.set(!test_open.get_untracked())
            })
            .aria_expanded(move || Some(test_open.get())),
        );
        let body = pane("voice-agent-console")
            .on_window_key(move |e| {
                if e.is(NamedKey::Escape)
                    && view.get_untracked() == ConsoleView::Calls
                    && active_call.with_untracked(Option::is_some)
                {
                    active_call.set(None);
                    return true;
                }
                if (e.modifiers.command || e.modifiers.control)
                    && matches!(e.key,gui::Key::Character(ref s) if s.eq_ignore_ascii_case("t"))
                {
                    test_open.set(!test_open.get_untracked());
                    return true;
                }
                false
            })
            .child(
                heading(1, move || match view.get() {
                    ConsoleView::Configure => agent.with(|p| {
                        if p.id.is_empty() {
                            "Configure agent".into()
                        } else {
                            p.name.clone()
                        }
                    }),
                    ConsoleView::Calls => reviewing.with(|c| {
                        c.as_ref()
                            .map_or_else(|| "Calls".into(), |c| format!("Call with {}", c.entry.caller))
                    }),
                })
                .focusable()
                .track_focus(focus),
            )
            .child(status(move || announce.get()))
            .child(show(
                move || error.with(Option::is_some),
                move || alert(move || error.get().unwrap_or_default()),
            ))
            .child(dynamic_view(
                move || view.get(),
                move |current| match current {
                    ConsoleView::Configure => col(8.0)
                        .child(show(
                            move || agent.with(|a| a.id.is_empty()),
                            move || status(|| "No agents in this workspace".into()),
                        ))
                        .child(show(
                            move || agent.with(|a| !a.id.is_empty()),
                            move || {
                                col(8.0)
                                    .child(show(dirty, move || {
                                        row(6.0)
                                            .child(quiet(c, move || changes(&draft.get(), live.get().as_ref())))
                                            .child(action("voice-console-discard", "Discard", move || {
                                                let next = live
                                                    .get_untracked()
                                                    .unwrap_or_else(|| agent.with_untracked(|a| a.draft.clone()));
                                                set(next);
                                                announce.set("Changes discarded".into());
                                            }))
                                            .child(action("voice-console-publish", "Publish", publish_now))
                                    }))
                                    .child(crate::observability::parts::segmented(
                                        c,
                                        "voice-console-config-tabs",
                                        "Configuration",
                                        vec![("Agent", ConsoleTab::Agent), ("Voice", ConsoleTab::Voice)],
                                        move || tab.get(),
                                        move |t| tab.set(t),
                                    ))
                                    .child(dynamic_view(
                                        move || tab.get(),
                                        move |tab| match tab {
                                            ConsoleTab::Agent => {
                                                let models = source.now(|p| {
                                                    p.models.iter().filter_map(|p| p.option.clone()).collect()
                                                });
                                                let providers = source.now(|p| p.providers.clone());
                                                col(8.0)
                                                    .child(
                                                        model_picker(ModelPickerProps::new(models, providers))
                                                            .value(move || draft.with(|d| d.model_id.clone()))
                                                            .on_change(move |id: String| {
                                                                let mut next = draft.get_untracked();
                                                                next.model_id = id;
                                                                set(next);
                                                            }),
                                                    )
                                                    .child(quiet(c, move || {
                                                        source.read(|p| {
                                                            if p.variables.is_empty() {
                                                                String::new()
                                                            } else {
                                                                format!("Variables: {}", p.variables.join(", "))
                                                            }
                                                        })
                                                    }))
                                                    .child(voice_agent_config(
                                                        VoiceAgentConfigProps::default()
                                                            .value(move || draft.with(|d| d.settings.clone()))
                                                            .tools(move || agent.with(|a| a.tools.clone()))
                                                            .on_value_change(move |v| {
                                                                let mut next = draft.get_untracked();
                                                                next.settings = v;
                                                                set(next);
                                                            }),
                                                    ))
                                                    .child(heading(2, || "Response delay".into()))
                                                    .child(
                                                        shadcn::slider(shadcn::Orientation::Horizontal)
                                                            .min(0.0)
                                                            .max(3000.0)
                                                            .step(50.0)
                                                            .model(gui::Model::local(vec![
                                                                crate::observability::parts::fd64(
                                                                    draft.with_untracked(|d| d.response_delay_ms),
                                                                ),
                                                            ]))
                                                            .on_change(move |v: Vec<f64>| {
                                                                if let Some(ms) = v.first() {
                                                                    let mut next = draft.get_untracked();
                                                                    next.response_delay_ms =
                                                                        crate::observability::parts::round_count(*ms);
                                                                    set(next);
                                                                }
                                                            }),
                                                    )
                                                    .child(quiet(c, move || {
                                                        draft.with(|d| {
                                                            format!(
                                                                "{} milliseconds before replying",
                                                                d.response_delay_ms
                                                            )
                                                        })
                                                    }))
                                                    .into_element()
                                            }
                                            ConsoleTab::Voice => col(8.0)
                                                .child(voice_library(move || {
                                                    VoiceLibraryProps::default()
                                                        .voices(source.read(|p| p.voices.clone()))
                                                        .value(gui::Bind::from(voice_pick).on_change(
                                                            move |id: Option<String>| {
                                                                let mut next = draft.get_untracked();
                                                                next.settings.voice = id;
                                                                set(next);
                                                                announce.set("Draft voice updated".into());
                                                            },
                                                        ))
                                                }))
                                                .child(speech_settings(move || {
                                                    SpeechSettingsProps::default().value(
                                                        gui::Bind::default_value(draft.with(|d| d.speech.clone()))
                                                            .on_change(move |v: crate::audio::SpeechValues| {
                                                                let mut next = draft.get_untracked();
                                                                next.speech = v;
                                                                set(next);
                                                            }),
                                                    )
                                                }))
                                                .into_element(),
                                        },
                                    ))
                            },
                        ))
                        .into_element(),
                    ConsoleView::Calls => col(8.0)
                        .child(show(
                            move || reviewing.with(Option::is_none),
                            move || {
                                col(6.0)
                                    .child(quiet(c, move || {
                                        format!(
                                            "{} calls · {} test calls",
                                            all.with(Vec::len),
                                            all.with(|r| r.iter().filter(|r| r.test).count())
                                        )
                                    }))
                                    .child(
                                        row(6.0)
                                            .child(
                                                shadcn::input()
                                                    .model(search)
                                                    .placeholder("Search callers or agents")
                                                    .named("voice-console-search"),
                                            )
                                            .child(button_label(
                                                "voice-console-filter",
                                                move || outcomes.get().unwrap_or_else(|| "All outcomes".into()),
                                                move || {
                                                    outcomes.set(if outcomes.with_untracked(Option::is_some) {
                                                        None
                                                    } else {
                                                        Some("Test completed".into())
                                                    });
                                                },
                                            )),
                                    )
                                    .child(call_log_table(
                                        CallLogTableProps::default().calls(move || calls.get()).on_open(open),
                                    ))
                            },
                        ))
                        .child(show(
                            move || reviewing.with(Option::is_some),
                            move || {
                                col(8.0)
                                    .child(action("voice-console-call-back", "Back to calls", move || {
                                        active_call.set(None)
                                    }))
                                    .child(show(
                                        move || reviewing.with(|v| v.as_ref().is_some_and(|v| v.recording.is_some())),
                                        move || {
                                            audio_player(
                                                AudioPlayerProps::default()
                                                    .src(move || {
                                                        reviewing.with(|v| {
                                                            v.as_ref()
                                                                .and_then(|v| v.recording.clone())
                                                                .unwrap_or_default()
                                                        })
                                                    })
                                                    .duration(move || {
                                                        reviewing.with(|v| {
                                                            v.as_ref().map_or(0.0, |v| {
                                                                crate::observability::parts::fd64(v.entry.duration_s)
                                                            })
                                                        })
                                                    })
                                                    .current_time(move || playback.get())
                                                    .on_seek(move |sec| playback.set(sec))
                                                    .peaks(move || {
                                                        reviewing.with(|v| {
                                                            v.as_ref().map_or_else(Vec::new, |v| v.peaks.clone())
                                                        })
                                                    }),
                                            )
                                        },
                                    ))
                                    .child(transcript(
                                        TranscriptProps::default()
                                            .segments(move || {
                                                reviewing
                                                    .with(|r| r.as_ref().map_or_else(Vec::new, |r| r.turns.clone()))
                                            })
                                            .show_timestamps(true)
                                            .on_seek(move |ms| {
                                                playback.set(crate::observability::parts::fd64(ms) / 1000.0)
                                            }),
                                    ))
                                    .child(quiet(c, move || {
                                        reviewing.with(|r| {
                                            r.as_ref().map_or_else(String::new, |r| {
                                                format!(
                                                    "{} · {} s · {}",
                                                    r.entry.outcome,
                                                    r.entry.duration_s,
                                                    r.entry.latency_ms.map_or_else(
                                                        || "Latency unknown".into(),
                                                        |n| format!("{n} ms")
                                                    )
                                                )
                                            })
                                        })
                                    }))
                            },
                        ))
                        .into_element(),
                },
            ));
        let panel = {
            let finish = finish.clone();
            pane("voice-console-test-panel")
                .child(heading(2, || "Test the draft".into()))
                .child(voice_orb(VoiceOrbProps::default().state(move || {
                    if muted.get() {
                        VoiceOrbState::Muted
                    } else if test.with(Option::is_some) {
                        VoiceOrbState::Listening
                    } else {
                        VoiceOrbState::Idle
                    }
                })))
                .child(show(
                    move || test.with(Option::is_none),
                    move || {
                        call_simulator(
                            CallSimulatorProps::default()
                                .personas(move || {
                                    scripts.with(|s| {
                                        s.iter()
                                            .map(|s| CallPersona {
                                                id: s.id.clone(),
                                                label: s.label.clone(),
                                            })
                                            .collect()
                                    })
                                })
                                .persona(gui::Bind::from(scenario))
                                .on_run(begin.clone()),
                        )
                    },
                ))
                .child(show(
                    move || test.with(Option::is_some),
                    move || {
                        let finish = finish.clone();
                        col(7.0)
                            .child(status(move || {
                                if muted.get() {
                                    "Microphone muted".into()
                                } else {
                                    "Test call live".into()
                                }
                            }))
                            .child(transcript(
                                TranscriptProps::default()
                                    .segments(move || {
                                        test.with(|s| s.as_ref().map_or_else(Vec::new, |s| s.lines.clone()))
                                    })
                                    .announce(true),
                            ))
                            .child(quiet(c, move || {
                                test.with(|t| {
                                    t.as_ref().map_or_else(String::new, |t| {
                                        let budget = source.read(|p| p.budget);
                                        format!(
                                            "{} ms response delay · {}",
                                            t.latency,
                                            if t.latency > budget {
                                                "Over budget"
                                            } else {
                                                "Within budget"
                                            }
                                        )
                                    })
                                })
                            }))
                            .child(
                                shadcn::input()
                                    .model(words)
                                    .named("voice-console-caller-input")
                                    .placeholder("Type as the caller"),
                            )
                            .child(
                                row(6.0)
                                    .child(action("voice-console-caller-send", "Send caller line", move || {
                                        let text = words.get_untracked();
                                        if text.trim().is_empty() {
                                            return;
                                        }
                                        test.update(|t| {
                                            if let Some(t) = t {
                                                let line = make_line(t, "Caller", text);
                                                t.lines.push(line);
                                            }
                                        });
                                        words.set(String::new());
                                    }))
                                    .child(button_label(
                                        "voice-console-mute",
                                        move || if muted.get() { "Unmute".into() } else { "Mute".into() },
                                        move || muted.set(!muted.get_untracked()),
                                    ))
                                    .child(action("voice-console-end-test", "End and save test", move || finish())),
                            )
                    },
                ))
        };
        shell(
            move || source.read(|p| p.layout),
            focus,
            side,
            body,
            Some(("Test call", test_open, panel)),
            &[
                ("Open or close test call", "Mod+T", "Test call"),
                ("Back to calls", "Escape", "Calls"),
            ],
        )
    })
    .into_element()
}

const VOICE_TABS: [(ConsoleView, &str, &str); 2] = [
    (ConsoleView::Configure, "voice-console-configure", "Configure"),
    (ConsoleView::Calls, "voice-console-calls", "Calls"),
];
fn changes(draft: &ConsoleDraft, live: Option<&ConsoleDraft>) -> String {
    let Some(live) = live else {
        return "This agent has never been published".into();
    };
    let mut fields = Vec::new();
    if live.model_id != draft.model_id {
        fields.push("model");
    }
    if live.settings != draft.settings {
        fields.push("agent settings");
    }
    if live.response_delay_ms != draft.response_delay_ms {
        fields.push("response delay");
    }
    if live.speech != draft.speech {
        fields.push("speech");
    }
    format!("Unpublished: {}", fields.join(", "))
}
fn make_line(call: &TestCall, speaker: &str, text: String) -> TranscriptSegment {
    TranscriptSegment {
        id: format!("{}-{}", call.id, call.lines.len()),
        role: if speaker == "Agent" {
            TranscriptRole::Assistant
        } else {
            TranscriptRole::User
        },
        speaker: Some(speaker.into()),
        text,
        at: duration_ms(gui::clock::current_time().saturating_sub(call.started)),
        ..Default::default()
    }
}
fn advance_call(test: Signal<Option<TestCall>>, timer: Timer) {
    let Some(call) = test.get_untracked() else {
        return;
    };
    let Some(next) = call.todo.front() else {
        return;
    };
    let delay = if next.speaker == "Agent" { call.latency } else { 220 };
    let next_timer = timer.clone();
    timer.start(std::time::Duration::from_millis(delay), move || {
        test.update(|state| {
            if let Some(call) = state
                && let Some(turn) = call.todo.pop_front()
            {
                let line = make_line(call, &turn.speaker, turn.text);
                call.lines.push(line);
            }
        });
        advance_call(test, next_timer.clone());
    });
}
