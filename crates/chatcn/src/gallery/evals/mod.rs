//! Evals pages. One `pub mod` and one `PAGES` line per element.

use crate::gallery::Page;

// Scores and runs.
pub mod calibration_chart;
pub mod confusion_matrix;
pub mod dataset_table;
pub mod eval_results_table;
pub mod eval_run_progress;
pub mod expected_vs_actual;
pub mod experiment_summary;
pub mod leaderboard;
pub mod score_delta;

// Review and safety.
pub mod context_window_map;
pub mod injection_warning;
pub mod judge_rubric_editor;
pub mod pairwise_vote;
pub mod prompt_lint;
pub mod red_team_panel;
pub mod review_queue;
pub mod sampling_explainer;
pub mod span_annotator;

// Prompts and schemas.
pub mod logprob_view;
pub mod model_compare;
pub mod prompt_diff;
pub mod prompt_playground;
pub mod prompt_variables;
pub mod prompt_versions;
pub mod schema_builder;
pub mod tokenizer_view;
pub mod tool_schema_builder;

/// The built pages.
pub const PAGES: &[Page] = &[
    // Scores and runs.
    Page::new("score-delta", score_delta::render, score_delta::script),
    Page::new(
        "experiment-summary",
        experiment_summary::render,
        experiment_summary::script,
    ),
    Page::new(
        "eval-run-progress",
        eval_run_progress::render,
        eval_run_progress::script,
    ),
    Page::new(
        "expected-vs-actual",
        expected_vs_actual::render,
        expected_vs_actual::script,
    ),
    Page::new(
        "eval-results-table",
        eval_results_table::render,
        eval_results_table::script,
    ),
    Page::new("dataset-table", dataset_table::render, dataset_table::script),
    Page::new("leaderboard", leaderboard::render, leaderboard::script),
    Page::new("confusion-matrix", confusion_matrix::render, confusion_matrix::script),
    Page::new(
        "calibration-chart",
        calibration_chart::render,
        calibration_chart::script,
    ),
    // Review and safety.
    Page::new("review-queue", review_queue::render, review_queue::script),
    Page::new("pairwise-vote", pairwise_vote::render, pairwise_vote::script),
    Page::new("span-annotator", span_annotator::render, span_annotator::script),
    Page::new(
        "judge-rubric-editor",
        judge_rubric_editor::render,
        judge_rubric_editor::script,
    ),
    Page::new("red-team-panel", red_team_panel::render, red_team_panel::script),
    Page::new(
        "injection-warning",
        injection_warning::render,
        injection_warning::script,
    ),
    Page::new("prompt-lint", prompt_lint::render, prompt_lint::script),
    Page::new(
        "context-window-map",
        context_window_map::render,
        context_window_map::script,
    ),
    Page::new(
        "sampling-explainer",
        sampling_explainer::render,
        sampling_explainer::script,
    ),
    // Prompts and schemas.
    Page::new("prompt-diff", prompt_diff::render, prompt_diff::script),
    Page::new("logprob-view", logprob_view::render, logprob_view::script),
    Page::new("tokenizer-view", tokenizer_view::render, tokenizer_view::script),
    Page::new("prompt-variables", prompt_variables::render, prompt_variables::script),
    Page::new("model-compare", model_compare::render, model_compare::script),
    Page::new("prompt-versions", prompt_versions::render, prompt_versions::script),
    Page::new(
        "tool-schema-builder",
        tool_schema_builder::render,
        tool_schema_builder::script,
    ),
    Page::new("schema-builder", schema_builder::render, schema_builder::script),
    Page::new(
        "prompt-playground",
        prompt_playground::render,
        prompt_playground::script,
    ),
];
