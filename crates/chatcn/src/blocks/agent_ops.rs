//! Multi-run operations console with shared approval dispatch.
use super::chatbot::{
    BlockChatActions, BlockSlot, ChatSlots, ChatbotHeader, ChatbotProps, chat_surface, column, control, row,
};
use crate::agents::{ToolRenderers, trace, trace_item};
use crate::contract::ApprovalScope;
use crate::runs::{
    AgentNotice, AgentNoticeKind, AgentNotificationsProps, AgentNotifier, ApprovalInboxProps,
    ApprovalScope as InboxScope, BackgroundRunData, BackgroundRunProps, BackgroundRunStatus, PendingApproval,
    RunInboxProps, agent_notification, approval_inbox, background_run, run_inbox,
};
use crate::workspace::{resizable_group, resizable_handle, resizable_panel};
use crate::{ChatcnMessage, StreamStatus, ToolDisplayState};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, NamedKey, Signal};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::collections::{BTreeMap, BTreeSet};

/// A run row and its live message history.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentOpsRun {
    /// Metadata and progress used in the run inbox.
    pub run: BackgroundRunData,
    /// Agent messages including pending approvals.
    pub messages: Vec<ChatcnMessage>,
}
/// One activity event, in feed order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentOpsNotification {
    /// Stable notification id.
    pub id: String,
    /// What happened.
    pub kind: AgentNoticeKind,
    /// Short title.
    pub title: String,
    /// Optional detail.
    pub description: Option<String>,
    /// Associated run.
    pub run_id: Option<String>,
    /// Unix time in seconds, if supplied.
    pub created_at: Option<i64>,
}

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct AgentOpsProps {
    /// Runs.
    pub runs: Value<Vec<AgentOpsRun>>,
    /// Selected run id.
    pub selected_run_id: Bind<Option<String>>,
    /// On open run.
    pub on_open_run: Option<Callback<String>>,
    /// On mark all read.
    pub on_mark_all_read: Option<Callback<()>>,
    /// On approve.
    pub on_approve: Option<Callback<(String, ApprovalScope, String)>>,
    /// On deny.
    pub on_deny: Option<Callback<(String, Option<String>, String)>>,
    /// On cancel run.
    pub on_cancel_run: Option<Callback<String>>,
    /// On retry run.
    pub on_retry_run: Option<Callback<String>>,
    /// Notifications.
    pub notifications: Value<Vec<AgentOpsNotification>>,
    /// Toasts.
    pub toasts: Value<bool>,
    /// Title.
    pub title: Value<String>,
    /// Header actions.
    pub header_actions: Option<BlockSlot>,
    /// Tool renderers.
    pub tool_renderers: Option<ToolRenderers>,
    /// Loading.
    pub loading: Value<bool>,
    /// Full height.
    pub full_height: Value<bool>,
}
impl Default for AgentOpsProps {
    fn default() -> Self {
        Self {
            runs: Value::Fixed(Vec::new()),
            selected_run_id: Bind::default(),
            on_open_run: None,
            on_mark_all_read: None,
            on_approve: None,
            on_deny: None,
            on_cancel_run: None,
            on_retry_run: None,
            notifications: Value::Fixed(Vec::new()),
            toasts: Value::Fixed(true),
            title: Value::Fixed("Agents".to_owned()),
            header_actions: None,
            tool_renderers: None,
            loading: Value::Fixed(false),
            full_height: Value::Fixed(false),
        }
    }
}
impl AgentOpsProps {
    setters!(selected_run_id: Bind<Option<String>>, header_actions: Option<BlockSlot>, tool_renderers: Option<ToolRenderers>);
    /// Bind runs to a value or getter.
    #[must_use]
    pub fn runs<M>(mut self, value: impl IntoValue<Vec<AgentOpsRun>, M>) -> Self {
        self.runs = value.into_value();
        self
    }

