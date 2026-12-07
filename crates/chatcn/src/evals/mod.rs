//! Evals: the elements of chatcn's Evals category, laid out as [`crate::composer`] is. Callers write
//! `chatcn::evals::confusion_matrix(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

// Scores and runs: confusion matrix, calibration, leaderboard, score delta, results, summary, progress, datasets,
// expected against actual.
pub(crate) mod scores_parts;
pub use scores_parts::{ScoreDirection, ScoreFormat, ScoreKind};
mod score_delta;
pub use score_delta::{
    ScoreDeltaCompareProps, ScoreDeltaCompareRow, ScoreDeltaProps, ScoreDeltaSize, ScoreDeltaTileProps, score_delta,
    score_delta_compare, score_delta_tile,
};
mod experiment_summary;
pub use experiment_summary::{ExperimentSummaryProps, SummaryMetric, experiment_summary};
mod eval_run_progress;
pub use eval_run_progress::{
    EvalCase, EvalRunProgressProps, EvalRunVariant, EvalSuiteRingProps, EvalTally, eval_run_progress, eval_suite_ring,
};
mod expected_vs_actual;
pub use expected_vs_actual::{ExpectedVsActualProps, FieldDiff, FieldVerdict, compare_fields, expected_vs_actual};
mod eval_results_table;
pub use eval_results_table::{EvalDetail, EvalResultsTableProps, EvalRow, EvalScorer, eval_results_table};
mod dataset_table;
pub use dataset_table::{DatasetParseError, DatasetRow, DatasetSplit, DatasetTableProps, dataset_table, parse_dataset};
mod leaderboard;
pub use leaderboard::{
    LeaderboardEntry, LeaderboardProps, LeaderboardScore, LeaderboardTask, RankedEntry, leaderboard, rank_entries,
};
mod confusion_matrix;
pub use confusion_matrix::{ConfusionExample, ConfusionMatrixProps, ConfusionNormalize, confusion_matrix};
mod calibration_chart;
pub use calibration_chart::{
    CalibrationBin, CalibrationChartProps, CalibrationSeries, CalibrationVariant, bin_predictions, calibration_chart,
    expected_calibration_error, max_calibration_error,
};

// Review and safety: review queue, pairwise vote, span annotator, judge rubric, red team, injection warning,
// prompt lint, context window map, sampling explainer.
mod review_parts;
mod review_queue;
pub use review_queue::{ReviewItem, ReviewLabel, ReviewQueueProps, review_queue};
mod pairwise_vote;
pub use pairwise_vote::{PairwiseChoice, PairwiseVoteProps, pairwise_vote};
mod span_annotator;
pub use span_annotator::{SpanAnnotation, SpanAnnotatorProps, SpanTag, span_annotator};
mod judge_rubric_editor;
pub use judge_rubric_editor::{
    CriterionGrade, JudgeRubricEditorProps, Rubric, RubricCriterion, RubricSample, RubricScale, RubricTest,
    judge_rubric_editor,
};
mod red_team_panel;
pub use red_team_panel::{
    RedTeamCategory, RedTeamFailure, RedTeamPanelProps, RedTeamSeverity, RedTeamSpeaker, RedTeamTurn, red_team_panel,
};
mod injection_warning;
pub use injection_warning::{
    InjectionSource, InjectionSourceKind, InjectionStatus, InjectionVariant, InjectionWarningProps, injection_warning,
};
mod prompt_lint;
pub use prompt_lint::{LintIssue, LintRule, LintSeverity, PromptLintProps, lint_prompt, prompt_lint};
mod context_window_map;
pub use context_window_map::{ContextCategory, ContextItem, ContextWindowMapProps, context_window_map};
mod sampling_explainer;
pub use sampling_explainer::{
    SampledChance, SamplingCandidate, SamplingExplainerProps, SamplingValue, entropy_bits, sample_distribution,
    sampling_explainer,
};

// Prompts and schemas: playground, variables, versions, diff, model compare, tool schema, schema builder,
// tokenizer, logprobs.
mod prompt_diff;
pub use prompt_diff::{
    DiffKind, PromptDiffPart, PromptDiffProps, PromptDiffStats, PromptDiffView, diff_prompts, diff_stats, prompt_diff,
};
mod tool_schema_builder;
pub use tool_schema_builder::{
    ToolDefinition, ToolIssue, ToolIssueLevel, ToolParam, ToolParamType, ToolSchemaBuilderProps, ToolSchemaView,
    to_parameters_schema, tool_issues, tool_schema_builder,
};
mod prompt_playground;
pub use prompt_playground::{
    PlaygroundMessage, PlaygroundModel, PlaygroundRequest, PlaygroundRole, PlaygroundRun, PlaygroundTool,
    PlaygroundValue, PromptPlaygroundProps, RunStatus, SaveVersion, playground_request, prompt_playground,
};
mod schema_builder;
pub use schema_builder::{
    OutputProblem, SchemaBuilderProps, SchemaField, SchemaFieldType, SchemaTab, example_for, schema_builder,
    to_json_schema, validate_output,
};
mod prompt_versions;
pub use prompt_versions::{Promote, PromptVersionEntry, PromptVersionsProps, prompt_versions};
mod model_compare;
pub use model_compare::{CompareColumn, CompareStatus, ModelCompareProps, model_compare};
mod prompt_variables;
pub use prompt_variables::{
    CountTokens, PromptVariableInfo, PromptVariablesProps, PromptVariablesView, prompt_variables,
};
mod tokenizer_view;
pub use tokenizer_view::{
    Encode, FixtureRules, TokenDisplay, TokenSpan, TokenTone, Tokenizer, TokenizerViewProps, fixture_tokenizer,
    tokenizer_view,
};
mod logprob_view;
pub use logprob_view::{
    LogprobStatus, LogprobToken, LogprobViewProps, logprob_summary, logprob_unscored, logprob_view,
};
