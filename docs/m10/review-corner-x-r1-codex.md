### IMPORTANT — Focus can still end up outside the settled frame

**`crates/gui/src/app.rs:1302–1315`, `crates/gui/src/interact/in_view.rs:50–52`**

`keep_focus_in_view` runs through `settle()` only during open feedback rounds. The fourth layout pass can move the focused node, but its feedback returns before `settle()`. The next frame's `begin_layout()` clears the retained reason, leaving the node offscreen permanently.

**Repro sketch:** Extend `page_that_settles_late` with two 100px spacers above the target. Let the first grow when the scroll offset becomes positive and the second grow when the published content height reflects the first spacer. Tab to a button initially at y=1000 in a 600px viewport. The fourth pass applies the second spacer after the last focus correction. Assert that the button's final window bounds remain inside the viewport.

### IMPORTANT — An `.inner()` wrapper can put scrolling content under the X

**`crates/shadcn/src/dialog.rs:370–372, 452–465`**

`clears_close` calculates the scroller's top margin using only the surface padding. With `.inner()`, the scroller is positioned relative to the wrapper's content box. The wrapper's margin, border and padding are absent from the calculation. A negative wrapper margin can therefore move the scrolling viewport back underneath the X.

**Repro sketch:** Open an overflowing VEGA dialog with a typed footer and `.inner(div().margin_top(-16.0))`. Scroll its body and assert `dialog-body.y >= dialog-close.bottom()`. The calculated clearance is 16px short.

### IMPORTANT — Fractional overflow can leave the entire X overlapping the scrolling body

**`crates/shadcn/src/dialog.rs:457–459`**

The decision ignores overflow up to and including 0.5 logical pixels. `ScrollLayout.max` retains fractional geometry (`crates/gui/src/layout/place.rs:776–783, 842–854`). At 2× scale, 0.5 logical pixels is a full scrollable device pixel. The body consequently retains its original position underneath the X despite being scrollable.

**Repro sketch:** At 2× scale, construct a dialog with a typed footer, hidden header and fixed-height body whose natural height exceeds the available space by exactly 0.5 logical pixels. Verify that the body scrolls by one device pixel, then assert its top is at or below the X's bottom.

These are source-traced findings. I did not run builds or tests, as requested.