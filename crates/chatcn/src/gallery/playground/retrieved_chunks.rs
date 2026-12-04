//! Retrieved chunks: a retrieval with a cutoff, rank order, and the states.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::playground::{ChunkSort, RetrievedChunk, retrieved_chunks};

/// The demo query.
pub const QUERY: &str = "Can I restore a branch to a point in time from 9 days ago on the Launch plan?";

const PASSAGES: [(&str, &str, &str, f64, u64, bool); 7] = [
    (
        "docs/branching/point-in-time-restore.md",
        "Restore window",
        "Point in time restore rewinds a branch to any moment inside your plan's history window. The window is 7 days \
         on Launch, 14 days on Scale and 30 days on Business. A restore outside the window fails before any data \
         changes, so the branch is left as it was. Open the branch, choose Restore and pick a timestamp or a log \
         sequence number; the restore creates a backup branch first, so you can go back if the result is not what \
         you expected. Restores of large branches can take several minutes, during which the branch stays readable \
         but rejects writes.",
        0.89,
        214,
        true,
    ),
    (
        "docs/plans/launch.md",
        "Limits by plan",
        "Launch includes 300 compute hours, 10 GB of storage and 7 days of history for point in time restore.",
        0.84,
        96,
        true,
    ),
    (
        "docs/branching/restore-a-branch.md",
        "Restore from the console",
        "Open the branch, choose Restore, then pick a timestamp. The console only offers times inside the history \
         window of your plan.",
        0.79,
        118,
        true,
    ),
    (
        "docs/plans/scale.md",
        "Limits by plan",
        "Scale keeps 14 days of history and adds read replicas in every region.",
        0.74,
        72,
        false,
    ),
    (
        "changelog/2026-09.md",
        "History window",
        "The history window for Business plans went from 14 to 30 days.",
        0.70,
        54,
        false,
    ),
    (
        "docs/branching/schema-diff.md",
        "Compare branches",
        "Schema diff compares two branches and shows the tables, columns and indexes that differ.",
        0.61,
        240,
        false,
    ),
    (
        "docs/connect/pooling.md",
        "Connection pooling",
        "Pooled endpoints use PgBouncer in transaction mode.",
        0.55,
        240,
        false,
    ),
];

/// The demo chunks, in the retriever's order.
pub fn chunks() -> Vec<RetrievedChunk> {
    PASSAGES
        .iter()
        .enumerate()
        .map(|(k, (source, location, text, score, tokens, used))| {
            RetrievedChunk::new(format!("chunk-{}", k.saturating_add(1)), *source, *text, *score)
                .location(Some((*location).to_owned()))
                .tokens(Some(*tokens))
                .used(Some(*used))
        })
        .collect()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let states = stack(20.0)
            .child(labelled(
                "Retrieving",
                retrieved_chunks(Vec::new()).query(QUERY).loading(true),
            ))
            .child(labelled(
                "Search failed",
                retrieved_chunks(Vec::new())
                    .query(QUERY)
                    .error(Some(
                        "The vector index did not answer within 10 s. Check that the index is running, then retry."
                            .to_owned(),
                    ))
                    .on_retry(|| {}),
            ))
            .child(labelled(
                "No results",
                retrieved_chunks(Vec::new()).query(QUERY).threshold(Some(0.72)),
            ));
        page_frame(
            "Retrieved chunks",
            "The passages a retriever returned for a query, with their sources, similarity, matched terms and \
             whether the answer used them.",
            [
                example(
                    "Retrieval with a cutoff",
                    retrieved_chunks(chunks())
                        .query(QUERY)
                        .threshold(Some(0.72))
                        .on_chunk_select(|_| {}),
                ),
                example(
                    "Rank order",
                    retrieved_chunks(chunks())
                        .query(QUERY)
                        .threshold(Some(0.72))
                        .default_sort(ChunkSort::Rank),
                ),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Score order, then rank order, then a passage opened.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "retrieved-chunks-more")?;
    s.frame("more")?;
    Ok(())
}
