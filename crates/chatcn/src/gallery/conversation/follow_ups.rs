//! Follow-ups: related questions under an answer, streaming in, as chips, and their states.

use std::time::Duration;

use gui::clock;
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use super::stack;
use crate::conversation::{FollowUp, FollowUpsIcon, FollowUpsProps, FollowUpsVariant, follow_ups};
use crate::gallery::{example, page_frame};

const RELATED: [&str; 4] = [
    "How do I roll back the deploy if the migration fails?",
    "Which queries does the new index slow down?",
    "Can the backfill run in batches overnight?",
    "What should the alert threshold be after this change?",
];

fn related() -> Vec<FollowUp> {
    RELATED.iter().copied().map(FollowUp::from).collect()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let sent = Signal::new(String::new());
        // Streaming: a question is written word by word, then the next, on the clock.
        let written: Signal<Vec<FollowUp>> = Signal::new(Vec::new());
        let streaming = Signal::new(true);
        let words: Vec<(usize, usize)> = RELATED
            .iter()
            .enumerate()
            .take(3)
            .flat_map(|(q, text)| (1..=text.split(' ').count()).map(move |w| (q, w)))
            .collect();
        for (n, (q, w)) in words.iter().copied().enumerate() {
            let at = Duration::from_millis(u64::try_from(n).unwrap_or(0).saturating_mul(60).saturating_add(400));
            let _t = clock::after(at, move || {
                let text: String = RELATED
                    .get(q)
                    .map(|t| t.split(' ').take(w).collect::<Vec<_>>().join(" "))
                    .unwrap_or_default();
                written.update(|v| {
                    if let Some(last) = v.get_mut(q) {
                        last.text = text;
                    } else {
                        v.push(FollowUp::new(text));
                    }
                });
            });
        }
        let end = Duration::from_millis(
            u64::try_from(words.len())
                .unwrap_or(0)
                .saturating_mul(60)
                .saturating_add(400),
        );
        let _done = clock::after(end, move || streaming.set(false));
        page_frame(
            "Follow-ups",
            "Related questions after an answer. Choosing one sends it as the next turn.",
            [
                example(
                    "Related questions",
                    stack(8.0)
                        .width(560.0)
                        .child(follow_ups(
                            FollowUpsProps::new(related()).on_select(move |text, _| sent.set(format!("Sent: {text}"))),
                        ))
                        .child(gui::text_bound(move || sent.get()).named("follow-ups-sent")),
                ),
                example(
                    "Streaming in",
                    stack(0.0).width(560.0).child(follow_ups(
                        FollowUpsProps::new(move || written.get())
                            .streaming(move || streaming.get())
                            .expected(3),
                    )),
                ),
                example(
                    "Compact chips",
                    stack(0.0).width(420.0).child(follow_ups(
                        FollowUpsProps::new(related())
                            .variant(FollowUpsVariant::Chips)
                            .icon(FollowUpsIcon::Arrow)
                            .hide_label(true),
                    )),
                ),
                example(
                    "Disabled while a reply generates",
                    stack(0.0).width(560.0).child(follow_ups(
                        FollowUpsProps::new(related()).icon(FollowUpsIcon::Arrow).disabled(true),
                    )),
                ),
                example(
                    "Waiting for the first question",
                    stack(0.0)
                        .width(560.0)
                        .child(follow_ups(FollowUpsProps::new(Vec::new()).streaming(true).expected(3))),
                ),
            ],
        )
    })
    .into_element()
}

/// Streaming in, then choosing a question.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("streaming")?;
    s.wait(Duration::from_millis(3_000));
    s.frame("streamed")?;
    crate::gallery::click_named(s, "follow-up")?;
    s.frame("sent")?;
    Ok(())
}
