//! Evals scores and runs: confusion matrix, calibration chart, leaderboard, score delta, eval results table,
//! experiment summary, eval run progress, dataset table, expected vs actual.

#![expect(
    clippy::disallowed_types,
    reason = "the dataset tests' `RefCell` records what the change handler heard; only that test touches it"
)]

use super::support::*;

use std::cell::OnceCell;
use std::rc::Rc;

use chatcn::evals::*;
use gui::Signal;

/// A signal the test holds, made inside the mount closure on its first run (a cold rebuild runs it again).
type Slot<T> = Rc<OnceCell<Signal<T>>>;

fn slot<T>() -> Slot<T> {
    Rc::new(OnceCell::new())
}

fn plain(s: Option<String>) -> String {
    s.unwrap_or_default()
}

// ---- Score delta ----

#[test]
fn score_delta_reads_a_share_in_points_with_a_hidden_word() {
    let s = mount(|| score_delta(ScoreDeltaProps::new(0.86, Some(0.81))));
    let t = plain(text_in(&s, "score-delta"));
    assert!(t.contains("86%"), "{t}");
    assert!(t.contains("+5 pts"), "{t}");
    assert!(t.contains(", better"), "{t}");
}

#[test]
fn score_delta_flips_words_when_lower_is_better() {
    let s = mount(|| {
        score_delta(
            ScoreDeltaProps::new(1.3, Some(1.7))
                .kind(ScoreKind::Number)
                .unit(" s")
                .higher_is_better(false),
        )
    });
    let t = plain(text_in(&s, "score-delta"));
    assert!(
        t.contains("1.3 s") && t.contains("-0.4 s") && t.contains(", better"),
        "{t}"
    );
}

#[test]
fn score_delta_calls_an_unseen_change_unchanged() {
    let s = mount(|| score_delta(ScoreDeltaProps::new(0.9004, Some(0.9))));
    let t = plain(text_in(&s, "score-delta"));
    assert!(t.contains("±0 pts") && t.contains(", unchanged"), "{t}");
}

#[test]
fn score_delta_follows_fixed_digits_in_the_change() {
    let f = ScoreFormat::number().prefix("$".into()).digits(Some(3));
    assert_eq!(f.score(0.026), "$0.026");
    // The change keeps the prefix: a cost moved by two tenths of a cent, not by a bare number.
    assert_eq!(f.change(0.026, 0.024), "+$0.002");
    assert_eq!(f.change(0.024, 0.026), "-$0.002");
    assert_eq!(f.change(0.024, 0.024), "±$0.000");
}

#[test]
fn score_delta_shows_no_change_without_a_baseline_and_only_the_change_when_asked() {
    let s = mount(|| score_delta(ScoreDeltaProps::new(0.86, None)));
    assert!(has(&s, "score-delta-value"));
    assert!(!has(&s, "score-delta-change"));
    let s = mount(|| score_delta(ScoreDeltaProps::new(0.86, Some(0.81)).delta_only(true)));
    assert!(!has(&s, "score-delta-value"));
    assert!(has(&s, "score-delta-change"));
}

#[test]
fn score_delta_follows_a_baseline_its_props_closure_changes_while_mounted() {
    let base: Slot<Option<f64>> = slot();
    let kept = base.clone();
    let mut s = mount(move || {
        let b = *kept.get_or_init(|| Signal::new(None));
        score_delta(move || ScoreDeltaProps::new(0.86, b.get()))
    });
    assert!(!has(&s, "score-delta-change"));
    let b = base.get().copied();
    act(&mut s, || {
        if let Some(b) = b {
            b.set(Some(0.9));
        }
    });
    let t = plain(text_in(&s, "score-delta"));
    assert!(t.contains("-4 pts") && t.contains(", worse"), "{t}");
}

#[test]
fn score_delta_tile_draws_history_only_with_two_points_and_shows_its_caption() {
    let s = mount(|| {
        score_delta_tile(
            ScoreDeltaTileProps::new("Correct", 0.86, Some(0.81))
                .history(vec![0.74, 0.81, 0.86])
                .caption("Up on last week".into()),
        )
    });
    assert!(has(&s, "score-delta-tile-sparkline"));
    assert_eq!(plain(text_in(&s, "score-delta-tile-caption")), "Up on last week");
    let s = mount(|| score_delta_tile(ScoreDeltaTileProps::new("Cases", 120.0, None).kind(ScoreKind::Number)));
    assert!(!has(&s, "score-delta-tile-sparkline"));
    assert!(shows(&s, "120"));
}

#[test]
fn score_delta_compare_keeps_rows_by_label_and_moves_the_dot_when_data_changes() {
    let now: Slot<f64> = slot();
    let kept = now.clone();
    let mut s = mount_sized(800, 400, move || {
        let v = *kept.get_or_init(|| Signal::new(0.8));
        score_delta_compare(move || {
            ScoreDeltaCompareProps::default()
                .runs(("v1".into(), "v2".into()))
                .rows(vec![
                    ScoreDeltaCompareRow::new("Cites", 0.7, v.get()),
                    ScoreDeltaCompareRow::new("Brief", 0.9, 0.9),
                ])
        })
    });
    assert_eq!(count(&s, "score-delta-compare-row"), 2);
    let t = plain(text_in(&s, "score-delta-compare"));
    assert!(t.contains("+10 pts") && t.contains("±0 pts"), "{t}");
    let v = now.get().copied();
    act(&mut s, || {
        if let Some(v) = v {
            v.set(0.6);
        }
    });
    step(&mut s, 400);
    let t = plain(text_in(&s, "score-delta-compare"));
    assert!(t.contains("-10 pts") && t.contains(", worse"), "{t}");
    assert_eq!(count(&s, "score-delta-compare-row"), 2);
}

// ---- Experiment summary ----

fn summary() -> ExperimentSummaryProps {
    ExperimentSummaryProps::default()
        .name("v13 against v12".into())
        .metrics(vec![
            SummaryMetric::new("Correct", 0.86, Some(0.81)),
            SummaryMetric::new("Tone", 0.84, None),
        ])
        .improved(23)
        .unchanged(89)
        .regressed(8)
        .cost(Some("$4.12".into()))
        .cost_delta(Some("+$0.38".into()))
}

