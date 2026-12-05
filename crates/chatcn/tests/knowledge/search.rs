//! Knowledge search and grounding: hybrid search box, query rewrite, retrieval debugger, grounding meter,
//! unsupported claim, entity card, embedding map.

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use chatcn::knowledge::*;
use gui::{NamedKey, Signal};

use super::support::*;

/// A signal made inside the mount closure, kept across the cold check's rebuilds.
fn kept<T: Clone + PartialEq + 'static>(slot: &Rc<OnceCell<Signal<T>>>, first: impl FnOnce() -> T) -> Signal<T> {
    *slot.get_or_init(|| Signal::new(first()))
}

fn held<T: Clone + PartialEq + 'static>(s: &mut gui::Scenario, slot: &Rc<OnceCell<Signal<T>>>) -> Option<T> {
    s.read(|| slot.get().map(|v| v.get_untracked()))
}

// --- unsupported claim -------------------------------------------------------------------------------------------

#[test]
fn unsupported_claim_names_the_note_and_opens_it_on_enter() {
    let mut s = mount(|| {
        gui::text("Before ")
            .child(unsupported_claim(UnsupportedClaimProps::new(
                "Revenue doubled",
                "No source mentions 2024.",
            )))
            .span(" after.")
    });
    let claim = with_role(&mut s, "Button");
    assert_eq!(
        claim.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Revenue doubled, check this: No source mentions 2024.")
    );
    assert_eq!(claim.first().and_then(|h| h.expanded), Some(false));
    assert!(!has(&s, "unsupported-claim-note"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "unsupported-claim-note"));
    assert!(shows(&s, "No source mentions 2024."));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "unsupported-claim-note"));
}

#[test]
fn unsupported_claim_runs_its_next_step_once_and_closes() {
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    let mut s = mount(move || {
        unsupported_claim(UnsupportedClaimProps::new("A", "Why").action(Some("Search again".into())))
            .on_action(move || seen.set(seen.get() + 1))
    });
    click(&mut s, "unsupported-claim");
    assert!(shows(&s, "Search again"));
    click(&mut s, "unsupported-claim-action");
    assert_eq!(calls.get(), 1);
    assert!(!has(&s, "unsupported-claim-note"));
}

#[test]
fn unsupported_claim_follows_props_that_change_while_mounted() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount(move || {
        let title = kept(&kept_slot, || "Check this".to_owned());
        unsupported_claim(move || UnsupportedClaimProps::new("A claim", "A note").title(title.get()))
    });
    click(&mut s, "unsupported-claim");
    assert!(shows(&s, "Check this"));
    let title = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(t) = title {
            t.set("Needs a figure".into());
        }
    });
    assert!(shows(&s, "Needs a figure"), "the open note follows the new title");
    assert_eq!(held(&mut s, &slot).as_deref(), Some("Needs a figure"));
}

// --- hybrid search box -------------------------------------------------------------------------------------------

fn three() -> Vec<HybridResult> {
    vec![
        HybridResult::new("k", "Keyword heavy", 0.9, 0.1).kind(Some("a".into())),
        HybridResult::new("s", "Meaning heavy", 0.1, 0.9).kind(Some("b".into())),
        HybridResult::new("m", "Middle", 0.5, 0.5).kind(Some("a".into())),
    ]
}

fn order(s: &gui::Scenario) -> Vec<String> {
    texts(s)
        .into_iter()
        .filter(|t| ["Keyword heavy", "Meaning heavy", "Middle"].contains(&t.as_str()))
        .collect()
}

#[test]
fn hybrid_search_box_fuses_scores_with_the_weight() {
    let r = three();
    let ids = |w: f64| -> Vec<String> {
        hybrid_rank(&r, HybridMode::Hybrid, w, &[], 0.2)
            .into_iter()
            .map(|x| x.result.id)
            .collect()
    };
    assert_eq!(ids(0.2), ["k", "m", "s"]);
    assert_eq!(ids(0.8), ["s", "m", "k"]);
    let keyword: Vec<String> = hybrid_rank(&r, HybridMode::Keyword, 0.5, &[], 0.2)
        .into_iter()
        .map(|x| x.result.id)
        .collect();
    assert_eq!(keyword, ["k", "m"], "the threshold hides 0.1");
    let (k, s) = hybrid_shares(&r[0], HybridMode::Hybrid, 0.6);
    assert!((k - 0.36).abs() < 1e-9 && (s - 0.06).abs() < 1e-9);
}