    /// Register the open run handler.
    #[must_use]
    pub fn on_open_run(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_run = Some(Callback::from(f));
        self
    }

    /// Register the mark all read handler.
    #[must_use]
    pub fn on_mark_all_read(mut self, f: impl Fn() + 'static) -> Self {
        self.on_mark_all_read = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the approve handler.
    #[must_use]
    pub fn on_approve(mut self, f: impl Fn((String, ApprovalScope, String)) + 'static) -> Self {
        self.on_approve = Some(Callback::from(f));
        self
    }

    /// Register the deny handler.
    #[must_use]
    pub fn on_deny(mut self, f: impl Fn((String, Option<String>, String)) + 'static) -> Self {
        self.on_deny = Some(Callback::from(f));
        self
    }

    /// Register the cancel run handler.
    #[must_use]
    pub fn on_cancel_run(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_cancel_run = Some(Callback::from(f));
        self
    }

    /// Register the retry run handler.
    #[must_use]
    pub fn on_retry_run(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry_run = Some(Callback::from(f));
        self
    }

    /// Bind notifications to a value or getter.
    #[must_use]
    pub fn notifications<M>(mut self, value: impl IntoValue<Vec<AgentOpsNotification>, M>) -> Self {
        self.notifications = value.into_value();
        self
    }

    /// Bind toasts to a value or getter.
    #[must_use]
    pub fn toasts<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.toasts = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Bind loading to a value or getter.
    #[must_use]
    pub fn loading<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loading = value.into_value();
        self
    }

    /// Bind full height to a value or getter.
    #[must_use]
    pub fn full_height<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.full_height = value.into_value();
        self
    }
}
impl AgentOpsProps {
    /// Initial selected run id when locally owned.
    pub fn default_selected_run_id(mut self, value: Option<String>) -> Self {
        self.selected_run_id = self.selected_run_id.with_default(value);
        self
    }
    /// Observe selected run id changes.
    pub fn on_selected_run_id_change(mut self, action: impl Into<Callback<Option<String>>>) -> Self {
        self.selected_run_id = self.selected_run_id.on_change(action);
        self
    }
}

type DecisionKey = (String, String);
fn pending(runs: &[AgentOpsRun]) -> BTreeMap<DecisionKey, PendingApproval> {
    let mut pending = BTreeMap::new();
    for run in runs {
        for tool in run
            .messages
            .iter()
            .flat_map(ChatcnMessage::tools)
            .filter(|t| t.display_state() == ToolDisplayState::ApprovalRequested)
        {
            if let Some(a) = &tool.approval {
                let id = format!("{}:{}{}", run.run.id.len(), run.run.id, a.id);
                pending.insert(
                    (run.run.id.clone(), a.id.clone()),
                    PendingApproval::new(id, &run.run.id, &run.run.title, &tool.name, &tool.name)
                        .reason(a.reason.clone())
                        .input(tool.input.clone()),
                );
            }
        }
    }
    pending
}
fn notice(event: &AgentOpsNotification) -> AgentNotice {
    AgentNotice::new(event.kind, event.title.clone())
        .id(Some(event.id.clone()))
        .description(event.description.clone())
        .run(event.run_id.clone())
}
#[derive(Clone)]
enum Answer {
    Allow(ApprovalScope),
    Deny(Option<String>),
}