#[test]
fn experiment_summary_says_the_split_in_words_and_hides_the_bar() {
    let mut s = mount_sized(800, 400, || experiment_summary(summary()));
    let t = plain(text_in(&s, "experiment-summary-split"));
    assert!(
        t.contains("23 improved") && t.contains("89 held") && t.contains("8 regressed"),
        "{t}"
    );
    assert!(t.contains("of 120 cases"), "{t}");
    let bar = bounds(&s, "experiment-summary-bar").map(|b| b.width).unwrap_or(0.0);
    assert!(bar > 0.0);
    // The bar's segments are not heard; the words are.
    assert!(heard(&mut s).iter().any(|h| h.role == "DescriptionList"));
}

#[test]
fn experiment_summary_lists_metrics_with_changes_only_where_there_is_a_baseline() {
    let mut s = mount_sized(800, 400, || experiment_summary(summary()));
    assert_eq!(count(&s, "experiment-summary-metric"), 2);
    let t = plain(text_in(&s, "experiment-summary-metrics"));
    assert!(
        t.contains("Correct") && t.contains("86%") && t.contains("+5 pts"),
        "{t}"
    );
    assert_eq!(t.matches("pts").count(), 1, "Tone has no baseline: {t}");
    assert!(t.contains("$4.12") && t.contains("+$0.38"), "{t}");
    assert_eq!(with_role(&mut s, "Term").len(), 3);
}

#[test]
fn experiment_summary_follows_counts_its_props_closure_changes_while_mounted() {
    let regressed: Slot<usize> = slot();
    let kept = regressed.clone();
    let mut s = mount_sized(800, 400, move || {
        let r = *kept.get_or_init(|| Signal::new(8));
        experiment_summary(move || summary().regressed(r.get()))
    });
    let r = regressed.get().copied();
    act(&mut s, || {
        if let Some(r) = r {
            r.set(30);
        }
    });
    let t = plain(text_in(&s, "experiment-summary-split"));
    assert!(t.contains("30 regressed") && t.contains("of 142 cases"), "{t}");
}

// ---- Eval run progress ----

fn cases(spec: &str) -> Vec<EvalCase> {
    spec.chars()
        .map(|c| match c {
            'p' => EvalCase::Pass,
            'f' => EvalCase::Fail,
            'e' => EvalCase::Error,
            'r' => EvalCase::Running,
            _ => EvalCase::Pending,
        })
        .collect()
}

#[test]
fn eval_run_progress_tallies_live_and_says_finished_of_total() {
    let spec: Slot<String> = slot();
    let kept = spec.clone();
    let mut s = mount_sized(800, 400, move || {
        let v = *kept.get_or_init(|| Signal::new("pfrr..".to_owned()));
        eval_run_progress(move || {
            EvalRunProgressProps::default()
                .title("Run".into())
                .cases(cases(&v.get()))
        })
    });
    let t = plain(text_in(&s, "eval-run-progress-tally"));
    assert!(
        t.contains("1 passed") && t.contains("1 failed") && t.contains("2 of 6"),
        "{t}"
    );
    assert!(!t.contains("errored"), "errors show only when there are any: {t}");
    assert!(with_role(&mut s, "Status").iter().any(|h| h.role == "Status"));
    let v = spec.get().copied();
    act(&mut s, || {
        if let Some(v) = v {
            v.set("pfpepp".to_owned());
        }
    });
    let t = plain(text_in(&s, "eval-run-progress-tally"));
    assert!(
        t.contains("4 passed") && t.contains("1 errored") && t.contains("6 cases"),
        "{t}"
    );
}

#[test]
fn eval_run_progress_names_failed_cases_by_number_without_a_node_per_case() {
    let mut s = mount_sized(800, 600, || {
        let mut all = vec![EvalCase::Pass; 5_000];
        if let Some(c) = all.get_mut(2) {
            *c = EvalCase::Fail;
        }
        if let Some(c) = all.get_mut(40) {
            *c = EvalCase::Error;
        }
        eval_run_progress(EvalRunProgressProps::default().cases(all))
    });
    assert!(s.last().nodes.len() < 200, "{} nodes", s.last().nodes.len());
    let img = with_role(&mut s, "Image");
    let label = img.iter().find_map(|h| h.label.clone()).unwrap_or_default();
    assert!(
        label.contains("Failed cases 3.") && label.contains("Errored cases 41."),
        "{label}"
    );
    // 5,000 squares wrap: the picture grows to hold every row.
    let h = bounds(&s, "eval-run-progress-dots").map(|b| b.height).unwrap_or(0.0);
    assert!(h > 100.0, "{h}");
}

#[test]
fn eval_run_progress_bar_is_an_image_described_by_counts() {
    let mut s = mount_sized(800, 400, || {
        eval_run_progress(
            EvalRunProgressProps::default()
                .variant(EvalRunVariant::Bar)
                .cases(cases("ppfer.")),
        )
    });
    assert!(has(&s, "eval-run-progress-bar"));
    assert!(!has(&s, "eval-run-progress-dots"));
    let img = with_role(&mut s, "Image");
    let label = img.iter().find_map(|h| h.label.clone()).unwrap_or_default();
    assert!(
        label.contains("4 of 6 cases finished: 2 passed, 1 failed, 1 errored"),
        "{label}"
    );
}

#[test]
fn eval_suite_ring_shows_the_pass_rate_of_finished_cases() {
    let s = mount(|| eval_suite_ring(EvalSuiteRingProps::new("Refunds", cases("pppf......"))));
    assert_eq!(plain(text_in(&s, "eval-suite-ring-rate")), "75%");
    assert_eq!(plain(text_in(&s, "eval-suite-ring-detail")), "4 of 10");
    let s = mount(|| eval_suite_ring(EvalSuiteRingProps::new("Tone", cases("pppf"))));
    assert_eq!(plain(text_in(&s, "eval-suite-ring-detail")), "4 cases , 1 failed");
    let s = mount(|| eval_suite_ring(EvalSuiteRingProps::new("Empty", cases("...")).size(Some(64))));
    assert_eq!(plain(text_in(&s, "eval-suite-ring-rate")), "0%");
    assert_eq!(bounds(&s, "eval-suite-ring-image").map(|b| b.width), Some(64.0));
}