#[test]
fn hybrid_search_box_reranks_live_when_the_weight_moves() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(800, 700, move || {
        let w = kept(&kept_slot, || 0.2);
        hybrid_search_box(HybridSearchBoxProps::default().results(three())).weight(w)
    });
    assert_eq!(order(&s), ["Keyword heavy", "Middle", "Meaning heavy"]);
    assert_eq!(text_in(&s, "hybrid-search-status").as_deref(), Some("3 results"));
    let w = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(w) = w {
            w.set(0.8);
        }
    });
    assert_eq!(order(&s), ["Meaning heavy", "Middle", "Keyword heavy"]);
    assert!(shows(&s, "0.02 keyword + 0.72 semantic at 80%"));
    // Tab: field, modes, then the weight, which the arrows step by 5%.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    let w = held(&mut s, &slot).unwrap_or_default();
    assert!((w - 0.85).abs() < 1e-9, "weight {w}");
}

#[test]
fn hybrid_search_box_submits_on_enter_and_escape_clears() {
    let calls = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = calls.clone();
    let mut s = mount(move || {
        hybrid_search_box(HybridSearchBoxProps::default().results(three()))
            .default_mode(HybridMode::Semantic)
            .on_submit(move |q, m, w| seen.borrow_mut().push((q, m, w)))
    });
    press(&mut s, NamedKey::Tab);
    type_text(&mut s, "night bus");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        calls.borrow().as_slice(),
        [("night bus".to_owned(), HybridMode::Semantic, 0.6)]
    );
    assert!(has(&s, "hybrid-search-clear"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "hybrid-search-clear"), "Escape clears the field");
}

#[test]
fn hybrid_search_box_filters_are_pressed_buttons_and_an_empty_mode_offers_another() {
    let mut s = mount_sized(800, 700, || {
        hybrid_search_box(
            HybridSearchBoxProps::default()
                .results(three())
                .filters(vec![HybridFilter::new("b", "Decks")]),
        )
        .default_mode(HybridMode::Keyword)
    });
    let pressed = |s: &mut gui::Scenario| {
        with_role(s, "Button")
            .into_iter()
            .filter(|h| h.label.as_deref() == Some("Decks"))
            .count()
    };
    assert_eq!(pressed(&mut s), 1);
    click(&mut s, "hybrid-search-filter");
    assert_eq!(
        text_in(&s, "hybrid-search-status").as_deref(),
        Some("No result shares a word with the query.")
    );
    assert!(shows(&s, "Try semantic"));
    click(&mut s, "hybrid-search-try");
    assert_eq!(order(&s), ["Meaning heavy"]);
    assert!(shows(&s, "0.90 similarity"));
}

#[test]
fn hybrid_search_box_filter_the_props_drop_stops_filtering() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(800, 700, move || {
        let filters = kept(&kept_slot, || vec![HybridFilter::new("b", "Decks")]);
        hybrid_search_box(move || HybridSearchBoxProps::default().results(three()).filters(filters.get()))
    });
    click(&mut s, "hybrid-search-filter");
    assert_eq!(count(&s, "hybrid-search-result"), 1, "Decks on");
    let f = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(f) = f {
            f.set(vec![HybridFilter::new("c", "Docs")]);
        }
    });
    assert_eq!(
        count(&s, "hybrid-search-result"),
        3,
        "Decks is gone, so it filters nothing"
    );
}

