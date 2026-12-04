//! Source document: chips in prose and a card that open the document with the passage marked.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use crate::gallery::research::document_viewer::study;
use crate::gallery::{click_named, example, page_frame};
use crate::research::{SourceDocumentProps, SourceDocumentVariant, source_document};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let chip = |page: u32, quote: &str| {
            source_document(
                SourceDocumentProps::new(study())
                    .page(Some(page))
                    .quote(Some(quote.to_owned())),
            )
        };
        let prose = text(
            "Your own data points the same way. Capping help articles at 75 characters raised yes answers to \
             \u{201c}Did this answer your question?\u{201d} by 9 percent",
        )
        .child(chip(4, "9 percent more often than readers in layout A"))
        .span(" and cut the ticket rate from 4.1 to 3.4 percent. The study recommends a 68ch column with a 1.6 line height")
        .child(chip(8, "68ch column"))
        .span(".")
        .text_size(14.0)
        .line_height(LineHeight::Px(26.0));
        let card = source_document(
            SourceDocumentProps::new(study())
                .variant(SourceDocumentVariant::Card)
                .page(Some(5))
                .quote(Some(
                    "Several lost their place when moving from the end of one line to the start of the next".to_owned(),
                )),
        );
        let demo = div()
            .max_width(576.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(20.0)
            .child(prose)
            .child(card);
        page_frame(
            "Source document",
            "A document source with its cited page. It opens the document with the passage marked and scrolled \
             into view.",
            [example("Document sources", demo)],
        )
    })
    .into_element()
}

/// The chips, then the dialog the first one opens.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("chips")?;
    click_named(s, "source-document")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("dialog")?;
    Ok(())
}
