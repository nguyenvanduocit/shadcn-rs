# ADR-0062: Work is owed to what is observed

Status: accepted 2026-12-31 (the user, D591, D592; read through again by the agent, D593); the hidden-node boundary and (a), for bound styles only
paint reads, are built: clippy and the existing layout tests pass, and no test exercises the gate itself (see
"As built"); (b) is decided against. Amends
[ADR-0026](0026-a-component-runs-once.md) "The frame" (a mark asks for a frame) and
[ADR-0016](0016-paint-goes-through-property-trees-and-retained-chunks.md) (what is recorded). Research:
[research-2026-12-31-observed-work](../research-2026-12-31-observed-work.md).

## 1. Context

The engine keeps things mounted so that no state is lost: a closed select's options, kept panels, rows around a
list's view. A binding in any of them marks its node on every write, and every mark asks for a UI frame
(`layout/binding.rs`, `resolve_mark`), whether or not anything can perceive the node. So the cost of a change grows
with what was ever opened, not with what is seen, which is against "a small change costs its own size" (D519).

Hayai answers this for list rows by putting the scope of a row outside a quarter of a view to sleep. Read against
five other peers and our own threads, that answer is wrong for us in two ways: it stops the row's own effects, and
our render thread may show a prefetched row before the next UI frame (D453), so a sleeping row could be shown stale.

## 2. Decision

1. **Observers.** A node's phase is *observed* when one of these can reach its result before the next UI frame:
   the render thread (what lies in a cull rectangle of a shown window, and every built row of a list), a hit test,
   the accessibility tree, or app code that reads the node (a `NodeRef`, focus, a reveal, `Members`).
2. **A mark on an unobserved phase asks for no frame.** It is recorded on the nearest *boundary* above the node and
   goes no further up, as Blink's display lock blocks dirty bits. The binding's own mark stays set.
3. **The frame that makes a boundary observed replays its marks first.** They resolve in that frame's layout phase,
   before paint and accessibility. No frame shows a node that became observed and was not resolved. Each binding
   runs once, however often it was marked (already true of `Tracked`).
4. **Only bindings are blocked.** Effects, computeds, timers, mail and handlers run as they do today. An effect has
   duties outside the window; a binding has none but its node's phase.
5. **A boundary is never blocked itself.** The binding that makes it unobserved sits on it and always resolves.
6. **Boundaries, in the order they are built.**
   - (a) A dormant node (`Div::dormant`): the paint, property and accessibility phases of every node under it. A
     node under it that has a layout-phase binding resolves as today, since a dormant subtree is laid out.
   - (b) The paint phase of a node no cull rectangle holds (`paint::CULL_MARGIN`).
   - (c) A window that is granted no frame (ADR-0015, ADR-0056) is one already; this record names it.
7. **A read forces a replay.** App code or the engine reading a blocked node's result (focus moving in, a reveal,
   `Members`, devtools `node` or `screenshot`, a capture) replays the boundary's marks for the phases it reads, each
   phase implying those before it. A list of the reasons lives beside the gate.
8. **A built list row stays observed.** Prefetch and render-thread travel share one allowance, so a prefetched row's
   bindings run as today.
9. **The referee does not change.** The cold build resolves everything and knows no boundary. What it compares
   holds nothing of an unobserved phase, so it needs no exemption. The broken variant drops the replay of rule 3;
   a scenario that writes under a dormant boundary and then shows it must fail the cold check with it.
10. **The count.** `crates/gui/tests/small_change.rs` gains a line: an edit that only an unobserved phase reads
    costs no UI frame, at 20 rows and at 200.

## 3. Alternatives

- **Sleep the scope of a far row (Hayai, Vue's `EffectScope.pause`).** Rejected: it stops app effects (Vue's open
  issue 5386 is this), and it lets the render thread show a row of an older time.
- **Two bands in a list: built rows the render thread may reach, and built rows beyond that asleep.** Not now. It
  buys mount time only, and no measure shows mounts are what a scroll waits for. See "Revisit when".