#[test]
fn hybrid_search_box_windows_a_long_result_list() {
    let many: Vec<HybridResult> = (0..2_000)
        .map(|i| HybridResult::new(format!("r{i}"), format!("Result {i}"), 0.9, 0.5))
        .collect();
    let s = mount_sized(800, 700, move || {
        hybrid_search_box(HybridSearchBoxProps::default().results(many))
    });
    let n = count(&s, "hybrid-search-result");
    assert!(n > 0 && n < 40, "only the rows in view are built: {n}");
}

#[test]
fn hybrid_search_box_follows_status_its_props_change_while_mounted() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let retries = Rc::new(Cell::new(0));
    let seen = retries.clone();
    let mut s = mount(move || {
        let status = kept(&kept_slot, || HybridStatus::Idle);
        hybrid_search_box(move || {
            HybridSearchBoxProps::default()
                .results(three())
                .status(status.get())
                .error(Some("Timed out".into()))
        })
        .on_retry(move || seen.set(seen.get() + 1))
    });
    assert!(!has(&s, "hybrid-search-retry"));
    let st = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(st) = st {
            st.set(HybridStatus::Error);
        }
    });
    assert_eq!(text_in(&s, "hybrid-search-status").as_deref(), Some("Timed out"));
    click(&mut s, "hybrid-search-retry");
    assert_eq!(retries.get(), 1);
    assert_eq!(count(&s, "hybrid-search-result"), 3, "a failure keeps what came before");
}

// --- query rewrite -----------------------------------------------------------------------------------------------

fn searches() -> Vec<SubQuery> {
    vec![
        SubQuery::new("a", "q3 revenue")
            .source(Some("Finance".into()))
            .results(Some(6)),
        SubQuery::new("b", "churn")
            .source(Some("Metrics".into()))
            .results(Some(1)),
        SubQuery::new("c", "headcount")
            .source(Some("HR".into()))
            .status(SubQueryStatus::Failed),
    ]
}

#[test]
fn query_rewrite_says_counts_and_failures_in_words() {
    let mut s = mount(|| query_rewrite(QueryRewriteProps::new("How did Q3 go?", searches())));
    let header = with_role(&mut s, "Button");
    assert_eq!(
        header.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Searched for 3 queries, 7 results, 1 failed")
    );
    assert_eq!(header.first().and_then(|h| h.expanded), Some(true));
    assert!(shows(&s, "Finance, 6 results") && shows(&s, "Metrics, 1 result") && shows(&s, "HR, failed"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(!has(&s, "query-rewrite-body"));
    assert_eq!(
        with_role(&mut s, "Button").first().and_then(|h| h.expanded),
        Some(false)
    );
}

#[test]
fn query_rewrite_follows_queries_its_props_change_while_mounted() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount(move || {
        let qs = kept(&kept_slot, || {
            vec![SubQuery::new("a", "refunds").status(SubQueryStatus::Running)]
        });
        query_rewrite(move || QueryRewriteProps::new("Refunds?", qs.get())).default_open(false)
    });
    assert!(!has(&s, "query-rewrite-body"), "collapsed by default_open(false)");
    click(&mut s, "query-rewrite-header");
    assert!(shows(&s, "searching"));
    let qs = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(qs) = qs {
            qs.set(vec![SubQuery::new("a", "refunds").results(Some(2))]);
        }
    });
    assert!(shows(&s, "2 results") && !shows(&s, "searching"));
    assert_eq!(text_in(&s, "query-rewrite-count").as_deref(), Some("1 query"));
}

// --- entity card -------------------------------------------------------------------------------------------------

fn entity(counts: &[u64]) -> EntityCardProps {
    let labels = ["Jan", "Feb", "Mar", "Apr"];
    EntityCardProps::default()
        .entity(
            EntityCardData::new("Line N7", "Product").mentions(
                counts
                    .iter()
                    .zip(labels)
                    .map(|(n, l)| EntityPeriod::new(l, *n))
                    .collect(),
            ),
        )
        .documents(vec![
            EntityDocument::new("a", "Few", 2),
            EntityDocument::new("b", "Many", 9),
            EntityDocument::new("c", "Some", 5),
        ])
        .document_limit(2)
}

