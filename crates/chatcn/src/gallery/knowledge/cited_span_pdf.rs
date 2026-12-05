//! Cited span PDF gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::pdf_viewer::policy;
use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{CitedSentence, CitedSpanPdfLabels, CitedSpanPdfProps, PdfSpan, cited_span_pdf};

/// The passages the answer cites in the leave policy.
pub(crate) fn spans() -> Vec<PdfSpan> {
    vec![
        PdfSpan::quote("weeks", 2, "Primary carers take up to 20 weeks at full pay."),
        PdfSpan::quote("early", 2, "Leave can start up to four weeks before the expected date."),
        PdfSpan::quote("return", 3, "people may work four days a week at full pay"),
        PdfSpan::quote("local", 1, "local law applies and this policy fills the gap"),
    ]
}

fn cites(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// An answer about the leave policy, two paragraphs.
pub(crate) fn answer() -> Vec<Vec<CitedSentence>> {
    vec![
        vec![
            CitedSentence::new("Yes, at full pay."),
            CitedSentence::new("As the primary carer she can take up to 20 weeks, paid in full.")
                .cite(cites(&["weeks"])),
            CitedSentence::new("She may start up to four weeks before the due date.").cite(cites(&["early"])),
        ],
        vec![
            CitedSentence::new("For her first month back she can work four days a week without a pay cut.")
                .cite(cites(&["return"])),
            CitedSentence::new("If her country's law gives more, the law wins.").cite(cites(&["local", "weeks"])),
        ],
    ]
}

fn props() -> CitedSpanPdfProps {
    CitedSpanPdfProps::new(policy())
        .question("An employee is expecting her first child in March. Is her leave paid, and for how long?".into())
        .answer(answer())
        .spans(spans())
        .labels(CitedSpanPdfLabels::default().waiting("Reading the policy".into()))
}

/// The answer beside the policy, then its streaming states.
pub fn render() -> Element {
    page_frame(
        "Cited span PDF",
        "An answer beside the PDF it cites; each citation jumps to its passage.",
        [
            example("Leave policy", cited_span_pdf(props().height(520.0))),
            example(
                "Streaming",
                cited_span_pdf(
                    props()
                        .answer(answer().into_iter().take(1).collect())
                        .streaming(true)
                        .height(360.0),
                ),
            ),
            example(
                "Before the first token",
                cited_span_pdf(props().answer(Vec::new()).streaming(true).height(360.0)),
            ),
        ],
    )
    .into_element()
}

/// Press the first citation.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "cited-span-pdf-cite")?;
    s.frame("cited")?;
    Ok(())
}
