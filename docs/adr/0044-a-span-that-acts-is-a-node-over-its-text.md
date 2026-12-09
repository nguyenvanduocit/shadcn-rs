# ADR-0044: A span that acts is a node over its text

Status: proposed 2026-12-07 (architect, GUI-SPAN design step, D245). Not yet built. When built, it supersedes the
span click path: `SpanSpec.click`, `SpanTarget.click`, the span branch of click dispatch at `interact.rs:2604`,
and `compositor::SpanId` as a hit target.

## Context

A `Span` (`crates/gui/src/element.rs:778`) is styled text inside a paragraph. It can take a click and set the
cursor (`SpanTarget`, `layout/frame.rs:378`), and nothing more. chatcn needs more than that:
- citations that light a card on hover, take Tab focus, are named "Source 2: title" and open a preview on
  focus (347);
- sentences that light a meter on hover (586);
- claims that anchor a popover (561);
- translation pairs that light on hover (608).

Today these are built as atomic inlines, which wrap as one box instead of with the line, or as 1 px focus
anchors beside the text. Separately, a clickable span is not keyboard-reachable and is not a link to a screen
reader. That is an accessibility gap in every markdown link.

Owner: gui (layout and interact). Workload: a markdown page with hundreds of links, a grounded answer with about
100 sentence spans, and a code block with thousands of cursor-only tokens. The code block's tokens must stay
free.

## Decision

1. **A span that acts gets a node.** `Span::acts(f: impl FnOnce(SpanActs) -> SpanActs)` attaches a node to the
   span. `SpanActs` is a narrow builder that wraps a `Div` and forwards only behaviour setters:
   - input: `on_click`, `on_hover`, `on_pointer_move`, `on_key_down`;
   - focus: `focusable`, `track_focus`, `tab_stop`;
   - semantics: `role`, `aria_*`, `labelled_by`, `described_by`, `controls`, `node_ref`;
   - identity and layers: `key`, and `child` for a `Deferred` layer such as a popover or hover card.

   It has no box styling, so nothing can be set that would be silently ignored. `Span::on_click` becomes
   shorthand for `acts(|a| a.on_click(f))`, and the node implies `Role::Link` and focusability unless set
   otherwise. A span with only a style or a cursor gets **no node**, and its cursor stays in the paragraph's
   `SpanTarget`, which keeps only `range`, `cursor` and `boxes`.
2. **Geometry.**
   - The node is a child of the paragraph's node, ordered among its atomic inlines by text
     offset, so Tab and paint order follow the text.
   - The paragraph places it, not `Lay`. Its box is the union of the span's line boxes, and its **fragments**
     are the line boxes themselves, the way Chrome splits an inline box into fragments.
   - Hit testing on both the UI path and the compositor path uses the fragments, not the union, which is
     Compose's `clipLink` path shape.
   - The focus ring is drawn per fragment.
   - A `Deferred` child anchors to the union box, so an anchored popover works with no new `Positioning`.