// ---- Expected vs actual ----

#[test]
fn expected_vs_actual_ignores_key_order_and_numbers_compare_by_value() {
    let d = compare_fields(
        &serde_json::json!({ "a": 1, "b": { "c": 89 } }),
        &serde_json::json!({ "b": { "c": 89.0 }, "a": 1 }),
    );
    assert!(d.iter().all(|f| f.verdict == FieldVerdict::Same), "{d:?}");
}

#[test]
fn expected_vs_actual_names_each_differing_field_in_words() {
    let d = compare_fields(
        &serde_json::json!({ "reason": "twice", "refund": { "amount": 89 }, "order": "A" }),
        &serde_json::json!({ "refund": { "amount": 98 }, "order": "A", "priority": "high", "items": [1, 2] }),
    );
    let get = |p: &str| d.iter().find(|f| f.path == p).map(|f| f.verdict);
    assert_eq!(get("reason"), Some(FieldVerdict::Missing));
    assert_eq!(get("refund.amount"), Some(FieldVerdict::Different));
    assert_eq!(get("priority"), Some(FieldVerdict::Unexpected));
    assert_eq!(get("items[1]"), Some(FieldVerdict::Unexpected));
    assert_eq!(get("order"), Some(FieldVerdict::Same));
}

#[test]
fn expected_vs_actual_hides_matches_unless_asked_and_counts_them() {
    let all: Slot<bool> = slot();
    let kept = all.clone();
    let mut s = mount_sized(800, 500, move || {
        let a = *kept.get_or_init(|| Signal::new(false));
        expected_vs_actual(move || {
            ExpectedVsActualProps::new(
                serde_json::json!({ "intent": "refund", "order": "A-1" }),
                serde_json::json!({ "intent": "exchange", "order": "A-1" }),
            )
            .show_same(a.get())
        })
    });
    assert_eq!(count(&s, "expected-vs-actual-row"), 1);
    assert_eq!(plain(text_in(&s, "expected-vs-actual-verdict")), "1 of 2 fields differ");
    assert_eq!(
        plain(text_in(&s, "expected-vs-actual-hidden")),
        "1 matching field hidden"
    );
    assert!(shows(&s, "Different"));
    assert_eq!(with_role(&mut s, "RowHeader").len(), 1);
    let a = all.get().copied();
    act(&mut s, || {
        if let Some(a) = a {
            a.set(true);
        }
    });
    assert_eq!(count(&s, "expected-vs-actual-row"), 2);
    assert!(shows(&s, "Matches"));
    assert!(!has(&s, "expected-vs-actual-hidden"));
}

#[test]
fn expected_vs_actual_says_exact_match_and_compares_plain_text_as_one_value() {
    let s = mount(|| {
        expected_vs_actual(ExpectedVsActualProps::new(
            serde_json::json!({ "a": 1, "b": 2 }),
            serde_json::json!({ "b": 2, "a": 1 }),
        ))
    });
    assert_eq!(plain(text_in(&s, "expected-vs-actual-verdict")), "Exact match");
    assert_eq!(plain(text_in(&s, "expected-vs-actual-match")), "All 2 fields match.");
    let s = mount(|| expected_vs_actual(ExpectedVsActualProps::text("14 days", "30 days")));
    assert!(shows(&s, "(value)"));
    assert!(shows(&s, "\"14 days\"") && shows(&s, "\"30 days\""));
}

#[test]
fn expected_vs_actual_bounds_nesting_so_deep_input_still_compares() {
    let mut deep = serde_json::json!(1);
    for _ in 0..500 {
        deep = serde_json::json!({ "k": deep });
    }
    let d = compare_fields(&deep, &deep);
    assert_eq!(d.len(), 1);
    assert_eq!(d.first().map(|f| f.verdict), Some(FieldVerdict::Same));
}

// ---- Eval results table ----

fn result_rows() -> Vec<EvalRow> {
    let row = |id: &str, input: &str, now: f64, before: f64| {
        EvalRow::new(id, input)
            .output(Some(format!("answer {id}")))
            .scores(vec![("correct".into(), now)])
            .baseline(vec![("correct".into(), before)])
    };
    vec![
        row("a", "First case", 0.9, 0.8),
        row("b", "Second case", 0.5, 0.7),
        row("c", "Third case", 1.0, 1.0),
    ]
}

fn results() -> EvalResultsTableProps {
    EvalResultsTableProps::default()
        .scorers(vec![EvalScorer::new("correct", "Correct")])
        .rows(result_rows())
        .baseline_label(Some("v12".into()))
}

fn row_inputs(s: &gui::Scenario) -> Vec<String> {
    let all = texts(s);
    all.into_iter().filter(|t| t.ends_with(" case")).collect()
}

#[test]
fn eval_results_table_puts_regressions_first_with_a_count_and_says_so() {
    let s = mount_sized(900, 600, || eval_results_table(results()));
    assert_eq!(row_inputs(&s), vec!["Second case", "First case", "Third case"]);
    assert_eq!(count(&s, "eval-results-table-worse"), 1);
    assert!(shows(&s, "1 worse"));
    let t = plain(text_in(&s, "eval-results-table-summary"));
    assert_eq!(t, "3 cases  against v12, 1 regressed, regressions first");
    let s = mount_sized(900, 600, || eval_results_table(results().regressions_first(false)));
    assert_eq!(row_inputs(&s), vec!["First case", "Second case", "Third case"]);
}

#[test]
fn eval_results_table_header_shows_the_average_and_its_change() {
    let s = mount_sized(900, 600, || eval_results_table(results()));
    // Mean now 0.8, mean before 0.8333: -3.3 pts.
    let t = plain(text_in(&s, "eval-results-table-sort"));
    assert!(
        t.contains("Correct") && t.contains("80%") && t.contains("-3.3 pts"),
        "{t}"
    );
}

