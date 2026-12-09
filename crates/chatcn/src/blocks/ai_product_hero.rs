//! Landing hero with an approval-aware scripted agent run.
use super::chatbot::{
    BlockChatActions, BlockSlot, ChatSlots, ChatbotHeader, ChatbotProps, chat_surface, column, control, row,
};
use crate::agents::{RunState, RunStatusProps, run_status};
use crate::contract::{ApprovalScope, Decision};
use crate::{ChatcnStream, Script, StreamStatus, ToolDisplayState};
use crate::{read, use_chatcn};
use gui::component::each;
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, text, text_bound};
use gui::{Computed, Live, Role, Signal};

/// Tool calls that complete one step in the demonstration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeroRunStep {
    /// Stable rail identity.
    pub id: String,
    /// Visible step title.
    pub title: String,
    /// Tool ids that must finish for this step.
    pub calls: Vec<String>,
}
/// A metric shown before and after the run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeroRunMetric {
    /// Name of the metric.
    pub label: String,
    /// Value during investigation.
    pub before: String,
    /// Value once the work is complete.
    pub after: String,
}
/// The contents of the interactive demo window.
#[derive(Clone)]
pub struct AiProductHeroRun {
    /// Scripted transport events and any approval.
    pub script: Script,
    /// Steps in nominal order.
    pub steps: Vec<HeroRunStep>,
    /// Optional recovering metric.
    pub metric: Option<HeroRunMetric>,
    /// Context facts shown alongside the run.
    pub facts: Vec<(String, String)>,
    /// Host visibility gate for starting the demo.
    pub visible: Value<bool>,
}
impl Default for AiProductHeroRun {
    fn default() -> Self {
        Self {
            script: crate::script()
                .assistant()
                .reasoning("The error rate rose after the deployment.")
                .tool_call("inspect_deploy")
                .stream_input(serde_json::json!({"service":"checkout"}))
                .output(serde_json::json!({"version":"v2","error_rate":"3.8%"}))
                .tool_call("rollback")
                .stream_input(serde_json::json!({"version":"v1"}))
                .await_approval("rollback")
                .reason("Restore the last healthy deployment")
                .output(serde_json::json!({"version":"v1","error_rate":"0.2%"}))
                .text("Checkout recovered. The previous deployment is serving traffic again.")
                .build(),
            steps: vec![
                HeroRunStep {
                    id: "inspect".into(),
                    title: "Inspect deployment".into(),
                    calls: vec!["call-1".into()],
                },
                HeroRunStep {
                    id: "restore".into(),
                    title: "Restore healthy release".into(),
                    calls: vec!["call-2".into()],
                },
            ],
            metric: Some(HeroRunMetric {
                label: "Checkout error rate".into(),
                before: "3.8%".into(),
                after: "0.2%".into(),
            }),
            facts: vec![
                ("Service".into(), "Checkout".into()),
                ("Environment".into(), "Production".into()),
            ],
            visible: Value::Fixed(true),
        }
    }
}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct AiProductHeroProps {
    /// Title.
    pub title: Value<String>,
    /// Description.
    pub description: Value<String>,
    /// Primary action.
    pub primary_action: Option<BlockSlot>,
    /// Secondary action.
    pub secondary_action: Option<BlockSlot>,
    /// Note.
    pub note: Value<String>,
    /// Run.
    pub run: AiProductHeroRun,
    /// Demo.
    pub demo: Option<BlockSlot>,
}
impl Default for AiProductHeroProps {
    fn default() -> Self {
        Self {
            title: Value::Fixed("Run your agent with confidence.".to_owned()),
            description: Value::Fixed("Follow the work, review approvals, and see what changed.".to_owned()),
            primary_action: None,
            secondary_action: None,
            note: Value::Fixed("".to_owned()),
            run: AiProductHeroRun::default(),
            demo: None,
        }
    }
}
impl AiProductHeroProps {
    setters!(primary_action: Option<BlockSlot>, secondary_action: Option<BlockSlot>, run: AiProductHeroRun, demo: Option<BlockSlot>);
    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Bind description to a value or getter.
    #[must_use]
    pub fn description<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.description = value.into_value();
        self
    }

    /// Bind note to a value or getter.
    #[must_use]
    pub fn note<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.note = value.into_value();
        self
    }
}

