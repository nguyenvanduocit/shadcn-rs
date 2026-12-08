# FRAME-SLOT research

GUI layout owns the lifetime and order of visible frame entries. Paint, hit
testing and accessibility consume that order. Inserting a row into a window of
a million-row list should place the new row and update its neighbours, even
when the page and open layers follow it in paint order. An insert into an eager
container with thousands of siblings should have the same frame-write cost as
the same insert into a small container.

## Prior art

- Chromium finds cached paint subsequences by client identity and can reuse
  them at a different paint position. Its swap-order tests exercise both
  subsequences displaced by other subsequences and individual display items
  moved across a subsequence boundary. Keep identity and traversal order
  separate, and test the actual order produced after moves.
  [Cache lookup](../references/chromium/third_party/blink/renderer/platform/graphics/paint/paint_controller.cc#L339),
  [subsequence reorder](../references/chromium/third_party/blink/renderer/platform/graphics/paint/paint_controller_test.cc#L809),
  [mixed reorder](../references/chromium/third_party/blink/renderer/platform/graphics/paint/paint_controller_test.cc#L962).
- Flutter inserts and removes render children by repairing both neighbouring
  links and the parent's first and last links. Its assertions check both
  directions against the parent's endpoints. A move unlinks and relinks the
  same child, retaining its render identity. A retained layer also has an
  explicit handle lifetime. Check both traversal directions after edits and
  verify that removing and reusing a frame entry invalidates its old address.
  [Insertion](../references/flutter/packages/flutter/lib/src/rendering/object.dart#L4465),
  [removal](../references/flutter/packages/flutter/lib/src/rendering/object.dart#L4542),
  [move](../references/flutter/packages/flutter/lib/src/rendering/object.dart#L4598),
  [layer handles](../references/flutter/packages/flutter/lib/src/rendering/layer.dart#L783).

Blink can still walk a container's children when recomputing scrollable
overflow. FRAME-SLOT's budget is for publishing and consuming local structural
edits even when every following entry belongs to a different subtree. A
generation check keeps an old address from naming a replacement when a reader
is delayed. Freezing the scope of each log drain protects edits made during
dispatch. Compare each step's actual frame order, geometry, behaviour and scene
with a cold rebuild, and inject both a lost backward link and a stale generation
to test the checks.
[Blink overflow walk](../references/chromium/third_party/blink/renderer/core/layout/scrollable_overflow_calculator.cc#L28),
[ADR-0046](adr/0046-frame-entries-are-addressed-by-stable-slot.md).

A dense index still requires repairing the suffix after an insertion. A hash
lookup by node id adds work to each hot lookup. Stable slots with linked order
let a local edit preserve existing addresses and describe exactly what changed.
Revisit the order representation if hit-query visits rise, if cold walk cost
exceeds D260's instruction tolerance, or if field frames approach 100,000 live
entries and readers need frequent order comparisons.
