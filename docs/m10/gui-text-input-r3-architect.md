# GUI-TEXT-INPUT r3: architect ruling on key dispatch (D141; ADR-0024 amended)

## Rule
1. `begin_key` captures the path before any user code runs: the focused node and its ancestors, taken from the
   pre-handler frame as `(index, NodeId)` in `KeyTarget`. It costs O(depth), uses a SmallVec, and does no per-row work.
2. After the one refresh, `finish_key` resolves each entry in the refreshed frame. It first tries the index fast
   path (`nodes[i].id == id`). For the misses only, it makes one pass over `frame.nodes`. Do not call `index_of` once
   per entry.
3. Liveness: a captured node is live if its NodeId resolves (ids are generational and never reused,
   geometry.rs:140), it is `shown`, it is not `disabled`, and `!layers.blocked`. A dead node is skipped. Its handler,
   though still held as an Rc in the old frame, is never called.
4. Bubbling walks the captured path in captured order and skips the target, which was already asked. Each ancestor is
   judged once, against the frame after the one settle. There is no refresh between ancestors.
5. The target's default actions (edit, paste, Enter/Space press) run only if the round-2 target check passes. A
   failed check skips only these actions and never stops dispatch.
6. The document-level stages read the refreshed frame and the current state:
   - layer Escape goes to the top live entry now;
   - the floor chain skips any NodeId already on the captured path. This replaces `focused_layer != floor_layer`,
     which cannot be computed once the target is gone;
   - window listeners.
7. Tab runs from the current focus, as before, still ahead of the chain. With no focus, it runs from the ring start,
   as today. The browser's sequential starting point is filed separately.

## Peers
- DOM (Ladybird):
  - The path is built before any listener runs (`references/ladybird/Libraries/LibWeb/DOM/EventDispatcher.cpp:389-393`)
    and then iterated unchanged (:514, :527).
  - Default actions read the current `focused_area()` (`Page/EventHandler.cpp:2063`, then :2108-2114). Tab does the
    same (:3387-3389).
- GPUI: `dispatch_path` is computed once (`references/zed/crates/gpui/src/window.rs:6498-6499`). The capture and
  bubble loops iterate that same path (:6759, :6771).
- Chromium aura skips handlers destroyed mid-dispatch (`references/chromium/ui/events/event_dispatcher.cc:158-178`)
  and does not dispatch to a target that has been invalidated (:180-186).
- Rejected: a refreshed path from the current focus. When the field blurs, the ancestors are lost (the round-2 bug).
  When focus moves, the key bubbles through ancestors that have nothing to do with it.
- Rejected: running dead handlers as the DOM does. That breaks the disposal-mid-flight class.

## Tests (each plain and with GUI_COLD_CHECK=1; the field text stays unchanged in every case)
- A1: the field blurs itself on Escape and returns false. The parent's `on_key_down` runs, `on_window_key` runs, and
  the dialog closes (Claude's two repros, plus the dialog).
- A2: the handler removes its field and a different node takes the old index. The surviving ancestors are asked,
  and the replacement node's handler is not.
- A3: the handler removes the field and its direct parent. The parent's handler is not called, and the grandparent's
  is.
- A4: the handler moves focus to B under a different parent and returns false. B's ancestors are not asked, and the
  old path is.
- A5: Tab after a handler moves focus to B. Focus goes to the stop after B.
- A6: Enter after the handler removes a button. There is no press on the node now at that index.
- A7: the focused node is in the floor's layer. The floor root is asked once, never twice.
- Generator: the focused-handler edits in the text_input_mode generator gain "remove target" and "remove an
  ancestor". The referee is the set of handlers called, computed from the pre-handler path minus the nodes the edit
  removed. A broken variant that bubbles from the current focus must fail it.

## Scope
This fits round 3. It changes `KeyTarget`, `begin_key` and `finish_key` in `interact.rs` only, with no change to
`route_key`. It does not need a task of its own. If it grows past these two functions, it stops and returns here.