fn terminal_ok(state: ToolDisplayState) -> bool {
    state == ToolDisplayState::OutputAvailable
}
fn hero_demo(run: AiProductHeroRun) -> Element {
    component(move || {
        let c = use_chatcn();
        let stream = ChatcnStream::new(run.script);
        let started = Signal::new(false);
        let visibility = run.visible;
        let initial = visibility.clone();
        let begin = move || {
            started.set(true);
            stream.start();
        };
        gui::on_mounted(move || {
            if read(&initial) {
                begin();
            }
        });
        let _visibility = gui::watch(
            move || read(&visibility),
            move |visible, _| {
                if *visible && !started.get_untracked() {
                    begin();
                }
            },
        );
        let steps = Rc::new(run.steps);
        let needed = steps.clone();
        let stats = Computed::new(move || {
            stream.with_messages(|messages| {
                let mut map = std::collections::BTreeMap::new();
                for tool in messages.iter().flat_map(crate::ChatcnMessage::tools) {
                    map.insert(tool.tool_call_id.clone(), tool.display_state());
                }
                map
            })
        });
        let waiting = move || stats.with(|states| states.values().any(|s| *s == ToolDisplayState::ApprovalRequested));
        let complete = move || {
            started.get()
                && stream.status() == StreamStatus::Ready
                && stats.with(|map| {
                    if needed.is_empty() {
                        !stream.messages().is_empty()
                    } else {
                        needed
                            .iter()
                            .flat_map(|s| &s.calls)
                            .all(|id| map.get(id).copied().is_some_and(terminal_ok))
                    }
                })
        };
        let finished = complete.clone();
        let progress = complete;
        let failed = move || {
            stream.status() == StreamStatus::Error
                || stats.with(|v| {
                    v.values().any(|s| {
                        matches!(
                            s,
                            ToolDisplayState::OutputDenied
                                | ToolDisplayState::OutputError
                                | ToolDisplayState::Cancelled
                        )
                    })
                })
        };
        let action = BlockChatActions::default()
            .approve(Some(Callback::new(move |(id, scope): (String, ApprovalScope)| {
                let _ = stream.resolve(&id, Decision::approve(scope));
            })))
            .deny(Some(Callback::new(move |(id, reason): (String, Option<String>)| {
                let _ = stream.resolve(&id, Decision::deny(reason));
            })));
        let thread = chat_surface(
            ChatbotProps::default()
                .header(ChatbotHeader::Hidden)
                .messages(move || Some(stream.messages()))
                .status(move || Some(stream.status()))
                .error(move || stream.error())
                .actions(action),
            ChatSlots {
                hide_composer: true,
                ..Default::default()
            },
        );
        column(0.0)
            .named("ai-product-hero-demo")
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.xl)
            .overflow(Overflow::Hidden)
            .background(move || Some(c.get().card))
            .child(
                row(8.0)
                    .padding(12.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(text("Live agent run").font_weight(600).flex_grow(1.0))
                    .child(run_status(move || {
                        let (state, word) = if waiting() {
                            (RunState::Waiting, "Needs approval")
                        } else if failed() {
                            (RunState::Failed, "Run needs attention")
                        } else if finished() {
                            (RunState::Done, "Resolved")
                        } else if started.get() {
                            (RunState::Running, "Investigating")
                        } else {
                            (RunState::Idle, "Ready")
                        };
                        RunStatusProps::default().status(state).label(Some(word.to_owned()))
                    }))
                    .child(control("ai-product-hero-replay", "Replay", begin)),
            )
            .child(
                row(12.0)
                    .align_items(Align::Stretch)
                    .flex_wrap(true)
                    .child(div().height(336.0).min_width(280.0).flex_grow(2.0).child(thread))
                    .child(
                        column(8.0)
                            .role(Role::Complementary)
                            .aria_label("Run progress")
                            .padding(12.0)
                            .min_width(170.0)
                            .flex_grow(1.0)
                            .child(text("Run progress").font_weight(600))
                            .child(each(
                                move || steps.as_ref().clone(),
                                |s| s.id.clone(),
                                move |entry| {
                                    text_bound(move || {
                                        entry.with_item(|step| {
                                            stats.with(|state| {
                                                let done = !step.calls.is_empty()
                                                    && step
                                                        .calls
                                                        .iter()
                                                        .all(|id| state.get(id).copied().is_some_and(terminal_ok));
                                                let active = step.calls.iter().any(|id| state.contains_key(id));
                                                let status = if done {
                                                    "Done"
                                                } else if active {
                                                    "In progress"
                                                } else {
                                                    "Pending"
                                                };
                                                format!("{} · {status}", step.title)
                                            })
                                        })
                                    })
                                    .text_size(13.0)
                                },
                            ))
                            .when_some(run.metric, |d, metric| {
                                d.child(
                                    column(4.0)
                                        .child(text(metric.label).text_size(12.0).text_color(move || c.get().fg_muted))
                                        .child(
                                            text_bound(move || {
                                                if progress() {
                                                    metric.after.clone()
                                                } else {
                                                    metric.before.clone()
                                                }
                                            })
                                            .named("ai-product-hero-metric")
                                            .aria_live(Live::Polite)
                                            .text_size(26.0)
                                            .font_weight(600),
                                        ),
                                )
                            })
                            .children(run.facts.into_iter().map(|(key, value)| {
                                text(format!("{key} · {value}"))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted)
                            })),
                    ),
            )
    })
    .into_element()
}
/// Show a product headline and a scripted demo or caller-provided replacement.
pub fn ai_product_hero(p: AiProductHeroProps) -> Element {
    component(move || {
        let c = use_chatcn();
        column(22.0)
            .named("ai-product-hero")
            .width(pct(100.0))
            .padding(18.0)
            .child(
                row(24.0)
                    .flex_wrap(true)
                    .align_items(Align::End)
                    .child(
                        text_bound(move || read(&p.title))
                            .named("ai-product-hero-title")
                            .role(Role::Heading)
                            .aria_level(1_usize)
                            .text_size(40.0)
                            .font_weight(650)
                            .min_width(240.0)
                            .flex_grow(2.0),
                    )
                    .child(
                        column(8.0)
                            .min_width(230.0)
                            .flex_grow(1.0)
                            .child(text_bound(move || read(&p.description)).text_color(move || c.get().fg_muted))
                            .child(
                                row(8.0)
                                    .flex_wrap(true)
                                    .children(p.primary_action.as_ref().map(|f| f()))
                                    .children(p.secondary_action.as_ref().map(|f| f())),
                            )
                            .child(
                                text_bound(move || read(&p.note))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted),
                            ),
                    ),
            )
            .child(p.demo.as_ref().map_or_else(|| hero_demo(p.run), |f| f()))
    })
    .into_element()
}