#[test]
fn eval_results_table_sorts_by_a_scorer_from_its_header_by_click_and_key() {
    let mut s = mount_sized(900, 600, || eval_results_table(results()));
    click(&mut s, "eval-results-table-sort");
    assert_eq!(row_inputs(&s), vec!["Third case", "First case", "Second case"]);
    let sorts = |s: &mut gui::Scenario| {
        with_role(s, "ColumnHeader")
            .into_iter()
            .filter_map(|h| h.sort)
            .collect::<Vec<_>>()
    };
    assert_eq!(sorts(&mut s), ["Descending"], "the header says the sort by aria-sort");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Sort by Correct"))
    );
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(row_inputs(&s), vec!["Second case", "First case", "Third case"]);
    assert_eq!(sorts(&mut s), ["Ascending"]);
    press(&mut s, gui::NamedKey::Space);
    assert!(sorts(&mut s).is_empty(), "back to the default order: no header sorts");
}

#[test]
fn eval_results_table_opens_a_row_in_place_by_key_and_reads_the_handler_live() {
    let calls = Rc::new(std::cell::Cell::new(0_u32));
    let seen = calls.clone();
    let mut s = mount_sized(900, 600, move || {
        eval_results_table(results().render_detail(move |r| {
            seen.set(seen.get().saturating_add(1));
            gui::IntoElement::into_element(gui::text(format!("detail of {}", r.id)))
        }))
    });
    assert!(!has(&s, "eval-results-table-detail"));
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert!(shows(&s, "detail of b"), "{:?}", texts(&s));
    assert!(heard(&mut s).iter().any(|h| h.expanded == Some(true)));
    press(&mut s, gui::NamedKey::Enter);
    assert!(!has(&s, "eval-results-table-detail"));
    assert!(calls.get() >= 1);
}

#[test]
fn eval_results_table_without_a_baseline_shows_scores_alone() {
    let s = mount_sized(900, 600, || {
        eval_results_table(
            EvalResultsTableProps::default()
                .scorers(vec![EvalScorer::new("correct", "Correct")])
                .rows(result_rows().into_iter().map(|r| r.baseline(Vec::new())).collect()),
        )
    });
    assert!(!texts(&s).iter().any(|t| t.contains("pts")));
    // Without a baseline nothing is known about regressions, so the summary does not claim there are none.
    assert_eq!(plain(text_in(&s, "eval-results-table-summary")).trim(), "3 cases");
}

#[test]
fn eval_results_table_builds_only_the_rows_in_view() {
    let s = mount_sized(900, 600, || {
        let rows = (0..5_000)
            .map(|i| EvalRow::new(format!("r{i}"), format!("Case {i}")).scores(vec![("correct".into(), 0.5)]))
            .collect();
        eval_results_table(
            EvalResultsTableProps::default()
                .scorers(vec![EvalScorer::new("correct", "Correct")])
                .rows(rows)
                .max_height(400.0),
        )
    });
    let n = count(&s, "eval-results-table-row");
    assert!(n > 0 && n < 60, "{n} rows built");
}

// ---- Dataset table ----

fn dataset() -> Vec<DatasetRow> {
    vec![
        DatasetRow::new("a", "Refund window?", "21 days").split(DatasetSplit::Test),
        DatasetRow::new("b", "Change address?", "No").split(DatasetSplit::Train),
        DatasetRow::new("row-3", "Two charges?", "A hold").split(DatasetSplit::Train),
    ]
}

