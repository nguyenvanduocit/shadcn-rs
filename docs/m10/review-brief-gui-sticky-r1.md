# Review brief: GUI-STICKY r1 (engine lane, cap 3)

## Canonical design

- **ADR-0045** (`docs/adr/0045-sticky-is-a-scroll-constraint-the-compositor-applies.md`), as amended by its section
  "Amended by ADR-0048" (D276).
- **D259** gives the acceptance criteria: STICKY-MEASURE, and the chainable `Sticky::top(0.0).left(0.0)`.
- **Background:** ADR-0046, ADR-0048 and D270(c).
- The brief and the r1 report are in `docs/m10/handoff-gui-sticky.md`.

The engineer marked ADR-0045 accepted and resolved issues 300 and 750 ahead of this review. Judge the work on its merits.

## Scope

The scope is the uncommitted diff of GUI-STICKY's claimed paths:
- `crates/gui/src/compositor/`;
- `crates/gui/src/layout/{place,frame,write,boxstyle,mod}.rs` and the referee;
- `crates/gui/src/{paint,access,interact,style,styled,value,lib}.rs`, `interact/shown.rs`, `text/ranges.rs` and
  `focus_selector_tests.rs`;
- `tools/measures.txt`, `tools/score.py`, `tools/api_closed_values.tsv`;
- the Sticky lines of `docs/api/gui.txt`;
- ADR-0045.

Ignore LIST-INSET-LIVE, which is running in parallel and owns `layers.rs`, `list/`, `scroll.rs`, `select.rs` and the
`set_alignment_overlays` lines. Also ignore GUI-MONO-ROWS and chatcn.

## Hunt for

1. **Clamp correctness, against Chromium's sticky semantics.** Check:
   - top, bottom, left and right, and their combinations;
   - the containing-block limit, and a sticky box larger than its scrollport;
   - nested scrollers, where only the nearest scroller applies;
   - RTL;
   - fractional scales, where rounding to whole device pixels must not change the glyph raster path;
   - inset changes made later;
   - a scroller removed mid-fling.
2. **Shown offset.** Is the live fling input always the shown, built-bounds-clamped offset, never the target? This
   covers fling-cancel (D274) and the LIST-COORDS rebase, which rewrites constraints in the same commit.
3. **Hits and accessibility.**
   - UI hits use the presented transform and do not compute sticky.
   - `Frame::to_window` and AccessKit use the laid sticky offset. Is it consistent with what is painted?
   - `access_sent` must equal 1 plus the changed sticky nodes. Check whether the 81 changed cells for a 20 px pan
     are right, or over-sending.
4. **Cold equality.** Is the compositor oracle independent? Are both broken variants really caught? Does the
   generator cover sticky under rebase and nested scrollers?
5. **Cost.**
   - Is a fling frame 0 UI frames and 0 allocations?
   - Is the clamp evaluated only for the scrolled scroller's sticky entries?
   - Is there no per-row work outside sticky nodes, and no REGRESS in the scoped measures?
   - Do the D273 SCROLL-SPACE gates still hold with sticky present?

## Rules

- Source is read-only. You may write only a PoC test, `crates/gui/tests/poc_st_<you>.rs` (or `repro_st_<you>.rs` if
  your rules require it), which you delete afterwards.
- An IMPORTANT finding needs a code path and a repro that you ran. A finding without both is PLAUSIBLE.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-ST-<you>`. Run only filtered tests, plain and with
  `GUI_COLD_CHECK=1`. Never run a full suite.
- The verdict is PASS or FAIL. List the findings as IMPORTANT, NIT or PLAUSIBLE, each with file:line.
