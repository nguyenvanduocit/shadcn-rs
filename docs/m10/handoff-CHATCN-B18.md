# CHATCN-B18 handoff

All three groups (Scores and runs, Review and safety, Prompts and schemas) were built by one engineer after the
pause; the earlier "paused before any code" note no longer holds.

## Scores and runs (9)

score-delta, experiment-summary, eval-run-progress, expected-vs-actual, eval-results-table, dataset-table,
leaderboard, confusion-matrix, calibration-chart. Tests in `tests/evals/scores.rs`, green plain and cold.

## Review and safety (9)

review-queue, pairwise-vote, span-annotator, judge-rubric-editor, red-team-panel, injection-warning, prompt-lint,
context-window-map, sampling-explainer. Shared helpers in `src/evals/review_parts.rs`. Tests in
`tests/evals/review.rs`.

## Prompts and schemas (9)

prompt-diff, logprob-view, tokenizer-view, prompt-variables, model-compare, prompt-versions, tool-schema-builder,
schema-builder, prompt-playground. Tests in `tests/evals/prompts.rs` (3 per element).

- prompt-versions reuses `prompt_diff` for its Changes pane. model-compare and the playground reuse
  `content::markdown`; the playground reuses `playground::{model_parameters, fill_template, template_variables}`.
- Async APIs from the React docs are shaped for run-once Rust: the playground's reply comes back through a `run`
  prop the app updates (`on_run` and `on_stop` ask), prompt-versions' `on_promote` and the playground's
  `on_save_version` return `Result` synchronously.
- Gaps filed as POST-RELEASE issues: no text-range geometry in text inputs (prompt-lint squiggles, prompt-variables
  highlighting), no aria-busy, no Scenario click with modifiers, no window-level keys, the injection sweep and
  calibration fade, buttons instead of popover menus for the baseline and Promote.

## Status at hand-back

See the engineer's final report for the last command results. The chatcn lib build was blocked at times by other
batches (knowledge `chunk_inspector.rs`), not by evals files.
