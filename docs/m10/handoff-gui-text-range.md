# Handoff: GUI-TEXT-RANGE

GUI-TEXT-RANGE is an engine-lane task with a cap of 3 rounds. It covers issues 588 and the geometry half of 608.

## Canonical design

The canonical design is **D258**, written up in docs/m10/design-2026-12-08-text-range.md. Treat the whole note as
the contract: the API, the validity rule, engine-drawn marks, cost, accessibility, failure cases, the referee, and the
generator and measure harness.

## Scope

**In scope** is the gui engine only.

**Out of scope:**
- chatcn callers (prompt_lint, prompt_variables, side_by_side_translate). They move to marks later in a port-lane
  follow-up. File one CHATCN issue for that when you are done.
- The internal-scroll textarea gutter, which the note lists under "Revisit when".

## Claims

The guard ledger is authoritative. LIST-ALIGN transferred `layout/mod.rs`, `layout/write.rs`, and
`docs/api/gui.txt` after commit `6c55c9c8`. The final integration also claims `effects.rs`,
`list/virtual_list.rs`, `reactive/mod.rs`, and `tools/api_closed_values.tsv`.

## Process

1. Write a research note at `docs/research-2026-12-08-text-range.md`. Keep it short and reuse the design note's
   citations.
2. Before writing the code, write red failure-class tests for every class the note lists, and show that they fail.
3. Build the independent AccessKit `bounding_boxes` referee, with a broken variant that it catches.
4. Extend the seeded layout generator with steps for edits, width changes, scrolling, IME composition and late marks.
5. Add the `TEXT-RANGE-MEASURE` harness to `tools/measures.txt`, but only once its test passes. Its counts are a
   steady frame of 0, and a caret blink that recomputes nothing.
6. For every cargo command, set `SHADCN_RS_AGENT=GUI-TEXT-RANGE`. Run only filtered tests, both plain and with
   `GUI_COLD_CHECK=1`. Then run `tools/check.sh <paths>`.
7. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

**Initial checkpoint, before the layout claim transfer.** The research note, bounded edit history, offset conversions, range
geometry over shared broken text pieces, mark draw path, AccessKit run splitting, and tests are in the claimed
paths. The retained layout still needs to wire these pieces into node resolution and ownership. Acting marks
also need their own path segment and the retained tree referee's support.

The guard transferred `layout/patch.rs` and the referee paths. Those changes now include the self-read
guard in resolution, construction of acting mark declarations, and a referee input for those declarations.
`layout/mod.rs`, `layout/write.rs`, and `docs/api/gui.txt` still belong to LIST-ALIGN. The acting-mark path
segment also needs an exhaustive-match update in `list/virtual_list.rs` once that narrow claim is available.

Cargo reported a build-volume I/O error before a successful build. The orchestrator asked me to hold every
Cargo invocation until the volume returns. The initial edit-history red attempt reported missing API and
mapping symbols. The subsequent runtime red/green runs, generated scenarios, scoped checks, API snapshot,
and measure registration remain pending. `rustfmt` parsed the edited Rust files and `git diff --check` passed.
No commit was made.

### Verification after builds resumed

- The three edit-range tests and the two geometry tests pass in normal and cold modes. The geometry
  referee merges touching AccessKit runs that share a direction before comparison, and it rejects a
  deliberately unioned rectangle.
- The integrated `text_range` tests reached their expected red state while the layout hooks are still
  disconnected. They check publication, mark output, panic containment, owner disposal, marked paint
  order, and compositor-routed acting marks. The cold run had five passing standalone tests, eight
  failing integration tests, and one ignored measure.
- The draft API is temporarily visible only to tests and builds with the `testing` feature so LIST-ALIGN
  can verify the released API. Temporary lint expectations identify helpers awaiting wiring. Remove
  those expectations and restore unconditional public exports when the layout integration lands.
- The pinned GUI rustdoc export matches `docs/api/gui.txt` byte for byte with zero D258 signatures or
  unapproved literal types. `cargo clippy -p gui --lib --tests -- -D warnings` also passed while waiting for
  the claim transfer.

### Integration checklist from the claim transfer

- `mod.rs` owns the optional annotation state on `Extra`. Keep the mark binding, its resolved declarations,
  and the placement cache there. In `held_values`, carry the binding's held result into a cold rebuild,
  including a first run that panicked and produced no marks. In `leave_frame`, call
  `Annotations::leave_frame` to unpublish a retained offstage node's geometry. Dropping its mount covers
  removal.
- Capture `RangeValue` alongside the input's `Shown` in `patch.rs`, before running the mark getter.
  Resolve marks with `binding::resolve_marks`. Append `acting_mark_children` to the node's existing
  children and register those declarations with the identity referee before child reconciliation. Give
  marks their own keyed path segment so they cannot alias keyed spans.
- In `place_node`, call `Annotations::place` before comparing the fresh and retained frame nodes. Reuse
  the cache on scroll and caret-only changes. Detached cold placement should resolve the same mark boxes
  and flags while leaving the live `TextRef` publication alone.
