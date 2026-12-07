//! Meeting summary gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::writing::{
    MeetingAction, MeetingDecision, MeetingQuestion, MeetingStatus, MeetingSummaryProps, meeting_summary,
};

const MIN: u64 = 60_000;

fn decisions() -> Vec<MeetingDecision> {
    vec![
        MeetingDecision::new(
            "d1",
            "Compress photos on the device before queueing, capped at 2,048 px on the long edge; keep the original \
             until the upload is confirmed.",
        )
        .at(Some(9 * MIN + 40_000)),
        MeetingDecision::new(
            "d2",
            "Merge offline checklist edits per field. When the same field differs, show both values and let the \
             inspector pick.",
        )
        .at(Some(17 * MIN + 30_000)),
        MeetingDecision::new(
            "d3",
            "Roll out to 10 % of regions on 16 Nov, and to the rest two weeks later if sync failures stay under 1 %.",
        )
        .at(Some(22 * MIN + 4_000)),
    ]
}

fn actions() -> Vec<MeetingAction> {
    vec![
        MeetingAction::new("a1", "Design the conflict screen for per field merges")
            .at(Some(27 * MIN + 51_000))
            .owner(Some("Ruth Adeyemi".into()))
            .due(Some("Fri 6 Nov".into())),
        MeetingAction::new("a2", "Add on device compression behind a remote flag")
            .at(Some(11 * MIN + 2_000))
            .owner(Some("Tomas Lindqvist".into()))
            .due(Some("Thu 12 Nov".into())),
        MeetingAction::new("a3", "Pick the first 10 % of regions and tell their site leads")
            .at(Some(23 * MIN + 40_000))
            .owner(Some("Ines Okafor".into()))
            .due(Some("Mon 9 Nov".into()))
            .done(true),
        MeetingAction::new("a4", "Send support the beta failure numbers")
            .at(Some(4 * MIN + 15_000))
            .owner(Some("Ines Okafor".into()))
            .due(Some("Mon 2 Nov".into()))
            .overdue(true),
    ]
}

fn questions() -> Vec<MeetingQuestion> {
    vec![
        MeetingQuestion::new(
            "q1",
            "Do we tell inspectors when a photo was compressed? Some audit sites need originals.",
        )
        .at(Some(31 * MIN + 9_000))
        .raised_by(Some("Support".into())),
        MeetingQuestion::new("q2", "Who owns the rollback call if failures cross 1 % on a weekend?")
            .at(Some(35 * MIN + 30_000)),
    ]
}

/// A rollout review, streaming, loading, a standup with nothing decided, an error and read only.
pub fn render() -> Element {
    let done: Signal<Vec<String>> = Signal::new(vec!["a3".to_owned()]);
    let full = move || {
        MeetingSummaryProps::new("Offline sync rollout review")
            .meta(Some(
                "Tue 3 Nov · 38 min · Ines Okafor, Tomas Lindqvist, Ruth Adeyemi".into(),
            ))
            .duration_ms(Some(38 * MIN + 12_000))
            .decisions(decisions())
            .questions(questions())
    };
    page_frame(
        "Meeting summary",
        "Decisions, action items and open questions, each linked to its moment.",
        [
            example(
                "A rollout review",
                meeting_summary(move || {
                    let done_now = done.get();
                    full()
                        .actions(
                            actions()
                                .into_iter()
                                .map(|a| {
                                    let on = done_now.contains(&a.id);
                                    a.done(on)
                                })
                                .collect(),
                        )
                        .on_seek(|_, _| {})
                        .on_action_done_change(move |id, on| {
                            done.update(|d| {
                                d.retain(|x| *x != id);
                                if on {
                                    d.push(id);
                                }
                            });
                        })
                }),
            ),
            example(
                "Streaming",
                meeting_summary(
                    full()
                        .questions(Vec::new())
                        .actions(actions().into_iter().take(2).collect())
                        .status(MeetingStatus::Streaming),
                ),
            ),
            example(
                "Loading",
                meeting_summary(MeetingSummaryProps::new("Weekly standup").status(MeetingStatus::Loading)),
            ),
            example(
                "Nothing decided",
                meeting_summary(MeetingSummaryProps::new("Weekly standup").meta(Some("Mon 9 Nov · 12 min".into()))),
            ),
            example(
                "Error, partial summary kept",
                meeting_summary(
                    full()
                        .questions(Vec::new())
                        .status(MeetingStatus::Error)
                        .error(Some(
                            "The transcript stopped at 22:10. Upload the rest of the recording, then retry.".into(),
                        ))
                        .on_retry(|| {}),
                ),
            ),
            example("Read only", meeting_summary(full().actions(actions()))),
        ],
    )
    .into_element()
}

/// Tick an action and play a moment.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "meeting-summary-check")?;
    s.frame("checked")?;
    click_named(s, "meeting-summary-jump")?;
    s.frame("played")?;
    Ok(())
}
