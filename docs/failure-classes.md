# Failure classes

The kinds of bugs that review has found in code that passed its own author's tests. The author goes
through every class the change touches and says from the code why it holds. A test is written only for a class that
reading cannot settle or a bug that was reproduced, and it is seen failing first (D535). A reviewer probes every
class that applies. When a review finds a bug that fits no class here, add the class
with its first example in the same round.

Each class names the question to ask and where it bit us.

## Interruption

1. **Panic part-way.** A user closure (binding, callback, body, cleanup, `Drop`, `PartialEq`, `Debug`) panics
   in the middle of an engine operation. Does every structure stay consistent, and does the next frame behave
   as if the panicking piece were absent?
   *K4b: a panicking binding showed another attribute's old value, and a panicked binding reran on unrelated
   updates. K4b: a panicking role closure lost a virtual row's index. K4g: a panic broke FIFO order in a queue.*
2. **Re-entry.** User code called by the engine calls back into the engine: it writes a signal, opens a check,
   sets an active row, drains a queue, disposes a scope. Which borrows and half-done states are live at that
   moment? This includes trait methods the engine calls implicitly (`PartialEq`, `Debug`, `Drop`, `Hash`).
   *F1b: a check opened inside `PartialEq::eq` during `Signal::set` and inside `Debug`. K4g: a nested layout
   drain ran the next hook before the current one returned. K4c: a sibling's `on_layout` changed
   `active_from` before the list committed.*
3. **Disposal mid-flight and after.** The owner is disposed while its work is running, queued, or about to
   answer. Is the work cancelled exactly once, and is a late answer dropped, not delivered or miscounted?
   *K4g: disposal during mailbox delivery left the worker running and the sender open; an answered job was
   marked cancelled. K4c: a duplicate-key effect ran after its list state was disposed. Leptos #4457, #4847.*

## Order and values

4. **Unordered iteration.** Does any observable order (teardown, cleanup, events, reports) come from a
   `HashMap`, a `HashSet`, thread timing or an address? It must come from insertion order or the tree.
   *K4a: teardown order of an `each` followed `HashMap` order and changed from run to run. Issue 138 (D280):
   check drains and `Keyed::retain` followed `RandomState` and foldhash per-instance order. The fix sorts by a
   sequence the engine owns, never by a caller's key, and tests the drain under two hash seeds.*
5. **Laws the bound does not promise.** `PartialEq` need not be reflexive (`NaN`). A `&T` need not be
   immutable (`Cell`, `RefCell`, atomics). `Clone` need not be cheap. `Send` work may run on another thread.
   *K4a: an unchanged `NaN` item failed the cold check. F1b: a `Cell` row written through a collection
   snapshot. F1b: a lend counter was per thread, and a Rayon job crossed threads.*
6. **Repeated and mixed setters.** The same attribute set several times, as a value and as a closure, in
   different orders. Is the documented rule (replace or merge) what happens?
   *K4b: `controls(A).controls(|| B).controls(C)` gave `[A, C]`.*

## Structure

7. **Nesting and wrappers.** A control node inside another control node, as a component's root, inside
   `deferred`, a layer, or a hidden ancestor. Does every rule that holds at the top level still hold?
   *K4a: `show { each }` lost every row after the first. K4a: a component whose root was `show` lost its
   key. K4a and K4e: `deferred` wrappers broke the referee and layer identity. ENGFIX (issue 113): a key
   no focused node took went to the top `deferred` root, so a shown toaster swallowed the page's shortcut.*
8. **Identity across change.** A node keeps its identity only if its key, kind and parent's identity all
   match (React's reconciliation, Flutter's `Widget.canUpdate`). Do unkeyed siblings keep theirs when
   something is inserted before them? Can a stale id ever name a replacement?
   *K4a: a sibling's path changed when a branch before it opened. K4e: a stale AccessKit id resolved to a
   child of the replacing component; a layer got a new id when its anchor hid and returned.*
9. **Introduced later, not only at mount.** A condition checked at mount (duplicate key, invalid state)
   can also arise from a later edit, an in-place replacement, or a count-preserving change.
   *K4c: a duplicate key present at mount was reported; one created by a later edit was not.*
10. **State that switches off its own way back.** A node whose bound attribute hides or disables it, so
    the event or binding that would restore it no longer runs.
    *K4b: a node hidden by its own bound `disabled` never came back.*

## Verification and scale

