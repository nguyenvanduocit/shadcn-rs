# Research 2026-12-05: nsh (longbridge/nsh, "Native Shell")

Peer: `references/nsh`, shallow clone of `main` at `552dfae` (2026-11-24, 1,388 `.rs` files). Read: `README.md`,
`AGENTS.md`, `docs/dev/{architecture,reactive-components,scrolling-and-lists,pitfalls,tui,tooling,compatibility}.md`,
`crates/nsh-core/src/{reactive,fenwick,time}.rs`, `core/{terminal_layout,tests}.rs`, `crates/nsh-testing`.
Not read: the platform backends' code, the JS runtime, the bundler, the sandbox and packaging.
This note looks for failure modes (our rule: study problems, not recipes). It is not engine-lane research for one
task, so it has no failing tests; each lead below names the class or generator it would feed.

## What it is, and where it overlaps with us

nsh renders one app (TSX on QuickJS, or Rust) through each platform's own native views (UIKit, Android views,
AppKit, Win32, GTK, HTML, a ratatui grid, and GPUI). Rust owns the runtime, reactive graph, layout and renderer.
We paint everything ourselves on the GPU, so its whole platform layer (and most of `pitfalls.md`, ~1,000 lines of
iOS, Android, macOS, Windows and web quirks) has no counterpart here.

Same idea, independently reached (`docs/dev/architecture.md`, `reactive-components.md`):

| Idea | nsh | Us |
|---|---|---|
| A component runs once; signals drive bindings; nothing is diffed | `reactive-components.md`, "a component runs once ... nothing is diffed"; moved Rust components from re-render + diff to this | ADR-0026 |
| Reactive graph on an arena, `Copy` handles with generation | `reactive.rs:1-20`, `Signal<T>` "Copy, 8 bytes (index + generation)" | ADR-0012 |
| Owners dispose what they made; late handle reads as gone (`try_get`) | `reactive-components.md` "Signals and friends" | owner disposal, class 3 |
| Three layers, base has no styling | `nsh-core` / `nsh-base` / app's styled set (`architecture.md` "Layers") | `gui` / `primitives` / `shadcn` |
| Layout changes only dirty what they touch; cache per node | `core/layout_tree.rs`, relayout boundaries | typed `Lay`, one pass |
| Typed units and colours from GPUI | README "Acknowledgements" | same source |
| Deterministic counts as the perf evidence | `AGENTS.md` perf rule 6: `nsh test --trace` item counts and timings per hot-path change | `<NAME>-MEASURE`, `score.py --measure` |
| Seeded random edits judged against a from-scratch rebuild | `core/tests.rs:37981` `mod layout_consistency` | the seeded generators |
| Injectable clock, manual stepping | `time.rs:1-14`, `Clock::manual`, `advance_clock`, `flush` answers "idle?" | `gui::clock` |
| Headless driver that acts by selector, same on every platform | `crates/nsh-testing` (`Screen`, `Selector`, agent) | agent-operated apps |
| Windowed list with prefix sums | `fenwick.rs:1-12`: Fenwick tree, O(log n) offset-of-item and item-at-offset, `f64` sums | list window |

Where it differs (so we do not borrow a limit):

- **Reactive core uses `unsafe`.** `pub unsafe trait Host` with `unsafe fn graph<'a>(self) -> &'a mut Graph<Self>`
  (`reactive.rs:83,104`). We forbid unsafe outside `gui-display`, so we cannot take its re-entry discipline as
  a type guarantee; it relies on "nothing holds a reference to the graph across a call into the host"
  (`reactive.rs:12-16`), which is a convention.
- **Layout is Taffy (CSS flexbox and grid) with RN defaults**, not typed slots. Most of its layout bugs below come from
  Taffy's caching and rounding, which we do not have. They still show what a retained, incremental layout must
  survive.
- **Backward compatibility is a first-class contract** (`compatibility.md`: nothing released is ever removed).
  Opposite of our "no backward compatibility". Not a model for us.