#[test]
fn dataset_table_counts_each_split_and_filters_to_one() {
    let mut s = mount_sized(900, 600, || {
        dataset_table(DatasetTableProps::default().default_rows(dataset()))
    });
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    for n in ["All, 3", "Train, 2", "Test, 1", "Holdout, 0"] {
        assert!(names.iter().any(|l| l == n), "{n} in {names:?}");
    }
    assert_eq!(count(&s, "dataset-table-row"), 3);
    // Train is the second filter chip.
    let chips: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("dataset-table-split-filter"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let train = chips.get(1).copied().unwrap_or_default();
    s.click(train.x + train.width / 2.0, train.y + train.height / 2.0);
    ok(s.settle());
    assert_eq!(count(&s, "dataset-table-row"), 2);
}

#[test]
fn dataset_table_names_each_field_by_column_and_row() {
    let mut s = mount_sized(900, 600, || {
        dataset_table(DatasetTableProps::default().default_rows(dataset()))
    });
    let labels: Vec<String> = heard(&mut s).into_iter().filter_map(|h| h.label).collect();
    for n in ["Input, row 1", "Expected, row 2", "Tags, row 3", "Split, row 1"] {
        assert!(labels.iter().any(|l| l == n), "{n} in {labels:?}");
    }
}

#[test]
fn dataset_table_edits_in_place_and_reports_every_row_once_per_edit() {
    let told: Rc<std::cell::RefCell<Vec<Vec<DatasetRow>>>> = Rc::default();
    let seen = told.clone();
    let mut s = mount_sized(900, 600, move || {
        dataset_table(
            DatasetTableProps::default()
                .default_rows(dataset())
                .on_rows_change(move |rows| seen.borrow_mut().push(rows)),
        )
    });
    click(&mut s, "dataset-table-input");
    type_text(&mut s, "!");
    let last = told.borrow().last().cloned().unwrap_or_default();
    assert_eq!(last.len(), 3, "{:?}", texts(&s));
    assert_eq!(last.first().map(|r| r.input.as_str()), Some("Refund window?!"));
    assert_eq!(told.borrow().len(), 1);
}

#[test]
fn dataset_table_adds_a_row_with_an_id_no_row_has_and_in_the_filtered_split() {
    let told: Rc<std::cell::RefCell<Vec<DatasetRow>>> = Rc::default();
    let seen = told.clone();
    let mut s = mount_sized(900, 600, move || {
        dataset_table(
            DatasetTableProps::default()
                .default_rows(dataset())
                .on_rows_change(move |rows| *seen.borrow_mut() = rows),
        )
    });
    click(&mut s, "dataset-table-add");
    let rows = told.borrow().clone();
    assert_eq!(rows.len(), 4);
    let new = rows.last().cloned().unwrap_or_default();
    assert!(
        new.id != "row-3" && !dataset().iter().any(|r| r.id == new.id),
        "{}",
        new.id
    );
    assert_eq!(count(&s, "dataset-table-row"), 4);
}

#[test]
fn dataset_table_follows_controlled_rows_and_shows_the_empty_state() {
    let rows: Slot<Vec<DatasetRow>> = slot();
    let kept = rows.clone();
    let mut s = mount_sized(900, 600, move || {
        let r = *kept.get_or_init(|| Signal::new(Vec::new()));
        dataset_table(move || DatasetTableProps::default().rows(Some(r.get())).on_import(|| {}))
    });
    assert!(has(&s, "dataset-table-empty"));
    assert!(has(&s, "dataset-table-import"));
    let r = rows.get().copied();
    act(&mut s, || {
        if let Some(r) = r {
            r.set(dataset());
        }
    });
    assert_eq!(count(&s, "dataset-table-row"), 3);
    // Controlled: adding a row the owner ignores leaves the rows as the owner holds them.
    click(&mut s, "dataset-table-add");
    assert_eq!(count(&s, "dataset-table-row"), 3);
}

#[test]
fn dataset_table_import_calls_the_handler_the_props_hold_now() {
    let which: Slot<u32> = slot();
    let kept = which.clone();
    let hits = Rc::new(std::cell::Cell::new((0_u32, 0_u32)));
    let seen = hits.clone();
    let mut s = mount_sized(900, 600, move || {
        let w = *kept.get_or_init(|| Signal::new(0));
        dataset_table(move || {
            let seen = seen.clone();
            let first = w.get() == 0;
            DatasetTableProps::default().on_import(move || {
                let (a, b) = seen.get();
                seen.set(if first {
                    (a.saturating_add(1), b)
                } else {
                    (a, b.saturating_add(1))
                });
            })
        })
    });
    let w = which.get().copied();
    act(&mut s, || {
        if let Some(w) = w {
            w.set(1);
        }
    });
    click(&mut s, "dataset-table-import");
    assert_eq!(hits.get(), (0, 1));
}

#[test]
fn dataset_table_parses_jsonl_and_csv_with_quotes_and_fresh_ids() {
    let rows = parse_dataset(
        "{\"input\":\"a\",\"expected\":\"b\",\"tags\":[\"x\"],\"split\":\"test\"}\n\n{\"id\":\"row-1\",\"input\":\"c\",\"output\":\"d\"}",
    )
    .unwrap_or_default();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows.first().map(|r| (r.split, r.tags.clone())),
        Some((DatasetSplit::Test, vec!["x".to_owned()]))
    );
    assert!(
        rows.first().is_some_and(|r| r.id != "row-1"),
        "a fresh id never repeats a given one"
    );
    let csv = "input,expected,tags,split\n\"Hello, \"\"world\"\"\",\"line one\nline two\",\"a, b\",holdout\n";
    let rows = parse_dataset(csv).unwrap_or_default();
    assert_eq!(rows.len(), 1);
    let r = rows.first().cloned().unwrap_or_default();
    assert_eq!(r.input, "Hello, \"world\"");
    assert_eq!(r.expected, "line one\nline two");
    assert_eq!(r.tags, vec!["a".to_owned(), "b".to_owned()]);
    assert_eq!(r.split, DatasetSplit::Holdout);
    assert!(parse_dataset("name\nx").is_err(), "no input column");
    assert_eq!(parse_dataset("{\"input\":1}\n[1]").map_err(|e| e.line), Err(2));
}

// ---- Leaderboard ----

fn board_entries() -> Vec<LeaderboardEntry> {
    let e = |id: &str, s: f64, m: f64, prev: Option<usize>| {
        LeaderboardEntry::new(id, format!("Model {id}"))
            .scores(vec![
                ("all".into(), LeaderboardScore::pm(s, m)),
                ("code".into(), LeaderboardScore::pm(1.0 - s, m)),
            ])
            .previous_rank(prev.map(|p| vec![("all".to_owned(), p)]).unwrap_or_default())
    };
    vec![
        e("a", 0.781, 0.017, Some(2)),
        e("b", 0.774, 0.018, Some(1)),
        e("c", 0.746, 0.019, None),
        e("d", 0.738, 0.024, Some(4)),
        e("e", 0.702, 0.020, Some(3)),
    ]
}

fn board() -> LeaderboardProps {
    LeaderboardProps::default().entries(board_entries()).tasks(vec![
        LeaderboardTask::new("all", "Overall"),
        LeaderboardTask::new("code", "Code"),
    ])
}

#[test]
fn leaderboard_ranks_honestly_so_overlapping_models_share_a_rank() {
    let r = rank_entries(&board_entries(), "all");
    let ranks: Vec<(String, usize)> = r.iter().map(|x| (x.id.clone(), x.rank)).collect();
    assert_eq!(
        ranks,
        vec![
            ("a".to_owned(), 1),
            ("b".to_owned(), 1),
            ("c".to_owned(), 1),
            ("d".to_owned(), 2),
            ("e".to_owned(), 4)
        ]
    );
    assert!(r.first().is_some_and(|x| x.tied));
    assert!(r.last().is_some_and(|x| !x.tied));
}

#[test]
fn leaderboard_names_each_row_in_full_and_says_who_ties_for_first() {
    let mut s = mount_sized(1000, 700, || leaderboard(board()));
    assert_eq!(count(&s, "leaderboard-row"), 5);
    let t = plain(text_in(&s, "leaderboard-summary"));
    assert!(t.contains("5 models") && t.contains("3 tied for first"), "{t}");
    let rows: Vec<String> = with_role(&mut s, "Row").into_iter().filter_map(|h| h.label).collect();
    assert!(
        rows.iter()
            .any(|l| l == "Rank 1, tied, Model a, 78.1 ±1.7, overlaps 2, up 1"),
        "{rows:?}"
    );
    assert!(
        rows.iter()
            .any(|l| l.starts_with("Rank 1, tied, Model c") && l.ends_with("new")),
        "{rows:?}"
    );
    assert!(
        rows.iter()
            .any(|l| l.starts_with("Rank 4, Model e") && l.ends_with("down 1")),
        "{rows:?}"
    );
    // The rank shows once per group: the three tied for first print one "1".
    let ranks: Vec<String> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("leaderboard-rank"))
        .filter_map(|n| match &n.content {
            gui::layout::Content::Text { content, .. } => Some(content.to_string()),
            _ => None,
        })
        .filter(|t| !t.is_empty())
        .collect();
    assert_eq!(ranks.first().map(String::as_str), Some("1"), "{ranks:?}");
    assert_eq!(ranks.iter().filter(|t| *t == "1").count(), 1, "{ranks:?}");
}