11. **A referee that shares the path it checks.** The cold check or referee computes its answer with the
    same function, the same records, or at the same moment as the live path, so it repeats the bug. It must
    compute independently, read the real output (the tree, not the commit's notes), run after the commit,
    and be shown to catch a deliberately broken variant.
    *K4a: the referee read the commit's own records and missed lost rows. K4e: the cold check accepted two
    layers swapping ids. K4c: the pin check ran before the new plan committed.*
12. **Check or cold work touching live work.** A check, fork or cold frame cancels, writes or advances
    something live.
    *K4g: a cold check cancelled a live worker. F1b: a check wrote a live value through a lent borrow.*
13. **Growth per frame and quadratic scans.** Anything appended on every commit must be drained or bounded.
    Any scan over N items done for each of N items is quadratic.
    *K4a: duplicate-key reports grew by one per commit. K4g: idle frames scanned mailboxes quadratically.
    K4e: parking N hidden siblings scanned N(N−1)/2 entries.*
14. **Lint holes.** A lint that bans a call must also catch it through `use` aliases, renames, sibling
    modules, relative paths and macros, and its test must include each of those forms.
    **Shared-lint suppression:** an allow/expect written for one ban also silences another ban carried by the same lint.
    *K4g: `Instant::now()` was missed under an alias, a sibling import, a relative path and a macro.*
15. **State gated per mechanism.** When a node gains a state that must stop all of its user code (frozen,
    disposed, poisoned), is the state checked at the one gate every engine-to-user call passes through, or
    separately in each queue (effects, callbacks, hooks, timers, mail, tasks), so a queue without the check
    still runs it? The test must drive every kind of engine-to-user call against that state.
    *K4d: a leaving (frozen) row's `clock::after` timer ran while its exit played; mail and port answers
    had no check either. D551: a leaving copy's text field was not a binding, so it kept its claim on the
    `TextField`, wrote its scroll and showed what was typed in the field that came.*
16. **Shared flag across owners.** A flag or queue meant for one owner (a root, a window, a control node) is
    kept once per runtime, so another owner's step clears or drains it early.
    *K4d: one runtime-wide "structure pending" flag and parked queue; resolving an unrelated root released
    a removed branch's effect before its own control node froze it.*
17. **A scarce process-wide resource taken per owner.** Each renderer, window, runtime or check copy takes
    some of a resource the OS or driver grants per process (GPU counter buffers, file handles, threads), with no
    budget. Does it still work with N owners alive at once, as parallel tests or many windows make them? Does
    running out degrade gracefully rather than fail?
    *ENGFIX (issue 114): every chunk runtime, and its cold-check copy, made two timestamp query sets. Metal
    grants a process about 32, and wgpu turns a failure to make one into a lost device. The ninth scenario
    checked cold at once panicked in wgpu.*
18. **Read once where it used to be read again.** When a body moves to run-once, does every value its old
    render read (theme and design, props, context) become a binding or a structure control, rather than a
    value captured at setup? Does the cold check rebuild run-once bodies, so that a captured stale value
    differs from the cold result?
    *SLICE r1 review (Claude): the run-once select's trigger, list and items stayed light after a switch to the
    dark scheme, because `theme()` was read once at setup, while tabs followed the scheme. The combobox demo's
    rows did the same. The cold check passed, because it never re-ran a live instance's setup.*
19. **A late call into a disposed owner.** A handle that outlives its component (a model, a callback, a
    sender held by the caller) is used after the unmount. Is the call dropped, or answered with "gone", rather
    than reaching a slot that was disposed?
    *SLICE r1 review (Codex): `once::UseModel::set` after the unmount checked the parent's live signal, then
    wrote to the `write` slot of the disposed child scope, which panicked.*
20. **A detector below the noise floor.** Does an incident or budget detector fire during ordinary operation on
    an idle app? Its threshold must be in the unit and at the scale its consumers (buckets, budgets) assume.
    *FIELD-REC r1 (Claude): the `slow-input` budget was 50 µs against 50 ms buckets, so ordinary clicks recorded
    incidents in every session.*
21. **A per-key cap enforced on multi-key items.** When an item carries several keys and a cap applies per key,
    can evicting the item for one key's cap delete the last copy for another key?
    *FIELD-REC r1 (Claude): retention deleted a session once its common `hang` signature had two newer copies,
    losing the only report of a rare panic.*
22. **Shutdown that joins a thread running user code.** Can a slow or hung user callback hold up close, drop or
    exit with no bound?
    *FIELD-REC r1 (Claude): with field recording on, closing the app joined the UI thread with no timeout, so a
    3 s handler delayed exit by 2.7 s.*
23. **Replayed state installed on one thread.** When a value was process-wide live (a seed, an epoch, a clock
    origin), does replay give every thread that read it the replayed value, not only the thread that starts the
    replay?
    *FIELD-REPLAY r1 (Claude): replay seeded only its UI thread, so `gui::random` in a `gui::spawn` job drew from
    the replay process's own origin and two replays of one log differed.*
    And the converse: does the replayed value reach only the replay's threads? A process-wide install leaks it to
    every other thread of the process (a test running beside a replay read its frozen clock).
    *TREE-GREEN-2 (issue 979, review r1 T1): the replay's clock and seed are thread membership. Every engine thread
    that runs app code (a `gui::spawn` job, a list's view worker, a window's UI thread) starts through
    `port::app_thread`, which carries its starter's membership. A raw `std::thread` the app starts itself during a
    replay is not an engine thread and reads the process's own clock and seed.*
24. **A target chosen by position, not by meaning.** When a check picks "the first" record of a kind as its target
    (the first incident, the first error), can an ordinary, machine-dependent record come first, or can a later
    event satisfy an earlier expectation?
    *FIELD-REPLAY r1: a startup hang line before a panic made replay chase the hang and report Diverged (Claude);
    a later input advanced the clock and a timer panic was credited to an earlier line, or missed and reported
    Clean (Codex).*
25. **A budget spent on a queue or on contention.** Does a deadline or budget meant for the work also count time
    spent waiting for a shared lock, slot or CPU, so a correct job beside a slow one, or on a loaded machine, is
    reported as hung or refused? Does the suite pass under the default parallel test runner and at the load the
    machine really runs at, not only `--test-threads=1` on a quiet machine?
    *FIELD-REPLAY r2 verify (Claude): `execute` started the replay deadline before taking the process lock, so a
    replay beside a hung one reported `Hung { frame: 0 }` for a correct app, and 6 of 15 tests failed in parallel.
    FIELD-REPLAY r3 verify (Claude): a wall-clock budget of the log's last stamp + 5 s covered startup too, so at
    load 17–25 a correct 47 ms replay printed `hung at frame 0` and exited 1.*
26. **A second path to one judgement.** A feature re-derives a result that a shared path owns
    (hit, hover, focus, the shown frame) by remembered identity, and skips that path's rules
    (occlusion, clip, modal, coordinate frame) and its state.
    *PLOT-HOVER r1: a re-hit by id ignored an overlay, an ancestor clip and the compositor scroll,
    and told a leave twice.*
27. **Stale snapshot in a run-once body.** A mounted body embeds a signal value in its description.
    Can a later write leave that value on screen? The cold traversal reuses the description. The write must
    identify the live body, signal and read site, including reads through a computed, collection or nested
    construction scope. A trigger that collects several inputs must check them all before notifying anyone.
    Exercise explicit snapshots, nested callbacks, failed setup, disposal and reuse of the same arena slot.
28. **A ratchet looser than the step it locks.** Does the gate a round adds (a ceiling, a budget, a count
    assertion) still pass when that round's change is reverted? Show both outcomes on the same assertion:
    green with the change, red without it.
    *TOAST-ALLOC r1 (Codex, Claude): a 2,650 Burst 30 ceiling also accepted the pre-change 2,641; r2 set 2,150,
    green at 2,146 and red at 2,626 with the old announcer restored.*
29. **A shared resource provided inside its consumer's own scope.** Is a lazily built shared resource (a cache,
    grammar set, font or atlas) owned by something that outlives every consumer? Or does it land in the first
    consumer's private scope, where siblings can't see it, so that each one rebuilds it? Warm the resource, mount
    one consumer and then N siblings, and measure the extra cost per sibling. The owner must outlive the
    siblings, and per-consumer state must stay independent when one sibling changes or unmounts.
    *API r1 (Claude): each CodeBlock built its own 22 grammars in its own setup scope, about 126k allocations
    and 39 MB per block; r2 moved them to a process-wide immutable `OnceLock`, and 20 blocks dropped from 2.7M
    to 181k allocations.*
