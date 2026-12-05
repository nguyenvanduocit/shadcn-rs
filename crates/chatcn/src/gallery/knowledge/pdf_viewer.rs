//! PDF viewer gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{PdfBlock, PdfDocument, PdfHighlight, PdfPage, PdfSpan, PdfViewerProps, PdfZoom, pdf_viewer};

/// A short leave policy, as a parser would extract it.
pub(crate) fn policy() -> PdfDocument {
    PdfDocument::new(
        "Parental leave policy 2026",
        vec![
            PdfPage::new(
                1,
                vec![
                    PdfBlock::heading("1. Who this covers"),
                    PdfBlock::new(
                        "This policy covers every employee on a permanent or fixed term contract after their \
                         probation period, in every country where we employ people directly.",
                    ),
                    PdfBlock::new(
                        "Where local law gives more time or more pay, local law applies and this policy fills the gap.",
                    ),
                ],
            ),
            PdfPage::new(
                2,
                vec![
                    PdfBlock::heading("2. How much leave"),
                    PdfBlock::item("Primary carers take up to 20 weeks at full pay."),
                    PdfBlock::item("Secondary carers take up to 8 weeks at full pay."),
                    PdfBlock::item("Leave can start up to four weeks before the expected date."),
                    PdfBlock::new("Unused leave lapses 12 months after the birth or placement."),
                ],
            ),
            PdfPage::new(
                3,
                vec![
                    PdfBlock::heading("3. Coming back"),
                    PdfBlock::new(
                        "For the first month back, people may work four days a week at full pay. Managers agree \
                         the pattern in writing before the leave ends.",
                    ),
                ],
            ),
        ],
    )
    .filename(Some("parental-leave-2026.pdf".into()))
}

/// Find, zoom and follow the cited passages.
pub fn render() -> Element {
    page_frame(
        "PDF viewer",
        "Pages drawn from extracted text, with cited spans, highlights, find and zoom.",
        [
            example(
                "Policy",
                gui::div().height(520.0).child(
                    pdf_viewer(
                        PdfViewerProps::new(policy())
                            .spans(vec![PdfSpan::quote("s1", 2, "up to 20 weeks at full pay")])
                            .active_span(Some("s1".into())),
                    )
                    .default_highlights(vec![PdfHighlight::new("h1", 1, "local law applies")]),
                ),
            ),
            example(
                "A password protected file",
                gui::div().height(220.0).child(
                    pdf_viewer(
                        PdfViewerProps::new(PdfDocument::new("Board pack", Vec::new())).error(Some(
                            "This file needs a password. Ask its owner for an unlocked copy.".into(),
                        )),
                    )
                    .on_retry(|| {}),
                ),
            ),
            example(
                "Narrow, at 150%",
                gui::div().width(420.0).height(360.0).child(
                    pdf_viewer(PdfViewerProps::new(policy()))
                        .default_zoom(PdfZoom::Scale(1.5))
                        .default_page(3),
                ),
            ),
        ],
    )
    .into_element()
}

/// Go to the next page.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "pdf-viewer-page-next")?;
    s.frame("next page")?;
    Ok(())
}
