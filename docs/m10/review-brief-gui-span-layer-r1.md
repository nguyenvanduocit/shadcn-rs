# Review brief: GUI-SPAN-LAYER r1 (engine lane, cap 3, round 1 = hunt)

**Canonical sources.**
- Decision D279 in `docs/decisions.tsv`.
- Design: `docs/m10/design-2026-12-09-gui-span-layer.md`.
- The D279 section of `docs/adr/0044-a-span-that-acts-is-a-node-over-its-text.md`.
- Issues 665 and 760.
- Handoff, with the Round 1 report at its end: `docs/m10/handoff-gui-span-layer.md`.

**Scope.** The uncommitted diff in `crates/gui/src/`:
- `element.rs`, `component.rs`, `focus.rs`, `app.rs`
- `layout/write.rs`, `layout/layers.rs`, `layout/frame.rs`, `layout/patch.rs`
- `layout/referee/tests.rs`

Also `crates/gui/tests/span_measure.rs` and `docs/api/gui.txt`. Ignore chatcn and other agents' files.

**Checks.**
1. **Contract.** A layer declared outside the paragraph, with `Deferred::anchor_span(text, key)`:
   - stays mounted across text rebinds that keep its key, with no setup;
   - is placed on the union box of the keyed span;
   - follows the span in Tab order, unless `tab_after` is given.

   When the anchor is missing (no paragraph, no key, or a span with no line boxes because of an ellipsis), the layer is not painted, hit, focused or exposed, and its placement is `None`. It is never shown in the wrong place. A component inside the binding still faults, and the message names `anchor_span` and D279.
2. **Offstage and patch path.** When the declarer goes offstage, `patch.rs` clears the placement signal and reconciles the retained subtree, including nested layers and exits. Check for stale focus, stale accessibility nodes or stale hit regions afterwards.
3. **Issue 760.** On a missing key, the `anchor_part` lookup stops at the declarer's subtree.
4. **Cost.**
   - A steady frame does no work (counts 0/0/0/0).
   - "Ten same-key rebinds" gives 10 bindings and 10 layout misses. Is that inherent to a text rebind (the same as without a layer), or extra work the layer adds?
   - A lookup costs O(spans of that paragraph), and only when the layer is laid out.
   - Issue 761: the scoreboard parser skips `GUI-SPAN-MEASURE`.
5. **Tests.** The failure-class tests named in the handoff (1, 2, 3, 7, 8, 9, 13, 24, 27) are real. The generator's anchor referee computes the anchor box independently from the text runs. The four broken variants would really be caught.

**Rules.**
- Read-only, except one `repro_<tag>.rs` per finding, deleted afterwards.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-GSL-<you>`.
- Run filtered tests only, plain and with `GUI_COLD_CHECK=1`. Never a full suite or a whole crate.
- An IMPORTANT finding needs a code path and a repro that was run. Otherwise mark it PLAUSIBLE or NIT.

**Verdict.** PASS, or FAIL with findings: severity, file:line, the repro command and its result.
