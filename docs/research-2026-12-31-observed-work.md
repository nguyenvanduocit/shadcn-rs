# OBSERVED-WORK: what a write owes a node that no one sees (research, 2026-12-31)

Lane: engine (reactive marks, the frame's phases, the list window, the render thread's reach). Requested by the
owner after reading Hayai ("study its theory, what must we learn"). Decision: D590. ADR: 0062 (proposed).

Nothing here was built or run. The build volume was not mounted, so the probe in section 6 is written down and not
run. Peer files were read over the network, which gives no line numbers: peers are cited by revision and symbol.

## 1. Goal, invariant, workload

**User-visible goal.** An app that keeps things mounted so that no state is lost (closed selects, kept panels, rows
around the view) pays for a change only when someone can perceive it.

**Invariant, and its owner.** Every frame a window shows equals a cold rebuild at its commit (`gui`, the cold
check). The new rule must not weaken it: a node that an observer can reach is never stale.

**Workload.** A table or log fed many times a second with a closed popup of live options beside it; a page with kept
panels; a list of a million rows scrolled by the render thread while the UI thread is busy.

**What would rule the design out.** A frame presented with a node whose binding had not run since its last write.

## 2. What we do today (read in the code)

- A binding is a `Tracked` closure with a tracker of its own. A write does not run it: it marks. The closure runs
  again at its node's next resolve, once, however often it was marked (`crates/gui/src/layout/binding.rs:9-12`,
  `:79-86`). So "many writes, one run" already holds.
- Every mark asks for a UI frame, whoever can see the node: `resolve_mark` pushes `(node, need::RESOLVE, cause)` and
  calls `frame_due()` with no condition (`crates/gui/src/layout/binding.rs:833-839`,
  `crates/gui/src/component.rs:1039`).
- A node's bindings share one mark (`Tracked::marking`, `binding.rs:40`), so a mark names the node, not the phase.
- Paint records what lies within 4000 px of its clip, "Chromium's cull rect", so that "a scroll within it records
  nothing again" (`crates/gui/src/paint.rs:110-112`). The render thread scrolls inside that without the UI thread.
- A virtual list builds its viewport and a prefetch margin of one viewport on each side
  (`crates/gui/src/list/virtual_list.rs:2062`), and "prefetch and compositor travel share the same row allowance on
  each side" (D453, `virtual_list.rs:137-139`). A prefetched row is therefore one the render thread may show.
- `dormant` is "laid out but not shown (not painted, hit, focused, given keys or read by a screen reader)"
  (`crates/gui/src/element.rs:3324-3330`). It is a binding resolved in the layout phase, parent first, and written
  to the frame node (`docs/adr/0026-a-component-runs-once.md:527-528`).
- A hidden or occluded window is granted no frame (ADR-0015, ADR-0056 section 1). Marks wait; the app's effects run.
- A leaving row's bindings are held by a gate: each "keeps what it gave, still marked", and runs again "at the first
  resolve that is not held, if what it read changed" (`binding.rs:26-31`, `:70-77`). Holding a binding while its
  mark survives is therefore a mechanism we have.

**Consequence.** A write read only by a paint binding of a dormant node costs a UI frame, a resolve and a run of the
closure, and changes no pixel, hit or accessibility node. The same holds for a node further than 4000 px from its
clip. A prefetched row is different: its pixels can be shown before the next UI frame, so its work is owed.

## 3. Peers

| Peer (revision) | Where | Rule | Assumption that makes it correct | Where it breaks |
|---|---|---|---|---|
| Jane Street Incremental (`371fc83a`) | `src/incremental_intf.ml`, header; `src/state.ml` `became_necessary`, `became_unnecessary` | "a node is necessary if there is a path from that node to an observed node"; stabilize "will not compute unnecessary nodes"; a node is in the recompute heap "iff [p] is necessary and stale"; on becoming necessary it is recomputed once if stale | staleness is a stamp comparison, so an old value is trusted only when no input changed | side effects in a node are not run while it is unnecessary; `on_update` handlers get no `Changed` for it; `Unordered_array_fold` must do a full compute because it missed deltas |
| Blink display lock (`6018d65d`) | `core/display_lock/README.md`, `display_lock_context.h` (`ShouldStyleChildren` … `ShouldPaintChildren`), `display_lock_context.cc` `Unlock` | the lock "block[s] dirty-bit propagation and restor[es] the dirty-bit state upon unlocking"; the element itself always renders; a forced update replays a phase and "implies all previous ones", paint is never forced | the locked box has size containment, so nothing outside reads what is skipped | visibility comes from an IntersectionObserver that is a frame late, so it "stay[s] unlocked for two frames"; an unlock that shrinks the box relocks it (the scroll-anchor TODO in `Lock`); fast-path updates had to be cancelled on lock; `crbug.com/1262742` (stale blocked change after disconnect) |
| Vue (`1d11d9d0`, and branch `minor`) | `packages/reactivity/src/effect.ts` `pause`, `resume`, `trigger`; `effectScope.ts` | a paused effect is flagged; a trigger is recorded, not run; `resume` runs it once. On `minor` (alien-signals, our core) the node's `Dirty`/`Pending` flags are the record | the effect has no duty to the outside world while paused | `watch` callbacks pause like render effects, so missed values are lost; an effect made inside a paused scope is not paused; `KeepAlive` does not use it, and issue #5386 (kept components still update) is open because pausing user watchers "would be a breaking change" |
| Flutter (`e5eacc24`) | `rendering/viewport.dart` `scrollCacheExtent`; `sliver_multi_box_adaptor.dart` `paint`; `rendering/proxy_box.dart` `RenderOffstage` | cache-extent children "are laid out even though they are not (yet) visible"; they are painted only when they intersect; `Offstage` lays out and skips paint, hit test and semantics | the raster thread shows only what the UI thread painted | no gate on rebuilds of a hidden subtree was found; `TickerMode` exists only to mute tickers there |
| Compose (`35c039a5`) | `ui/layout/SubcomposeLayout.kt` `PausedPrecomposition`; `runtime/Composition.kt` `deactivate` | a state change read by a paused precomposition means it must "be resumed before it is used"; a deactivated composition drops its observations and is recomposed on reuse | use always passes through one gate that completes it | "Nested prefetch logic is best-effort" |
| Hayai (`893cba2f`) | `src/reactive.rs:1235` `Scope::sleep`; `src/ui/list.rs:890` `wake_rows` | effects under a sleeping scope are parked and run once on wake; tiles further than a quarter of a view sleep, except the focused and the pressed | the row is not shown while asleep | the scope holds the row's own effects too, so app side effects stop; its render thread scrolls on its own, and nothing found ties its reach to the awake band |