30. **A wake consumed by a hold.** When a hold gate postpones a source's shared
    re-read, does the wake survive until thaw? Edit a frozen provider, revive it
    with an external consumer still mounted, and check the revival frame and
    subsequent edits against a cold rebuild.
31. **A retained identity transform picks a different raster path at rest.** When nested transforms retire
    independently, compare clipped edges and glyphs on the projected deadline frame with the next UI commit.
    A retained matrix can map every point identically while still selecting a different drawing primitive.
32. **A source grapheme spans several display units.** When text expands, can a display cursor land
    inside the original grapheme? Can a bounded output run split a character before all its geometry
    has been counted? Compare editing against the source and accessible geometry against an
    independently shaped display literal at both sides of a run boundary.
    *GUI-TEXTCASE r2: forward Delete removed only ß from ß plus an acute accent. After 254 preceding
    characters, the 255-entry AccessKit run limit discarded half the advance of uppercase ß.*
33. **A queue drained until empty before due work.** Does a loop wait until a queue is empty before it
    runs work that is already due (a frame, a timer, a close)? If the queue's producer keeps pace with its
    consumer, the due work never runs. Due work takes its place behind what was queued when it fell due
    (Android posts the frame at its vsync stamp), and anything that arrives later goes after it. The test
    floods the queue from inside the handler, so the queue never empties.
    *ENGINE-FAULT (issues 19, 20): after the render thread failed, the UI's own frame ran only once the
    input channel was empty, so an input flood held the frame back with no bound.*
