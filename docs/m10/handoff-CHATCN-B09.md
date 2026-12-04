# Handoff CHATCN-B09 (Code 1), round 1: all 17 built, uncommitted

Claimed: `crates/chatcn/src/code`, `crates/chatcn/src/gallery/code`, `crates/chatcn/tests/code.rs`. In the shared
`crates/chatcn/src/gallery/mod.rs` only `pub mod code;` and the Code category entry were added.

## Done: element, gallery page, tests in tests/code.rs, all passing plain and with GUI_COLD_CHECK=1
- diff-viewer, changed-files, commit-card, file-tree, terminal, test-results, stack-trace, sandbox, preview-toolbar,
  environment-variables, package-info, schema-display, findings-report, ci-checks (first engineer).
- agent-commits (`code/agent_commits.rs`), request-inspector (`code/request_inspector.rs`, bodies through
  `content::json_viewer`), review-comment (`code/review_comment.rs`, reply field is the composer's `prompt_input`).
- `every_code_gallery_page_plays_its_script` plays all 17 Code pages, plain and cold.
- `code::glyphs` is private again; the unused `cpu` glyph was dropped.

## Known limits
- review-comment code lines are plain mono: shadcn's per-line tokenizer is `pub(super)` (issue filed,
  POST-RELEASE minor).
- Strings are not passed through `labels` for translation in package-info and schema-display; every string is
  English.

## Engine trap (GUI-SHOW-DEDUP)
A show or dynamic_view inside an `each` row goes stale when the row looks its data up in the props by id, or when
the each's items come from a Computed that re-ran to an equal list. Use `each` over the full items, read them
with `row.with_item`, and use plain closures instead of such Computeds.