3. **Identity.** The node's key is the span's `key`, or else its index among the paragraph's spans. That is
   today's `SpanTarget::id` rule, now enforced by K4e node identity. Spans in a bound paragraph reconcile by key
   on each resolution, as an `each` row does, and their handlers are owned by the paragraph's owner
   (`Span::append`'s rule).
4. **Accessibility.** A paragraph that holds span nodes is told as a sequence of children: plain text runs and
   span nodes, each span named by its own text unless labelled. The paragraph's text is then not read a second
   time. This is Flutter's `RenderParagraph.assembleSemanticsNode`
   (`references/flutter/packages/flutter/lib/src/rendering/paragraph.dart:1362-1460`), with child nodes kept by
   key (`_cachedChildNodes`, `:1355-1359`) so a re-layout re-sends only what moved.
5. **Phases.** Span styles already re-resolve their paragraph when a closure is bound. A hover that recolours
   a span (`color(move || if hot.get() …)`) repaints the paragraph and does not lay it out. Fragments are a
   layout output of the paragraph, so a re-wrap moves the span node's box in the same pass.

### Component layers on spans of a bound paragraph (D279, 2026-12-09)

A bound paragraph's spans are made in its layout binding, after structure ran, so a component in a span's
`child` layer there has no owner (issue 665). Such a component is not mounted from the binding. It is declared
in structure, outside `text_spans`, by a box that contains the paragraph, usually as a row of a control node keyed
like the spans, and anchored with `Deferred::anchor_span(text: NodeRef, span: ElementKey)`:
- **Owner.** The control node that declares it owns setup, keyed identity, disposal, panic, re-entry, leaving and
  the cold rebuild (ADR-0026, ADR-0041). The text binding never mounts. A re-bound paragraph does no setups.
- **Anchor.** The union box (§2) of the span node keyed `span` among the span nodes of the paragraph carrying
  `text`, resolved when the layer is laid out. The paragraph must be the declarer or in-flow below it.
- **No anchor, no layer.** When the paragraph, the key or the span's fragments are missing, the layer is hidden
  (no paint, hit, Tab stop or accessibility node; placement `None`). It is never placed against anything else.
- **Focus.** With no `tab_after`, its Tab stops follow the span node.
- A component inside a bound span layer stays a fault that keeps the last good paragraph, and its message names
  `anchor_span`. Element-only span layers in bound paragraphs, and component span layers in static paragraphs, are
  unchanged.

Peers, alternatives and tests: [design-2026-12-09-gui-span-layer](../m10/design-2026-12-09-gui-span-layer.md).

## Peers

- **Compose `TextLinkScope`**
  (`references/androidx/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/text/TextLinkScope.kt:120-160, 312-370`):
  - each link becomes a `Box` measured to the link range's path bounds (`getPathForRange`) and placed over
    it;
  - `clipLink` clips its input to the path;
  - it gets `hoverable`, `combinedClickable`, semantics and focus from the ordinary modifier system.

  This is the closest prior art, and the shape adopted here.
  Where it falls short: the box is the bounding rectangle of a multi-line range, so its focus indication and
  bounds span unrelated text. Fragments fix that.
- **Flutter `TextSpan`** implements `MouseTrackerAnnotation` (`painting/text_span.dart:74, 208-211`). So hover is
  per span, but focus is not, and focus needs a `WidgetSpan`, which wraps as one box. That is the issue we have
  today.
- **Chromium.** An inline `<a>` is a DOM element with per-line fragments (`getClientRects`), focusable and
  hit-tested per fragment. Anchor positioning uses its bounding box.

## Alternatives

- **Add hover, focus and semantics to `SpanTarget` (no node).** This duplicates focus order, the owner gate,
  a11y nodes, layer anchoring and hover tracking for a second kind of target. It is rejected: every later
  behaviour would be needed twice.
- **Every span is a node.** This is simplest to state, but it puts thousands of nodes in a code block for
  tokens that only colour text. Rejected for the workload above.
- **Keep `on_click` on `SpanTarget` and add nodes only for the rest.** That leaves two click paths and keeps
  links unreachable by keyboard. Rejected under "final shape, no cheaper wrong shape".

## Out of scope

The task GUI-TEXT-RANGE (split) will take these on:
- range nodes over a `TextInput`'s text (`TextInput::acts_over(range closure, f)`, the same mechanism over a
  value range);
- decorated ranges inside an input (squiggles: issue 588 and the geometry half of 608). These use the GUI-FX
  decoration styles.

Parked post-release: selection in static text (584, pdf viewer "ask about this").

Not planned: a span node with box styling.

## Verification

- **Failure classes, as red tests first:**
  - a span node disposed while hovered;
  - re-entry, where its hover handler rewrites the paragraph's spans;
  - a keyed span moved within a bound paragraph, which keeps focus and its open popover;
  - an unkeyed span with one inserted before it, which follows the index rule like an unkeyed child.
- **Structure generator:** gains span insert, remove, move and rekey inside paragraphs. Its referee is a cold
  rebuild comparing span node ids, fragments and a11y children.
- **Broken variant:** the union box used for hit testing. A click between two fragments' lines must not reach
  the span.
- **Measure:** a paragraph with 1000 cursor-only spans adds 0 nodes. A hover recolour runs 1 binding with 0
  layouts.

## Revisit when

- Field data shows paragraphs with more than about 1000 acting spans, where node cost would matter. Then
  consider a lighter node kind.
- A static-text selection design lands, since selection may want span nodes as anchors.

## Files

- `crates/gui/src/element.rs`: `Span::acts`, `SpanActs`, and spec changes.
- `layout/patch.rs` and `layout/place.rs`: span nodes as paragraph children, and fragments.
- `layout/frame.rs`: `SpanTarget` reduced.
- `interact.rs`: span click branch removed, fragment hit test.
- `paint.rs`: hits by fragment, and the per-fragment focus ring.
- `access.rs` and `text/access.rs`: paragraph children.
- `app.rs`: `Scenario::locate` and `click_text` through span nodes.
- chatcn callers: sources_first_answer, grounded_text, unsupported_claim, side_by_side_translate.