34. **A clamp in a relocatable frame.** When coordinates are rebased into a band, does every clamp
    on input or a target still use the logical range? Compare one large impulse, several impulses
    delivered before a commit, and small steps across a band boundary against a model in data
    coordinates. Drawing can separately clamp to the built range.
    *LIST-COORDS r1: band coordinate zero clipped upward input from the middle of a million-row
    list even though the logical start of the data lay much farther above the viewport.*
35. **Constraint construction against reference.** Can the live path and referee agree because
    they use the same incorrect constraint? Derive the referee's edges and resolved insets
    independently from layout inputs. Exercise padding, margins and boxes larger than the
    space between opposing insets. Check the assembled constraint against the peer rule as
    well as the final presented displacement.
    *L2F-BASELINE checks the first line against padding and the resolved line height. An 8 px
    child centered in 20 and 40 px with a 5 px first line must report 11 and 21 px. Rebuild
    each proposal with a fresh cache and compare both lines, even when the boxes agree.*
    *L2F-BASELINE r2 checks text in both question orders. With 30 px padding in an 80 px
    box, a fresh measure and a placement must both wrap at 50 px. Check a fixed-height
    box too, where only the last line moves.*
    *GUI-STICKY r1: both paths used the border-inset scrollport and unreduced opposing insets.*
36. **A frame composited at the wrong size.** Does each composite carry pixels laid out for the
    window's size, and do late pixels keep their own scale and top-left origin?
    *RESIZE-SYNC (issue 782): AppKit stretched the previous Metal drawable during a live resize.*
37. **A latch that outlives its reason.** When one owner sets a hold, pin or sticky flag for a reason (a
    one-shot request, a mode, a frame), does every transition that ends the reason clear it (the request
    consumed, the mode turned off, the frame over, input taking over), and does every transition that brings
    the reason back set it again?
    *MSG-SCROLL r1: the scroll handle's end hold survived a consumed `scroll_to_end` and `follow_tail(false)`, so
    a growing reply dragged a free reader; wheeling back to the end did not re-arm it.*
