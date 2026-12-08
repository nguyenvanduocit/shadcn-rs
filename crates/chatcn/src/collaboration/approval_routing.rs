//! Sequential approval with local feedback while the app saves a decision.

use super::presence_stack::{CollabMember, action, column, editor, muted, names, panel, row, windowed};
use crate::{motion, read};
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, Role, Signal, TextField, text_bound};

/// Status of one approval step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApprovalStepStatus {
    /// Accepted.
    Approved,
    /// Denied.
    Declined,
    /// Ready for a decision.
    Waiting,
    /// Earlier steps remain.
    #[default]
    Pending,
    /// No decision is required.
    Skipped,
}
/// How a step with several approvers is decided.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApprovalMode {
    /// Any approver can decide.
    #[default]
    Any,
    /// All approvers must approve.
    All,
}
/// A step's reviewers and recorded decision.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApprovalStep {
    /// Stable step id.
    pub id: String,
    /// People or agents permitted to decide.
    pub approvers: Vec<CollabMember>,
    /// Approval threshold.
    pub mode: ApprovalMode,
    /// Optional role or group label.
    pub label: Option<String>,
    /// The route status.
    pub status: ApprovalStepStatus,
    /// Latest recorded decider.
    pub decided_by: Option<CollabMember>,
    /// Ids that already approved a step requiring every approver.
    pub approved_by: Vec<String>,
    /// Display timestamp.
    pub at: Option<String>,
    /// Decision note.
    pub note: Option<String>,
}
/// An approval request and its completion callback.
pub type ApprovalDecision = (String, Callback<Result<(), String>>);
/// A decline request, reason and completion callback.
pub type ApprovalDecline = (String, String, Callback<Result<(), String>>);
/// Translatable wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalRoutingLabels {
    /// Text for title.
    pub title: String,
    /// Text for asking.
    pub asking: String,
    /// Text for any.
    pub any: String,
    /// Text for all.
    pub all: String,
    /// Text for approved.
    pub approved: String,
    /// Text for declined.
    pub declined: String,
    /// Text for waiting.
    pub waiting: String,
    /// Text for pending.
    pub pending: String,
    /// Text for skipped.
    pub skipped: String,
    /// Text for approve.
    pub approve: String,
    /// Text for decline.
    pub decline: String,
    /// Text for remind.
    pub remind: String,
    /// Text for note.
    pub note: String,
    /// Text for cancel.
    pub cancel: String,
    /// Text for saved.
    pub saved: String,
    /// Closing message after a decline.
    pub route_declined: String,
    /// Text for error.
    pub error: String,
    /// Text for saving.
    pub saving: String,
}
impl Default for ApprovalRoutingLabels {
    fn default() -> Self {
        Self {
            title: "Approval route".into(),
            asking: "asks to".into(),
            any: "Any of".into(),
            all: "All of".into(),
            approved: "Approved".into(),
            declined: "Declined".into(),
            waiting: "Waiting".into(),
            pending: "Pending".into(),
            skipped: "Not needed".into(),
            approve: "Approve".into(),
            decline: "Decline".into(),
            remind: "Remind".into(),
            note: "Why are you declining?".into(),
            cancel: "Cancel".into(),
            saved: "All decisions recorded".into(),
            route_declined: "The request was declined".into(),
            error: "Could not save the decision".into(),
            saving: "Saving decision".into(),
        }
    }
}
/// Configures ApprovalRouting.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ApprovalRoutingProps {
    /// The requester setting.
    pub requester: CollabMember,
    /// The action setting.
    pub action: String,
    /// The detail setting.
    pub detail: String,
    /// The rule setting.
    pub rule: String,
    /// The steps setting.
    pub steps: Vec<ApprovalStep>,
    /// The current user id setting.
    pub current_user_id: String,
    /// The on approve setting.
    pub on_approve: Option<Callback<ApprovalDecision>>,
    /// The on decline setting.
    pub on_decline: Option<Callback<ApprovalDecline>>,
    /// The on remind setting.
    pub on_remind: Option<Callback<String>>,
    /// The locale setting.
    pub locale: String,
    /// Localized wording.
    pub labels: ApprovalRoutingLabels,
}
impl Default for ApprovalRoutingProps {
    fn default() -> Self {
        Self {
            requester: Default::default(),
            action: Default::default(),
            detail: Default::default(),
            rule: Default::default(),
            steps: Default::default(),
            current_user_id: Default::default(),
            on_approve: Default::default(),
            on_decline: Default::default(),
            on_remind: Default::default(),
            locale: "en".into(),
            labels: ApprovalRoutingLabels::default(),
        }
    }
}
impl ApprovalRoutingProps {
    setters!(requester: CollabMember, action: String, detail: String, rule: String, steps: Vec<ApprovalStep>, current_user_id: String, on_approve: Option<Callback<ApprovalDecision>>, on_decline: Option<Callback<ApprovalDecline>>, on_remind: Option<Callback<String>>, locale: String, labels: ApprovalRoutingLabels);
}

