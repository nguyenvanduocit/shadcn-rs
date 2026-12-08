//! Collaboration scenarios for CHATCN-B25.

use std::time::{Duration, UNIX_EPOCH};

use chatcn::collaboration::{
    AgentInChannelProps, ApprovalRoutingProps, ApprovalStep, ApprovalStepStatus, ChannelItem, ChannelPost,
    CollabMember, CursorPosition, FollowMember, FollowModeProps, HandoffCandidate, HandoffTeammateProps, LiveCursor,
    LiveCursorsProps, PresenceMember, PresenceStackProps, SharedPrompt, SharedPromptUse, SharedPromptsProps,
    TeamActivityEvent, TeamActivityKind, TeamActivityProps, ThreadCommentsProps, ThreadReply, TypingPresenceProps,
    TypingPresenceTyper, agent_in_channel, approval_routing, follow_mode, handoff_teammate, live_cursors,
    presence_stack, shared_prompts, team_activity, thread_comments, typing_presence,
};
use gui::prelude::*;
use gui::{Callback, NamedKey, Signal, div, text};

use crate::support::{act, click, has, mount, press, shows, step, type_text};

/// Whether some text run of the last frame contains `text`: these elements join a name with its status in one run.
fn mentions(s: &gui::Scenario, text: &str) -> bool {
    crate::support::texts(s).iter().any(|t| t.contains(text))
}

fn member() -> CollabMember {
    CollabMember::new("ines", "Ines Okafor")
}

#[test]
fn presence_stack_opens_and_escape_dismisses_the_member_list() {
    let mut s = mount(|| {
        presence_stack(PresenceStackProps::default().members(vec![PresenceMember {
            member: member(),
            ..PresenceMember::default()
        }]))
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "presence-list"));
    assert!(mentions(&s, "Ines Okafor · Here"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "presence-list"));
}

#[test]
fn typing_presence_debounces_and_lingers_without_announcing_the_viewer() {
    let active = std::rc::Rc::new(std::cell::OnceCell::new());
    let slot = active.clone();
    let mut s = mount(move || {
        let live = Signal::new(true);
        slot.get_or_init(|| live);
        typing_presence(move || {
            TypingPresenceProps::default()
                .fallback("Send hint".to_owned())
                .typers(if live.get() {
                    vec![
                        TypingPresenceTyper {
                            member: member(),
                            activity: None,
                        },
                        TypingPresenceTyper {
                            member: CollabMember::new("me", "Viewer").you(true),
                            activity: None,
                        },
                    ]
                } else {
                    Vec::new()
                })
        })
    });
    step(&mut s, 299);
    assert!(shows(&s, "Send hint"));
    step(&mut s, 1);
    assert!(shows(&s, "Ines is typing"));
    assert!(!shows(&s, "Viewer"));
    if let Some(live) = active.get() {
        act(&mut s, || live.set(false));
    }
    step(&mut s, 1499);
    assert!(shows(&s, "Ines is typing"));
    step(&mut s, 1);
    assert!(shows(&s, "Send hint"));
}

#[test]
fn thread_comments_retries_a_rejected_reply_and_folds_after_resolving() {
    let mut s = mount(|| {
        let failed = Signal::new(false);
        thread_comments(
            ThreadCommentsProps::default()
                .current_user(Some(member()))
                .on_reply(Some(Callback::new(move |(_, done): ThreadReply| {
                    if failed.get_untracked() {
                        done.call(Ok(()));
                    } else {
                        failed.set(true);
                        done.call(Err("Offline".into()));
                    }
                }))),
        )
    });
    click(&mut s, "thread-comments-input");
    type_text(&mut s, "Confirm the refund.");
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "thread-comments-retry"));
    click(&mut s, "thread-comments-retry");
    assert!(!has(&s, "thread-comments-retry"));
    assert!(shows(&s, "Confirm the refund."));
    click(&mut s, "thread-comments-resolve");
    assert!(has(&s, "thread-comments-reopen"));
}

