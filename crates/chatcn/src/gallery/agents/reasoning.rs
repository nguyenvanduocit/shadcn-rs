//! Reasoning: streaming reasoning with its live timer and summary, the three variants, and hidden reasoning.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, text};

use crate::agents::{ReasoningProps, ReasoningState, ReasoningVariant, reasoning};
use crate::contract::ChatcnPart;
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as run};

const THOUGHT: &str = "**Comparing the two caching options**
Revalidating every 60 s keeps the dashboard fresh enough and cuts API calls by about 90 percent. Tag based revalidation is more precise but needs a webhook from the billing service, which does not exist yet.

**Choosing**
Start with time based revalidation and leave a note to switch once the webhook ships.";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(
            run()
                .user("Which caching should the dashboard use?")
                .assistant()
                .reasoning(THOUGHT)
                .build(),
        );
        let part = move || {
            stream.with_messages(|m| {
                m.iter()
                    .flat_map(|m| m.parts.iter())
                    .find(|p| matches!(p, ChatcnPart::Reasoning { .. }))
                    .cloned()
            })
        };
        let live = stack(560.0, 0.0).child(
            reasoning(move || {
                part().map_or_else(
                    || ReasoningProps::new("", ReasoningState::Streaming),
                    |p| ReasoningProps::from_part(&p),
                )
            })
            .default_open(true),
        );
        let done = |v| {
            ReasoningProps::new(THOUGHT, ReasoningState::Done)
                .duration(Some(Duration::from_secs(12)))
                .variant(v)
        };
        let variants = stack(560.0, 16.0)
            .child(reasoning(done(ReasoningVariant::Inline)).default_open(true))
            .child(reasoning(done(ReasoningVariant::Card)))
            .child(
                stack(560.0, 6.0)
                    .child(reasoning(done(ReasoningVariant::Minimal)))
                    .child(
                        text("Use time based revalidation for now: it keeps data fresh within a minute.")
                            .text_size(14.0),
                    ),
            );
        let redacted = stack(560.0, 12.0)
            .child(reasoning(
                ReasoningProps::new("", ReasoningState::Streaming)
                    .redacted(true)
                    .hide_summary(true),
            ))
            .child(
                reasoning(
                    ReasoningProps::new("", ReasoningState::Done)
                        .redacted(true)
                        .duration(Some(Duration::from_secs(8))),
                )
                .default_open(true),
            );
        page_frame(
            "Reasoning",
            "Model reasoning behind one quiet line: Thinking with a live timer, then Thought for 12 s.",
            [
                example("Streaming reasoning", live),
                example("Variants", variants),
                example("Hidden reasoning", redacted),
            ],
        )
    })
    .into_element()
}

/// The reasoning streams, then ends.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("thinking")?;
    s.wait(Duration::from_millis(1_500));
    s.frame("streaming")?;
    s.wait(Duration::from_secs(12));
    s.frame("thought")?;
    Ok(())
}