- **Skip layout under a boundary too.** Not now. Every peer that does fixes the box's size from outside first
  (Blink's size containment). ADR-0027's `Exact` boundary could carry it; it needs its own decision.
- **Leave it.** Rejected as the standing rule: the cost is small per write and unbounded in what an app keeps
  mounted, and the wrong fix (sleeping rows) is the one a reader of Hayai reaches for first.

## 4. Consequences

- A mark can no longer be assumed to bring a frame. Code that waits for "the next frame after a write" must force
  the read it wants (rule 7). The task lists such callers before it changes the gate.
- A node's mark names the node, not the phase. The gate needs one bit per node, fixed at mount: "has a layout-phase
  binding". If that bit cannot be had cheaply, (a) covers fewer nodes, never wrong ones.
- The gain of (a) and (b) is not measured. This record is a contract first; D475 keeps its speed for `n.0.0`.

## 5. As built (2026-12-31, D591)

Written with no build volume mounted, at the owner's word ("code blind, no tests"): `rustfmt --check` passed, and
nothing was compiled, linted or run. The first build decides whether it stands.

- **A fourth boundary, which section 2 missed: a hidden node (`display: none`, `Extra::offstage`).** The tree
  already kept marks below one from going up (`LayoutTree::mark_by`, "Chrome's `content-visibility` rule"), but
  every such mark still asked for a frame. This is the boundary built.
- **Mechanism.** `layout::MarkLog` holds the marks and `unseen`, the nodes a hidden node holds. `resolve_mark`
  pushes its mark as before and calls `frame_due` only when its node is not in `unseen`. The mark waits in the list;
  `take_marks` takes it at the start of the next pass, which the write that shows the hidden node asks for, so the
  node resolves before that frame paints (rule 3) with no replay code of its own.
- **Kept in step at one site.** `patch` calls `LayoutTree::set_unseen` when a node's `hidden` differs from its
  `offstage`: every node it holds (children in flow and offstage, declared layers) goes in or comes out, the node
  itself never (rule 5).
- **Only ever too small.** A slot given to a new node is taken out (`alloc`), and a repair after a panicked pass
  empties the set. A node wrongly out of it costs a frame; a node wrongly in it would show a stale value. A layer
  withdrawn for a lost span anchor is not hidden by `offstage`, so it is not put in.
- **Why no replay code is needed, for either boundary.** A pass always takes every mark first, so at each frame
  everything is resolved; only the *asking* for a frame is left out. What must hold is that nothing reads the
  blocked result between two passes: a hidden node is in no frame, and a dormant one is laid out and not painted,
  hit or read (`Look::invisible` holds `dormant`).

### Boundary (a), dormant, the same day (D592)

Written blind as well. It is narrower than section 2 says, by choice:

- **What is blocked.** The mark of a node's bound *styles* alone (`binding::style_mark`, which `StyleBinding`
  takes in place of `resolve_mark`), and only while the node is in `MarkLog::unshown`: it is dormant, and every
  bound write of its style and of its spans' styles writes fields of `value::Fields::PAINT` only (background,
  background image, border colour, text colour, decoration, placeholder and selection colour, opacity, shadows
  and ring), with no restyle (`StyleBinding::paints_only`), and motion keeps no state for it. Its text, drawing,
  attribute and layer bindings keep `resolve_mark` and ask as before, so the bit section 4 feared is not per node
  but per style binding, and costs no allocation.
- **Left out of `PAINT` on purpose:** transforms (they move what scrolls and what is hit), filters, masks and
  backdrops (their layer paths were not read).
- **Kept in step at one site.** `patch` writes the node's membership after each resolve. A node whose dormancy
  changes resolves (its `Inherit` differs, and `Inherit::paints_as` compares `dormant`), so the set is exact
  after every pass. `alloc` and `repair` take nodes out as for `unseen`.
- **The dormant node that binds `dormant` itself** has an attribute binding, whose mark is `resolve_mark`: rule 5
  holds with no special case.
- The trackers a node's own resolve and placement run under (`Tracker::run`) now leave the frame unasked under a
  hidden node too.

### Read through again, the same day (D593)

The owner asked for the open points to be settled by reading and reasoning, with no test. Each line names what
was read. Nothing was compiled.

- **A fault found in the dormant boundary, and closed.** A dormant node is not hidden, so `resolve_own` samples
  its motion (`patch.rs`, `if !quiet { … pass.motion.sample … }`). With its frame withheld, a bound colour with a
  transition would change at the frame that shows the node and play there, in sight; today it plays at the write,
  unseen. A node is in `unshown` only while `Extra::motion` is false. `Motion::sample` keeps a state, and reports
  `kept`, for every node whose style declares a transition, an animation, an exit or a report, so the flag is set
  from the first resolve of any such node.
