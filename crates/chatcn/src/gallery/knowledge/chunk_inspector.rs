//! Chunk inspector gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{Chunk, ChunkDocument, ChunkInspectorProps, ChunkNeighbor, ChunkTone, chunk_inspector};

const TEXT: &str = "# Returns, disputes and chargebacks\n\nThis page covers how agents handle money going back to a buyer: returns the shop starts, disputes the cardholder opens with their bank, and the chargebacks that follow when a dispute is lost.\n\n## Full and partial returns\n\nA shop can return any captured payment in full or in part from the dashboard or the returns endpoint. Partial returns can be issued more than once until the captured amount is used up. Each return carries a reason code.\n\nReturns go back to the original payment method. Card returns usually land in five to ten business days, depending on the issuing bank.\n\n## Return windows\n\nA payment captured more than 180 days ago cannot be returned through the endpoint; agents pay those out by bank transfer instead.";

/// Fixed-size chunks with a quarter overlap, as a splitter would cut `TEXT`.
fn chunks(size: usize, overlap: usize) -> Vec<Chunk> {
    let n = TEXT.chars().count();
    let mut out = Vec::new();
    let mut start = 0;
    let mut k = 0_usize;
    while start < n {
        let end = start.saturating_add(size).min(n);
        k = k.saturating_add(1);
        out.push(Chunk::new(format!("c{k}"), start, end));
        if end == n {
            break;
        }
        start = end.saturating_sub(overlap);
    }
    out
}

fn neighbors_of(id: &str) -> Vec<ChunkNeighbor> {
    vec![
        ChunkNeighbor::new(
            format!("{id}-n1"),
            840,
            "Partial returns can be issued more than once until the captured amount is used up.",
        )
        .chunk_id(Some("c4".into())),
        ChunkNeighbor::new(
            format!("{id}-n2"),
            800,
            "Returns window_closed when the payment was captured more than 180 days ago.",
        )
        .source(Some("api-reference-v4.html".into()))
        .location(Some("Returns › Create a return".into())),
        ChunkNeighbor::new(
            format!("{id}-n3"),
            790,
            "This page covers how agents handle money going back to a buyer.",
        )
        .chunk_id(Some("c1".into())),
    ]
}

/// A page in 160-character chunks with neighbors; then mono with a limit, a failed search and errors.
pub fn render() -> Element {
    let selected = Signal::new(Some("c3".to_owned()));
    page_frame(
        "Chunk inspector",
        "See a document as the retriever does: boundaries, overlap, token counts and nearest neighbors.",
        [
            example(
                "Selecting a chunk fetches its nearest vectors",
                chunk_inspector(move || {
                    ChunkInspectorProps::default()
                        .document(
                            ChunkDocument::new("Returns, disputes and chargebacks", TEXT)
                                .source(Some("support-handbook/returns-and-disputes.md".into())),
                        )
                        .chunks(chunks(160, 32))
                        .neighbors(selected.get().map(|id| neighbors_of(&id)).unwrap_or_default())
                        .height(360.0)
                })
                .selected_id(selected),
            ),
            example(
                "Mono, over the limit, failed neighbor search",
                chunk_inspector(
                    ChunkInspectorProps::default()
                        .document(ChunkDocument::new("Returns, disputes and chargebacks", TEXT))
                        .chunks(chunks(240, 60))
                        .tone(ChunkTone::Mono)
                        .token_limit(Some(50))
                        .neighbors_error(Some("The vector store timed out. Try again in a moment.".into()))
                        .on_retry_neighbors(|| {})
                        .height(240.0),
                )
                .default_selected_id(Some("c2".into())),
            ),
            example(
                "Document error",
                chunk_inspector(
                    ChunkInspectorProps::default()
                        .document(ChunkDocument::new("Returns", ""))
                        .error(Some(
                            "The extracted text is gone. Re-run extraction for this file.".into(),
                        ))
                        .on_retry(|| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Step through the ruler, then jump from a neighbor.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "chunk-inspector-next")?;
    s.frame("next")?;
    click_named(s, "chunk-inspector-neighbor")?;
    s.frame("jumped")?;
    Ok(())
}
