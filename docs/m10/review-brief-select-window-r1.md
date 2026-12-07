# Review brief: SELECT-WINDOW r1 (port lane)

This is the single Codex review for the port lane (cap 2). Report IMPORTANT findings only.

## Canonical design

The canonical design is **D253** in docs/m10/design-2026-12-07-select-window.md. D254 supersedes only the item-aligned
second placement of D253 §1, and that wiring waits on the LIST-ANCHOR engine API. The engineer's report is
docs/m10/handoff-select-window.md, and its claimed files are listed under `guard.py status`.

Two repros stay `#[ignore]`d on purpose, and they are not findings:

- the set size after a dormant wake (issue 680);
- item-aligned placement at row 9000 (issue 681).

Both are owned by the LIST-ANCHOR engine task.

## Claims

- The Select and Combobox options run through `virtual_each_in`, with lazy body builders and focus on the listbox.
- The binding counts are:

  | Action | Bindings at n=1,000 and n=10,000 |
  |---|---|
  | Open | 3 |
  | Close | 3 |
  | Option mount | 539 |

  Setups and unmounts do not rise. The baseline was 5 for open and close, and 4,005 and 40,005 for mount.
- The a11y snapshot changes to the listbox active descendant, with set positions counted over the full n.
- 62 filtered tests pass, both plain and cold. All three Select verdict demos score 100.

## Look at

1. **Behaviour parity with the old mounted list.** Check these cases:
   - typeahead reaching unmounted options;
   - Home and End, PageUp and PageDown;
   - a selected option far down the list when the Select opens;
   - group labels and separators;
   - disabled options;
   - form value;
   - Combobox filtering;
   - calendar month and year selects.
2. **A11y.** Check the active descendant, the selected state and the labels. Set positions are 680 and are excluded.
3. **No per-row work on open or close, and no remount that loses state.**
4. **Callers.** Check the docs pages and button_group for semantics that changed silently.

## Rules

- This review is read-only.
- Put PoCs in `crates/shadcn/tests/poc_sw_cx.rs` and delete the file afterwards.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-SW-cx`.
- Run filtered tests only, both plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a PoC that you ran.
- Report PASS or FAIL with a short list of findings.
