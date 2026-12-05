//! Embedding map gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{
    EmbeddingCluster, EmbeddingMapProps, EmbeddingNeighbor, EmbeddingPoint, EmbeddingQuery, embedding_map,
};

/// Six clusters of a support corpus, laid out on a seeded spiral so the page is deterministic.
pub(crate) fn corpus() -> EmbeddingMapProps {
    let clusters = [
        ("refunds", "Refunds", (-2.0, -0.6), "refund-policy.md"),
        ("disputes", "Disputes", (-0.6, -1.4), "chargeback-playbook.pdf"),
        ("payouts", "Payouts", (1.8, -0.9), "payouts-guide.md"),
        ("webhooks", "Webhooks", (2.1, 1.3), "webhooks-reference.html"),
        ("errors", "API errors", (0.3, 2.0), "api-errors.md"),
        ("onboarding", "Onboarding", (-1.9, 1.8), "onboarding-faq.md"),
    ];
    let mut points = Vec::new();
    for (ci, (id, _, (cx, cy), src)) in clusters.iter().enumerate() {
        for k in 0..36_u32 {
            let a = f64::from(k) * 2.399_963 + f64::from(u32::try_from(ci).unwrap_or(0));
            let r = 0.12 * f64::from(k).sqrt();
            points.push(
                EmbeddingPoint::new(format!("{id}-{k}"), cx + r * a.cos(), cy + r * a.sin())
                    .cluster(Some((*id).into()))
                    .source(Some((*src).into()))
                    .text(Some(format!("Passage {} from the {} notes.", k.saturating_add(1), id))),
            );
        }
    }
    EmbeddingMapProps::default()
        .points(points)
        .clusters(
            clusters
                .iter()
                .map(|(id, label, _, _)| EmbeddingCluster::new(*id, *label))
                .collect(),
        )
        .query(Some(EmbeddingQuery::new(
            "Can a customer still get a refund on a card payment from seven months ago?",
            -1.5,
            -0.9,
        )))
        .neighbors(vec![
            EmbeddingNeighbor::new("refunds-3", 0.83),
            EmbeddingNeighbor::new("refunds-8", 0.81),
            EmbeddingNeighbor::new("disputes-14", 0.8),
            EmbeddingNeighbor::new("disputes-21", 0.75),
            EmbeddingNeighbor::new("refunds-15", 0.75),
            EmbeddingNeighbor::new("refunds-30", 0.74),
        ])
        .method(Some("UMAP, 15 neighbors".into()))
}

/// The corpus with a query, no query with a hidden cluster, projecting, failed and empty.
pub fn render() -> Element {
    page_frame(
        "Embedding map",
        "Six clusters of a support corpus and the neighbours a query retrieved.",
        [
            example("Refund question", embedding_map(corpus())),
            example(
                "No query, one cluster hidden",
                embedding_map(corpus().query(None).height(240.0))
                    .default_hidden_clusters(vec!["payouts".into()])
                    .default_selected(Some("webhooks-4".into())),
            ),
            example(
                "Projecting",
                embedding_map(
                    EmbeddingMapProps::default()
                        .loading(true)
                        .progress(Some(0.42))
                        .height(160.0),
                ),
            ),
            example(
                "Failed",
                embedding_map(
                    EmbeddingMapProps::default()
                        .error(Some("The projection ran out of memory.".into()))
                        .height(160.0),
                )
                .on_retry(|| {}),
            ),
            example("Empty", embedding_map(EmbeddingMapProps::default().height(160.0))),
        ],
    )
    .into_element()
}

/// Pin the best neighbour, then hide a cluster.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "embedding-map-neighbor")?;
    s.frame("pinned")?;
    click_named(s, "embedding-map-cluster")?;
    s.frame("hidden")?;
    Ok(())
}
