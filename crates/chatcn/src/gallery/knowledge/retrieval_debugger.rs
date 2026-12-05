//! Retrieval debugger gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{
    RetrievalCandidate, RetrievalDebuggerProps, RetrievalStage, RetrievalTimings, RetrievalVariant,
    RetrievalVariantKind, retrieval_debugger,
};

fn trace() -> RetrievalDebuggerProps {
    let v = |id: &str, t: &str, k| RetrievalVariant::new(id, t, k);
    let c = |id: &str, src: &str, loc: &str, rank: usize, score: f64, rerank: f64, vars: &[&str]| {
        RetrievalCandidate::new(id, src, rank, score)
            .location(Some(loc.into()))
            .rerank_score(Some(rerank))
            .vector_score(Some(0.5 + rerank / 4.0))
            .keyword_score(Some(score * 400.0))
            .variants(vars.iter().map(|x| (*x).to_owned()).collect())
            .tokens(Some(rank.saturating_mul(4).saturating_add(60)))
            .text(format!("Passage {rank} about refunds on card payments from {src}."))
    };
    RetrievalDebuggerProps::default()
        .query("Can a customer still get a refund on a card payment from seven months ago?".into())
        .variants(vec![
            v(
                "o",
                "Can a customer still get a refund on a card payment from seven months ago?",
                RetrievalVariantKind::Original,
            ),
            v(
                "r",
                "refund window for card payments older than 180 days",
                RetrievalVariantKind::Rewrite,
            ),
            v(
                "h",
                "Card payments can be refunded for 180 days after capture.",
                RetrievalVariantKind::Hyde,
            ),
            v(
                "k",
                "refund window closed 180 days card refund",
                RetrievalVariantKind::Keywords,
            ),
        ])
        .candidates(vec![
            c(
                "c1",
                "refunds-and-disputes.md",
                "Full and partial refunds",
                1,
                0.033,
                0.41,
                &["o", "r"],
            ),
            c("c2", "refund-policy-2026.pdf", "p. 2", 2, 0.032, 0.22, &["o"]),
            c(
                "c3",
                "refunds-and-disputes.md",
                "Refund windows",
                3,
                0.032,
                0.62,
                &["r", "k"],
            ),
            c("c4", "chargeback-playbook.pdf", "p. 4", 4, 0.030, 0.08, &["h"]),
            c(
                "c5",
                "refunds-and-disputes.md",
                "Fees on refunds",
                5,
                0.029,
                0.31,
                &["o"],
            ),
            c(
                "c6",
                "refunds-and-disputes.md",
                "Refund windows",
                6,
                0.029,
                0.94,
                &["r", "h", "k"],
            )
            .used(true),
            c(
                "c7",
                "api-reference-v4.html",
                "Refunds › Create a refund",
                7,
                0.028,
                0.88,
                &["k"],
            )
            .used(true),
            c("c8", "refund-policy-2026.pdf", "p. 3", 8, 0.026, 0.56, &["h"]).used(true),
        ])
        .top_k(4)
        .timings(RetrievalTimings::new(Some(182), Some(41), Some(215)))
        .retriever(Some("Hybrid, k 8".into()))
        .reranker(Some("Cross-encoder".into()))
}

/// A full trace, a reranker that timed out, nothing retrieved, and a narrow panel with a chunk selected.
pub fn render() -> Element {
    page_frame(
        "Retrieval debugger",
        "Rewrite, retrieve, rerank: the refund window rule climbs from 6th to 1st.",
        [
            example("Rewrite, retrieve, rerank", retrieval_debugger(trace()).on_retry(|| {})),
            example(
                "Reranker timed out",
                retrieval_debugger(
                    trace()
                        .error(Some("The reranker timed out after 5 s.".into()))
                        .error_stage(Some(RetrievalStage::Reranking))
                        .timings(RetrievalTimings::new(Some(182), Some(41), None)),
                ),
            ),
            example(
                "Nothing retrieved",
                retrieval_debugger(trace().candidates(Vec::new()).timings(RetrievalTimings::default())),
            ),
            example(
                "Narrow panel",
                gui::div()
                    .max_width(420.0)
                    .child(retrieval_debugger(trace()).default_selected(Some("c6".into()))),
            ),
        ],
    )
    .into_element()
}

/// Choose a variant, then a chunk.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "retrieval-debugger-variant")?;
    s.frame("variant")?;
    click_named(s, "retrieval-debugger-rerank-row")?;
    s.frame("chunk")?;
    Ok(())
}