- **No whole-frame replay.** Its determinism is a manual clock plus headless steps; it has no input log that
  replays a frame sequence, and no cold-check referee beyond layout. Our verification is stronger here.
- **Hot reload is central** (TSX hot updates). Out of scope for us.

## Failure modes worth feeding into our classes and generators

Citations are `references/nsh/<path>:line`.

1. **Incremental layout dirty-propagation misses hidden and absolute subtrees.**
   `docs/dev/pitfalls.md:49-52,69-74`: Taffy's `mark_dirty` stops at the first node whose cache is already
   empty. Nodes under `display: none`, and absolutely positioned nodes, always have empty caches while the
   nodes above keep theirs, so a view moved into such a subtree kept its old layout. The fix clears caches up to
   the root. A stale "hoisted children" list also made a freed node panic the next pass (`invalid SlotMap key`)
   and rounded an incremental layout one point off a from-scratch one.
   *Lead:* the layout generator must include hidden, overlay and out-of-flow subtrees, with moves into and out
   of them. Class 7 (nesting and wrappers) and class 9 (introduced later).
2. **Relayout boundaries: each condition was needed, and the harness found them.** `pitfalls.md:75-81`: an item
   whose size nothing inside can change is a boundary only with fixed size both ways, flex basis `auto`,
   `flexShrink: 0`, no baseline alignment. A percentage basis against an indefinite parent resolves as `auto`;
   shrinking is floored at the content's automatic minimum. "The layout consistency harness found the first."
   *Lead:* any shortcut that stops dirtying at a boundary needs the generator to vary exactly the
   conditions the boundary relies on.
3. **"A changed text measures as before" shortcut.** `pitfalls.md:82-88`: skip relayout when a leaf answers every
   query it was asked since its cache was cleared the same way (at most 8 recorded answers). The record is
   cleared with the cache, never alone: dropping an answer while a layout above still holds what it was computed
   from lets a change through unseen.
   *Lead:* our "one phase of one node" invalidation has the same hazard for any memo of a measure; the referee
   should compare against a cold rebuild after a text change that keeps the width but changes the height.
4. **Fractional device-pixel ratios make every frame resend.** `pitfalls.md:55-69`: at 2.625 px/pt, a 28 pt row
   is 73.5 px, so every other edge lands on a half pixel, and `round(to) - round(from)` differs in its last
   bits with where the edges are. A scroll moved a table body by one pixel and 460-1000 mount items were sent
   per frame instead of 3. Fix: snap half pixels first so they always round up; count sizes in whole pixels
   before turning them into points; a box thinner than a pixel never rounds to nothing.
   *Lead:* this is our "no redraw in a steady frame" invariant under 1.25, 1.5 and 2.625 scales. Check that a
   scroll by whole pixels leaves chunk hashes of unscrolled content unchanged at those ratios, and that a
   0.5 pt rule survives. Candidate measure harness.
5. **A stale report from the other thread moves a list backwards.** `pitfalls.md:103-105`: a scroll report from
   the platform can predate the core's own scrolls, so each report carries how many of the core's scrolls it has
   applied, and the core adds the pending ones; otherwise a stale offset moves the window back and fires
   `onLoadMore` again. This is class 3 (a late answer) on the compositor/UI boundary.
   *Lead:* check that our scroll offsets from the compositor thread carry a generation, and that a stale one
   cannot trigger a window move or a load-more edge.
6. **Recycled list cells stay reachable.** `pitfalls.md:106-109`, `scrolling-and-lists.md:113-120`
   (`Core::set_spare`, `core/mod.rs:10776`): out of sight is not out of reach. Backends' accessibility trees go
   by props, not frames; a browser keeps hidden cells as Tab stops and test-id hits. They hide spare cells
   explicitly, and never give a never-placed cell a NaN frame (UIKit throws).
   *Lead:* for our lists with millions of rows, no recycled row may appear in the AccessKit tree, in focus
   traversal or in the agent's selector results. Add to the list-window generator's referee: the a11y tree
   equals a cold rebuild's.
