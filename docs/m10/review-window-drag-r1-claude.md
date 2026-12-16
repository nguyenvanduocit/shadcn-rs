# WINDOW-DRAG r1 review (orchestrator, by reading, D471/D472)

**Verdict:** PASS, provisional. I reviewed by reading only. Nothing was built, and neither the probes nor the live
check ran (`/Volumes/Build` is hung). The full engine-lane review (two reviewers) is owed when the drive returns.

## Checked

- **The diff touches WINDOW-DRAG files only.** The handoff's note about other tasks' dirty hunks is stale, because
  those tasks are committed in 1a9b45bb and a365b1b2. Each of `patch.rs`, `app.rs`, `access/bound.rs`,
  `compositor/thread.rs` and `clip*.rs` carries only the `window_drag` field, the setter, the `Told::WindowDrag`
  arm or `WindowPart::App` in test literals.
- **`drag_window` (`gui-display/src/macos.rs`):**
  - it refuses off the main thread, for a gone window, a non-movable window, and full screen;
  - it uses `currentEvent` only when that event is a LeftMouseDown to this window within 1 pt of the point it
    judged; otherwise it counts a mismatch and does not drag, as D465 (2) requires;
  - a double click is reported back rather than acted on inside the dispatch, which keeps the dispatch free of
    re-entry.
- **Rung 1, site 26:** `class_addMethod` on `WinitView`.
  - The SAFETY comment states the signature and the type encoding per arch: `B@:` on aarch64, `c@:` otherwise.
  - The implementation catches unwinds and answers NO when it panics.
  - `class_addMethod` returns false when the class has its own method, so a future winit that defines it is
    reported rather than overridden.
  - The answer is NO only for a transparent title bar with a full-size content view. Elsewhere it is NSView's
    default, `!isOpaque`.
  - `isMovable` stays true, as rung 1 says.
- **Double click:** `AppleActionOnDoubleClick` gives `performMiniaturize:`, `performZoom:` or nothing, on a later
  turn. Nothing happens when the window is hidden or gone.

## Owed

- Everything in the handoff's "Owed" list, and the open decisions that depend on the probes: probe 1 under Unified,
  the mismatch count, and B4 `windowWillMove`.
- A likely compile fix: `strip_can_move_window` takes `&AnyObject` but is coerced to `fn(&'static AnyObject, …)`. A
  higher-ranked function coerces to that type, so this should hold, but check it at the first build.
- `tools/public_api.py --write` for `docs/api/gui.txt`.

No IMPORTANT findings by reading.