fn eligible(p: &ApprovalRoutingProps, step: &ApprovalStep) -> bool {
    step.status == ApprovalStepStatus::Waiting
        && step.approvers.iter().any(|a| a.id == p.current_user_id)
        && !step.approved_by.contains(&p.current_user_id)
        && step.decided_by.as_ref().is_none_or(|m| m.id != p.current_user_id)
}

fn apply(steps: &mut [ApprovalStep], id: &str, user: &str, note: Option<&str>) {
    let Some((at, step)) = steps.iter_mut().enumerate().find(|(_, s)| s.id == id) else {
        return;
    };
    if note.is_none() && !step.approved_by.iter().any(|id| id == user) {
        step.approved_by.push(user.to_owned());
    }
    let partial = note.is_none()
        && step.mode == ApprovalMode::All
        && step.approvers.iter().any(|a| !step.approved_by.contains(&a.id));
    step.decided_by = step.approvers.iter().find(|a| a.id == user).cloned();
    step.note = note.map(str::to_owned);
    if partial {
        return;
    }
    step.status = if note.is_some() {
        ApprovalStepStatus::Declined
    } else {
        ApprovalStepStatus::Approved
    };
    let mut following = steps.iter_mut().skip(at.saturating_add(1));
    if note.is_some() {
        for next in following.filter(|s| matches!(s.status, ApprovalStepStatus::Pending | ApprovalStepStatus::Waiting))
        {
            next.status = ApprovalStepStatus::Skipped;
        }
    } else if let Some(next) = following.find(|s| s.status != ApprovalStepStatus::Skipped)
        && next.status == ApprovalStepStatus::Pending
    {
        next.status = ApprovalStepStatus::Waiting;
    }
}

