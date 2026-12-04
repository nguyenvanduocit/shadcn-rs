//! Document viewer: citations in an answer drive a document panel; loading and error.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text};

use crate::gallery::{click_named, example, page_frame};
use crate::research::{
    DocumentHighlight, DocumentPage, DocumentSource, DocumentViewerProps, SourceDocumentProps, SourceDocumentViewer,
    document_viewer, source_document,
};

/// The readability study, eight pages of it known.
#[must_use]
pub fn study() -> DocumentSource {
    let pages = [
        "# Help center readability study\n\nWe tested three column widths on the help center between March and May.",
        "# Background\n\nSupport articles ran edge to edge on wide screens, and lines reached 140 characters.",
        "# Method\n\nThe study split 212,480 sessions across three layouts: A full width, B capped at 75 characters, \
         C capped at 65.\n\nIn total 212,480 sessions met the inclusion rules: desktop only, article loaded fully, at \
         least 10 seconds on the page.",
        "# Results\n\nReaders in layout B answered yes to \u{201c}Did this answer your question?\u{201d} 9 percent more \
         often than readers in layout A. Layout C was within one point of layout B.\n\nTicket rate fell from 4.1 \
         percent in layout A to 3.4 percent in layout B and 3.5 percent in layout C. Time on page was slightly \
         longer in the capped layouts.\n\nScroll depth was the clearest signal. In layout A, half of readers stopped \
         before the steps section.",
        "# Think-aloud sessions\n\nSeveral lost their place when moving from the end of one line to the start of the \
         next.\n\nNobody asked for wider text.",
        "# Mobile\n\nPhones already sit below 45 characters per line, so they were out of scope.",
        "# Costs\n\nThe change needs one CSS rule and no new components.",
        "# Recommendation\n\nCap help articles at a 68ch column with a 1.6 line height.",
    ];
    DocumentSource::new("Help center readability study")
        .filename(Some("help-center-readability-study-2026.pdf".to_owned()))
        .page_count(Some(14))
        .url(Some("https://example.com/study.pdf".to_owned()))
        .pages(
            pages
                .iter()
                .zip(1_u32..)
                .map(|(t, n)| DocumentPage::new(n, *t))
                .collect(),
        )
}

/// The citations of the side panel demo: page and quote.
pub const CITES: [(u32, &str); 4] = [
    (3, "212,480 sessions"),
    (4, "Ticket rate fell from 4.1 percent in layout A to 3.4 percent"),
    (5, "lost their place"),
    (8, "68ch column"),
];

/// The answer on the left, the viewer on the right; a citation moves the viewer.
fn side_panel() -> gui::Div {
    let cited = Signal::new(1_usize);
    let chips = CITES.iter().enumerate().map(move |(i, (page, quote))| {
        let (page, quote) = (*page, *quote);
        source_document(move || {
            SourceDocumentProps::new(study())
                .page(Some(page))
                .quote(Some(quote.to_owned()))
                .index(Some(i.saturating_add(1)))
                .hide_title(true)
                .viewer(SourceDocumentViewer::None)
                .active(cited.get() == i)
                .on_open(move || cited.set(i))
        })
    });
    let mut answer = text("The study compared three layouts and ");
    for (i, chip) in chips.enumerate() {
        answer = answer.child(chip).span(if i == 3 { "." } else { ", " });
    }
    div()
        .display(Display::Flex)
        .height(480.0)
        .border(1.0)
        .radius(16.0)
        .overflow(Overflow::Hidden)
        .child(
            div()
                .width(320.0)
                .padding(24.0)
                .flex_shrink(0.0)
                .child(answer.text_size(14.0).line_height(LineHeight::Px(26.0))),
        )
        .child(
            div()
                .flex_grow(1.0)
                .min_width(0.0)
                .border_left(1.0)
                .child(document_viewer(move || {
                    let (page, quote) = CITES.get(cited.get()).copied().unwrap_or((1, ""));
                    DocumentViewerProps::new(study()).highlight(Some(DocumentHighlight::new(page, quote)))
                })),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let states = div()
            .display(Display::Flex)
            .gap(16.0)
            .height(320.0)
            .child(
                div()
                    .flex_grow(1.0)
                    .border(1.0)
                    .radius(16.0)
                    .overflow(Overflow::Hidden)
                    .child(document_viewer(DocumentViewerProps::new(study()).loading(true))),
            )
            .child(
                div()
                    .flex_grow(1.0)
                    .border(1.0)
                    .radius(16.0)
                    .overflow(Overflow::Hidden)
                    .child(document_viewer(
                        DocumentViewerProps::new(DocumentSource::new("Quarterly support report"))
                            .error(Some("The file was moved or deleted.".to_owned()))
                            .on_retry(|| {}),
                    )),
            );
        page_frame(
            "Document viewer",
            "Page sheets with the cited passage marked, a rule in the margin and page navigation that follows the \
             scroll.",
            [
                example("Side panel", side_panel()),
                example("Loading and error", states),
            ],
        )
    })
    .into_element()
}

/// The panel shows page 4's passage, then follows a citation to page 8.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("page 4")?;
    click_named(s, "document-viewer-next")?;
    s.wait(Duration::from_millis(100));
    s.frame("page 5")?;
    Ok(())
}
