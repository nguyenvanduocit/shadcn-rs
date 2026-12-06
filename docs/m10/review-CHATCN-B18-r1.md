# CHATCN-B18 r1 QA (Claude): FAIL, 7 IMPORTANT

Each IMPORTANT finding was reproduced in one repro file (`repro_b18.rs`, since deleted). All 7 failed both plain and
with `GUI_COLD_CHECK=1`. The batch's own suite passes: 106 plain and 106 cold. Line numbers are as of the review.

## IMPORTANT (fix all in r2, each with a test that fails without the fix)

1. **pairwise-vote: a new pair keeps the old vote and shows the new pair's model names before anyone votes.**
   - Code path: `pairwise_vote.rs:112-113` (the local vote is made once and never reset), then `:123` (`shown` = a vote
     exists).
   - Repro: vote A, then switch to pair 2. The names are visible and the result reads "Voted: A is better…".
   - Fix: key the uncontrolled vote by the pair (a, b and names) and clear it when the pair changes. Test: vote, change
     the pair, the names are hidden and the result is empty.
   - Same class, also fix: `span_annotator.rs:234-246`. Uncontrolled annotations and the selection carry over to a new
     `text`. Reset them when the text changes, or check each one against its quoted text.
2. **context-window-map: a zero limit reads as an empty window that is fine.**
   - Code path: `context_window_map.rs:163-169` returns 0, then `:202-210` sets the level to Fine.
   - Repro: limit 0 with 5,000 tokens shows "0%", "5,000 of 0 tokens" and no notice.
   - Fix: give an unknown limit its own state ("–", "No window size"), or treat used > 0 with limit 0 as Over. Test
     both.
3. **expected-vs-actual: a dotted key and a nested object fold into one path and read as Matches.**
   - Code path: `expected_vs_actual.rs:60-66` (`join` writes `a.b`), then `:69-84`, then `:117-121`.
   - Repro: `compare_fields({"user.name":"Ada"}, {"user":{"name":"Ada"}})` returns `[user.name Same]`.
   - Fix: compare on a structured path (`Vec<Seg>` of keys and indices) and only render it as text. Quote or escape
     keys that contain `.`, `[` or `]`. Test dotted keys and keys that look like indices.
4. **injection-warning: Allow once and Keep ignoring report on every press, and both can be reported for one pause.**
   - Code path: `injection_warning.rs:473-492`.
   - Repro: Paused, click Allow twice, then Ignore. Result: `["allow","allow","ignore"]`.
   - Fix: keep a per-pause `answered` flag that the first choice sets. Reset it only when `status` changes, as the B20
     gate does, and show both buttons as unavailable while it is set.
   - Same class, also fix: Playground Run (`prompt_playground.rs:419-427`), context-window Compact (`:525`), and the
     Retry buttons in leaderboard, calibration and red-team.
5. **dataset-table: imported rows with a repeated id both resolve to the first row.**
   - Code path: `dataset_table.rs:254-261` (`parse_dataset` keeps duplicate ids), then `:576-590` (lookup with `find`),
     and the `virtual_each` keys collide too.
   - Fix: in `parse_dataset`, give a repeated id a fresh id. In the table, key rows by `(id, repeat)` with
     `scores_parts::keys`/`by_key`.
6. **prompt-diff: two prompts of more than about 450 words diff as one whole swap.**
   - Code path: `prompt_diff.rs:99` (`CELLS = 1_000_000`), then `:107-109`.
   - Repro: two 600-word prompts that differ by one word give 2 parts: all 600 words removed and all 600 added.
     prompt-versions has the same problem.
   - Fix: trim the common prefix and suffix, then run a linear-space diff (Myers or Hirschberg). If any cap remains,
     apply it per line with a visible "diff too large" note. Test a 2,000-word prompt with one edit.
7. **logprob-view: a token with no finite logprob counts as certain in the perplexity.**
   - Code path: `logprob_view.rs:141-145` maps a non-finite logprob to 0.0, but `probability()` (`:53-59`) reads the
     same token as 0.
   - Repro: the perplexity of `[0.5]` is 2, and of `[0.5, -inf]` it is 1.414.
   - Fix: leave non-finite tokens out of both figures and show "1 token without a logprob", or show the perplexity as
     unknown. Use one rule for both figures.

## PLAUSIBLE (fix where cheap, else file)

- prompt-versions Undo of a first-time promotion (`was = None`, `:309-330`) changes the deployments locally and never
  calls `on_promote`. Undo also does not check that the environment still serves the promoted version.
- eval-results-table: a custom `render_detail` is built from a snapshot when the row opens (`:600-606`), so it does not
  follow a streamed output.
- leaderboard tabs: the arrow keys change the selected task but focus stays on the old tab. There is no roving
  tabindex, and the arrows are not mirrored right to left.
- red-team-panel: a category with nothing finished gets `rate() = 0` and sorts with the clean ones (`:176-179`,
  `:249-256`).

## NIT

- `bin_predictions` (`calibration_chart.rs:76-84`): a confidence of exactly 0.3, 0.6 or 0.7 lands in the lower bin.
  Use `floor(c*n)`. `vec![..; n]` with a caller-sized `n` can abort.
- `ScoreFormat::change` drops the prefix.
- The eval-results summary says "no regressions" when there is no baseline.
- `sample_distribution`: a NaN or infinite logit makes every chance NaN.
- JSON number equality goes through `as_f64`, so integers above 2^53 compare equal.

## Windowing

- dataset-table and eval-results-table use `virtual_each`: OK.
- leaderboard, the confusion matrix and the red-team list are fine with `each` at their sizes.
- logprob-view and tokenizer-view build one node per token. Acceptable for now; file it if 10k-token transcripts are a
  target.

Proposed new failure class: "flattened identity collision". A structured value is flattened into text or a
non-unique key, and two distinct things then compare equal (findings 3 and 5).
