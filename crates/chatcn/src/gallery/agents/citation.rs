//! Citation: inline pills and superscript numbers in a paragraph, with their hover cards.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, text};

use crate::agents::{CitationProps, CitationSource, CitationVariant, Source, citation};
use crate::gallery::agents::samples::{self, stack};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

fn cite(n: usize, variant: CitationVariant) -> crate::agents::Citation {
    let src = samples::sources()
        .into_iter()
        .nth(n.saturating_sub(1))
        .unwrap_or_else(|| Source::new(""));
    let quote = match n {
        1 => Some("wraps the page and its children in a Suspense boundary".to_owned()),
        3 => Some("blocks rendering before the loading boundary".to_owned()),
        _ => None,
    };
    citation(
        CitationProps::new(
            n,
            CitationSource::new(src.url)
                .title(src.title)
                .snippet(src.snippet)
                .quote(quote),
        )
        .variant(variant)
        .on_open(|_| ()),
    )
}

/// The page.
pub fn render() -> Element {
    let c = use_chatcn();
    let body = stack(560.0, 20.0)
        .child(
            text("loading.tsx only wraps the page below its layout, so an await in the layout blocks the route before the fallback can show")
                .child(cite(1, CitationVariant::Inline))
                .child(cite(3, CitationVariant::Inline))
                .span(". Pass the promise down instead and read it with use(), which suspends only what needs the data")
                .child(cite(2, CitationVariant::Inline))
                .span(".")
                .text_size(15.0)
                .line_height(LineHeight::Px(24.0)),
        )
        .child(
            text("Superscript reads better in dense reports: the layout blocks the route")
                .child(cite(1, CitationVariant::Superscript))
                .child(cite(3, CitationVariant::Superscript))
                .span(" until the request resolves")
                .child(cite(2, CitationVariant::Superscript))
                .span(".")
                .text_size(14.0)
                .line_height(LineHeight::Px(24.0))
                .text_color(move || c.get().fg_muted),
        );
    page_frame(
        "Citation",
        "An inline numbered source with a card: the site, the title, and the supporting passage highlighted.",
        [example("Citations", body)],
    )
    .into_element()
}

/// The pointer rests on the first citation and its card opens.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("paragraphs")?;
    let (x, y) = crate::gallery::center_of(s, "citation")?;
    s.hover(x, y);
    s.wait(Duration::from_millis(400));
    s.frame("card")?;
    Ok(())
}