#[test]
fn leaderboard_focusing_a_row_drops_its_band_and_counts_overlaps() {
    let mut s = mount_sized(1000, 700, || leaderboard(board()));
    assert!(!has(&s, "leaderboard-band"));
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    assert!(has(&s, "leaderboard-band"), "focus shows the band");
    let t = plain(text_in(&s, "leaderboard-footer"));
    assert!(t.contains("overlaps"), "{t}");
}

#[test]
fn leaderboard_switches_tasks_by_arrow_keys_and_tells_the_app() {
    let told: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let seen = told.clone();
    let mut s = mount_sized(1000, 700, move || {
        leaderboard(board().on_task_change(move |t| seen.borrow_mut().push(t)))
    });
    let first = texts(&s).iter().position(|t| t == "Model a");
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(told.borrow().as_slice(), ["code".to_owned()]);
    // On Code the order turns over: e leads.
    let t = texts(&s);
    let a = t.iter().position(|x| x == "Model a");
    let e = t.iter().position(|x| x == "Model e");
    assert!(e < a, "{t:?}");
    assert!(first.is_some());
}

#[test]
fn leaderboard_tabs_rove_so_focus_follows_the_arrow_and_tab_leaves_the_list() {
    let told: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let seen = told.clone();
    let mut s = mount_sized(1000, 700, move || {
        leaderboard(board().on_task_change(move |t| seen.borrow_mut().push(t)))
    });
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowRight);
    // Focus moved to Code with the selection, and Overall is no tab stop: Tab leaves the tab list, so the next
    // ArrowLeft lands outside it and changes no task.
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowLeft);
    assert_eq!(told.borrow().as_slice(), ["code".to_owned()]);
}

#[test]
fn leaderboard_shows_loading_empty_error_and_who_was_not_run() {
    let s = mount_sized(1000, 700, || leaderboard(board().loading(true)));
    assert!(has(&s, "leaderboard-loading"));
    let hits = Rc::new(std::cell::Cell::new(0_u32));
    let seen = hits.clone();
    let mut s = mount_sized(1000, 700, move || {
        leaderboard(
            board()
                .error(Some("Run still scoring".into()))
                .on_retry(move || seen.set(seen.get().saturating_add(1))),
        )
    });
    assert!(shows(&s, "Run still scoring"));
    click(&mut s, "leaderboard-retry");
    assert_eq!(hits.get(), 1);
    let s = mount_sized(1000, 700, || {
        leaderboard(LeaderboardProps::default().tasks(vec![LeaderboardTask::new("v", "Vision")]))
    });
    assert!(has(&s, "leaderboard-empty"));
    let s = mount_sized(1000, 700, || {
        let mut e = board_entries();
        e.push(LeaderboardEntry::new("z", "Model z"));
        leaderboard(board().entries(e))
    });
    assert_eq!(plain(text_in(&s, "leaderboard-not-run")), "Not run: Model z");
}

// ---- Confusion matrix ----

fn intents() -> ConfusionMatrixProps {
    ConfusionMatrixProps::new(
        vec!["Refund".into(), "Exchange".into(), "Other".into()],
        vec![vec![80, 15, 5], vec![10, 85, 5], vec![0, 2, 48]],
    )
    .examples(vec![(
        (0, 1),
        vec![ConfusionExample::new("x", "Money back please").confidence(Some(0.58))],
    )])
}

#[test]
fn confusion_matrix_names_accuracy_and_the_worst_confusion() {
    let s = mount_sized(900, 700, || confusion_matrix(intents()));
    let t = plain(text_in(&s, "confusion-matrix-summary"));
    assert!(
        t.contains("85.2% accuracy") && t.contains("on 250 cases, 3 classes"),
        "{t}"
    );
    assert!(shows(&s, "Refund read as Exchange"));
    assert!(shows(&s, "(15 cases, 15% of Refund)"));
    assert_eq!(count(&s, "confusion-matrix-cell"), 9);
}

#[test]
fn confusion_matrix_names_every_cell_in_full() {
    let mut s = mount_sized(900, 700, || confusion_matrix(intents()));
    let labels: Vec<String> = with_role(&mut s, "Cell").into_iter().filter_map(|h| h.label).collect();
    assert!(
        labels
            .iter()
            .any(|l| l == "Actual Refund, predicted Exchange: 15 cases, 15% of actual, incorrect"),
        "{labels:?}"
    );
    assert!(
        labels
            .iter()
            .any(|l| l == "Actual Other, predicted Other: 48 cases, 96% of actual, correct")
    );
}

#[test]
fn confusion_matrix_walks_by_arrows_and_opens_cases_with_enter_and_closes_with_escape() {
    let mut s = mount_sized(900, 700, || confusion_matrix(intents()));
    // Tab past the three normalize options and the most-confused link to the grid's one stop.
    for _ in 0..5 {
        press(&mut s, gui::NamedKey::Tab);
    }
    let name = |s: &mut gui::Scenario| {
        with_role(s, "Grid")
            .into_iter()
            .find_map(|h| h.label)
            .unwrap_or_default()
    };
    assert!(
        name(&mut s).starts_with("Actual Refund, predicted Refund"),
        "{}",
        name(&mut s)
    );
    press(&mut s, gui::NamedKey::ArrowRight);
    assert!(
        name(&mut s).starts_with("Actual Refund, predicted Exchange"),
        "{}",
        name(&mut s)
    );
    press(&mut s, gui::NamedKey::End);
    assert!(name(&mut s).starts_with("Actual Refund, predicted Other"));
    press(&mut s, gui::NamedKey::Home);
    press(&mut s, gui::NamedKey::ArrowRight);
    press(&mut s, gui::NamedKey::Enter);
    assert!(has(&s, "confusion-matrix-drill"));
    assert!(shows(&s, "Money back please") && shows(&s, "58% sure"));
    let t = plain(text_in(&s, "confusion-matrix-drill-title"));
    assert!(
        t.contains("15 cases") && t.contains("labeled Refund, predicted Exchange, showing 1"),
        "{t}"
    );
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "confusion-matrix-drill"));
}

