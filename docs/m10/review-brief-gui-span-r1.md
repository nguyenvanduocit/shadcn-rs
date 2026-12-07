# Review brief: GUI-SPAN r1 (engine lane, round 1 of 3; this round hunts, later rounds only verify)

**Canonical design:**
- ADR-0044 (docs/adr/0044-a-span-that-acts-is-a-node-over-its-text.md)
- decision D245 in docs/decisions.tsv

Judge the work against these two documents, not only against this brief. The engineer's report is the r1 section of
docs/m10/handoff-gui-span.md, which lists every changed file. The research note is
docs/research-2026-12-07-gui-span.md.

## Claim

- **Acting spans.** `Span::acts` uses the `SpanActs` builder, and `on_click` is shorthand for it (Link role, focusable).
  - A span that acts becomes a node under the paragraph, ordered by text offset.
  - The node's box is the union of its fragments.
  - Hit testing on both the UI and compositor paths uses a fragment predicate that the two paths share (clip.rs).
  - The focus ring is drawn per fragment.
  - A `Deferred` child anchors to the union.
  - Span path segments are separate from atomic inline keys. This applies to PathSeg, child_step and virtual_list.
- **Removed.** The old span click path is gone.
- **Accessibility.** AccessKit sees the paragraph as text runs and span nodes, keyed.
- **Component mounting.** Static spans' `Deferred` components mount through the normal component expansion. A
  component inside a `Deferred` returned by a `text_spans` binding raises a named fault; this is issue 665, not built.
- **Evidence.**
  - 12 tests and both seeded generators pass plain and cold.
  - GUI-SPAN-MEASURE: hover recolour runs 1 binding with 0 layouts and 0 setups; 2,000 cursor-only tokens add 0 nodes
    and 0 bindings.
  - The scoped check.sh passes.

REBIND-PANIC has small hunks in layout/binding.rs and layout/attrs.rs (`Tracked`, `AttrRun::rebind`). They are not in
scope for this review.

## Look hardest at

- **Identity across re-resolves.** For keyed spans that get reordered, inserted or removed while a span is hovered or
  focused, focus, hover and popover state must follow the key. Each step must match a cold rebuild.
- **Re-wrap.** On resize or text edit while a span is hovered, focused or anchoring an open popover:
  - fragments move;
  - hit testing follows;
  - the popover re-anchors;
  - nothing stale remains.
- **Hit-path agreement.** The UI and compositor hit paths must agree at fragment edges, in gaps between lines, under
  transforms, and inside scrolled containers.
- **AccessKit.** Check that a span re-layout resends only what moved, and that the paragraph text is not read twice.
- **Failure classes.** Cover these:
  - a panicking span handler;
  - re-entry, for example a click handler that edits the paragraph;
  - a span removed while it has focus;
  - a late event after unmount.
- **Cost.** Spans that only carry a style or cursor stay free. Look for any per-token work added on paint or hit-test
  paths.

## Rules

- **Read-only.** Do not edit source.
- **PoC file.** Put PoCs in `crates/gui/tests/poc_sp_<tag>.rs`, all in one file. Delete it after.
- **Cargo.** Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-SP-<cx|cl>`.
- **Tests.** Run only filtered tests, plain and with GUI_COLD_CHECK=1.
- **IMPORTANT findings.** Each needs a code path and a PoC you actually ran. Without a run PoC, mark it PLAUSIBLE.
- **Report.** Give a PASS or FAIL verdict. For each finding give severity, CONFIRMED or PLAUSIBLE, file:line, the
  scenario, and the PoC command and its output. Keep it short.