#[test]
fn entity_card_strip_reads_each_period_by_key() {
    let mut s = mount_sized(640, 700, || entity_card(entity(&[3, 12, 1, 4])));
    assert_eq!(
        text_in(&s, "entity-card-readout").as_deref(),
        Some("20 mentions in 3 documents")
    );
    assert!(shows(&s, "Peak Feb"));
    let strip = with_role(&mut s, "Slider");
    assert_eq!(
        strip.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Mentions by period: 20 mentions in 3 documents, peak Feb")
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(text_in(&s, "entity-card-readout").as_deref(), Some("Feb: 12 mentions"));
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(text_in(&s, "entity-card-readout").as_deref(), Some("Mar: 1 mention"));
    press(&mut s, NamedKey::End);
    assert_eq!(text_in(&s, "entity-card-readout").as_deref(), Some("Apr: 4 mentions"));
    press(&mut s, NamedKey::Home);
    assert_eq!(text_in(&s, "entity-card-readout").as_deref(), Some("Jan: 3 mentions"));
}

#[test]
fn entity_card_keeps_the_period_read_by_its_label_when_the_window_slides() {
    let months = |labels: &[&str], counts: &[u64]| {
        EntityCardProps::default().entity(
            EntityCardData::new("Line N7", "Product").mentions(
                labels
                    .iter()
                    .zip(counts)
                    .map(|(l, n)| EntityPeriod::new(*l, *n))
                    .collect(),
            ),
        )
    };
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(640, 700, move || {
        let p = kept(&kept_slot, || months(&["Jan", "Feb", "Mar", "Apr"], &[3, 12, 1, 4]));
        entity_card(move || p.get())
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(text_in(&s, "entity-card-readout").as_deref(), Some("Feb: 12 mentions"));
    let p = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(p) = p {
            p.set(months(&["Feb", "Mar", "Apr", "May"], &[12, 1, 4, 2]));
        }
    });
    assert_eq!(
        text_in(&s, "entity-card-readout").as_deref(),
        Some("Feb: 12 mentions"),
        "the same period, at its new place"
    );
    act(&mut s, move || {
        if let Some(p) = p {
            p.set(months(&["Mar", "Apr", "May", "Jun"], &[1, 4, 2, 7]));
        }
    });
    assert!(
        !text_in(&s, "entity-card-readout")
            .unwrap_or_default()
            .starts_with("Feb"),
        "a period that left clears the read"
    );
}

#[test]
fn entity_card_ranks_documents_and_shows_more_then_opens_one() {
    let opened = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = opened.clone();
    let mut s = mount_sized(640, 700, move || {
        entity_card(entity(&[1, 2])).on_open_document(move |id| seen.borrow_mut().push(id))
    });
    let titles: Vec<String> = texts(&s)
        .into_iter()
        .filter(|t| ["Few", "Many", "Some"].contains(&t.as_str()))
        .collect();
    assert_eq!(titles, ["Many", "Some"]);
    assert!(shows(&s, "Show 1 more"));
    click(&mut s, "entity-card-more");
    assert_eq!(count(&s, "entity-card-document"), 3);
    click(&mut s, "entity-card-document");
    assert_eq!(opened.borrow().as_slice(), ["b"]);
}

#[test]
fn entity_card_follows_status_and_mentions_its_props_change_while_mounted() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(640, 700, move || {
        let p = kept(&kept_slot, || entity(&[0, 0]).status(EntityCardStatus::Loading));
        entity_card(move || p.get())
    });
    assert!(has(&s, "entity-card-loading"));
    let p = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(p) = p {
            p.set(entity(&[0, 0]));
        }
    });
    assert!(has(&s, "entity-card-no-mentions") && !has(&s, "entity-card-loading"));
    act(&mut s, move || {
        if let Some(p) = p {
            p.set(entity(&[5, 2]));
        }
    });
    assert!(!has(&s, "entity-card-no-mentions"));
    assert_eq!(count(&s, "entity-card-bar"), 2);
}

