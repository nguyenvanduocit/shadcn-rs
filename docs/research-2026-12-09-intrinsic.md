# Intrinsic widths for menu lists and card headers

D261 assigns the width contracts to the layout engine. NativeSelect should size to its widest shaped
option under inherited typography. A CardHeader should wrap at the width established by the rest
of the card, including on a shrink-to-fit page. This affects the labels in a single select and the
subtrees of fit-content cards. Containment should also avoid probing those subtrees for width.

Blink's menu-list intrinsic inline size rounds the widest shaped label up, then adds padding
(`references/chromium/third_party/blink/renderer/core/layout/layout_box.cc:358-386`).
Ceiling commutes with max, so each label can round its own width after shaping. The fast min/max
pair and ordinary leaf query must agree, and a supplied width must remain intact.

Blink answers an inline-size-contained width from its padding and border plus its declared
intrinsic override before examining the children
(`references/chromium/third_party/blink/renderer/core/layout/length_utils.cc:1913-1943`,
`references/chromium/third_party/blink/renderer/core/layout/layout_box.cc:1175-1180`).
Ladybird likewise supplies zero intrinsic content width without an override and accounts for
orthogonal flows (`references/ladybird/Libraries/LibWeb/Rust/src/layout/sizing_context.rs:3209-3228`,
`references/ladybird/Libraries/LibWeb/Rust/src/layout/node_facts.rs:48-56`). Its
`Tests/LibWeb/Layout/input/css/inline-size-containment-intrinsic-inline-size.html` covers inline-block
and flex sizing. Servo leaves containment open (`references/servo/components/layout/style_ext.rs:765,895,985`).

An as-if-empty twin can referee content-derived widths. A retained mark toggle exercises invalidation,
and a fixed-width parent exercises stretch and child height. The design should be revisited when
vertical writing modes, a nonzero intrinsic override or a second caller's rounding needs change the contract.

The r2 review found that containment skipped the definite-height transfer and hid transferred
height limits. Blink clamps content inline bounds with aspect-ratio transfers
(`references/chromium/third_party/blink/renderer/core/layout/block_node.cc:1145-1158`)
and applies the explicit inline constraints after the transfer
(`references/chromium/third_party/blink/renderer/core/layout/length_utils.cc:742-798`).
Resolve both transfers from style and the query before passing the contained width to the
layout algorithm. The emptied twin keeps the height and ratio declarations while removing the children.