**Read together.**
1. All six record the change and defer the work; none drops it. The record is a flag or a stamp on the node.
2. The three that are correct by construction (Incremental, Blink, Compose) define *observed* first and derive the
   rest. The two that pause by scope (Vue, Hayai) stop user code as well, and that is where their failures are.
3. Blink's late observer is the one failure that would cost us the invariant. We do not have it: `dormant` is
   resolved in the layout phase of the frame that shows the node, before paint.
4. Wherever layout is skipped, the box's size is fixed from outside (Blink's size containment and
   `contain-intrinsic-size`). Where it is not, layout stays live (Flutter).

## 4. What follows for us

- **A prefetched row is observed.** The render thread may show it before the next UI frame (D453). Putting it to
  sleep as Hayai does would let a window show rows of two different times. That gain is not available to us at
  this prefetch; section 5 of the ADR says what would change it.
- **Unobserved today, and still paid for:** the paint, property and accessibility phases of a node under a dormant
  boundary, and the paint phase of a node outside every cull rectangle.
- **The gate is one site.** Every binding's mark passes through `resolve_mark`. Failure class 15 (state gated per
  mechanism) is answered by gating there and nowhere else.
- **The record exists.** A mark that survives a hold is what the leaving gate already relies on; failure class 30
  (a wake consumed by a hold) is the test of it.

## 5. Failure classes the change touches

| Class | Answer |
|---|---|
| 3 Disposal mid-flight | a blocked mark belongs to its tracker and goes with it; the boundary keeps node ids, checked by generation on replay |
| 10 State that switches off its own way back | the binding that makes a boundary dormant sits on the boundary node, which is never blocked (Blink: "the self rendering always occurs") |
| 11 A referee that shares the path | the cold build resolves every node and knows no boundary; what it compares (chunks, hits, accessibility) holds nothing of a dormant subtree, so it needs no exemption |
| 15 State gated per mechanism | one gate, `resolve_mark`; effects, timers, mail and handlers are not gated at all |
| 30 A wake consumed by a hold | the blocked mark is replayed by the frame that makes the node observed; the broken variant drops the replay |
| 46 An age counted in frames | a blocked node's caches age while it draws nothing; shaped text of a dormant subtree is kept by ADR-0008's rule today and must stay so |
| 57 A skip certified by inputs the engine cannot observe | unchanged: a binding already runs again only when what it read changed |

## 6. The probe that was not run

`Scenario::measuring`, 200 x 100, rows of 10 px, one row holding a bound colour or a bound word; two edits, then
`visits.resolved`, `paint.recorded`, `drawn.encoded`, `drawn.uploaded`, `drawn.damage` and `drawn.submitted` for:

| Case | Expected from the reading |
|---|---|
| row seen in a scroller | resolved 1, recorded 1, damage > 0 |
| row at 1500 px in a scroller (inside the cull rectangle) | resolved 1, recorded 1, damage 0 |
| row in a dormant subtree | resolved 1, recorded 0, damage 0 |
| row seen in a virtual list | resolved 1, recorded 1, damage > 0 |
| prefetched row of a virtual list | resolved 1, recorded 1, damage 0 |
| row of a virtual list that is not built | no frame |

If the dormant case shows no resolve, the ADR's first step is already true and only its test is missing.

## 7. Not known

- Whether a node's shared mark can tell a paint binding from a layout binding at the time of the write (section 2
  says it names the node). The ADR assumes a per-node flag, fixed at mount, for "has a layout-phase binding".
- How often real apps bind paint-only properties inside dormant subtrees. Field data (D115) decides the priority.
- Hayai's behaviour when its render thread scrolls into a sleeping tile: read, not run.
