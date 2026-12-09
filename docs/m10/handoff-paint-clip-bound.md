# Handoff: PAINT-CLIP-BOUND (engine lane, cap 3; issue 758)

**Bug (issue 758).** A cold paint mismatch shows up when a bound style changes a virtual list's height.
LIST-GROUP's referee hit it at seed 666: a 300×400 Scenario, a list with `.height(move || height.get())`
toggled between 120 and 216 at steps 3, 12, 21 and 30, failed at cold frame 14.
- The retained heading text chunk (key 300) still carried a 216 px clip, stacked over a 120 px clip.
- The cold chunk had both clips at 120 px.
- A real `Scenario::resize` passes cold. The divergence is in retained paint clip state; the accessibility
  tree was not affected.

**Invariant.** Every step equals a cold rebuild (AGENTS.md). A read invalidates one phase of one node: a
height that changes a scroll container's clip must invalidate the paint (clip) of the chunks under it,
including pinned off-window rows such as a group heading (D278).

**Process (engine lane).**
1. Research note `docs/m10/research-2026-12-09-paint-clip-bound.md`: how the peers in `references/`
   invalidate a clip when an ancestor's size changes. Read two or three peers, e.g. Blink's property-tree
   clip-node updates or Flutter's `RenderObject.markNeedsPaint` with clip layers. Use refx, cite file:line.
2. Reduce seed 666 to a failing test. Name the failure class from `docs/failure-classes.md` and show the
   test red first.
3. Fix at the root: the state transition where a size change from a bound style fails to reach the
   retained clip.
4. Extend the paint/layout seeded generator with bound-height and bound-width edits on a scroll container,
   judged against cold.
5. Show that a deliberately broken variant is caught.

Claims: `crates/gui/src/paint.rs`, `clip.rs`, `chunk/`, `scene.rs`, `compositor/compose.rs`,
`list/virtual_list/windowed/tests.rs`, this handoff and the research note. If you need another
production path, ask once and list all of them. You may edit test files your change forces; list them.

## Round 1 report

- **Root cause.** A bound resize placed the scroll viewport, but its padding-box
  clip was updated only when paint placed a clipped descendant. A pinned heading
  could keep a 216 px inner clip after the outer list clip shrank to 120 px.
- **Fix.** Placing the clip owner refreshes the bounds of its existing clip through
  the normal property-write path. The pinned heading keeps its chunk ID and
  display list.
- **Tests.** The focused pinned-heading repro (failure classes 7 and 9) and the
  grouped-list generator both passed plain and with `GUI_COLD_CHECK=1`.
  `tools/check.sh` passed with the claimed paths. The only test file edited was
  `crates/gui/src/list/virtual_list/windowed/tests.rs`. No API snapshots were needed.
- **Broken variant.** Disabling the owner refresh produced `[216, 120]` instead
  of `[120, 120]` in the committed clip chain, plain and cold. The cold generator
  independently rejected the same mismatch at seed 0, frame 15 (class 11).
- **Generator.** The grouped-list generator now changes the bound height and
  width inside a fixed 300×400 scenario. All five seeds, including 666, passed
  with the fix.

Issue 758 was resolved as fixed. No commit was made.

## Round 2 report

- **Root cause.** A cached clip ID outlived the wrapper's clipping role when
  overflow became visible. Resizing the wrapper still wrote to that slot.
- **Fix.** Paint checks the first child's current clipper before looking up or
  refreshing the retained clip. Restoring clipping uses the wrapper's current size.
- **Red and green.** The former-owner regression failed plain and cold before
  the fix with one paint property write, one GPU clip entry written, 80 bytes
  uploaded, and 25,521 pixels redrawn. The framebuffer was byte-identical.
  All four counts are zero with the fix. The pinned-heading regression and the
  grouped-list generator also passed plain and with `GUI_COLD_CHECK=1`.
- **Generator.** The grouped-list generator restores a real window resize and
  resizes an ancestor after toggling its overflow in both directions, alongside
  the bound list size edits. All five seeds passed.

The scoped `tools/check.sh` passed. Tests are in `paint.rs` and
`list/virtual_list/windowed/tests.rs`. No API snapshots were needed and no
commit was made.