#[test]
fn confusion_matrix_switches_to_recall_and_precision_and_tells_the_app() {
    let told: Rc<std::cell::RefCell<Vec<ConfusionNormalize>>> = Rc::default();
    let seen = told.clone();
    let mut s = mount_sized(900, 700, move || {
        confusion_matrix(intents().on_normalize_change(move |n| seen.borrow_mut().push(n)))
    });
    assert!(shows(&s, "15"));
    let opts: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("confusion-matrix-normalize-option"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let precision = opts.get(2).copied().unwrap_or_default();
    s.click(
        precision.x + precision.width / 2.0,
        precision.y + precision.height / 2.0,
    );
    ok(s.settle());
    assert_eq!(told.borrow().as_slice(), [ConfusionNormalize::Precision]);
    // Refund predicted 90 times, 80 right: 88.9%.
    assert!(shows(&s, "88.9%"), "{:?}", texts(&s));
}

#[test]
fn confusion_matrix_clicking_a_cell_drills_and_a_controlled_selection_rules() {
    let sel: Slot<Option<(usize, usize)>> = slot();
    let kept = sel.clone();
    let mut s = mount_sized(900, 700, move || {
        let v = *kept.get_or_init(|| Signal::new(None));
        confusion_matrix(move || intents().selected(v.get()))
    });
    click(&mut s, "confusion-matrix-most-confused");
    assert!(
        !has(&s, "confusion-matrix-drill"),
        "controlled: the owner did not take it"
    );
    let v = sel.get().copied();
    act(&mut s, || {
        if let Some(v) = v {
            v.set(Some((2, 1)));
        }
    });
    assert!(has(&s, "confusion-matrix-drill"));
    assert!(shows(&s, "No cases were attached to this cell."));
}

#[test]
fn confusion_matrix_shows_loading_empty_and_error_with_retry() {
    let s = mount_sized(900, 700, || {
        confusion_matrix(ConfusionMatrixProps::default().loading(true))
    });
    assert!(has(&s, "confusion-matrix-loading"));
    let s = mount_sized(900, 700, || confusion_matrix(ConfusionMatrixProps::default()));
    assert!(has(&s, "confusion-matrix-empty"));
    let hits = Rc::new(std::cell::Cell::new(0_u32));
    let seen = hits.clone();
    let mut s = mount_sized(900, 700, move || {
        confusion_matrix(
            ConfusionMatrixProps::default()
                .error(Some("Some cases have no label".into()))
                .on_retry(move || seen.set(seen.get().saturating_add(1))),
        )
    });
    click(&mut s, "confusion-matrix-retry");
    assert_eq!(hits.get(), 1);
}

// ---- Calibration chart ----

fn calib() -> Vec<CalibrationBin> {
    vec![
        CalibrationBin::new(0.5, 0.6, 0.55, 0.55, 100),
        CalibrationBin::new(0.6, 0.7, 0.65, 0.55, 100),
        CalibrationBin::new(0.9, 1.0, 0.95, 0.75, 10),
    ]
}

#[test]
fn calibration_chart_bins_predictions_and_computes_errors() {
    let preds = [(0.05, false), (0.15, true), (0.95, true), (0.95, false), (1.0, true)];
    let b = bin_predictions(&preds, 10);
    assert_eq!(b.len(), 3);
    let top = b.last().copied().unwrap_or_default();
    assert_eq!(top.count, 3, "a confidence of 1 falls in the top bin");
    assert!((top.accuracy - 2.0 / 3.0).abs() < 1e-9);
    // (100*0 + 100*0.1 + 10*0.2) / 210
    let ece = expected_calibration_error(&calib()).unwrap_or_default();
    assert!((ece - 12.0 / 210.0).abs() < 1e-9, "{ece}");
    let mce = max_calibration_error(&calib()).unwrap_or_default();
    assert!((mce - 0.2).abs() < 1e-9, "{mce}");
    assert_eq!(expected_calibration_error(&[]), None);
}

#[test]
fn calibration_chart_reads_each_bin_by_tab_with_a_warning_when_thin() {
    let mut s = mount_sized(800, 800, || {
        calibration_chart(CalibrationChartProps::default().series(vec![CalibrationSeries::new("m", "Model", calib())]))
    });
    assert_eq!(count(&s, "calibration-chart-bin"), 3);
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        names
            .iter()
            .any(|l| l
                == "60% to 70% confidence: 100 cases, mean confidence 65%, accuracy 55%, overconfident by 10 points"),
        "{names:?}"
    );
    assert!(
        names
            .iter()
            .any(|l| l.starts_with("90% to 100%") && l.ends_with("too few cases to trust")),
        "{names:?}"
    );
    // Tab past the table toggle to the first bin: the readout follows.
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    let r = plain(text_in(&s, "calibration-chart-readout"));
    assert!(r.starts_with("50% to 60% confidence"), "{r}");
}

#[test]
fn calibration_chart_names_the_error_in_the_image_and_compares_a_second_series() {
    let mut s = mount_sized(800, 800, || {
        calibration_chart(CalibrationChartProps::default().title("QA".into()).series(vec![
            CalibrationSeries::new("m", "Model", calib()),
            CalibrationSeries::new(
                "s",
                "After scaling",
                vec![CalibrationBin::new(0.5, 0.6, 0.55, 0.54, 100)],
            ),
        ]))
    });
    let img = with_role(&mut s, "Image");
    let label = img.iter().find_map(|h| h.label.clone()).unwrap_or_default();
    assert!(label.contains("ECE") && label.contains("5.7%"), "{label}");
    let head = plain(text_in(&s, "calibration-chart-headline"));
    assert!(head.contains("5.7%") && head.contains("After scaling: 1%"), "{head}");
    assert!(plain(text_in(&s, "calibration-chart")).contains("Overconfident from 60% confidence up. 210 cases."));
}

