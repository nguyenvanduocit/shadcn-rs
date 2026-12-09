# GUI-SPAN-LAYER: a component anchored to a span of a bound paragraph (issue 665, D279)

Architect, 2026-12-09. Lane: **engine** (structure and identity + layers contract). Canonical for task GUI-SPAN-LAYER.
Decision row: **D279**. Builds on ADR-0044 (a span that acts is a node over its text; amended with a D279 section),
ADR-0026 (run-once control nodes), ADR-0024 (layer stack and focus), ADR-0041 (cold frame adopts state), D245.

## Goal, invariant, owner, workload

- **User-visible goal.** A citation, claim or translated sentence inside a *bound* paragraph (`text_spans`) opens a
  popover or hover card that sits on that span, keeps its state while the text streams or is re-bound, follows the
  span when it moves or re-wraps, and goes away when the span goes. Consumers: chatcn `sources_first_answer`,
  `grounded_text`, `unsupported_claim`, `side_by_side_translate`.
- **Today.** A component inside `SpanActs::child(deferred(..))` returned by a `text_spans` closure is never mounted.
  `BoundText::from_spans` (`crates/gui/src/element.rs:1432-1458`) runs inside the paragraph's *layout* binding
  (`layout/patch.rs:1157-1169`), after structure resolved the tree (`component.rs:2152-2328`), so no instance owns
  it. The engine reports `gui: component in a bound span layer: <component>` and keeps the last good paragraph
  (`app.rs:4198` test). Static paragraphs are fine: their span nodes are element kids resolved in structure
  (`app.rs:4223` test).
- **Invariant (owner: gui `component` for lifetime, gui `layout` layers for the anchor).**
  1. A component shown against a span is owned by the run-once control node that declares its layer, in the
     structure phase. The paragraph's text binding never mounts, disposes or describes a component.
  2. A span layer is placed against the union box of the span node keyed `k` among the span nodes of the paragraph
     the layer names, or is not shown. It is never placed against anything else.
- **Workload.** A grounded answer of ~100 sentence spans streamed token by token (one re-bind per token), a markdown
  answer with 240 links, one hover card or popover open at a time; at most a few dozen keyed layers declared at once
  (`each` over claims with `show` inside).
- **What would change the decision.** Field data showing apps need many *simultaneously mounted* component layers
  per paragraph (hundreds), where per-layer anchor lookup would matter (then index span nodes by key per paragraph);
  a text-selection design (selection handles anchored to ranges may want the same anchor kind); a need to move span
  identity into structure for other reasons (then revisit mounting in the span itself).

## Peer research (the research note for this task)

| Peer | Who owns the inline / anchored content | Where it breaks / what we take |
|---|---|---|
| Compose | `BasicText` resolves `inlineContent: Map<String, InlineTextContent>` against the text's annotations **in composition** and composes them as `InlineChildren` beside the text layout (`references/androidx/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/text/BasicText.kt:913-943`, `AnnotatedStringResolveInlineContent.kt:37-77`). The text refers to content by id; lifecycle is composition's. | (a) Ids with no entry are "ignored silently" (`AnnotatedStringResolveInlineContent.kt:30-36`). (b) `InlineChildren` composes by list position with no `key` (`:67-77`), so inserting a placeholder before shifts every later child's state. (c) Placeholder rects measured in layout are written to a `MutableState` and read back (`BasicText.kt:919-926`): a layout-to-composition round trip. We take the split (content in structure, text refers by id); we key by span key, not position; we report nothing silently. |
| Flutter | `RichText` pulls `WidgetSpan` children out of the span tree **at build** (`references/flutter/packages/flutter/lib/src/widgets/basic.dart:6599`, `widgets/widget_span.dart:96-126`); `RenderParagraph` only places them. | Each child is wrapped in `_WidgetSpanParentData` with no key (`widget_span.dart:284-285`), so element reconciliation is positional and a widget span inserted before another takes its state. Truncated placeholders leave children without geometry (`rendering/paragraph.dart:1391`). We take "lifecycle at build, geometry at layout", and define the no-geometry case (hide). |
| Blink | An atomic inline or an anchored popover is a DOM element; its `LayoutObject` is built from the DOM, and a text run only refers to it (`references/chromium/third_party/blink/renderer/core/layout/inline/inline_items_builder.cc:1292-1299`). CSS anchor positioning finds the anchor by name at layout; an inline anchor's rect is the union of its fragments (`layout/anchor_evaluator_impl_test.cc:221-265`). | A missing anchor makes `anchor()` invalid (`anchor_evaluator_impl.cc:353-362`) and the box falls back to its static position, a visible wrong place; `position-visibility: anchors-visible` exists to hide it instead (`layout/anchor_position_visibility_observer.h:23-34`). Removing the name updates the map next lifecycle (`anchor_evaluator_impl_test.cc:141-170`). We take anchoring by reference with the union rect, and hide on absence by default. |