/// Render the approval rail and activate only a waiting step assigned to the viewer.
pub fn approval_routing<M>(props: impl IntoValue<ApprovalRoutingProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let optimistic = Signal::new(None::<Vec<ApprovalStep>>);
        let pending = Signal::new(None::<u64>);
        let serial = Signal::new(0_u64);
        let error = Signal::new(None::<String>);
        let editing = Signal::new(None::<String>);
        let _sync = gui::watch(
            move || data.with(|p| (p.steps.clone(), p.current_user_id.clone())),
            move |_, _| {
                optimistic.set(None);
                pending.set(None);
                error.set(None);
                editing.set(None);
            },
        );
        let steps = Computed::new(move || optimistic.get().unwrap_or_else(|| data.with(|p| p.steps.clone())));
        let request = Signal::new(Callback::new(move |(id, note): (String, Option<String>)| {
            let p = latest.now(Clone::clone);
            if pending.get_untracked().is_some()
                || note.as_ref().is_some_and(|note| note.trim().is_empty())
                || !steps.with_untracked(|steps| steps.iter().any(|s| s.id == id && eligible(&p, s)))
            {
                return;
            }
            let token = serial.get_untracked().wrapping_add(1);
            serial.set(token);
            pending.set(Some(token));
            error.set(None);
            let (target, reason) = (id.clone(), note.clone());
            let baseline = p.steps.clone();
            let user = p.current_user_id;
            let done = Callback::new(move |answer: Result<(), String>| {
                if !pending.is_alive() || pending.get_untracked() != Some(token) {
                    return;
                }
                pending.set(None);
                if !data.with_untracked(|p| p.steps == baseline && p.current_user_id == user) {
                    return;
                }
                match answer {
                    Ok(()) => {
                        let mut list = steps.get_untracked();
                        apply(&mut list, &target, &user, reason.as_deref());
                        optimistic.set(Some(list));
                        editing.set(None);
                    }
                    Err(message) => error.set(Some(message)),
                }
            });
            match (note, p.on_decline, p.on_approve) {
                (Some(note), Some(cb), _) => {
                    cb.call((id, note, done));
                }
                (None, _, Some(cb)) => {
                    cb.call((id, done));
                }
                _ => {
                    done.call(Ok(()));
                }
            }
        }));
        let submit = move |id, note| {
            request.get_untracked().call((id, note));
        };
        let c = crate::use_chatcn();
        panel()
            .named("approval-routing")
            .child(
                text_bound(move || data.with(|p| format!("{} {} {}", p.requester.name, p.labels.asking, p.action)))
                    .font_weight(600),
            )
            .child(muted(move || data.with(|p| p.detail.clone())))
            .child(muted(move || data.with(|p| p.rule.clone())))
            .child(
                column(0.0)
                    .role(Role::List)
                    .aria_label(move || Some(data.with(|p| p.labels.title.clone())))
                    .child(windowed(
                        steps,
                        |s| &s.id,
                        56.0,
                        400.0,
                        move |step| {
                            let id = move || step.with(|s| s.id.clone());
                            let mine = move || data.with(|p| step.with(|s| eligible(p, s)));
                            let note_open = move || editing.with(|value| value.as_deref() == Some(id().as_str()));
                            column(5.0)
                                .role(Role::ListItem)
                                .named("approval-routing-step")
                                .padding_left(10.0)
                                .padding_y(6.0)
                                .border_left(1.0)
                                .border_color(move || {
                                    if step.with(|s| s.status == ApprovalStepStatus::Approved) {
                                        c.get().fg
                                    } else {
                                        c.get().border
                                    }
                                })
                                .aria_current(move || {
                                    step.with(|s| {
                                        (s.status == ApprovalStepStatus::Waiting).then_some(gui::AriaCurrent::Step)
                                    })
                                })
                                .child(text_bound(move || {
                                    step.with(|s| {
                                        data.with(|p| {
                                            let people: Vec<_> = s.approvers.iter().map(|m| m.name.clone()).collect();
                                            let names = names(&people, &p.locale);
                                            let mode = if people.len() <= 1 {
                                                ""
                                            } else if s.mode == ApprovalMode::Any {
                                                &p.labels.any
                                            } else {
                                                &p.labels.all
                                            };
                                            format!("{} {mode} {names}", s.label.as_deref().unwrap_or_default())
                                                .trim()
                                                .to_owned()
                                        })
                                    })
                                }))
                                .child(muted(move || {
                                    step.with(|s| {
                                        data.with(|p| {
                                            let (shape, word) = match s.status {
                                                ApprovalStepStatus::Approved => ("✓", &p.labels.approved),
                                                ApprovalStepStatus::Declined => ("×", &p.labels.declined),
                                                ApprovalStepStatus::Waiting => ("◆", &p.labels.waiting),
                                                ApprovalStepStatus::Pending => ("○", &p.labels.pending),
                                                ApprovalStepStatus::Skipped => ("–", &p.labels.skipped),
                                            };
                                            let by = s
                                                .decided_by
                                                .as_ref()
                                                .map_or(String::new(), |m| format!(" · {}", m.name));
                                            let at = s.at.as_ref().map_or(String::new(), |s| format!(" · {s}"));
                                            let note = s.note.as_ref().map_or(String::new(), |s| format!(" · {s}"));
                                            format!("{shape} {word}{by}{at}{note}")
                                        })
                                    })
                                }))
                                .child(show(
                                    move || mine() && !note_open(),
                                    move || {
                                        row(6.0)
                                            .child(action(
                                                "approval-routing-approve",
                                                move || data.with(|p| p.labels.approve.clone()),
                                                move || pending.with(Option::is_some),
                                                move || submit(id(), None),
                                            ))
                                            .child(action(
                                                "approval-routing-decline",
                                                move || data.with(|p| p.labels.decline.clone()),
                                                move || pending.with(Option::is_some),
                                                move || editing.set(Some(id())),
                                            ))
                                    },
                                ))
                                .child(show(
                                    move || mine() && note_open(),
                                    move || {
                                        let field = TextField::new("");
                                        let decline = move || {
                                            if !field.edit.with_untracked(|e| e.preedit().is_some()) {
                                                submit(id(), Some(field.text()));
                                            }
                                        };
                                        column(6.0)
                                            .child(editor(
                                                field,
                                                "approval-routing-note",
                                                move || data.with(|p| p.labels.note.clone()),
                                                move || pending.with(Option::is_some),
                                                decline,
                                            ))
                                            .child(
                                                row(6.0)
                                                    .child(action(
                                                        "approval-routing-confirm-decline",
                                                        move || data.with(|p| p.labels.decline.clone()),
                                                        move || pending.with(Option::is_some),
                                                        decline,
                                                    ))
                                                    .child(action(
                                                        "approval-routing-cancel",
                                                        move || data.with(|p| p.labels.cancel.clone()),
                                                        move || pending.with(Option::is_some),
                                                        move || editing.set(None),
                                                    )),
                                            )
                                    },
                                ))
                                .child(show(
                                    move || {
                                        !mine()
                                            && step.with(|s| s.status == ApprovalStepStatus::Waiting)
                                            && data.with(|p| p.on_remind.is_some())
                                    },
                                    move || {
                                        action(
                                            "approval-routing-remind",
                                            move || data.with(|p| p.labels.remind.clone()),
                                            || false,
                                            move || {
                                                if let Some(cb) = latest.now(|p| p.on_remind.clone()) {
                                                    cb.call(id());
                                                }
                                            },
                                        )
                                    },
                                ))
                        },
                    )),
            )
            .child(show(
                move || error.with(Option::is_some),
                move || {
                    row(0.0)
                        .role(Role::Alert)
                        .named("approval-routing-error")
                        .child(muted(move || {
                            format!(
                                "{} · {}",
                                data.with(|p| p.labels.error.clone()),
                                error.get().unwrap_or_default()
                            )
                        }))
                },
            ))
            .child(
                row(0.0).role(Role::Status).child(
                    muted(move || {
                        steps.with(|s| {
                            let settled = s
                                .iter()
                                .filter(|s| {
                                    matches!(
                                        s.status,
                                        ApprovalStepStatus::Approved
                                            | ApprovalStepStatus::Declined
                                            | ApprovalStepStatus::Skipped
                                    )
                                })
                                .count();
                            if pending.with(Option::is_some) {
                                data.with(|p| p.labels.saving.clone())
                            } else if s.iter().any(|step| step.status == ApprovalStepStatus::Declined) {
                                data.with(|p| p.labels.route_declined.clone())
                            } else if !s.is_empty() && settled == s.len() {
                                data.with(|p| p.labels.saved.clone())
                            } else {
                                format!("{settled}/{}", s.len())
                            }
                        })
                    })
                    .animation(motion::fade_in(0.2)),
                ),
            )
    })
    .into_element()
}
