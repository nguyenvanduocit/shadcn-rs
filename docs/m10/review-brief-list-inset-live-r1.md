# Review brief: LIST-INSET-LIVE r1 (engine lane, cap 3)

## Canonical design

- **D277** (docs/decisions.tsv):
  - `ListState::set_alignment_overlays(top: Option<NodeRef>, bottom: Option<NodeRef>)` replaces the f32 setter.
  - Depths are read in `place_layer` with `bounds_by_ref` after the width lay and after each cut or re-lay.
  - A bad ref raises the `over-overlay-ref` fault.
  - Select uses node refs.
- **Background:** D254–D257, D270, D274 and ADR-0048.
- The brief and the r1 report are in `docs/m10/handoff-list-inset-live.md`.

## Scope

The scope is the uncommitted diff of:
- `crates/gui/src/layout/layers.rs`, `crates/gui/src/list/`, `crates/gui/src/scroll.rs`;
- `crates/shadcn/src/select.rs`;
- the `set_alignment_overlays` lines of `docs/api/gui.txt`;
- `docs/research-2026-12-09-list-inset-live.md`.

Ignore GUI-STICKY, which is running in parallel and owns the compositor, place, paint and other files plus the Sticky
lines in `gui.txt`. Also ignore GUI-MONO-ROWS and chatcn.

## Hunt for

1. **Same-pass correctness.**
   - Are the overlay depths always read from the current pass? Check after the width lay, after a cut, and after a
     re-lay.
   - Can any path still use a stale or cached depth? Check: a resize in the opening turn, an overlay mounted or
     unmounted mid-open, a dormant button, and padding on the viewport.
   - Do the depths use the same coordinate space as the viewport (ADR-0048 content space vs window)?
2. **Fault rule.** Does a ref outside the layer, or inside the scroller, raise `over-overlay-ref` and count as no
   overlay? Can a typo still yield 0 silently?
3. **Interactions.**
   - LIST-COORDS rebases, built bounds and fling-cancel.
   - Scroll after alignment supersedes it (LIST-ALIGN-EDGE 708).
   - Both data edges with no scroll room.
   - Typeahead reveal.
4. **Cold equality.** Do the generator's opening-turn resize steps match a cold rebuild? Is the broken variant (stale
   depth) really caught?
5. **Cost.** Is there no extra layout pass or remount, and nothing per row?

## Rules

- Source is read-only. You may write only a PoC test, `crates/gui/tests/poc_il_<you>.rs` or
  `crates/shadcn/tests/poc_il_<you>.rs` (or `repro_il_<you>.rs` if your rules require it), which you delete
  afterwards.
- An IMPORTANT finding needs a code path and a repro that you ran. A finding without both is PLAUSIBLE.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-IL-<you>`. Run only filtered tests, plain and with
  `GUI_COLD_CHECK=1`. Never run a full suite.
- The verdict is PASS or FAIL. List the findings as IMPORTANT, NIT or PLAUSIBLE, each with file:line.