#[test]
fn calibration_chart_shows_loading_empty_and_error_and_follows_its_props() {
    let s = mount_sized(800, 800, || {
        calibration_chart(CalibrationChartProps::default().loading(true))
    });
    assert!(has(&s, "calibration-chart-loading"));
    let variant: Slot<bool> = slot();
    let kept = variant.clone();
    let mut s = mount_sized(800, 800, move || {
        let v = *kept.get_or_init(|| Signal::new(false));
        calibration_chart(move || {
            if v.get() {
                CalibrationChartProps::default().series(vec![CalibrationSeries::new("m", "Model", calib())])
            } else {
                CalibrationChartProps::default()
            }
        })
    });
    assert!(has(&s, "calibration-chart-empty"));
    let v = variant.get().copied();
    act(&mut s, || {
        if let Some(v) = v {
            v.set(true);
        }
    });
    assert_eq!(count(&s, "calibration-chart-bin"), 3);
    let hits = Rc::new(std::cell::Cell::new(0_u32));
    let seen = hits.clone();
    let mut s = mount_sized(800, 800, move || {
        calibration_chart(
            CalibrationChartProps::default()
                .error(Some("No confidence field".into()))
                .on_retry(move || seen.set(seen.get().saturating_add(1))),
        )
    });
    click(&mut s, "calibration-chart-retry");
    assert_eq!(hits.get(), 1);
}

// ---- r2 regressions ----

#[test]
fn expected_vs_actual_keeps_a_dotted_key_apart_from_a_nested_path() {
    let json = |s: &str| serde_json::from_str::<chatcn::Json>(s).unwrap_or_default();
    let d = compare_fields(&json(r#"{"user.name":"Ada"}"#), &json(r#"{"user":{"name":"Ada"}}"#));
    let got: Vec<(String, FieldVerdict)> = d.iter().map(|f| (f.path.clone(), f.verdict)).collect();
    assert_eq!(
        got,
        vec![
            ("[\"user.name\"]".to_owned(), FieldVerdict::Missing),
            ("user.name".to_owned(), FieldVerdict::Unexpected),
        ]
    );
    // A key that looks like an index is not the index.
    let d = compare_fields(&json(r#"{"a":{"[0]":1}}"#), &json(r#"{"a":[1]}"#));
    assert!(d.iter().all(|f| f.verdict != FieldVerdict::Same), "{d:?}");
    // Integers past 2^53 compare exactly.
    let d = compare_fields(&json(r#"{"n":9007199254740993}"#), &json(r#"{"n":9007199254740992}"#));
    assert_eq!(d.first().map(|f| f.verdict), Some(FieldVerdict::Different));
}

#[test]
fn dataset_table_keeps_rows_with_a_repeated_id_apart() {
    let rows =
        parse_dataset("{\"id\":\"x\",\"input\":\"first\"}\n{\"id\":\"x\",\"input\":\"second\"}").unwrap_or_default();
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.first() == Some(&"x") && ids.get(1) != Some(&"x"), "{ids:?}");
    // Rows an app hands over with one id twice still read as two rows.
    let mut s = mount_sized(900, 600, || {
        dataset_table(DatasetTableProps::default().default_rows(vec![
            DatasetRow::new("a", "first", "x"),
            DatasetRow::new("a", "second", "y"),
        ]))
    });
    let labels: Vec<String> = heard(&mut s).into_iter().filter_map(|h| h.label).collect();
    assert!(
        labels.iter().any(|l| l == "Input, row 1") && labels.iter().any(|l| l == "Input, row 2"),
        "{labels:?}"
    );
}

/// Mounts `view` with an error and a retry count. The app answers each retry with the same error (ordinary: the cause
/// is not fixed yet), and every press must still reach it: Retry never goes dead on a repeated answer.
fn retries_reach_an_app_that_answers_the_same(
    name: &str,
    view: fn(Signal<Option<String>>, Rc<std::cell::Cell<u32>>) -> gui::Element,
) {
    let error = Signal::new(Some("Failed".to_owned()));
    let hits = Rc::new(std::cell::Cell::new(0_u32));
    let h = hits.clone();
    let mut s = mount_sized(1000, 800, move || view(error, h));
    for n in 1..=3_u32 {
        click(&mut s, name);
        act(&mut s, || error.set(Some("Failed".to_owned())));
        assert_eq!(hits.get(), n, "{name}");
    }
}

#[test]
fn retry_buttons_reach_an_app_that_answers_with_the_same_error() {
    retries_reach_an_app_that_answers_the_same("leaderboard-retry", |e, h| {
        leaderboard(move || {
            let h = h.clone();
            board()
                .error(e.get())
                .on_retry(move || h.set(h.get().saturating_add(1)))
        })
    });
    retries_reach_an_app_that_answers_the_same("confusion-matrix-retry", |e, h| {
        confusion_matrix(move || {
            let h = h.clone();
            ConfusionMatrixProps::default()
                .error(e.get())
                .on_retry(move || h.set(h.get().saturating_add(1)))
        })
    });
    retries_reach_an_app_that_answers_the_same("calibration-chart-retry", |e, h| {
        calibration_chart(move || {
            let h = h.clone();
            CalibrationChartProps::default()
                .error(e.get())
                .on_retry(move || h.set(h.get().saturating_add(1)))
        })
    });
}

#[test]
fn calibration_bins_put_a_confidence_on_a_bin_edge_in_the_upper_bin() {
    let bins = bin_predictions(&[(0.3, true), (0.6, true), (0.7, true)], 10);
    let lows: Vec<String> = bins.iter().map(|b| format!("{:.1}", b.lo)).collect();
    assert_eq!(lows, vec!["0.3", "0.6", "0.7"]);
    // A huge bin count is capped instead of allocating a bin per step.
    assert_eq!(bin_predictions(&[(0.5, true)], usize::MAX).len(), 1);
}
