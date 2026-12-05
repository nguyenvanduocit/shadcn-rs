//! Agent timeline layout: waiting on a person with actions inline, running, and a failed step with the fix.

use std::time::{Duration, SystemTime};

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::chat_layouts::{TimelineAction, TimelineEvent, TimelineKind, TimelineState, agent_timeline_layout};
use crate::composer::ScheduleZone;
use crate::gallery::{example, page_frame};
use crate::stream::StreamStatus;
use crate::theme::use_chatcn;

/// 3 Nov 2026, 21:00 UTC, plus `minutes`.
fn at(minutes: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(
            1_793_739_600_u64.saturating_add(minutes.saturating_mul(60)),
        ))
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

fn events(last: TimelineEvent) -> Vec<TimelineEvent> {
    vec![
        TimelineEvent::new(
            "e1",
            at(0),
            TimelineKind::Milestone,
            "Run started: migrate 1,240 tickets",
        ),
        TimelineEvent::new("e2", at(4), TimelineKind::Tool, "Exported tickets from Zendesk")
            .detail(Some("1,240 tickets, 3,918 attachments".to_owned())),
        TimelineEvent::new(
            "e3",
            at(9),
            TimelineKind::Update,
            "Mapped 14 custom fields to the new schema",
        ),
        last,
    ]
}

fn demo(list: Vec<TimelineEvent>, status: StreamStatus) -> gui::Div {
    let c = use_chatcn();
    stack(0.0)
        .height(420.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(12.0)
        .overflow(Overflow::Hidden)
        .child(
            agent_timeline_layout(list)
                .title("Helpdesk migration")
                .status(status)
                .started_at(Some(at(0)))
                .now(at(560))
                .time_zone(ScheduleZone::eu("Europe/Berlin", 60))
                .on_stop(|| {})
                .on_send(|_| {})
                .on_action(|_, _| {}),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Agent timeline layout",
            "A long running agent's thread as a timeline, with honest gaps between steps and a composer that steers \
             without stopping the run.",
            [
                example(
                    "Waiting on a person, with actions inline",
                    demo(
                        events(
                            TimelineEvent::new("e4", at(540), TimelineKind::Wait, "Approve deleting 212 spam tickets?")
                                .actions(vec![
                                    TimelineAction::new("approve", "Approve").primary(true),
                                    TimelineAction::new("skip", "Keep them"),
                                ]),
                        ),
                        StreamStatus::Ready,
                    ),
                ),
                example(
                    "Running",
                    demo(
                        events(TimelineEvent::new(
                            "e4",
                            at(550),
                            TimelineKind::Tool,
                            "Importing tickets 600 to 900",
                        )),
                        StreamStatus::Streaming,
                    ),
                ),
                example(
                    "A failed step with the fix",
                    demo(
                        events(
                            TimelineEvent::new("e4", at(552), TimelineKind::Error, "Import stopped at ticket 912")
                                .detail(Some("The attachment is over the 20 MB limit.".to_owned()))
                                .state(Some(TimelineState::Failed))
                                .actions(vec![TimelineAction::new("skip", "Skip the attachment").primary(true)]),
                        ),
                        StreamStatus::Ready,
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// The states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    s.wait(Duration::from_secs(2));
    s.frame("running")?;
    Ok(())
}
