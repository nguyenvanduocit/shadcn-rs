# Research: optional a11y attributes and label activation (GUI-ATTR-LABEL)

AccessKit represents expansion and selection as optional booleans. A collapsed
branch and a leaf therefore have different states. Toggled also admits Mixed.
Each property has both a setter and a clearer
(`references/accesskit/accesskit/src/lib.rs:2439,2453,2471`).
gui already keeps these options in Semantics and in its accessibility cache.
Preserve the option through the node's existing attribute binding. The delta
must send the retained node with the property absent when a binding clears it.
Test both the delivered delta and a fresh accessibility tree for that frame.

Blink resolves a label's control when processing a click, skips clicks already
inside the control, ignores interactive descendants, and suppresses forwarding
for a single click that selected text by dragging. A processing flag prevents
recursive activation. Focus follows the selection and mouse-focusability checks
(`references/chromium/third_party/blink/renderer/core/html/forms/html_label_element.cc:194–211,228–265`).
Radix renders a native label. Its mouse-down handler leaves nested form controls
alone and prevents selection on repeated clicks. The browser supplies activation.
[Radix Label implementation, lines 12–27](https://github.com/radix-ui/primitives/blob/main/packages/react/label/src/label.tsx#L12-L27)

The existing primitive samples availability at click time, then focuses its
stored handle and invokes its activation callback when actionable
(`crates/primitives/src/label.rs:72–92`). Whether that callback suffices across
control replacement and inherited disabled state belongs to PORT-form's probe.