// --- embedding map -----------------------------------------------------------------------------------------------

fn space() -> EmbeddingMapProps {
    EmbeddingMapProps::default()
        .points(vec![
            EmbeddingPoint::new("a", 0.0, 0.0)
                .cluster(Some("x".into()))
                .source(Some("a.md".into())),
            EmbeddingPoint::new("b", 1.0, 0.0)
                .cluster(Some("x".into()))
                .source(Some("b.md".into())),
            EmbeddingPoint::new("c", 0.0, 1.0)
                .cluster(Some("y".into()))
                .source(Some("c.md".into()))
                .text(Some("Card refunds land in 5 days.".into())),
        ])
        .clusters(vec![
            EmbeddingCluster::new("x", "Refunds"),
            EmbeddingCluster::new("y", "Disputes"),
        ])
        .query(Some(EmbeddingQuery::new("refund?", 0.2, 0.2)))
        .neighbors(vec![EmbeddingNeighbor::new("c", 0.9), EmbeddingNeighbor::new("a", 0.7)])
        .height(240.0)
}

#[test]
fn embedding_map_lists_neighbours_and_toggles_clusters_by_name() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(900, 600, move || {
        let hidden = kept(&kept_slot, Vec::<String>::new);
        embedding_map(space()).hidden_clusters(hidden)
    });
    assert_eq!(
        text_in(&s, "embedding-map-summary").as_deref(),
        Some("3 chunks · 2 clusters")
    );
    let buttons: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(buttons.contains(&"Refunds, 2 chunks".to_owned()));
    assert!(buttons.contains(&"1. c.md, score 0.90".to_owned()));
    assert_eq!(count(&s, "embedding-map-rank"), 2);
    let image = with_role(&mut s, "Image");
    assert!(
        image.iter().any(
            |h| h.label.as_deref() == Some("Embedding map of 3 chunks in 2 clusters. Query: refund?, 2 neighbors.")
        )
    );
    click(&mut s, "embedding-map-cluster");
    assert_eq!(held(&mut s, &slot), Some(vec!["x".to_owned()]));
}

#[test]
fn embedding_map_keys_zoom_fit_and_escape_clears_the_pin() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(900, 600, move || {
        let sel = kept(&kept_slot, || None::<String>);
        embedding_map(space()).selected(sel)
    });
    click(&mut s, "embedding-map-neighbor");
    assert_eq!(held(&mut s, &slot), Some(Some("c".to_owned())));
    assert!(shows(&s, "Card refunds land in 5 days."));
    click(&mut s, "embedding-map-zoom-in");
    assert_eq!(text_in(&s, "embedding-map-zoom").as_deref(), Some("125%"));
    // The pressed zoom button has focus; Tab: fit, then the map.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    type_text(&mut s, "0");
    assert_eq!(
        text_in(&s, "embedding-map-zoom").as_deref(),
        Some("100%"),
        "0 fits all points"
    );
    press(&mut s, NamedKey::Escape);
    assert_eq!(held(&mut s, &slot), Some(None));
}

#[test]
fn embedding_map_windows_a_long_neighbour_list() {
    let s = mount_sized(900, 700, move || {
        let points: Vec<EmbeddingPoint> = (0..1_000)
            .map(|i| EmbeddingPoint::new(format!("p{i}"), f64::from(i % 40), 0.0))
            .collect();
        let neighbors: Vec<EmbeddingNeighbor> = (0..1_000)
            .map(|i| EmbeddingNeighbor::new(format!("p{i}"), 0.5))
            .collect();
        embedding_map(space().points(points).neighbors(neighbors).height(400.0))
    });
    let n = count(&s, "embedding-map-neighbor");
    assert!(n > 0 && n < 40, "only the neighbours in view are built: {n}");
}