- **Opacity, shadows and ring join `PAINT`.** Three readings: `paint::record_node` returns at once for a node
  whose look is invisible, and `place` sets that for a dormant node; the effect of an invisible node is drawn at
  opacity 0 whatever its own; what scrolls is the layout engine's overflow rectangle, which has no term for
  shadow or ring. So nothing these fields change reaches a pixel, a hit test or a scroll range while the node is
  dormant, and the pass that wakes it takes the mark first.
- **The waiting marks are bounded.** A tracker that is marked loses its watching flag and stays dirty, "not
  notified again", until its tracked run (`reactive/runtime.rs`, the render branch of the queued run and
  `render_run`). So a tracker pushes one mark between two resolves of its node however often it is written: the
  list holds at most one entry per tracker while no frame comes (failure class 13).
- **The hidden set cannot keep a shown node.** Three guards instead of one walk: a node that resolves with no
  hidden node above it takes itself out; a show does not go below a node that is hidden itself, so what that one
  holds stays unseen; `MarkLog::set_unseen` writes only on a change. The first also covers a layer whose node the
  layer loop held out during the walk.
- **Still unread:** whether a pass can end with a node in `unseen` that was reparented out of a hidden subtree
  without resolving. A moved node's `Inherit` differs, which resolves it, but the move paths (`project_children`,
  held layers) were not read to the end. If one exists it shows as a stale node, the costly direction.

### First build (2026-12-31, on the internal disk)

- `cargo clippy -p gui --all-targets --locked -- -D warnings`: clean, with no change to what was written blind.
- `cargo test -p gui --lib -- layout::tests hidden dormant offstage`: 158 pass, 1 fails
  (`hiding_and_revealing_allocate_no_more_than_a_resolve`, 12 allocations against 11). It fails with the same
  numbers when the three sites `patch` calls this code from are compiled out, so it is not this change: issue
  #1277 on TEST-HYGIENE.
- `cargo test -p gui --test small_change`: 7 pass. The hidden, dormant and offstage tests under
  `GUI_COLD_CHECK=1`: 53 pass.
- These show the gate breaks nothing that was tested. None writes under a hidden or a dormant node and counts
  the frames asked for, so that the gate withholds a frame, and that a shown node is never stale, rest on the
  reading above.

### Not built, and why

- **(b) A node outside every cull rectangle: decided against (D593).** It can be made correct: every UI frame
  runs `LayoutTree::layout`, which takes all waiting marks before paint (`App::draw_frame` → `lay_out` →
  `write.rs`, `take_marks`), and a culled node is in no recorded chunk, so the render thread cannot show it until
  a UI frame records it. It is not built because of what it costs for what it buys. Only paint knows a node was
  culled (`record_node`), so paint would have to report every culled node to the layout tree each frame, a new
  dependency from paint back into layout and a set as large as the content. It would save frames only for a
  scroller with more than 4000 px of built, non-virtual content whose off-view nodes have bindings only paint
  reads; a list's rows are observed by rule 8. That is complexity that names no guarantee and a gain D475 says
  not to chase before `n.0.0`.
- **Accessibility-phase marks under a dormant node** (`AttrBinding`): its mark is shared with the binding that
  wakes the node.
- **Rule 7** needs nothing so far: nothing reads a hidden node, or a dormant node's paint fields.
- **Rule 10's line in `small_change.rs` and rule 9's broken variant.** Not written, at the owner's word (D591,
  D593). What replaces them is the reading above (D535); what the reading cannot replace is a compile, and the
  probe table of the research note once the build volume is mounted.

## 6. Revisit when

- Field data shows a scroll waiting for row mounts: weigh the two-band list, with the render thread's reach cut to
  the awake band so that no stale row can be shown.
- A trace of a real app shows UI frames caused by writes that only culled, non-list nodes read: build (b), with
  paint reporting what it culled.
- A dormant subtree's layout shows in a trace: decide layout under an `Exact` boundary.
- The probe of the research note, once run, shows a dormant node's paint binding already costs no resolve: then
  only rules 2, 9 and 10 are work.
