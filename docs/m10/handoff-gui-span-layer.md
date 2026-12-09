# Handoff: GUI-SPAN-LAYER (issue 665, folds in issue 760), engine lane

**Canonical: decision D279 and `docs/m10/design-2026-12-09-gui-span-layer.md`.** Where this brief and the design
differ, the design wins. Related: ADR-0044 (amended with a D279 section), ADR-0026, ADR-0024, ADR-0041, D245.

Note for the engineering-manager: D279 restates the ledger title. Components are **not** mounted from inside the
`text_spans` binding. They are declared in structure and anchored to a span with `Deferred::anchor_span`. The
in-binding case stays a fault, and its message names the fix.

## Problem

A component inside `SpanActs::child(deferred(..))` returned by `text_spans` has no lifecycle owner. The span list is
made in the paragraph's layout binding (`layout/patch.rs:1157-1169`, `element.rs:1432-1458`). The engine faults with
`gui: component in a bound span layer: <component>`. Repro: `gui_span_bound_layer_with_unexpanded_component_signals_a_fault`
(`crates/gui/src/app.rs:4198`).

## What to build (in order)

1. **Red tests first.** Write these and show that each one fails on HEAD:
   - `gui_span_layer_mounts_once_across_rebinds`: a bound paragraph of 3 keyed spans, and an `each` on its parent
     whose rows are `show(open == key, deferred(Anchored, counting component).anchor_span(r, key))`. Then: open the
     card on span 1, re-bind the text 10 times with the same keys, then insert a span before span 1. Expect setups 1
     and unmounts 0 throughout, and the anchor on span 1's line boxes after each step.
   - The failure-class tests in the design table: classes 1, 2, 3, 7, 8, 9, 13, 24 and 27.
   - The span-layer referee (design, "Tests" 1) with broken variants (a)–(d), each shown red.
2. **API.** Add `Deferred::anchor_span(text: NodeRef, span: ElementKey) -> Self`. Internally,
   `anchor_part: Option<ElementKey>` becomes one enum: declarer, part key, or span of ref. `anchor_span` and
   `anchor_part` replace each other. Copy the field where `Deferred` is rebuilt (`component.rs:2312-2321`,
   `:2519-2530`). Update the `docs/api/gui.txt` snapshot.
3. **Resolver** (`layout/write.rs:488-496`, `layout/layers.rs`):
   - Find the paragraph by `frame.ref_index(text)`, then the span node keyed `span` among its **span nodes only**.
     Use its union box.
   - Require the paragraph to be the declarer or in-flow below it.
   - If the anchor is absent (no paragraph, no key, no fragments, not under the declarer), lay out the layer hidden:
     no paint, no hit, no Tab stop, no AccessKit node, `placement` set to `None`.
   - The anchor rect joins the layer memo's reuse key.
   - Issue 760, in the same resolver: `frame_bounds_by_key` stops at the end of the declarer's subtree.
4. **Tab.** Without `tab_after`, an `anchor_span` layer follows its span node in sequential focus order.
5. **Fault text** (`element.rs:1446-1448`): `gui: component in a bound span layer: <component>; declare it outside
   text_spans with Deferred::anchor_span (D279)`. Update the repro's assertion.
6. **Generator.** Extend `seeded_structural_edits_keep_every_declared_nodes_id`
   (`crates/gui/src/layout/referee/tests.rs:1043`; `build` `:230`, `edit_spans` `:895`) as the design says
   ("Tests" 2):
   - bound paragraphs;
   - `M.layers` with `anchor_span` rows of a counting component;
   - these edits: layer add, remove and retarget; anchored span remove, move and re-key; width re-wrap; ellipsis
     clamp; a setup that panics for one pass.
   Judge every step by the cold rebuild, the identity referee and the span-layer referee.
7. **Measures.** Add case `span_layers` to `gui_span_measure` (`crates/gui/tests/span_measure.rs`), per the design's
   "Measure keys". Send the first numbers to the performance-dx-lead, who sets the budgets.

## Acceptance

- `gui_span_layer_mounts_once_across_rebinds` passes plain and with `GUI_COLD_CHECK=1`.
- Every failure-class test in the design table passes plain and cold.
- The generator (24 seeds) passes plain and cold with the span-layer referee. Each of the broken variants (a)–(d)
  is shown caught.
- `GUI-SPAN-MEASURE span_layers`:
  - steady frame: setups 0, unmounts 0, bindings 0;
  - re-bind with the same keys: setups 0, unmounts 0, 1 binding per re-bind;
  - hover from span a to span b: setups 1, unmounts 1;
  - removing the hovered span: unmounts 1, setups 0, and 0 frames where the layer shows away from its span.
- The `markdown`, `sentences` and `cursor_tokens` rows do not move. `score.py --measure` reports no REGRESS.
- No verdict run is needed, because no demo changes. If a demo is touched, run verdict on that demo only.

## Rules

- Minimal testing (D238): filter every test command to the tests you wrote or changed, plain and cold. Run no crate
  or workspace suites. Run `tools/check.sh <claimed paths>` before handing back.
- Engine lane: cap 3. Codex and Claude review. Round 1 hunts; later rounds only verify.
- If the change needs a structure-path change (`component.rs` resolve), a new paragraph child kind, or a second
  layout pass, stop and ask the architect. D279 rejected all three.
- Bridge rule: legacy-only defects go to K8.
- Out of scope: consumer adoption. That means primitives popover and hover-card split forms, and the chatcn
  `sources_first_answer`, `grounded_text`, `unsupported_claim` and `side_by_side_translate` moves. The EM files
  these as port-lane tasks after this lands.

## Claims (suggested)