- `write.rs` already checks the referee before and after a pass with dynamic text children.
  `Referee::has_bound_spans` now also covers acting-mark declarations, so retain that two-observation
  order when checking the merged integration.

### Integrated implementation

- The first integrated `text_range` filter passed 17 tests in normal mode and with `GUI_COLD_CHECK=1`. The separately
  filtered measure passed in both modes. `cargo check -p gui --lib --tests`, strict GUI Clippy with the same
  target scope, `rustfmt --check`, `git diff --check`, and the seven public API fixtures passed.
- The layout node owns the marks binding, the edit snapshot and the placement cache. Drawing, input routing,
  `TextRef` and accessibility read that placement. The GUI snapshot includes the public range, reference and
  mark types, with the three closed value shapes recorded against D258.
- A mark getter's field write pins the sampled input for the current presentation and the cold rebuild.
  The regression test caught both a write advancing in the current presentation and a value staying pinned
  when two scenario presentations shared a timestamp. The pin now follows the existing reactive frame number.
  A getter that disposes its field drops the result, detaches the reference and clears input routing.
- The 10,000-line measure initially recorded all 2,000 fills because a root textarea has no ancestor clip.
  Using the field padding clip for its content chunk brought the edit down to 35 recorded fills, with the
  compositor's existing paint margin. That edit ran 1 binding, shaped 1 piece, rebuilt 2,000 cached mark boxes
  and performed 0 setups. A steady frame and a caret blink each ran 0 bindings and rebuilt 0 boxes.
- Native selection and range queries use the same visual-fragment traversal over the broken Parley layouts.
  Native selection joins touching fragments into a fill, and range queries preserve their direction and gaps.
  Packed truncation uses shared selection math. The AccessKit oracle rejects a union rectangle, unshifted
  offsets after a preceding edit, and geometry from before a width change.
- Twelve seeded layout sequences compare retained marks and accessibility with a cold rebuild and compare
  every mapped test range with the AccessKit character-position oracle. Six seeded dispatch scenarios vary
  the scroll amount and verify that a hover-only mark passes presses to the field and keeps its key after
  an edit before the range. The paint tests cover input layer order and marks over glyph-clipped text.
- The self-read guard identifies the declaration being resolved during layout, including its marks getter.
  In a component build, the guard records reads until the binding returns. It checks the returned description
  for those references, including reused elements. It reports a matching read at the query site and leaves
  the build unsubscribed from its own publication. The regression checks the incident and source line for
  a component that queries before returning a prebuilt paragraph.
- CHATCN follow-up 702 covers the three callers. The engine review and commit remain with the orchestrator.

### Post-transfer verification

- The final GUI target check passed. The 19 `text_range` tests and seven selection regressions passed in
  normal and cold modes. The separately filtered `TEXT-RANGE-MEASURE` passed in both modes with 35 recorded
  fills on the measured edit and no box recomputations on the steady or blink frames.
- The first scoped `tools/check.sh` run passed the motion referee, release API check and doctest steps.
  Its workspace check reported two compile errors in CHATCN’s Apps SDK. The type inference error in
  `widget_skeletons.rs:175` is issue 705, and the borrowed `active_range` in `stock_quote.rs:300` is issue 706.
- The scoped rerun reproduced both workspace errors. After correcting the GUI build-body lint, the gate’s
  exact `cargo clippy -q -p gui --all-targets --locked -- -D warnings` step passed separately. The 26 filtered
  tests and the measure passed again in both modes on that revision. The workspace gate remains blocked by
  issues 705 and 706. No commit was made.

## r2 engineering report

- Both regression tests failed before the fixes in normal and cold runs. The merged AccessKit projection
  repeated the link text and put the link after the trailing text. The `é` query allocated 1,004 bytes on
  the 32-word sample and 114,796 bytes on the 4,096-word sample.
- Marks now split the labels in the existing inline reading order, including the label inside a semantic
  span when a mark overlaps it. The first split keeps the original label ID. The referee removes mark
  attributes by merging text fragments and checks the original tree, order, and link identity. It also
  compares incremental accessibility with a cold rebuild while moving a mark into the link and removing it.
- Source snapping streams ICU segmentation from nearby cached boundaries. Unchanged hard pieces reuse
  their checkpoints, and case-transformed text has checkpoints for the original source. Restart points
  are real ICU boundaries so regional-indicator pairing and oversized emoji or Indic clusters agree with
  whole-string segmentation. The measured query now allocates 96 bytes at both source lengths.
- The optional mark-box optimization remains open. The edit still recomputes 2,000 boxes and records 35
  fills. Reusing boxes across edits requires tracking which laid-out pieces a cached mark covers. Culling
  the layout cache by viewport would also need to preserve fragments used by compositor hit testing and
  accessibility. This round keeps the existing placement cache ownership.
- The 21 filtered tests and both measure cases passed in normal and cold modes. The scoped check passed
  motion, the API snapshots, doctests, the workspace build check, formatting, strict GUI Clippy, and
  dependency bans. The scoreboard completed and `tools/check.sh` exited successfully. The earlier Apps SDK
  compile errors did not recur. No commit was made.