38. **A recorded time that is not the time the recorded work read.** For each logged UI turn, does replay
    install the sample that the live consumer read? Queue work behind a slow handler and put a timer deadline
    between the producer's stamp and the consumer's turn, including for a frame grant. Compare the exact live
    and replay callback times and check that two reads in a live turn agree with telemetry off.
    Check held drag callbacks during renderer recovery and app cleanup during mailbox retirement or window close
    for the same guarantee.
    *REPLAY-DOCS Claude r1 and issue 810: replay armed a timer at the input's producer stamp, so it expired
    before a frame whose live counterpart still held the timer.*
    Which clock a turn reads is the loop's caller's choice, never the thread's script state: does a live window
    pin the instant it records even after its setup made and dropped a Scenario, and does a loop a Scenario drives
    read the script, a move of it within the turn included? Under a script, does `field::turn(at)` record the
    instant the turn read (the script's), never a real instant no turn read? Does a dropped Scenario leave a live
    thread live?
    *HEAD-SCROLL-FAILS: an idle turn pinned `Instant::now()` over the script, so a Scenario presented a frame at
    0.9 s of real uptime before one at 30 ms of script. Its r1 fix chose by the thread's script cursor, so a live
    frame read 0 ns after setup dropped a Scenario (`clock::tests::a_turn_under_a_script_*`,
    `tests/turn_clock.rs`).*
39. **A stamp read on another clock's epoch.** Can a producer's clock advance before the consumer spends
    a pending fact? Exercise an input refresh, another layout pass, and a nested turn between them.
    *FIELD-ATTR C1: input laid out a signal edit before the frame grant. The grant advanced the reactive frame
    number, so paint attributed the pending chunk recordings to Unknown. The recording paint consumes the cause.*
40. **Work charged where it was paid rather than where it was caused.** When a resident row runs during
    a scroll, vary the cause of its operation while keeping its site and cost fixed. Only work caused by
    the scroll counts toward the three-frame row-work detector. Interleave another window at the same
    frame numbers to check that its work cannot supply a missing qualifying frame.
41. **A bounded side table that spills into the main record.** Fill a detector's identity
    table and inspect the independently encoded attribution block. Removing 40 named rows
    in one frame exhausts the remount table. Each unmount still belongs to its original site.
42. **A retry that carries only part of a failed attempt's facts.** When an attempt fails, do all the
    facts it produced (inputs, counts, timings) reach their owner on retry? A timed-out draw carried its
    inputs forward but lost its render counts. Check both on the first showing present and check that a
    later renewal cannot charge the same commit again.
    *L2F-BASELINE r2 changes a hug and a fill in one frame. A pending job placed before its
    sibling settles can run twice. When placement waits, all pending positioning and
    overflow work must still reach its owner.*
43. **A time re-aimed on a refined or fresh estimate that undercuts one already recorded.** When the estimate a time
    is aimed from changes between two reads of the same event (a vsync phase refined by a tick or fit, a timing made
    afresh by a mode change), does every consumer that already recorded the first read floor the second to the
    one record that outlives the estimate? Refine the phase by a few nanoseconds, and change the mode, with a frame
    already in the timeline; the next frame must not enter before it. Floor at the record, not at local state
    the change resets.
    *REPLAY-TIMELINE: frame 5 at 2265843249 entered the presentation timeline after (4, 2265843374), 125 ns
    back, and a 60 to 120 Hz change entered a frame 5 ms before one drawn for the old grid; `RenderThread::aim`
    now floors at the timeline's last `present_at`.*
44. **A query point quantised to the data grid before a distance test.** When a query snaps the pointer to a
    sample, a cell or a row to find where to start, does it still measure every distance from the exact
    pointer, with the same orientation as the drawing (y down when data y grows up)? Does it accept and rank by
    that one number? Hover between two samples of a sparse plot, with no scale, and under a stretch and a turn
    in both orders. A dot just outside the reach must not be hovered, and one just inside must be.
    *PLOT-HOVER-SCALE r1 (I1, C2, C1): the pointer x was rounded to a whole data x, so a plot with 40 px per
    unit saw a dot 21 px away as 40 and missed it, and one 18 px away as 0 and took it. The walk also measured
    data y up against a screen y down, so a 45 degree turn inside a 2x stretch read 14.14 px as 28.28.
    `series::Probe` keeps the exact offset and `seen_length` is the one judgement.*
45. **A counter that stops at a delegation boundary, or two compared counters over different scopes.** When a
    count is taken where work is handed to a helper (a replay, a nested pass, a mask pass, an overlay drawn into
    the same frame), does the helper report what it issued, an early return counting nothing? When two counts
    are compared or divided, do both cover the same population, and does neither keep totals from an earlier
    frame? Drive a page through each delegation (a data chunk, an opacity layer, a backdrop, icons, an overlay)
    and check each count against the calls the GPU received, over the scope it names.
    *DRAW-BATCH-COUNT r1 (I1, C1; I2): the encoder charged a chart's replay one draw and none of the pipelines
    and bind groups the replay set, so a chart reported 0 of each. The batching measure covered the canvas
    pass's parts while the encoder's total covered every pass, so a page with a layer failed their equality
    and inflated their ratio. `DataRuntime::replay` now returns its own calls, `encode_pass` returns its own
    and its nested passes' apart, and an overlay keeps its calls out of the frame's.*
46. **An age counted in frames on a path that stops drawing.** When a cache, pool or retained resource expires
    after N frames (or N commits, N turns), does it ever expire on a path that stops producing them: an idle
    window, a render thread asleep, a hidden or occluded surface, a capture or test that draws no frame? Close
    the thing that let the resource go, then draw nothing, and check that its bytes come back within a bounded
    time; and drive the paths that allocate without ending a frame (a capture) and check the bound holds there
    too. Age such a resource by the clock while nothing is drawn, with one wake to let it go.
    *GPU-QUICK r1 (Q3; Q2): spare layer textures aged by frames drawn, so an app at rest after closing a 1500x1100
    overlay held 7 MB until its next frame, which might never come; and repeated captures, which end no frame,
    grew the spares past the 64 MiB layer budget (72.8 MB). `GpuRenderer::rest` now ages spares by the clock
    while the render thread sleeps, and a capture holds layers to the budget when it ends.*
47. **Session-ordinal identity.** Does an identity that must hold across sessions (a hash that aggregation, a
    signature or a baseline keys on) take a value assigned in first-seen, mount or arrival order? Mount the same
    bodies in fresh sessions in different orders ([A, B], [B, A], [A], [B]) and check each one keeps one identity
    and two bodies never share one. Also check that two raw spellings of one identity (a relative and an absolute
    path of one file) are one, not two sharing an ordinal.
    *FIELD-QUALIFIED-NAMES r2 (both reviews): a site's code hashed `ord`, how many sites under its parent already
    shared its type name, label and call site, in first-mount order, so a router's two pages swapped codes between
    sessions and the field data merged their costs; and two raw call sites that scrubbed to one file both took
    `ord` 0 and one code. D395 keys a site by `(TypeId, call site, label)`, codes it from those alone, and aliases
    a raw key to a known code (`class47_a_bodys_code_is_the_same_in_every_session`).*
48. **A floor that trusts a record from a clock that can jump.** When a value is floored at a persisted record so it
    never moves back (a day, an epoch, a sequence), can a record written by a clock that later jumps back hold the
    floor until real time reaches it? Bound the floor to the skew it was meant to absorb, and reset past it: write
    the record from a clock set ahead by one step and by a year, then read it at the true time; the first is kept,
    the second resets.
    *TELEMETRY-DATA-LOSS r1 (Claude I1): issue 900's fix kept the shared volume ledger's day whenever it was not
    behind today, so a ledger a forward clock jump dated a year ahead was charged by every worker of the install,
    and once full it dropped every log as volume for a year. The day is now kept only up to one day ahead
    (`class48_a_ledger_dated_past_tomorrow_resets`).*
49. **Permission read from a magnitude.** Can a consumer mistake a nonzero range for permission to act?
    Give two axes equal travel and different input permissions. Exercise a wheel on each axis, a diagonal
    wheel and a programmatic jump. In issue 148 a vertical ScrollArea exposed 300 px of horizontal travel
    for a wide label. Its hidden axis accepted a 120 px sideways wheel because routing checked the range.
50. **A second projected child question in a user run.** Does a warm answer let a
    layout measure at `2w` and place at `2w+1`? Exercise both call orders, height
    and width differences, and a legal escalation that changes only unread fields.
    Refuse before entering the child. The run cannot publish (ADR-0055 §6).
57. **A skip certified by inputs the engine cannot observe.** Can a callback read a captured cell, an
    untracked value or another object's state outside the inputs a cache compares? If so, the engine
    cannot safely skip it. Publish observable values on change and let readers track their own inputs.
    *L2F-BASELINE r2 changes an absolute inset beside an equal-size text edit. A matching
    flow answer cannot certify the position. A leaf's fixed width likewise says nothing
    about whether its baselines read height.*
    *STEADY-LIST-HOOK r1 saw a captured cell change under identical geometry and certified a stale anchor
    before reconciliation. LIST-OUTPUTS exercises the missed metadata edit in
    `class9_57_metadata_changes_without_geometry` and unnecessary wakeups in
    `class11_13_57_referee_rejects_forced_publication_and_missed_wheel`.*
58. **One spec rule computed per context, each with a subset of its preconditions.** Does one
    implementation own the rule and all its conditions? Cross the conditions with every context
    that uses the rule and check actual boxes against an independent browser. Remove a condition
    and show that the matrix fails.
    *RATIO (D426) checks the automatic minimum including an explicit zero (F1), transferred limits
    at the root (#1103), grid items (#1102), and the initial percentage basis inside a flex
    container (#1104) and on flex lines (#1108) in `class58_ratio_matrix`. D433 adds
    content-derived widths, percentage limits and explicit stretch (#1119) in
    `class58_ratio_cases`. Check ownership by attempting to read the private scalar and
    passing the property as a method reference (#1120). D434 tracks the general grid
    separately in `grid_ratio_1121_general_grid_item_sizing`.*
59. **A read-after-write moved to a published snapshot.** Does a caller write a request and then
    read a settled value to decide whether the write crossed a boundary? Both reads can see the
    previous pass. Compare the prior publication with the request the caller just computed, or
    observe the next publication if the decision needs the applied result. Test the crossing and
    one more update. A request cancelled before layout must never reach a reader.
    *LIST-OUTPUTS-END r1 (#1109) left an anchored reply at 136 px when its growing tail should
    have moved it to −100 px. `class59_a_growing_anchored_reply_hands_off_to_auto_scroll` checks
    the handoff and the next growth. `publish_only_the_room_that_was_laid_out` checks a request
    made and cancelled by two sibling watchers during one post-layout walk.*
60. **A command that subscribes its caller.** Does an imperative request (a scroll, a reveal, a splice) read through
    tracked getters, so that an effect calling it re-runs on every publication and issues the request again against
    the reader? Does it decide from the published snapshot instead of the live model, so that a change made earlier in
    the same callback is invisible to it? A command runs untracked and reads live state only (D431). Test: an effect
    issues a one-shot command, then the reader scrolls. The effect must not run again. Also append, then reveal, in one
    callback. Add a debug fault when a command adds a dependency.
    *SCROLL-OUTPUTS r1 (Codex 2, 3; Claude 1): a reveal effect re-ran 4 times and a 60 px wheel ended at 120. An
    append then a reveal in one callback stayed at top 20 instead of 1,920, because the command saw the previous
    length.*
61. **A permission toggle that acts.** Does turning on a permission or mode (follow, auto-scroll, snapping, a
    hold) also perform the action it permits, so that a toggle driven by app state (a stream starting again, a prop
    changing) moves the reader? Enabling a permission only arms it, judged against the last settled state. An action
    is an explicit command (D436). Test: with the reader away from the target, toggle the permission off and on with no
    new content. Nothing moves. Then return within the tolerance, and the permission takes effect.
    *FOLLOW-WITHIN r1 (Codex, Claude): restarting a chatcn stream turned follow on and pulled a reader 100 px away back
    to the end (1504 to 1604) with no new content.*
62. **A key disagrees with what the answer reads.** Does a single-line column run twice when only the
    available-height keyword changes? Can a wrapped column reuse the wrong line breaks, or a centred child
    the wrong baseline, when the height changes? Vary one input at a time. Count runs and compare the
    requested fields with a fresh subtree. Flip definiteness at identical sizes, vary the available height
    of a fixed paragraph and ask for all four margin modes. Record each optional input at its getter,
    propagating a forwarded block limit only when consumed (D446). Under D454, stretch reads the token
    when it creates a known height. For every forwarded probe the parent inherits the selected answer's
    limit read, including on a hit after a different run. Prime a keyword item, change only the limit and check sibling positions
    even when the outer size stays fixed. An unused forward must still reuse one entry.
    Give a leaf neutral values for undeclared inputs. Compare both margin
    sets and collapse-through, and reject duplicate insertions. Cross the slot limit in one pass and
    re-ask its first question before trimming at invalidation.
    *D441. A missed definiteness read returned a 20 px baseline instead of 50. A forwarded limit left
    an inline child at 60 px after its parent grew to 90.*
    *IMA-EDGE r1. A wrapped row reused 20×80 at a limit of 80 instead of 10×80. A keyword
    item left its sibling at x = 16 instead of 68. See `typed_layout/forwarding.rs`.*
    *IMA-KEYS (#1126, D439). Seeds 3 and 1000000 split equal vertical answers at 66 and 6 px respectively.*
63. **A length outside the layout domain.** Can a legal tree push a question, an answer, a placement, a
    margin set or an overflow past ±2^25 px, or to infinity or NaN? Look for an operation that compounds
    across nodes: a 1fr/2fr grid over a column-wrap chain triples per level and passes f32 max near 156 levels,
    after which NaN free space turns every cache hit into a miss. Hold the domain at the three channels
    between nodes, not at producers, which are an open set (ADR-0055 §7, D462): the question (`Asked`), the
    answer (`Sealed`) and the placement (`Published`), each a newtype whose private constructor admits, so a
    path that skips admission does not compile. Clamp entries off the layout path: style lengths, tracks,
    weights and ratios when the style is built, `Lay`'s `Px` and `Fraction`, leaf measures. Keep the fixed
    point: a container lays its children out in the size it answers, so its own size is admitted where it
    comes from its content (`Sum`), a ratio or a percentage over 1. Admission is the same in every build (no
    debug-only assertion). Test with hostile magnitudes (0 to `f32::MAX`, ±∞, NaN) in every input field at
    depth 1–4 under every container kind and spliced into chains past the depth where f32 overflows, on four
    schedules and in a cold rebuild, with a referee that walks every channel with its own literal E, a
    fixed-point referee, and each piece made the identity turning one of them red. Compare with Chrome
    controls past E; Blink saturates at `kMaxValueForCssLength`.
    *IMA-EDGE (#1147). The ColumnWrap/FrGrid pair reached 9.6e31 px at 128 levels.*
    *IMA-EXTENT r1. 25 R5 chains were missing producers: flex container sizes, typed outer and line sums, and
    block container outer sums. On seed 261 the block size had to saturate before its children ran. A padding
    of 6e25 or a margin of 300% escaped until style entry clamped it; then auto margins, `Edge::Span` and the
    `Lay` inputs escaped in review, each a new producer (D462 moved the guarantee to the channels).*
    *IMA-MEMBRANE. See `typed_layout/membrane.rs` (R-a `hostile_magnitudes_stay_in_the_extent`,
    `hostile_values_spliced_into_the_depth_chains_stay_in_the_extent`, R-d
    `a_container_lays_its_children_out_in_the_size_it_answers`, R-b `each_membrane_piece_is_needed`) and
    `depth.rs` `lengths_stay_in_the_layout_extent`.*
64. **A second bound that disagrees with the first's geometry.** A window is chosen in pixels, then cut
    again by a row count. Does the cut pick rows by index, from the anchor or from the edge, so that
    the rows it keeps are not the rows the pixels show? Then a tall row past a run of zero-height rows
    is left unbuilt and unpainted, the anchor lands on a row the viewport does not show, a jump lands
    short, a wheel step is swallowed, or the scroll position clamps to the rows that were built. The
    second bound must choose from the same geometry as the first: every visible row at least one
    device pixel tall, then rows below one pixel from the top until the budget is spent, with gaps
    standing in for the rest at their own heights. Take the device scale where the window is chosen.
    A rule that runs only while a request is pending must hand back to the geometry once the request
    is applied, as a cold plan would. Test with a model that sums its own heights, never through the
    list's tree. Give it a pixel check of every row one device pixel tall or more. Use zero-height
    runs longer than the budget, rows of half a pixel at 1x, 1.5x and 2x, scale switches, edge-exact
    reveals, follow-end growth and a `Stick::Row` past the cut rows, plain and cold.
    *LIST-WINDOW-ROWS r1 (#1154, D452). A contiguous cut by index from the top. A jump to row 30 of a
    list with 3,000 zero rows landed at 560 instead of 720. Ten wheel steps of 24 px did not move it.
    Rows 3,040–3,056 at top 960 were not painted. r2 (D455) found more. A reveal target kept built
    after its request differed from the cold plan. A tall row below the top became the anchor with
    its offset clamped to 0, which moved the view 117 px. A `Stick::Row` over cut rows clamped to
    the rows built (top 0 instead of 11). r3 (D457, D458): one edge rule in the slow path and the
    referee, the planner's rows; a row that starts on the bottom edge is not tall, or the window
    creeps one row per pass (142 unmounts). Rows built before get no larger allowance than rows not
    built; an opening's rows are held as pins. Tall rows are found by a max-height field in the
    tree, not by walking runs (46,081 runs per choice on 100k rows of 1/64 and 2/64 px, now 1).
    See `windowed/tests/row_budget.rs`.*
65. **An answer read past the node that is checked alone.** Does a container read something of a node deeper than its
    child (a table its cells' widths, through their row and group)? The nodes between were asked nothing, so
    nothing they keep shows that it was read. Checked alone, their own answers agree and the change stops below its
    reader. Whoever reads past a node marks it at the read (`NodeCache::lose`). Test with an edit that leaves every
    answer of the nodes between unchanged, such as a wider text on one line of the same height.
    *TABLE-CONTRIBUTION (T-453). A cell's text went from "2" to "2:47-3:14 and more" and its column stayed 10 px
    wide instead of 147. See `table_contribution.rs`.*