#[test]
fn approval_routing_advances_to_the_next_waiting_step() {
    let mut s = mount(|| {
        approval_routing(
            ApprovalRoutingProps::default()
                .current_user_id("ines".into())
                .steps(vec![
                    ApprovalStep {
                        id: "first".into(),
                        status: ApprovalStepStatus::Waiting,
                        approvers: vec![member()],
                        ..ApprovalStep::default()
                    },
                    ApprovalStep {
                        id: "finance".into(),
                        approvers: vec![CollabMember::new("noor", "Noor")],
                        ..ApprovalStep::default()
                    },
                ])
                .on_remind(Some(Callback::new(|_: String| {}))),
        )
    });
    click(&mut s, "approval-routing-approve");
    assert!(mentions(&s, "Approved · Ines Okafor"));
    assert!(has(&s, "approval-routing-remind"));
    assert!(!has(&s, "approval-routing-approve"));
}

#[test]
fn handoff_teammate_expires_the_undo_window() {
    let mut s = mount(|| {
        handoff_teammate(
            HandoffTeammateProps::default()
                .from(member())
                .teammates(vec![HandoffCandidate {
                    member: CollabMember::new("noor", "Noor"),
                    ..HandoffCandidate::default()
                }])
                .default_value(Some("noor".into()))
                .undo_seconds(1)
                .on_undo(Some(Callback::new(|()| {}))),
        )
    });
    click(&mut s, "handoff-teammate-send");
    assert!(has(&s, "handoff-teammate-undo"));
    step(&mut s, 1000);
    assert!(!has(&s, "handoff-teammate-undo"));
    assert!(shows(&s, "Handoff sent"));
}

#[test]
fn agent_in_channel_updates_a_post_under_the_same_id() {
    let mut s = mount(|| {
        let stream = chatcn::ChatcnStream::play(
            chatcn::script()
                .assistant()
                .wait(Duration::from_millis(350))
                .text("Matched both charges.")
                .build(),
        );
        agent_in_channel(move || {
            AgentInChannelProps::default().items(
                stream
                    .messages()
                    .into_iter()
                    .map(|m| {
                        ChannelItem::Post(ChannelPost {
                            body: m.text(),
                            id: m.id,
                            author: CollabMember::new("ledger", "Ledger").agent(true),
                            ..ChannelPost::default()
                        })
                    })
                    .collect(),
            )
        })
    });
    step(&mut s, 1000);
    assert!(shows(&s, "Matched both charges."));
}

