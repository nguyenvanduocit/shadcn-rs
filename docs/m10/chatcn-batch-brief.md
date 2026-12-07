# CHATCN-Bnn brief (shared by every batch)

Lane: port (D112), cap 2. Owner directive: the user, 2026-12-02 (D179). Binding: [chatcn-plan.md](chatcn-plan.md),
[chatcn-batch-guide.md](chatcn-batch-guide.md) (the recipe), D180–D184 in `docs/decisions.tsv`.

## Your batch

The rows of [chatcn-batches.tsv](chatcn-batches.tsv) whose `batch` column is your `Bnn`. Build every element in it, free
and Pro alike, to the guide's per-element standard: doc page, rendered previews (`references/chatcn-docs/previews/`),
and the token CSS are the sources; the three CHATCN-F elements (`send_button`, `thinking_indicator`, `tool_call`) are the
worked examples. If an element in your batch already exists (built by an earlier batch as a dependency), complete it
to the standard instead of duplicating it.

Elements that compose others (a block, a layout, a template) use the existing chatcn elements; if one they need is in a
later batch, build it to the standard in its own category file now and say so in your report.

## Working

- Claim your files: `python3 .claude/guard/guard.py claim CHATCN-Bnn <paths>` (your element files, your gallery page
  files, and the shared category `mod.rs`/test file you add lines to). Other CHATCN batches run beside you in other
  categories; in shared files add your lines, never reorder or rewrite others'.
- Do not edit `crates/gui`, `crates/primitives`, `crates/shadcn` (other tasks hold them). Gaps: `guard.py issue
  CHATCN-Bnn POST-RELEASE minor|long-term "<text>"`, then build with what exists.
- Go element by element: element, page, tests, green, then the next. Keep the tree compiling at every step; other
  batches build the same crate.
- If your context runs low before the batch is done, bring the tree to green and write
  `docs/m10/handoff-CHATCN-Bnn.md` (done elements, half-done ones with file:line, tests and their status), then stop.
- Edit with Edit/Write only. No stash/restore/reset/clean, no branches, no /tmp, no other target dir.
- Spawn no helper agents (at most 3 agents run at once across all batches). Never wait with `pgrep -f` loops: they
  match their own command line and never end. Wait for a command's own completion instead. Use `#[expect(lint,
  reason = ...)]`, never `#[allow]`.

## Checks before you report

The guide's command list for your category: build `--locked`, `--test it <category>::` plain and `GUI_COLD_CHECK=1`,
`--test it gallery::` plain and cold, clippy `-D warnings` on chatcn, rustfmt on your files only. Look at gallery shots of
your pages beside the preview PNGs. Failures in crates other tasks are editing are not yours; say which.

## Report

Per element: done or what is left, test names. Issues filed. Files touched. Command results. Do not commit.
