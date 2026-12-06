//! Span annotator gallery: an answer with two spans tagged, and one with nothing tagged yet.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::DataTone;
use crate::evals::{SpanAnnotation, SpanAnnotatorProps, SpanTag, span_annotator};
use crate::gallery::{click_named, example, page_frame};

const ANSWER: &str = "Our return window is 60 days from delivery, and refunds go back to the original card. \
Worn items can still be returned if the tags are attached.\nShipping labels are free for members, \
and most refunds arrive within a day.";

fn tags() -> Vec<SpanTag> {
    vec![
        SpanTag::new("halluc", "Made up", DataTone::Bad),
        SpanTag::new("unsupported", "Unsupported", DataTone::Warn),
        SpanTag::new("good", "Well grounded", DataTone::Good),
        SpanTag::new("tone", "Tone", DataTone::Neutral),
    ]
}

/// `phrase` in the answer tagged `tag`, by character offsets.
fn mark(id: &str, phrase: &str, tag: &str) -> SpanAnnotation {
    let start = ANSWER
        .find(phrase)
        .map_or(0, |b| ANSWER.get(..b).map_or(0, |s| s.chars().count()));
    SpanAnnotation::new(id, start, start.saturating_add(phrase.chars().count()), tag)
}

/// The annotators.
pub fn render() -> Element {
    page_frame(
        "Span annotator",
        "Select words in an output and tag them; each tag has its own underline.",
        [
            example(
                "Two spans already tagged",
                span_annotator(SpanAnnotatorProps::new(ANSWER, tags()).default_annotations(vec![
                    mark("m1", "60 days", "halluc"),
                    mark("m2", "most refunds arrive within a day", "unsupported"),
                ])),
            ),
            example(
                "Nothing tagged yet",
                span_annotator(SpanAnnotatorProps::new(ANSWER, tags())),
            ),
        ],
    )
    .into_element()
}

/// Select a word and tag it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "span-annotator-word")?;
    s.frame("selected")?;
    click_named(s, "span-annotator-tag")?;
    s.frame("tagged")?;
    Ok(())
}