Gap none of them close together: keyed (not positional) identity for content attached to text runs, a text source
that re-binds at layout cost with **zero** structure work, and a defined no-anchor outcome that never shows content
away from its run. The split itself is adopted from all three.

## Decision

### 1. Who owns the component (structure, existing rules)

A component layer for a span is an ordinary `Deferred` declared **outside** the `text_spans` closure, by a box that
contains the paragraph (its parent or any ancestor), usually under a control node keyed like the spans:

```rust
let answer = NodeRef::new();                 // in setup
column(...)
    .child(text_spans(move || claims.with(|c| c.iter().map(|c| span(&c.text).key(key_of(c.id)).acts(..)).collect()))
        .node_ref(answer))
    .child(each(move || claims.get(), |c| c.id, move |row| {
        show(move || open.get() == Some(row.key()), move || {
            deferred(Positioning::Anchored { .. }, claim_card(row.item()))
                .anchor_span(answer, key_of(row.key()))
        })
    }))
```

- **Setup once, keyed identity, disposal, panic, re-entry, leaving, cold rebuild:** exactly the rules of the control
  node that declares it (ADR-0026 "Control nodes", "Lists", "Leaving"; ADR-0041). Nothing new is owned.
- **Fresh data for a kept key** comes through `Row::item()` (class 27), which an in-closure component could not have.
- **The text binding stays layout-phase only.** A re-bound paragraph does no setups *by construction*, because no
  component is described inside it; streaming a token costs what it costs today.
- **A span and its layer agree** when both derive from the same data read in the same turn: the structure commit
  (which drops the layer) runs before the layout pass (which drops the span node). If an app derives them from
  different sources, rule 3 (hide) keeps the result correct.

### 2. Anchor: `Deferred::anchor_span(text: NodeRef, span: ElementKey)`

- Resolved when the layer is laid out (`layout/write.rs:488-496`, the `anchor_part` site): find the paragraph by
  `frame.ref_index(text)` (O(1)); take the span node whose key is `span` among that paragraph's **span nodes** only
  (not its atomic inlines, not nodes inside layers); the anchor is its union box (ADR-0044 §2). Cost: O(span nodes of
  that paragraph) per laid-out span layer; zero for paragraphs no layer names.
- The paragraph must be the declarer or in-flow below it (a parent walk, as `is_below`). This keeps hidden, inert and
  dormant inheritance (`write.rs:497-503`) consistent: a dialog that sleeps takes its span layers with it.
- Internally `anchor_part: Option<ElementKey>` becomes one enum (declarer | part key | span of ref); `anchor_span`
  and `anchor_part` replace each other. Fixed values only: a layer that follows "the hovered span" is a
  `dynamic_view` keyed by the hovered key, which also gives each span its own content state.