- `crates/gui/src/element.rs`, `crates/gui/src/component.rs` (only the two `Deferred` rebuild sites)
- `crates/gui/src/layout/write.rs`, `crates/gui/src/layout/layers.rs`
- `crates/gui/src/app.rs` (the `gui_span_*` tests module), `crates/gui/src/layout/referee/tests.rs`
- `crates/gui/tests/span_measure.rs`, `docs/api/gui.txt`

## Round 1 report

### Changes

- `Deferred::anchor_span(text, key)` resolves the acting span under the named in-flow paragraph. Placement uses its window-space union and follows edits and rewraps. The control node owns the component throughout.
- An absent anchor withdraws the layer and its nested layers from the frame and clears their placement signals. The normal offstage path retains their content. A returning anchor resamples motion on the retained root. Default Tab order follows the span and explicit `tab_after` takes precedence.
- The bound-span fault preserves the last good paragraph and names `Deferred::anchor_span (D279)`. A missing `anchor_part` key examines only the declarer's subtree.
- The added production claims were `layout/frame.rs`, `focus.rs` and `layout/patch.rs`. The API snapshot change is in `docs/api/gui.txt`. Test changes are in `app.rs`, `layout/layers.rs`, `layout/referee/tests.rs` and `tests/span_measure.rs`.

### Regression evidence

Before the fix, the fallback resolver skipped the card in Tab order, the bound-span fault lacked the D279 guidance, and the missing-part-key probe visited 128 nodes for a two-node subtree.
The motion regression also caught an entry animation that failed to restart when the anchor returned.

The 24-seed structural test also drives a span-layer model with bound paragraphs and keyed control rows. It compares published anchors and reported placements with a union from independent AccessKit character positions. It checks setup counts and retained IDs by layer identity, along with the accessibility tree and frame membership. A retarget creates a new control row identity because the anchor descriptor is fixed for a row.
The growth probe retains one layer across 1,000 rebinds and checks separately that 1,000 anchor lookups allocate zero times and visit only the two span nodes of the named paragraph.

All 12 targeted tests passed in both the plain and `GUI_COLD_CHECK=1` runs. The span measure harness passed in plain, cold and release runs. `tools/check.sh` passed with the claimed paths.
Guard issues 665 and 760 are marked fixed.

Each temporary broken variant failed and was removed:

| Variant | Failure |
| --- | --- |
| Resolve by index | Seed 1, step 1 chose the wrong lines after an insert before the anchor. |
| Fall back to the declarer | Seed 1, step 3 exposed a layer after its span disappeared. |
| Ignore the anchor in memo reuse | Seed 1, step 1 reported the old anchor after it moved. |
| Mount inside the binding | The fault regression counted one forbidden setup. |

### Deterministic measures

The release `gui_span_measure` run reported the following for 100 bound sentence spans and one hover layer.

| Step | Setups | Unmounts | Bindings | Layout misses |
| --- | ---: | ---: | ---: | ---: |
| Steady open layer | 0 | 0 | 0 | 0 |
| Ten rebinds, same keys | 0 | 0 | 10 | 10 |
| Pointer moves to another span | 1 | 1 | 0 | 3 |
| Remove the hovered span | 0 | 1 | 1 | 1 |

The steady frame placed zero nodes. Removing the hovered span exposed zero misplaced frames. The three existing rows matched the GUI-SPAN baseline exactly.

The scoreboard parser skips hyphenated harness names, including the existing `GUI-SPAN-MEASURE` prefix. The direct harness checks and baseline comparison cover these rows. The parser defect is tracked by ENGINE-COST issue 761.

## Round 2 report

- `anchor_part` searches the declarer's in-flow subtree first, then the earlier layers it owns in paint order, including nested layers. It discovers layers through retained ownership edges and checks that each has been published in the current pass. The miss probe includes an unrelated earlier layer with the requested key and visits only the declarer, its in-flow child and its owned layer.
- Held layers retain the placement signal that belongs to their declaration. Retirement clears the live signal, including when reconciliation drops the layer just before hiding its declarer or recursively removes the declarer itself.
- The span-anchor memo caches both resolved and missing anchors. The layout pass can reuse that result when the projection scale and slot journal show no intervening writes before the anchor is needed. The harness measures paragraph lookups and examined child nodes through `Visits::span_anchor_visits`. A scroll regression verifies that a changed projection refreshes the memo.
- The seeded test varies owned earlier parts and includes an unrelated same-key layer. It also hides a declarer while closing its cards and checks idle anchor visits, presented hit results and sequential Tab order.
- The additional production claim was `crates/gui/src/layout/mod.rs`. The public visit counter updates `docs/api/gui.txt`.

The three regressions failed on the Round 1 implementation in plain and cold runs. The earlier-layer query returned the entire 220×200 declarer, closing the hidden card left `Some(Placement)`, and a steady frame with a layer walked two span nodes compared with zero without a layer.

All 16 targeted tests passed plain and with `GUI_COLD_CHECK=1`, including the generator at 24 seeds in each run. The plain and cold harnesses agreed on all counts.

| Step | Setups | Unmounts | Bindings | Layout misses | Span anchor visits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Steady open layer | 0 | 0 | 0 | 0 | 0 |
| Ten same-key rebinds | 0 | 0 | 10 | 10 | 20 |
| Pointer moves to another span | 1 | 1 | 0 | 3 | 3 |
| Remove the hovered span | 0 | 1 | 1 | 1 | 0 |

Removal produced zero misplaced frames. The three baseline measure rows matched Round 1.

`tools/check.sh` passed with the claimed paths. Issues 665 and 760 remain marked fixed.
