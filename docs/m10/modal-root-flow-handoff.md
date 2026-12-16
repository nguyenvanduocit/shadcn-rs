# MODAL-ROOT-FLOW handoff (cove: chatcn markdown +12 px)

MODAL-ROOT-FLOW is a port-lane task with a cap of 2. One review, from the Codex slot, filled by a fresh Claude
reviewer under D456, looks for IMPORTANT findings.

## Symptom

cove's devtools tree shows the problem in a chat message:
- `markdown-paragraph` is 506×24 at y=174.
- `markdown` is a 506×36 Div.
- `dialog` is a 506×0 Div at y=210.

So every chatcn message has 12 px of extra space under it.

`crates/chatcn/src/content/markdown.rs:294-306` builds a flex column with `gap(12.0)` and these children:
1. the blocks;
2. `announcer(...)`, which is absolute;
3. `confirm`, a `dialog(...)` built with `.open(asking)` and no trigger.

The gap before the 0-height `confirm` box makes the column 24 + 12.

## Cause

The layout engine follows CSS: a flex gap goes between adjacent in-flow items, whatever their size. Out-of-flow
(absolute) children get no gap, which is why the announcer adds nothing. Keep that rule; the Taffy fixtures and the
Chrome layout depend on it.

The defect is in shadcn's modal root. `ModalRoot::into_element` (`crates/shadcn/src/dialog.rs:257-272`) always emits
`div().named(name)` in flow, holding the trigger and a `show` of the panel. The panel itself presents on a layer.

In React, Radix `Dialog.Root` renders no DOM, and only `Dialog.Trigger` sits in flow. So with no trigger, or with a
trigger hidden by `trigger_when`, shadcn-rs leaves a box that React does not have. Every controlled dialog, sheet,
alert dialog and drawer placed in a gap container has this bug, not just chatcn's markdown.

## Fix direction (port lane; do not touch layout)

When the root has no shown trigger, it takes no place in the flow: an absolute root with no inset, which gives zero
size and no gap.

- Under `trigger_when`, this must follow the predicate reactively, so the root is in flow only while its trigger
  shows.
- With a shown trigger, layout is unchanged.
- The panel, the layer, focus return and dismissal are unchanged.

## Tests

Scenario tests, plain and with `GUI_COLD_CHECK=1`:
- A flex column with gap 12 holding a 24 px child and a controlled dialog lays out 24 tall.
- The same holds for the sheet, alert dialog and drawer.
- A `trigger_when` toggle moves the root into and out of flow: 24 tall, then 24 + 12 + trigger height.
- A dialog with a trigger keeps its layout.
- The controlled dialog still opens, shows its panel and closes.

Also add a chatcn markdown check: one paragraph gives a 24 px `markdown` box.

Keep the score from getting worse. Run verdict only on the demos this change touches, if any.

## Claims

- `crates/shadcn/src/dialog.rs`
- a new test file under `crates/shadcn/tests/`
- the chatcn markdown test file, if one is added

## Release

cove pins a commit hash. Report it after the merge and the push.

## r1 written (D471)

Written by reading, with no cargo run: `/Volumes/Build` is hung, so builds and tests run later and failures are
fixed forward.

- `ModalRoot::into_element` (`crates/shadcn/src/dialog.rs`): with no trigger the root is `Position::Absolute`
  (no inset: zero size, no gap). Under `trigger_when` its position is bound to the predicate: `Relative` while
  the trigger shows, `Absolute` otherwise. With a plain trigger the root is untouched. The panel, layer, focus
  return and dismissal paths are unchanged. Dialog, sheet, alert dialog and drawer all build through
  `modal_root`, so all four get the fix.
- Possible visual delta: a demo that places a trigger-less controlled modal in a gap container loses 12 px,
  as React does. Run verdict on any such demo when builds return.

Merge paths:
- `crates/shadcn/src/dialog.rs`
- `crates/shadcn/tests/modal_root_flow.rs` (new)
- `crates/chatcn/tests/it/markdown_flow.rs` (new, claimed)
- `crates/chatcn/tests/it/main.rs` (`mod markdown_flow;`)
- `docs/m10/modal-root-flow-handoff.md`

contract-tests (not run, D471; each plain and with `GUI_COLD_CHECK=1`):
- `cargo test -p shadcn --test modal_root_flow`: `a_controlled_{dialog,sheet,alert_dialog,drawer}_adds_no_gap`,
  `a_dialog_with_a_trigger_keeps_its_layout`, `trigger_when_moves_the_root_into_and_out_of_flow`,
  `a_controlled_dialog_opens_shows_its_panel_and_closes`
- `cargo test -p chatcn --features gallery --test it markdown_flow::`: `one_paragraph_gives_a_24_px_markdown_box`
- Also owed: `tools/check.sh <paths>`, `score.py`.