7. **Rows that hold state must stay bound.** `scrolling-and-lists.md:121-129` (`Core::sync_kept`,
   `core/mod.rs:2392`): a row holding focus, an open overlay or an end of a text selection stays bound wherever
   the list scrolls; the rows on either side of the focused row are kept too, so Tab and Shift+Tab reach a row
   that exists even when keys repeat faster than the reveal scrolls.
   *Lead:* this is class 10 (state that switches off its own way back) for lists. Our "no remount that loses
   state" holds only if scrolling away from a focused row does not recycle it.
8. **Scroll-to-index on unmeasured rows.** `scrolling-and-lists.md:139-152`: the target index resolves to an
   offset from estimates; the list keeps following the pin as rows around it are measured, until the rows in the
   viewport are all measured, the user scrolls, or the items change. An animated scroll that moves away from the
   target farther than anchoring moved it was taken over by the user. A repeated End key queues nothing.
   *Lead:* our estimate-then-correct path needs the same "who took it over" rule; a generator step that mixes
   `scroll_to_index`, a wheel input and a measurement landing mid-animation.
9. **Keyed splice keeps the visible rows still.** `scrolling-and-lists.md:15-27`: inserts above the viewport keep
   what is shown in place (scroll anchoring); a keyed reorder anchors on the first visible row that kept its
   order; changing the column count remembers the anchor (`columns_anchor`) so resizing back and forth does not
   drift; load-at-start fires once per approach, never where the list opens.
   *Lead:* reorder-then-resize and resize-back-and-forth are cheap generator moves with a clear referee (the
   same anchor row at the same offset).
10. **Never re-insert a mounted child.** `pitfalls.md:42-44`: an insert of a mounted view is a move that ends its
    touches and its focus (an Android input loses the keyboard). Child diffs move only the out-of-order children,
    from the end, with `before` anchors. For us this is class 8 (identity across change) plus focus: a keyed
    reorder must not drop focus on the rows that did not move. Check it is in the structure generator's referee.
11. **Owner disposed while it runs.** `reactive.rs:24-29,375`: a `DISPOSED` sentinel is the "current owner" once
    the running owner is disposed, so anything created afterwards is disposed at once instead of attached to a
    slot that may be reused. They also cap a flush at 1,000,000 runs (`MAX_RUNS`, `reactive.rs:43,895`) as an
    infinite-loop guard. Compare with how our runtime treats nodes created under an owner disposed mid-flight
    (class 3) and what our loop guard reports (a fault that names the cause).

## Ideas that are not failures, worth a note

- **Terminal backend as another sink for the same tree.** `docs/dev/tui.md`, `CONTEXT.md`: unsupported features are
  left out, never imitated; a look made of surfaces (steps of the terminal's own background); a 16-colour
  "bandless" fallback; `terminal_layout.rs` lays out in whole cells with ratatui-style splits instead of the GUI
  algorithm, because a GUI layout in points "does not survive being put on a grid". For agent-operated apps it is
  a cheap way to run the same app headlessly with real keyboard input. Not on our release path; park.
- **Test agent waits for quiet with a cap.** `nsh-testing/src/agent.rs:1-25`: after an action, wait until no batch,
  no native animation that ends by itself (a looping spinner is not waited for), and no pending window, 100 ms
  minimum and 2 s at most. A usable definition of "idle" for an agent: finite animations count, infinite ones
  do not. Compare with the agent surface we plan.
- **`flush` answers "is the engine idle".** `architecture.md` "Time": run what is due now without moving the
  clock, and report whether anything is queued, due or in flight. Lets a headless step settle without a sleep.
- **Prefix sums in `f64`.** `fenwick.rs:1-6`: thousands of updates must not accumulate float error. Relevant to
  our list window at millions of rows if offsets are `f32`; check the type of our size accumulator.

## What would change our decisions

- If our list window or layout generator (once extended with leads 1, 4, 6, 7) finds a bug here, add the class
  or generator edit; if it finds nothing, the leads are closed with the generator as evidence.
- Nothing here argues for changing a standing ADR. The reactive and layout contracts it shares with us already
  have tests that name these classes; the value is the list above as extra generator moves.
