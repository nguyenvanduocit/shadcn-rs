# Acting text spans

GUI owns identity, focus and dispatch on links that wrap with their text. The target page has
hundreds of links or about 100 acting sentences. A code block with thousands of cursor-only
tokens should add no interaction nodes or bindings.

- Compose lays out an ordinary focusable and clickable box for a link, and clips its hit region
  to the range path. Its path helper explicitly handles still-unset layout and links truncated
  by ellipsis. Do not let an empty range or a union covering unrelated text become an actionable
  hit. [TextLinkScope.kt](../references/androidx/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/text/TextLinkScope.kt#L202)
- Flutter assembles paragraph semantics in character order, skips ranges with no boxes, and
  takes atomic children only if their placeholder survived truncation. It reuses synthetic
  semantics nodes out of its previous cache in order. GUI must also distinguish keyed links
  when inserts and reorders change that order.
  [paragraph.dart](../references/flutter/packages/flutter/lib/src/rendering/paragraph.dart#L1355)
- Chromium bounds the cost of enumerating culled inline fragments. Its regression test explains
  how walking a line from the beginning for each inline makes hit testing quadratic. GUI should
  harvest geometry without rescanning the paragraph for every link, and reuse it for a paint-only
  change. [inline_cursor.cc](../references/chromium/third_party/blink/renderer/core/layout/inline/inline_cursor.cc#L146)
  [inline_cursor_test.cc](../references/chromium/third_party/blink/renderer/core/layout/inline/inline_cursor_test.cc#L341)

`refx peers 'TextLinkScope clipLink paragraph getClientRects' -a text` located the Compose
clipping implementation and its range-coordinate helper.