#[test]
fn embedding_map_drag_pan_keeps_the_pinned_point() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(900, 600, move || {
        let sel = kept(&kept_slot, || Some("c".to_owned()));
        embedding_map(space()).selected(sel)
    });
    let plot = bounds(&s, "embedding-map-plot").unwrap_or_else(|| panic!("the plot"));
    // From the middle of the right edge, far from every point: a pan, not a click on empty space.
    let from = (plot.x + plot.width - 90.0, plot.y + plot.height / 2.0);
    s.drag(from, (from.0 + 60.0, from.1 - 30.0));
    ok(s.settle());
    assert_eq!(held(&mut s, &slot), Some(Some("c".to_owned())), "the pin stays");
    // A press that does not move past the slop is a click: on empty space it unpins.
    let _ = s.click(from.0, from.1);
    ok(s.settle());
    assert_eq!(held(&mut s, &slot), Some(None), "a click on empty space unpins");
}

#[test]
fn embedding_map_follows_states_its_props_change_while_mounted() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(900, 600, move || {
        let p = kept(&kept_slot, || {
            EmbeddingMapProps::default().loading(true).progress(Some(0.5))
        });
        embedding_map(move || p.get())
    });
    assert_eq!(text_in(&s, "embedding-map-message").as_deref(), Some("Projecting 50%"));
    let p = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(p) = p {
            p.set(space());
        }
    });
    assert!(!has(&s, "embedding-map-placeholder"));
    assert_eq!(count(&s, "embedding-map-neighbor"), 2);
    act(&mut s, move || {
        if let Some(p) = p {
            p.set(space().query(None));
        }
    });
    assert_eq!(count(&s, "embedding-map-neighbor"), 0, "no query, no neighbour list");
}

// --- retrieval debugger ------------------------------------------------------------------------------------------

fn retrieval() -> RetrievalDebuggerProps {
    RetrievalDebuggerProps::default()
        .query("refund window".into())
        .variants(vec![
            RetrievalVariant::new("o", "refund window", RetrievalVariantKind::Original),
            RetrievalVariant::new("k", "refund days", RetrievalVariantKind::Keywords),
        ])
        .candidates(vec![
            RetrievalCandidate::new("a", "a.md", 1, 0.03)
                .rerank_score(Some(0.2))
                .variants(vec!["o".into()]),
            RetrievalCandidate::new("b", "b.md", 2, 0.02)
                .rerank_score(Some(0.5))
                .variants(vec!["o".into()]),
            RetrievalCandidate::new("c", "c.md", 3, 0.01)
                .rerank_score(Some(0.9))
                .variants(vec!["k".into()])
                .text("The refund window is 180 days.".into()),
        ])
        .top_k(2)
}

#[test]
fn retrieval_debugger_says_rank_changes_in_words() {
    let r = retrieval_reranked(&retrieval().candidates);
    assert_eq!(r.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
    assert_eq!(retrieval_movement(3, 1), "up 2");
    assert_eq!(retrieval_movement(1, 3), "down 2");
    let mut s = mount_sized(900, 900, || retrieval_debugger(retrieval()));
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        names.contains(&"1. c.md, rerank score 0.90, up 2".to_owned()),
        "{names:?}"
    );
    assert!(names.contains(&"2. b.md, rerank score 0.50, same".to_owned()));
    assert!(shows(&s, "Top 2 sent to the model"));
}

#[test]
fn retrieval_debugger_variant_dims_and_chunk_shows_its_scores() {
    let mut s = mount_sized(900, 900, || retrieval_debugger(retrieval()));
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(names.contains(&"Keywords: refund days, 1 hit".to_owned()));
    // Tab: variants first, then first stage rows.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(!has(&s, "retrieval-debugger-detail"));
    click(&mut s, "retrieval-debugger-rerank-row");
    assert!(has(&s, "retrieval-debugger-detail"));
    assert!(shows(&s, "#3 · 0.010") && shows(&s, "#1 · 0.90"));
    assert_eq!(
        text_in(&s, "retrieval-debugger-found-by").as_deref(),
        Some("Found by Keywords")
    );
}