/// Mount the operations console. An approval can be answered from either pane.
pub fn agent_ops(p: AgentOpsProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let selection = use_model(p.selected_run_id.clone());
        let pushed = Signal::new(false);
        let width = Signal::new(0.0_f32);
        let compact = move || width.get() < 768.0;
        let wide = move || width.get() >= 1152.0;
        let data = p.runs.clone();
        let runs = Computed::new(move || {
            let mut seen = BTreeSet::new();
            read(&data)
                .into_iter()
                .filter(|r| seen.insert(r.run.id.clone()))
                .collect::<Vec<_>>()
        });
        let approvals = Computed::new(move || runs.with(|rows| pending(rows)));
        let done = Signal::new(BTreeSet::<DecisionKey>::new());
        let suppressed = Computed::new(move || done.get());
        let _prune = gui::watch(
            move || approvals.with(|v| v.keys().cloned().collect::<BTreeSet<_>>()),
            move |active, _| done.update(|keys| keys.retain(|key| active.contains(key))),
        );
        let original = p.clone();
        let answer = move |key: DecisionKey, decision: Answer| {
            if !approvals.with_untracked(|a| a.contains_key(&key))
                || done.with_untracked(|answers| answers.contains(&key))
            {
                return;
            }
            let enabled = match &decision {
                Answer::Allow(_) => original.on_approve.is_some(),
                Answer::Deny(_) => original.on_deny.is_some(),
            };
            if !enabled {
                return;
            }
            done.update(|d| {
                d.insert(key.clone());
            });
            let (run, id) = key;
            match decision {
                Answer::Allow(scope) => {
                    if let Some(f) = &original.on_approve {
                        f.call((id, scope, run));
                    }
                }
                Answer::Deny(note) => {
                    if let Some(f) = &original.on_deny {
                        f.call((id, note, run));
                    }
                }
            }
        };
        let chosen = Computed::new(move || {
            runs.with(|runs| {
                let selected = selection.get().flatten();
                selected
                    .and_then(|id| runs.iter().find(|r| r.run.id == id).cloned())
                    .or_else(|| {
                        if selection.is_controlled() {
                            None
                        } else {
                            runs.iter()
                                .find(|r| r.run.status == BackgroundRunStatus::NeedsInput)
                                .or_else(|| runs.first())
                                .cloned()
                        }
                    })
            })
        });
        let operational = p.clone();
        let open = move |id: String| {
            if runs.with_untracked(|rows| rows.iter().any(|r| r.run.id == id)) {
                let target = id.clone();
                selection.set(Some(id));
                pushed.set(true);
                if let Some(f) = &operational.on_open_run {
                    f.call(target);
                }
            }
        };
        let notifications = p.notifications.clone();
        let feed = Computed::new(move || {
            let mut seen = BTreeSet::new();
            let mut events = read(&notifications);
            events.reverse();
            events.retain(|n| seen.insert(n.id.clone()));
            events
        });
        let notifier = AgentNotifier::new(AgentNotificationsProps::default());
        let toast_policy = p.toasts.clone();
        let _toast = gui::watch(
            move || feed.get(),
            move |new, old| {
                if !read(&toast_policy) || wide() {
                    return;
                }
                let ids = old.iter().map(|n| n.id.as_str()).collect::<BTreeSet<_>>();
                for event in new.iter().rev().filter(|n| !ids.contains(n.id.as_str())) {
                    let _ = notifier.notify(notice(event));
                }
            },
        );
        let feed_panel = move || {
            message_scroller_provider(
                MessageScrollerProps::default().default_scroll_position(MessageScrollerDefaultScrollPosition::Start),
                move |scroller| {
                    message_scroller().height(240.0).child(scroller.viewport(
                        move || feed.get(),
                        |n: &AgentOpsNotification| (n.id.as_str(), false),
                        move |_, item| {
                            div().padding(4.0).child(gui::component::dynamic_view(
                                move || item.get(),
                                |event| agent_notification(notice(event)),
                            ))
                        },
                    ))
                },
            )
        };
        let approve_policy = p.on_approve.is_some();
        let deny_policy = p.on_deny.is_some();
        let batch_answer = answer.clone();
        let allow_answer = answer.clone();
        let shortcuts = move || {
            let allow = allow_answer.clone();
            let deny = batch_answer.clone();
            let send = move |ids: Vec<String>, answer: Answer| {
                let by_id = approvals.with_untracked(|map| {
                    map.iter()
                        .filter(|(_, a)| ids.contains(&a.id))
                        .map(|(key, _)| key.clone())
                        .collect::<Vec<_>>()
                });
                for key in by_id {
                    match &answer {
                        Answer::Allow(_) => allow(key, answer.clone()),
                        Answer::Deny(_) => deny(key, answer.clone()),
                    }
                }
            };
            let send_allow = send.clone();
            let mut inbox = approval_inbox(move || {
                let entries = approvals.with(|map| {
                    map.iter()
                        .filter(|(k, _)| !suppressed.with(|d| d.contains(*k)))
                        .map(|(_, v)| v.clone())
                        .collect::<Vec<_>>()
                });
                ApprovalInboxProps::new(entries).title("Needs you".to_owned())
            });
            if approve_policy {
                inbox = inbox.on_approve(move |ids, scope| {
                    send_allow(
                        ids,
                        Answer::Allow(match scope {
                            InboxScope::Once => ApprovalScope::Once,
                            InboxScope::Always => ApprovalScope::Always,
                        }),
                    )
                });
            }
            if deny_policy {
                inbox = inbox.on_deny(move |ids, reason| send(ids, Answer::Deny(reason)));
            }
            inbox.into_element()
        };
        let list_shortcuts = shortcuts.clone();
        let overview = p.clone();
        let list_open = open.clone();
        let overview_body = move || {
            let o = overview.clone();
            let action = list_open.clone();
            let pending = list_shortcuts.clone();
            let loading = o.loading.clone();
            let list = run_inbox(move || {
                RunInboxProps::new(runs.with(|r| r.iter().map(|r| r.run.clone()).collect()))
                    .selected_id(chosen.with(|v| v.as_ref().map(|r| r.run.id.clone())))
                    .loading(read(&loading))
            })
            .on_open(move |run| action(run.id));
            let list = if let Some(mark) = o.on_mark_all_read {
                list.on_mark_all_read(move || {
                    mark.call(());
                })
            } else {
                list
            };
            column(8.0)
                .named("agent-ops-overview")
                .height(pct(100.0))
                .padding(8.0)
                .child(show(move || !wide(), move || pending()))
                .child(div().flex_grow(1.0).min_height(0.0).child(list))
        };
        let detail_props = p.clone();
        let detail = move || {
            let p = detail_props.clone();
            let answer = answer.clone();
            let action = move |id: String| {
                let (approve, deny) = (answer.clone(), answer.clone());
                let deny_id = id.clone();
                let mut actions = BlockChatActions::default();
                if approve_policy {
                    actions.approve = Some(Callback::new(move |(approval, scope): (String, ApprovalScope)| {
                        approve((id.clone(), approval), Answer::Allow(scope))
                    }));
                }
                if deny_policy {
                    actions.deny = Some(Callback::new(move |(approval, note): (String, Option<String>)| {
                        deny((deny_id.clone(), approval), Answer::Deny(note))
                    }));
                }
                actions
            };
            column(8.0)
                .named("agent-ops-detail")
                .height(pct(100.0))
                .padding(8.0)
                .child(show(compact, move || {
                    control("agent-ops-back", "Back to runs", move || pushed.set(false))
                }))
                .child(gui::component::dynamic_view(
                    move || chosen.with(|r| r.as_ref().map(|r| r.run.id.clone())),
                    move |id| {
                        let Some(id) = id.clone() else {
                            return text("Choose a run to inspect.").into_element();
                        };
                        let cancel = p.on_cancel_run.clone();
                        let retry = p.on_retry_run.clone();
                        let meta = id.clone();
                        let run = background_run(move || {
                            let r = chosen.with(|r| r.as_ref().map(|r| r.run.clone())).unwrap_or_default();
                            let mut card = BackgroundRunProps::new(r);
                            if let Some(f) = cancel.clone() {
                                let id = meta.clone();
                                card = card.on_cancel(move || {
                                    f.call(id.clone());
                                });
                            }
                            if let Some(f) = retry.clone() {
                                let id = meta.clone();
                                card = card.on_retry(move || {
                                    f.call(id.clone());
                                });
                            }
                            card
                        });
                        let chat = chat_surface(
                            ChatbotProps::default()
                                .header(ChatbotHeader::Hidden)
                                .messages(move || chosen.with(|m| m.as_ref().map(|m| m.messages.clone())))
                                .status(move || {
                                    Some(chosen.with(|m| match m.as_ref().map(|m| m.run.status) {
                                        Some(BackgroundRunStatus::Running) => StreamStatus::Streaming,
                                        Some(BackgroundRunStatus::Failed) => StreamStatus::Error,
                                        _ => StreamStatus::Ready,
                                    }))
                                })
                                .error(move || chosen.with(|m| m.as_ref().and_then(|m| m.run.error.clone())))
                                .actions(action(id))
                                .tool_renderers(p.tool_renderers.clone()),
                            ChatSlots {
                                hide_composer: true,
                                ..Default::default()
                            },
                        );
                        column(6.0)
                            .height(pct(100.0))
                            .child(run)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .flex_grow(1.0)
                                    .min_height(0.0)
                                    .child(trace().child(trace_item(chat))),
                            )
                            .into_element()
                    },
                ))
        };
        let wide_inbox = shortcuts.clone();
        let aside = move || {
            column(8.0)
                .named("agent-ops-activity")
                .padding(8.0)
                .child(wide_inbox())
                .child(text("Activity").font_weight(600))
                .child(feed_panel())
        };
        let title = p.title.clone();
        let full = p.full_height.clone();
        let bell_panel = feed_panel;
        column(0.0)
            .named("agent-ops")
            .height(pct(100.0))
            .min_height(move || if read(&full) { 480.0 } else { 0.0 })
            .on_measured(move |gui::Placed { bounds: b, .. }| width.set(b.width))
            .overflow(Overflow::Hidden)
            .on_key_down(move |e| {
                if compact() && pushed.get_untracked() && e.is(NamedKey::Escape) {
                    pushed.set(false);
                    true
                } else {
                    false
                }
            })
            .child(
                row(8.0)
                    .min_height(48.0)
                    .padding_x(12.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(text_bound(move || read(&title)).font_weight(600).flex_grow(1.0))
                    .child(
                        text_bound(move || {
                            format!(
                                "{} need you",
                                approvals
                                    .with(|m| m.keys().filter(|k| !suppressed.with(|set| set.contains(*k))).count())
                            )
                        })
                        .text_size(12.0),
                    )
                    .children(p.header_actions.as_ref().map(|f| f()))
                    .child(show(
                        move || !wide(),
                        move || {
                            crate::primitives::popover::popover(
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .into_div()
                                    .named("agent-ops-bell")
                                    .child(text_bound(move || format!("Activity ({})", feed.with(Vec::len)))),
                                move |panel| panel.width(320.0).child(bell_panel()),
                            )
                        },
                    )),
            )
            .child(
                div().flex_grow(1.0).min_height(0.0).height(pct(100.0)).child(
                    resizable_group()
                        .panel(
                            resizable_panel(overview_body)
                                .default_size(28.0)
                                .min_size(20.0)
                                .collapsible(true)
                                .shown(move || !compact() || !pushed.get()),
                        )
                        .handle(resizable_handle())
                        .panel(
                            resizable_panel(detail)
                                .default_size(48.0)
                                .min_size(22.0)
                                .shown(move || !compact() || pushed.get()),
                        )
                        .handle(resizable_handle())
                        .panel(
                            resizable_panel(aside)
                                .default_size(24.0)
                                .min_size(18.0)
                                .collapsible(true)
                                .shown(wide),
                        ),
                ),
            )
            .child(notifier.viewport())
    })
    .into_element()
}
