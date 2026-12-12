# SCROLL-OVERFLOW-RANGE r1, review brief (engine lane: Codex + Claude hunt; later rounds verify only)

**Task:** SCROLL-OVERFLOW-RANGE, issue 148.
- Canonical:
  - ADR-0042, its first "Revisit when" item;
  - CSS Overflow 3, the scrollable overflow rectangle;
  - the Chrome goldens in `crates/gui/tests/chrome_layout/scroll_descendant*`;
  - `docs/m10/scroll-overflow-range-handoff.md`: the brief, the "Engineer handover" note, and "Round 1 (engineer)",
    which lists every merge path and every referee change;
  - `docs/research-2026-12-12-scroll-overflow-range.md`.
- A Claude engineer started the task and a Codex engineer finished it.

**Scope:** the uncommitted diff of the merge paths listed in the handoff:
- `crates/gui/src/layout/place.rs`
- `crates/gui/src/layout/engine/{flex,grid,overflow,row,stack,block,leaf,inline,typed,mod}.rs` (whichever changed)
- `crates/gui/tests/{chrome_layout.rs, chrome_layout/*, scroll_overflow_range.rs, typed_layout.rs}`
- `crates/shadcn/verdict/layout.mjs`

## What changed
- **The range.** A scroll container's range comes from its padding box plus its own retained
  `scrollable_overflow_rect` (descendant overflow), read in O(1).
- **End padding.** The CSS algorithms and typed pad only the in-flow margin bounds with end padding, not the
  descendants' overflow. This follows Blink and current Taffy.
- **One frame.** Overflow is recorded in one frame, inline-start, mirrored in RTL.
- **Block-end margin.** It counts toward the range, following Chrome rather than Taffy's test.
- **The typed generator's model** now derives direction and end padding from the generated styles and the placed
  boxes. 637 seeds pass on four schedules.
- **Evidence:**
  - Chrome goldens: range 0 → 110, and 100×100 → 113×107.
  - Seeded edits: the "direct children only" variant is caught.
  - `overflow_measure::row_edits` is unchanged.
  - layout_bench 5000 gives 170,007.
  - Vega: ScrollAreaDemo 100; MessageScrollerPreviousContextDemo 64.6, below its 69.5 floor, but the control run
    without the fix also gives 64.6 (issue 464).

## Hunt for
1. **Correctness against Chrome and the spec.**
   - A nested scroll container must add only its own border box, not its content.
   - `overflow: hidden` / `clip` descendants: clip is per axis.
   - Positioned descendants: does absolute or fixed overflow count, and relative to which containing block?
   - Negative overflow, to the start side, must not be scrollable.
   - Mixed-direction trees, where a child's direction differs from its parent's.
   - Transforms are none, per ADR-0042.
   - Find a shape where gui and Chrome disagree, and add a Chrome fixture if you can (`verdict/layout.mjs`).
2. **Incrementality (ADR-0042 invariant).**
   - After any edit, every node's `scrollable_overflow_rect` and the scroll range must equal cold.
   - When only a descendant's overflow changes, is the container placed again (the range updated), or does it keep a
     stale range?
   - Is the offset clamped as Chrome clamps it?
   - Does anything new walk descendants per frame or per row?
3. **The referee changes.**
   - Is the typed model still independent of the engine, derived from styles and boxes rather than engine code?
   - Did any change to the model or a fixture paper over a real difference?
   - Check each changed Taffy fixture expectation against Chrome.
4. **Frame change ripple.**
   - Switching x to inline-start can break readers of `scrollable_overflow_rect` elsewhere: paint culling, scroll
     into view, a11y bounds, list windows, MessageScroller.
   - Find every reader and check its frame.
5. **The L2F-GATES gates still hold:** the waiver, scaling, and G4.

## Rules
- Read-only.
- Write repro tests only in your own file, and delete it afterwards:
  - Codex: `crates/gui/tests/poc_sor_codex.rs`
  - Claude: `crates/gui/tests/repro_sor_claude.rs`
- No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=SCROLL-OVERFLOW-RANGE`. Run filtered tests only.
- An IMPORTANT finding needs a code path and a repro that was run. Without a run repro it is PLAUSIBLE.
- Verdict: PASS or FAIL, with findings.