#[test]
fn team_activity_boots_with_its_controlled_kind_filter() {
    let mut s = mount(|| {
        team_activity(
            TeamActivityProps::default()
                .default_filter(chatcn::collaboration::TeamActivityFilter::Approval)
                .now(Some(UNIX_EPOCH))
                .events(vec![
                    TeamActivityEvent {
                        id: "run".into(),
                        actor: member(),
                        kind: TeamActivityKind::Run,
                        object: "Charge sweep".into(),
                        ..TeamActivityEvent::default()
                    },
                    TeamActivityEvent {
                        id: "approval".into(),
                        actor: member(),
                        kind: TeamActivityKind::Approval,
                        object: "Refund decision".into(),
                        ..TeamActivityEvent::default()
                    },
                ]),
        )
    });
    assert!(mentions(&s, "Refund decision"));
    assert!(!mentions(&s, "Charge sweep"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(mentions(&s, "Charge sweep"));
}

#[test]
fn team_activity_default_day_heading_rolls_over_at_midnight() {
    let before_midnight = gui::clock::script_epoch() + Duration::from_secs(12 * 3_600 - 60);
    let mut s = mount(move || {
        team_activity(TeamActivityProps::default().events(vec![TeamActivityEvent {
            id: "late".into(),
            actor: member(),
            object: "Late run".into(),
            at: before_midnight,
            ..TeamActivityEvent::default()
        }]))
    });
    act(&mut s, || gui::clock::set_wall_time(before_midnight));
    assert!(shows(&s, "Today"));
    step(&mut s, 120_000);
    assert!(shows(&s, "Yesterday"));
    assert!(!shows(&s, "Today"));
}

#[test]
fn shared_prompts_inserts_each_occurrence_of_a_filled_variable() {
    let sent = std::rc::Rc::new(std::cell::OnceCell::new());
    let slot = sent.clone();
    let mut s = mount(move || {
        let result = Signal::new(None::<String>);
        slot.get_or_init(|| result);
        shared_prompts(
            SharedPromptsProps::default()
                .default_value(Some("reply".into()))
                .prompts(vec![SharedPrompt {
                    id: "reply".into(),
                    owner: member(),
                    title: "Reply".into(),
                    body: "Dear {{name}}, thanks {{name}}.".into(),
                    ..SharedPrompt::default()
                }])
                .on_use(Some(Callback::new(move |(_, text, _): SharedPromptUse| {
                    result.set(Some(text))
                }))),
        )
    });
    click(&mut s, "shared-prompts-variable");
    type_text(&mut s, "Noor");
    click(&mut s, "shared-prompts-use");
    assert_eq!(
        s.read(|| sent.get().and_then(Signal::get_untracked)),
        Some("Dear Noor, thanks Noor.".to_owned())
    );
}

#[test]
fn follow_mode_stops_on_escape_and_preserves_the_document() {
    let mut s = mount(|| {
        follow_mode(
            FollowModeProps::default()
                .default_following(Some("ines".into()))
                .members(vec![FollowMember {
                    member: member(),
                    location: Some("Refund policy".into()),
                    ..FollowMember::default()
                }]),
            div().named("policy").child(text("Refund policy")),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "follow-mode-stop"));
    assert!(has(&s, "policy"));
}

#[test]
fn live_cursors_pins_an_offscreen_cursor_and_folds_an_idle_label() {
    let s = mount(|| {
        live_cursors(
            LiveCursorsProps::default().cursors(vec![LiveCursor {
                member: member(),
                position: CursorPosition { x: 1.2, y: 0.5 },
                idle: true,
                ..LiveCursor::default()
            }]),
            div().height(120.0).child(text("Shared sheet")),
        )
    });
    assert!(has(&s, "live-cursors-pointer"));
    assert!(!has(&s, "live-cursors-label"));
    assert!(shows(&s, "Shared sheet"));
}

#[test]
fn approval_routing_ignores_a_completion_after_authoritative_steps_change() {
    use chatcn::collaboration::ApprovalDecision;
    let model = std::rc::Rc::new(std::cell::OnceCell::new());
    let finish = std::rc::Rc::new(std::cell::OnceCell::new());
    let model_slot = model.clone();
    let finish_slot = finish.clone();
    let mut s = mount(move || {
        let steps = Signal::new(vec![ApprovalStep {
            id: "ops".into(),
            approvers: vec![member()],
            status: ApprovalStepStatus::Waiting,
            ..ApprovalStep::default()
        }]);
        model_slot.get_or_init(|| steps);
        let owner_done = finish_slot;
        let approve = Callback::new(move |(_, done): ApprovalDecision| {
            owner_done.get_or_init(|| done);
        });
        approval_routing(move || {
            ApprovalRoutingProps::default()
                .steps(steps.get())
                .current_user_id("ines".into())
                .on_approve(Some(approve.clone()))
        })
    });
    click(&mut s, "approval-routing-approve");
    assert!(shows(&s, "Saving decision"));
    if let Some(steps) = model.get() {
        act(&mut s, || {
            steps.update(|items| {
                if let Some(step) = items.first_mut() {
                    step.status = ApprovalStepStatus::Declined;
                }
            })
        });
    }
    if let Some(done) = finish.get() {
        act(&mut s, || {
            done.call(Ok(()));
        });
    }
    assert!(shows(&s, "The request was declined"));
    assert!(!shows(&s, "Approved"));
}

#[test]
fn handoff_teammate_moves_the_checked_recipient_with_arrow_keys() {
    let mut s = mount(|| {
        handoff_teammate(
            HandoffTeammateProps::default()
                .teammates(vec![
                    HandoffCandidate {
                        member: member(),
                        ..HandoffCandidate::default()
                    },
                    HandoffCandidate {
                        member: CollabMember::new("noor", "Noor"),
                        ..HandoffCandidate::default()
                    },
                ])
                .default_value(Some("ines".into())),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    assert!(shows(&s, "Hand off Noor"));
}

#[test]
fn team_activity_holds_arrivals_under_the_pointer() {
    let events = std::rc::Rc::new(std::cell::OnceCell::new());
    let slot = events.clone();
    let mut s = mount(move || {
        let items = Signal::new(vec![TeamActivityEvent {
            id: "old".into(),
            object: "Reading an earlier run".into(),
            actor: member(),
            ..TeamActivityEvent::default()
        }]);
        slot.get_or_init(|| items);
        team_activity(move || TeamActivityProps::default().now(Some(UNIX_EPOCH)).events(items.get()))
    });
    let viewport = crate::support::bounds(&s, "virtual-list-viewport");
    assert!(viewport.is_some());
    if let Some(bounds) = viewport {
        s.hover(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    }
    if let Some(events) = events.get() {
        act(&mut s, || {
            events.update(|items| {
                items.insert(
                    0,
                    TeamActivityEvent {
                        id: "new".into(),
                        object: "A newly queued run".into(),
                        actor: member(),
                        ..TeamActivityEvent::default()
                    },
                )
            });
        });
    }
    assert!(has(&s, "team-activity-new"));
    assert!(!mentions(&s, "A newly queued run"));
    click(&mut s, "team-activity-new");
    assert!(mentions(&s, "A newly queued run"));
}

#[test]
fn shared_prompts_hides_edit_for_a_locked_prompt_until_the_viewer_is_its_owner() {
    let viewer = std::rc::Rc::new(std::cell::OnceCell::new());
    let slot = viewer.clone();
    let mut s = mount(move || {
        let user = Signal::new("noor".to_owned());
        slot.get_or_init(|| user);
        let edit = Callback::new(|_: SharedPrompt| {});
        shared_prompts(move || {
            SharedPromptsProps::default()
                .default_value(Some("reply".into()))
                .current_user_id(user.get())
                .prompts(vec![SharedPrompt {
                    id: "reply".into(),
                    owner: member(),
                    title: "Locked reply".into(),
                    locked: true,
                    ..SharedPrompt::default()
                }])
                .on_edit(Some(edit.clone()))
        })
    });
    assert!(!has(&s, "shared-prompts-edit"));
    if let Some(user) = viewer.get() {
        act(&mut s, || user.set("ines".into()));
    }
    assert!(has(&s, "shared-prompts-edit"));
}

#[test]
fn follow_mode_releases_a_measured_anchor_when_the_viewer_scrolls() {
    use chatcn::collaboration::{follow_anchor, follow_mode_sections};
    let mut s = mount(|| {
        follow_mode_sections(
            FollowModeProps::default()
                .height(140.0)
                .default_following(Some("ines".into()))
                .members(vec![FollowMember {
                    anchor: Some("end".into()),
                    member: member(),
                    ..FollowMember::default()
                }]),
            [
                follow_anchor("start", div().height(420.0).child(text("First section"))),
                follow_anchor("end", div().height(100.0).child(text("Last section"))),
            ],
        )
    });
    let viewport = crate::support::bounds(&s, "follow-mode-view");
    assert!(viewport.is_some());
    if let Some(bounds) = viewport {
        s.hover(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
        let _ = s.wheel(-45.0);
    }
    step(&mut s, 0);
    assert!(shows(&s, "You took over"));
    assert!(has(&s, "follow-mode-again"));
}