- A re-wrap, resize or text edit that moves the span node moves the layer in the same layout pass (the anchor rect
  is part of the layer memo's reuse key).

### 3. Absent anchor: hidden, never elsewhere

If the ref has no live paragraph, the key is not among its span nodes, the span has no fragments (ellipsized or
clamped away), or the paragraph is not under the declarer, the layer is laid out **hidden**: no paint, no hit, no Tab
stop, no AccessKit node, its `placement` signal reads `None`. It shows again, in place, when the anchor returns. Focus
inside it follows the existing lost-focus rule (`focus::drop_lost`). This is the named guarantee "never shown away
from its span"; the existing `anchor_part` fallback to the declarer (`write.rs:495`) is unchanged for its callers.

### 4. Sequential focus

With no `tab_after`, an `anchor_span` layer's Tab stops follow its span node (the invoker), as a popover follows its
trigger in Chrome. Absent anchor: the layer is hidden, so it has no stops. An explicit `tab_after` wins.

### 5. The fault stays and names the fix

A component inside a bound span layer remains a fault with the last good paragraph kept (`element.rs:1446-1448`).
Its text becomes `gui: component in a bound span layer: <component>; declare it outside text_spans with
Deferred::anchor_span (D279)`. Element-only span layers in bound paragraphs, and component span layers in static
paragraphs, are unchanged.

### Interactions

- **Run-once (ADR-0026):** none new; the layer is a control-node row like any other.
- **Layers (ADR-0024):** a span layer is a layer of its declarer: same stack order, same scopes, same
  inheritance. Only its anchor rect and default Tab target differ.
- **Cold check:** structure rebuilds the control node's rows with adopted state; layout resolves the anchor from the
  cold frame. No live-only state is read.
- **Accessibility:** relations (`controls`, `described_by`) from the span to the layer use NodeRefs as today. A
  hidden layer sends no node.

## Failure classes this touches (red first)

| Class | Test |
|---|---|
| 1 Panic part-way | (a) The layer component's setup panics: its slot stays empty and retries per the control rule; the paragraph and its other layers are unaffected; cold agrees. (b) The `text_spans` closure panics while a layer is shown: last good paragraph kept, layer stays on the last good span node. |
| 2 Re-entry | The layer component's setup and an effect write the claims signal, removing their own span: settles within `LAYOUT_PASSES`, no borrow panic, the layer is hidden for no visible frame when its `show` reads the same data, and unmounts once. |
| 3 Disposal mid-flight | (a) The span removed while its layer holds focus and while the layer's exit runs: hidden at once, focus follows `drop_lost`, exit ends, no fault. (b) The paragraph's owning component disposed with a layer open: layer unmounts with its control. (c) A late answer (async card content) arriving after the row unmounted is a class-19 no-op. |
| 7 Nesting | A span layer whose content holds a bound paragraph with its own span layer; a paragraph inside an `each` row and inside a virtual-list row that leaves the window (the layer goes with its declarer); a paragraph inside a hidden branch (layer hidden). |
| 8 Identity across change | Insert a span before, move the anchored span, re-wrap by width: layer keeps its mount (setups 0) and follows. Re-key the span: the layer under the old key is hidden until its row is dropped; the new key's row mounts once. |
| 9 Introduced later | A later edit gives two spans one key: the existing duplicate-key report fires; the anchor resolves to the identity `(key, 0)` deterministically, live and cold. |
| 11 Referee shares the path | The span-layer referee below computes the expected anchor from the paragraph's text layout of the span's byte range, never from the span node or the layer's placement code. |
| 13 Growth | 1000 re-binds with a layer open: no per-bind allocation in the layer path; anchor lookups count only laid-out span layers; a paragraph no layer names does no lookup. |
| 24 Target by position | Anchor by key, never by span index: the broken variant (index) is shown caught by the insert-before edit. |
| 26 Second path | The anchor is the span node's union box from ADR-0044 placement; no second geometry derivation in the layer code. |
| 27 Stale snapshot | A claim's text and evidence change with its key kept: the open card shows the new evidence with setups 0. |

## Tests, generator, referee

1. **Span-layer referee (independent).** For every shown layer that names `(text, k)`: its anchor equals the union of
   the line boxes of span `k`'s byte range computed from the paragraph's laid-out text runs by the existing
   independent range referee (`text::ranges::range_rects_agree_with_text_runs`, `crates/gui/src/text/ranges.rs:929`),
   never from `SpanTarget`, span-node boxes or the layer's placement code. For every layer whose `(text, k)` has no
   fragments: it is not in paint, hit or the AccessKit tree. Setups counted per layer key equal the model's newly
   introduced keys.
   Broken variants, each shown red then removed: (a) anchor by span index; (b) absent anchor falls back to the
   declarer; (c) anchor rect not in the memo reuse key (stale after a width edit); (d) a component in the binding
   mounted anyway (setups on re-bind).
2. **Generator (structure and identity area).** Extend `seeded_structural_edits_keep_every_declared_nodes_id`
   (`crates/gui/src/layout/referee/tests.rs:1043`, model `M.spans`, `build` at `:230`, `edit_spans` at `:895`):
   - a paragraph may be bound (`text_spans` over the model's spans) as well as static;
   - `M.layers: Vec<(layer key, span key)>` built as `each` on the paragraph's parent, rows
     `deferred(..).anchor_span(ref, key)` holding a counting component;
   - edits: add or remove a layer; retarget a layer to another span key; remove, move or re-key the anchored span;
     change the box width (re-wrap); clamp the paragraph so the anchored span is ellipsized; a layer setup that
     panics for one pass.
   Every step is judged by the cold rebuild (`GUI_COLD_CHECK=1`), the identity referee and the span-layer referee.
3. **Repro.** Rewrite `gui_span_bound_layer_with_unexpanded_component_signals_a_fault` (`app.rs:4198`) to assert the
   new fault text, and add `gui_span_layer_mounts_once_across_rebinds` (the supported shape) beside it.
4. **Failure-class tests** from the table, red before the code.

## Measure keys

Extend `gui_span_measure` (`crates/gui/tests/span_measure.rs`, `GUI-SPAN-MEASURE`, already in `tools/measures.txt`)
with case `span_layers`: 100 sentence spans in a bound paragraph, one `dynamic_view` layer keyed by the hovered span.

| Step | setups | unmounts | bindings | proposed budget (perf-dx-lead decides) |
|---|---|---|---|---|
| steady frame with a layer open | 0 | 0 | 0 | 0 layer layouts |
| re-bind text, same keys (x10) | 0 | 0 | 1 per re-bind (the paragraph's) | layer re-placed only if its span moved |
| hover moves from span a to b | 1 | 1 | as today's hover | |
| edit removes the hovered span (show reads the same data) | 0 | 1 | 1 | layer hidden frames 0 |

The existing `markdown`, `sentences` and `cursor_tokens` rows must not move.

## Files

- `crates/gui/src/element.rs`: `Deferred::anchor_span`, anchor enum, fault text.
- `crates/gui/src/layout/write.rs`, `crates/gui/src/layout/layers.rs`: anchor resolution, hide on absence, memo key,
  default Tab target; issue 760 (bound the `anchor_part` scan to the declarer's subtree) in the same resolver.
- `crates/gui/src/component.rs`: copy the new anchor field where `Deferred` is rebuilt (`:2312-2321`, `:2519-2530`).
- `crates/gui/src/app.rs`, `crates/gui/src/layout/referee/tests.rs`, `crates/gui/tests/span_measure.rs`: tests,
  generator, referee, measures.
- `docs/api/gui.txt`: snapshot.
- `docs/adr/0044-a-span-that-acts-is-a-node-over-its-text.md`: D279 section (done).

## Alternatives rejected

- **Mount the component from the layout binding (the issue's literal ask).** Either setups run inside layout (no
  gate, no control hold, effects outside the structure commit), or layout hands a keyed list to a hidden control
  node and the frame takes a second pass (Compose's round trip, `BasicText.kt:919-926`). Both make every streamed
  token re-describe every span's component in user code, give a kept key no channel for new data (class 27: props
  frozen at first setup), and need new cold-check plumbing for a layout-originated mount. It buys only "one closure
  instead of two", which is not a named guarantee.
- **Move the whole `text_spans` binding to structure when it holds layers.** It turns every token of a streamed
  answer into a structure commit plus a re-patch, a cost the current GUI-SPAN measures (bindings 1, setups 0) do not
  allow, and the result is only known after evaluating the closure.
- **Anchor by `anchor_part(key)` from an ancestor (works today).** A key search over an ancestor's subtree picks the
  first node with that key, which may be an atomic inline, a row of another list or a node in the layer itself
  (class 24), and its miss path scans past the subtree (issue 760). It also falls back to the declarer, showing the
  card away from its span.
- **`Text::layer(..)` so the paragraph declares its own layers.** Needs a second kind of paragraph child with range
  splicing in `resolve_element` and inline matching changes, to save one wrapper box in the rare case where the
  paragraph is a component's root. Not worth a new structure path.
- **A NodeRef per span (`anchor_ref`).** General, but makes apps store one ref per data item; the span key already
  names the span uniquely within its paragraph.

## Out of scope (filed or follow-up)

- Issue 760: `frame_bounds_by_key` miss scans to the frame end (folded into this task's resolver change).
- Consumer adoption (port lane, after this lands): primitives popover/hover-card gain a split form (state, span acts,
  content layer) so chatcn `sources_first_answer`, `grounded_text`, `unsupported_claim`, `side_by_side_translate` move
  from atomic inlines and focus proxies to span layers. CHATCN-B22 keeps its existing scope.
