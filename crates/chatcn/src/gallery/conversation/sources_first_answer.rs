//! Sources first answer (Pro): the sources as cards before the answer, tied to its citations.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use super::stack;
use crate::conversation::{AnswerSource, SourcesFirstProps, SourcesStatus, cite_text, sources_first_answer};
use crate::gallery::{example, page_frame};

fn bake() -> Vec<AnswerSource> {
    vec![
        AnswerSource::new(
            "Bulk fermentation by temperature: a working table",
            "https://crumbandcrust.net/bulk",
        ),
        AnswerSource::new("Watch the rise, not the timer", "https://millstone-notes.org/rise"),
        AnswerSource::new(
            "How yeast activity changes between 20 and 30 °C",
            "https://kitchenchemistry.dev/yeast",
        ),
        AnswerSource::new(
            "Why whole wheat doughs ferment faster",
            "https://flourandwater.blog/whole-wheat",
        ),
        AnswerSource::new(
            "Stretch and fold schedules for warm kitchens",
            "https://bakersjournal.eu/folds",
        ),
        AnswerSource::new("The poke test, and when it lies", "https://levainlab.io/poke"),
        AnswerSource::new("Cold retarding after bulk", "https://crumbandcrust.net/retard"),
    ]
}

const ANSWER: &str = "At 24 °C, plan on about four to five hours of bulk fermentation for a dough with 20 percent \
levain [1]. Treat that as a window, not a timer: end bulk when the dough has risen 50 to 75 percent [2]. Each degree \
warmer shortens it noticeably [3], and a whole wheat share speeds it up further [4].";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let arriving = Signal::labeled("sources demo", Vec::new());
        let all = bake();
        for (i, src) in all.iter().take(2).enumerate() {
            let src = src.clone();
            let at = Duration::from_millis(300_u64.saturating_mul(u64::try_from(i).unwrap_or(0).saturating_add(1)));
            let _arrive = gui::clock::after(at, move || arriving.update(|v| v.push(src.clone())));
        }
        let states = stack(32.0)
            .width(820.0)
            .child(sources_first_answer(
                SourcesFirstProps::new(move || arriving.get())
                    .status(SourcesStatus::Searching)
                    .expected(Some(4)),
            ))
            .child(
                sources_first_answer(SourcesFirstProps::new(bake()).read(Some(19))).child(cite_text(ANSWER.to_owned())),
            )
            .child(
                sources_first_answer(
                    SourcesFirstProps::new(bake())
                        .status(SourcesStatus::Error)
                        .on_retry(|| {}),
                )
                .child(cite_text(
                    "At 24 °C, plan on about four to five hours of bulk fermentation.".to_owned(),
                )),
            )
            .child(sources_first_answer(SourcesFirstProps::default()).child(cite_text(
                "A levain at 20 percent of the flour weight is a common starting point.".to_owned(),
            )));
        page_frame(
            "Sources first answer",
            "Where an answer comes from, before it says anything: source cards above the text, tied to its citations.",
            [example("States", states)],
        )
    })
    .into_element()
}

/// Sources arriving, then every card opened.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("searching")?;
    s.wait(Duration::from_millis(700));
    s.frame("sources arrived")?;
    crate::gallery::click_named(s, "sources-first-more")?;
    s.frame("all sources")?;
    Ok(())
}