#[test]
fn retrieval_debugger_windows_both_columns_of_a_long_trace() {
    let many: Vec<RetrievalCandidate> = (0..2_000)
        .map(|i| {
            RetrievalCandidate::new(format!("c{i}"), format!("{i}.md"), i + 1, 0.5)
                .rerank_score(Some(f64::from(u32::try_from(i % 97).unwrap_or(0)) / 100.0))
        })
        .collect();
    let s = mount_sized(900, 900, move || retrieval_debugger(retrieval().candidates(many)));
    let first = count(&s, "retrieval-debugger-candidate");
    let reranked = count(&s, "retrieval-debugger-rerank-row");
    assert!(first > 0 && first < 40, "first stage rows in view only: {first}");
    assert!(reranked > 0 && reranked < 80, "reranked rows in view only: {reranked}");
}

#[test]
fn retrieval_debugger_places_rows_by_line_whatever_gaps_the_ranks_have() {
    let gappy = vec![
        RetrievalCandidate::new("a", "a.md", 1, 0.3),
        RetrievalCandidate::new("b", "b.md", 5, 0.2),
        RetrievalCandidate::new("c", "c.md", 5, 0.1),
    ];
    let s = mount_sized(900, 900, move || {
        retrieval_debugger(retrieval().stage(RetrievalStage::Reranking).candidates(gappy))
    });
    let tops: Vec<f32> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("retrieval-debugger-rerank-row"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE).y)
        .collect();
    assert_eq!(tops.len(), 3);
    let mut sorted = tops.clone();
    sorted.sort_by(f32::total_cmp);
    sorted.dedup();
    assert_eq!(sorted.len(), 3, "no two rows on one line: {tops:?}");
    assert!(
        // One line apart, plus the top-k cut's 24 px below line 2; a rank gap would leave lines empty.
        sorted.windows(2).all(|w| matches!(w, [a, b] if b - a < 80.0)),
        "no gap for missing ranks: {tops:?}"
    );
}

#[test]
fn retrieval_debugger_narrow_keeps_the_reranked_list() {
    let s = mount_sized(420, 900, || retrieval_debugger(retrieval()));
    assert!(!has(&s, "retrieval-debugger-first"));
    assert_eq!(count(&s, "retrieval-debugger-rerank-row"), 3);
}

#[test]
fn retrieval_debugger_follows_the_stage_its_props_change_while_mounted() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(900, 900, move || {
        let stage = kept(&kept_slot, || RetrievalStage::Reranking);
        retrieval_debugger(move || {
            let st = stage.get();
            let p = retrieval().stage(st);
            if st == RetrievalStage::Reranking {
                p.candidates(
                    retrieval()
                        .candidates
                        .into_iter()
                        .map(|c| c.rerank_score(None))
                        .collect(),
                )
            } else {
                p
            }
        })
    });
    assert!(shows(&s, "Waiting for the reranker"));
    let st = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(st) = st {
            st.set(RetrievalStage::Done);
        }
    });
    assert!(!shows(&s, "Waiting for the reranker"));
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(names.contains(&"1. c.md, rerank score 0.90, up 2".to_owned()));
}

// --- grounding meter ---------------------------------------------------------------------------------------------

fn sentences() -> Vec<GroundedSentence> {
    vec![
        GroundedSentence::new("One.", GroundingSupport::Supported).sources(vec!["1".into()]),
        GroundedSentence::new("Two.", GroundingSupport::Partial).sources(vec!["2".into()]),
        GroundedSentence::new("Three.", GroundingSupport::Unsupported),
        GroundedSentence::new("Four.", GroundingSupport::Supported).sources(vec!["1".into()]),
    ]
}

#[test]
fn grounding_meter_counts_partial_sentences_as_half() {
    assert_eq!(grounding_share(&sentences()), Some(63));
    assert_eq!(grounding_share(&[]), None);
    let mut s = mount(|| grounding_meter(GroundingMeterProps::default().sentences(sentences())));
    assert_eq!(
        text_in(&s, "grounding-meter-share").as_deref(),
        Some("63% supported by sources")
    );
    assert!(shows(&s, "Supported 2") && shows(&s, "Partly supported 1") && shows(&s, "No source 1"));
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        names,
        [
            "Sentence 1 of 4, Supported",
            "Sentence 2 of 4, Partly supported",
            "Sentence 3 of 4, No source",
            "Sentence 4 of 4, Supported"
        ]
    );
}

