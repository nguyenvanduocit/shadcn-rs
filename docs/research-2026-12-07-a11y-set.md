# Research 2026-12-07: GUI-A11Y-SET peer section (busy, sort, key shortcuts, lang)

The design is decided (docs/m10/design-2026-12-07-gui-gaps.md section 1, D242). This note adds the peer
section the design leaves short: how the two closest peers carry `lang` down a tree, and what the pinned
AccessKit stack reads. `aria-busy`, `aria-sort` and `aria-keyshortcuts` are per-node values with no
inheritance in any peer; they need no research beyond the AccessKit setters
(`accesskit-0.25.2/src/lib.rs:1936` `set_busy`, `:2156` `set_keyboard_shortcut`, `SortDirection` at `:517`).

## Peers

- **Chromium.** The tree carries only the author's own `lang`; the reader side resolves inheritance:
  `AXNode::GetLanguage` walks up the parents to the first node with `kLanguage`
  (`references/chromium/ui/accessibility/ax_node.cc:1321-1331`). A lang edit re-sends one node.
- **AccessKit (consumer, what every adapter reads through).** `language` is an *inherited property* in the
  consumer: `NodeRef::language()` is `fetch_inherited_property(Node::language)`, which walks parents until a
  node has a value (`references/accesskit/accesskit_consumer/src/node.rs:534-546`,
  `accesskit_consumer/src/text.rs:1046-1052`, listed at `text.rs:1266-1269`). The same holds in the pinned
  `accesskit_consumer-0.39.2` (`src/node.rs:534`, `src/text.rs:1266`). The adapters call that consumer
  method: Windows UIA Culture `adapters/windows/src/node.rs:424` (`self.node` is a consumer `NodeRef`),
  macOS text attributes `adapters/macos/src/node.rs:929`, AT-SPI `adapters/atspi-common/src/text_attributes.rs:52`,
  iOS `adapters/ios/src/node.rs:289`. A text range reads it per position, through the run's node and up
  (`text.rs:1054-1056`).

## Rule adopted

D242 as decided: gui resolves the effective tag in its access walk (`Slot::lang`, an interned id) and sends
it on every node and text run under the declaring node. It is correct with any reader, including one that
reads a node's raw `language` without the consumer; a lang edit costs O(subtree) re-sends.

## Gap found (filed as a proposal, not acted on)

The design's premise "AccessKit adapters do not inherit" does not hold for the pinned stack: every adapter
reads `language` through the consumer, which inherits (citations above). Chromium's rule (send the own tag
only; the reader resolves) would give the same platform result with one node re-sent per lang edit and no
`Slot` field. Proposed to the architect with `guard.py propose`; the code follows D242 until decided.

## Failure the rule avoids

A tag sent only where declared, read by a consumer that does not inherit, leaves the runs of a text field
under a `lang` box in the platform default voice. The task's tests check the raw sent nodes (not the
consumer's inherited reading), so that failure is caught whichever rule is kept.
