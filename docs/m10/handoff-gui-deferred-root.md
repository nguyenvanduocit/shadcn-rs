# Handoff: GUI-DEFERRED-ROOT (engine lane, cap 3; issue 693)

**Bug.** Mounting a `deferred` or `deferred_at` element as the root of a Scenario produces no nodes at all.
`mount(|| deferred_at(Positioning::Fill, div().named("probe-fill")))` gives an empty `last().nodes`. The same
element under `div().child(..)` shows `probe-fill`. Chatcn's voice_widget and voice_fullscreen tests work
around this by wrapping the widget in a parent.

**Invariant.** Any element is a valid root. A deferred root is a layer root the same way a deferred child is,
and every step equals a cold rebuild.

**Process (engine lane).**
1. Reduce the bug to a failing test, red first, plain and with `GUI_COLD_CHECK=1`.
2. Find the state transition where a deferred element with no parent is dropped. Look at the element, mount
   and layer layers: `crates/gui/src/element.rs` `deferred_at`, the layer stack in `layout/layers.rs`, the
   frame roots in `layout/frame.rs`, and `testing.rs` `Scenario`.
3. Fix it at the root, not in Scenario alone: an app window root must behave the same way. Then check the
   other cases:
   - a deferred root that is removed and then re-added;
   - one nested inside another deferred root;
   - its accessibility nodes.
4. Extend the structure/identity seeded generator so the root may be a deferred element.
5. Show that a deliberately broken variant is caught.
6. Write a short research note on how one or two peers treat a portal or overlay at the root, e.g. Blink's
   top layer or React's createPortal at the root. Cite file:line, and append it to this handoff.

**Claims.** `crates/gui/src/element.rs`, `layout/layers.rs`, `layout/frame.rs`, `testing.rs`, `layer.rs`,
`overlay.rs`, `layout/referee.rs` and this handoff. Ask once, listing every path you need, for any other
production path. You may edit test files and API snapshots your change forces; list them.

## Peer note

Masonry owns a window-level `LayerStack` with a base entry and appends
overlays in window coordinates. Removal goes through the same stack.
See `references/xilem/masonry_core/src/app/render_root.rs:452–484,759–786`.
Vue's Teleport uses the renderer's container as the source of its anchor
and mounts enabled children into an explicit target. Toggling moves the
existing children, and removal cancels any pending mount before unmounting
them. See `references/vuejs/packages/runtime-core/src/components/Teleport.ts:131–157,299–309,315–357`.
Vue #14876 exercises removal of a pending Teleport with a component child.
See `references/vuejs/packages/runtime-core/__tests__/components/Teleport.spec.ts:292–344`.

The GUI layer pass already owns placement, ordering, and identity across
placement changes. A stable window anchor would let a root declaration use
that pass and give it the same viewport bounds as an equivalent full-window
parent. The seeded model and focused regressions should catch a missing
layer, stale identity after removal, or changed layer order.

## Round 1 report

- The shared layout pass treated a deferred declaration as an ordinary
  window root. It has no box of its own, so the node builder dropped it
  before the layer queue saw it.
- The layout tree now retains a viewport anchor for deferred roots and
  reconciles them through the existing layer pass. Nested declarations use
  the same partition as deferred children, including when a component
  exposes the inner declaration. Switching between an ordinary root and an
  anchor retires the previous root identity.
- Both filtered Scenario tests passed plain and with `GUI_COLD_CHECK=1`.
  They cover `deferred` and `deferred_at` with full-window placement,
  nested layer order and geometry, and a reachable AccessKit button.
  The 24-seed structure test passed in both modes. Its root edits switch
  between an empty window, an ordinary page, and bound deferred placement.
  Each step compares the frame with a freshly laid out explicit viewport
  parent, and checks identity across placement, removal, and re-addition.
- The baseline dropped the root content in plain and cold runs. Disabling
  anchor retirement also failed the generator in both modes at seed 0,
  step 1. The referee detected reuse of the anchor's ID for the page root.
- The peer note above records Masonry's window-owned layer stack and Vue's
  Teleport placement and teardown rules.
- Test files updated are `crates/gui/tests/layers.rs` and
  `crates/gui/src/layout/referee/tests.rs`. The API snapshot check passed.
- `tools/check.sh` passed for the full claim. Issue 693 is marked fixed.
  The changes are uncommitted for review.

## Round 2 report

- Motion walked the previous declared root with paths rooted at the
  implicit viewport anchor. It missed the parent of a newly inserted
  descendant and cancelled its `after_mount` enter animation.
- `LayoutTree` now supplies the root it laid out. The app retains it for
  Motion's next pass, and the identity referee observes and judges the
  same tree. The referee still distinguishes a viewport anchor from an
  ordinary page, and the generator compares against a separately declared
  viewport parent.
- The focused reproduction checks for a motion deadline after inserting
  an animated descendant. The Round 1 code failed that assertion for the
  implicit anchor in both plain and cold runs.
- The seeded root edits now insert animated children, swap in a different
  deferred declaration with a nested layer, and recover from a binding
  panic during a swap. The retry is checked against a fresh layout and
  must retain the same root content identity.
- All six filtered tests passed plain and with `GUI_COLD_CHECK=1`,
  including the 24-seed structure test. `tools/check.sh` passed for all
  claimed paths, including the API snapshot check. Changes are uncommitted
  for review.