#[test]
fn grounding_meter_waits_for_the_last_check_and_disables_unchecked_segments() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount(move || {
        let checked = kept(&kept_slot, || Some(1));
        grounding_meter(move || {
            GroundingMeterProps::default()
                .sentences(sentences())
                .checked(checked.get())
        })
    });
    assert_eq!(text_in(&s, "grounding-meter-share").as_deref(), Some("Checking 2 of 4"));
    let disabled = with_role(&mut s, "Button").into_iter().filter(|h| h.disabled).count();
    assert_eq!(disabled, 3);
    let checked = s.read(|| slot.get().copied());
    act(&mut s, move || {
        if let Some(c) = checked {
            c.set(None);
        }
    });
    assert_eq!(
        text_in(&s, "grounding-meter-share").as_deref(),
        Some("63% supported by sources")
    );
    assert_eq!(
        with_role(&mut s, "Button").into_iter().filter(|h| h.disabled).count(),
        0
    );
}

#[test]
fn grounding_meter_shares_its_highlight_with_the_text_by_focus_and_press() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let picks = Rc::new(Cell::new(None));
    let seen = picks.clone();
    let mut s = mount_sized(640, 600, move || {
        let active = kept(&kept_slot, || None::<usize>);
        gui::div()
            .child(grounded_text(GroundingMeterProps::default().sentences(sentences())).active(active))
            .child(
                grounding_meter(GroundingMeterProps::default().sentences(sentences()))
                    .active(active)
                    .on_select(move |i| seen.set(Some(i))),
            )
    });
    assert_eq!(count(&s, "grounded-text-source"), 3);
    assert!(has(&s, "grounded-text-no-source"));
    let notes: Vec<String> = with_role(&mut s, "Note").into_iter().filter_map(|h| h.label).collect();
    assert!(notes.contains(&"Source 2, partly supported".to_owned()) && notes.contains(&"No source".to_owned()));
    press(&mut s, NamedKey::Tab);
    assert_eq!(held(&mut s, &slot), Some(Some(0)), "keyboard focus lights sentence 1");
    assert_eq!(
        text_in(&s, "grounding-meter-readout").as_deref(),
        Some("Supported: One.")
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(picks.get(), Some(1));
    assert_eq!(held(&mut s, &slot), Some(Some(1)));
}

#[test]
fn grounded_text_hovering_the_no_source_mark_lights_the_meter() {
    let slot = Rc::new(OnceCell::new());
    let kept_slot = slot.clone();
    let mut s = mount_sized(640, 600, move || {
        let active = kept(&kept_slot, || None::<usize>);
        gui::div()
            .child(grounded_text(GroundingMeterProps::default().sentences(sentences())).active(active))
            .child(grounding_meter(GroundingMeterProps::default().sentences(sentences())).active(active))
    });
    let b = bounds(&s, "grounded-text-no-source").unwrap_or_else(|| panic!("the no-source mark"));
    s.hover(b.x + b.width / 2.0, b.y + b.height / 2.0);
    ok(s.settle());
    assert_eq!(held(&mut s, &slot), Some(Some(2)), "sentence 3 lights");
    assert_eq!(
        text_in(&s, "grounding-meter-readout").as_deref(),
        Some("No source: Three.")
    );
}

#[test]
fn grounding_meter_compact_is_one_labelled_image() {
    let mut s = mount(|| {
        grounding_meter(
            GroundingMeterProps::default()
                .sentences(sentences())
                .variant(GroundingVariant::Compact),
        )
    });
    let image = with_role(&mut s, "Image");
    assert_eq!(
        image.first().and_then(|h| h.label.clone()).as_deref(),
        Some("63% supported by sources: 2 supported, 1 partly supported, 1 no source")
    );
    assert!(with_role(&mut s, "Button").is_empty());
}
