# Research 2026-12-05: GUI-SHOW-DEDUP

Task: GUI-SHOW-DEDUP (engine lane, D219). Issues (guard numbers) 309, 370, 407, 452, 454, 465, 470, 472, 495
(show / dynamic_view / each lose updates after a Computed they read re-ran to an equal value) and 288
(Callback::eq).

## The defect, as found in our code

1. A control node's source tracker is a `Render` node marked `state::STRUCTURE`
   (`crates/gui/src/reactive/mod.rs:248`, `runtime.rs` `mark_structure`).
2. A write to a signal the tracker reads *through a Computed* propagates `PENDING` to the tracker and
   notifies it. `Runtime::notify` (`crates/gui/src/reactive/runtime.rs:1593`) calls `mark_pending` at once:
   the control node's scope becomes `state::PENDING`, `structure_pending` rises and the gate is on.
3. From then, every effect under that scope is held (`hold_of`, `runtime.rs:1104`, `Hold::Pending`) until
   the control node's commit calls `end_structure` (`crates/gui/src/component/control.rs:1651`).
4. The queued tracker runs (`run`, `runtime.rs:2493`). `check_dirty` recomputes the Computed, finds it
   equal, and the tracker is *not dirty*: `run` resets it to `WATCHING` and returns. No mark runs, so no
   commit runs, so `end_structure` never runs. The scope stays `PENDING` until some later write changes
   the source's value for real.
5. Everything under the control node (inner shows, watches, each sources, dynamic_views) is held: "effects
   inside the branch stop running; their Computeds still recompute" (issue 454). Every shape in the issues
   is this one transition: a speculative mark made at notify time that the not-dirty outcome never retracts.

Why a plain closure over the signal works: the signal's changed value makes the tracker `DIRTY`, the mark
runs, the commit runs and ends the structure. Why writing an equal value to the signal does not stall:
`Signal::set` drops an equal write before any propagation.

## Peers

- **alien-signals** (our core's model). `notify` only queues (`references/alien-signals/src/index.ts:52`);
  `run` decides with `checkDirty` and, when nothing changed, only resets the flags
  (`references/alien-signals/src/index.ts:272-313`, the `else if (e.deps !== undefined)` branch at 311).
  No state other than the queue entry is created at notification, so a not-dirty run leaves nothing behind.
- **Vue 3.5** computed stabilisation: a trigger queues a job (`references/vuejs/packages/runtime-core/src/renderer.ts:1651-1654`,
  `effect.scheduler = () => queueJob(job)`) whose body is `runIfDirty`
  (`references/vuejs/packages/reactivity/src/effect.ts:219-223`); `isDirty` refreshes computeds by version
  (`effect.ts:353-370`). Parent-before-child order comes from the queue's `job.id`, not from a hold made at
  trigger time. A computed that re-ran equal leaves no trace.
- **Leptos** memos: `mark_check` on subscribers, `update_if_necessary` resolves `Check` to clean or dirty
  (`references/leptos/reactive_graph/src/computed/inner.rs:106-124`); effects run the body only if it says
  so (`references/leptos/reactive_graph/src/effect/effect.rs:185`). Again, `Check` is the only state, and
  resolving it to clean ends it.
- Solid's `createMemo` (not in references/) has the same shape: `STALE`/`PENDING` states resolve by
  `lookUpstream`, and an equal memo leaves the downstream `PENDING` state cleared, not held.

## Rule adopted

A notification is a *maybe*. Any state the engine derives from it (our structure-pending hold, ADR-0036)
must be retracted when the check resolves the maybe to "not dirty", in the same place that resolves it.
That is the alien-signals / Leptos rule: the check's clean outcome clears every mark the notification set.

## The gap (why prior art does not just cover it)

None of the peers holds *other* effects on a notification: they order parent-first by queue position.
ADR-0036 / D037 holds controlled effects while their control node's commit is pending, which is stronger
(the branch never sees a half-committed structure) and which none of the peers needs to undo. The new
part is the undo: the tracker's clean outcome ends the pending it caused, exactly once, and only that
pending (a pending set by a real change, or one that a commit in progress holds, `state::AGAIN`, stays).

## Where the fix goes (phase B)

`crates/gui/src/reactive/runtime.rs` `run`, the not-dirty branch, for a `state::STRUCTURE` node: undo its
`mark_pending` (clear `AGAIN` if a commit is under way, else clear `PENDING`, lower `structure_pending`,
`regate`, `bump_hold`, then `release_held` so effects held earlier in the same flush rejoin its queue;
`flush` calls `release_held` only at its start, `runtime.rs:2882` as built). The control node's commit is held too
(`commit_control` asks `engine::hold(Site::Render, ..)`, `crates/gui/src/component/control.rs:1599`), which
is why inner shows and eaches stop committing, not only effects. Not a patch in `show`: every
control node, and any future structure tracker, goes through this branch.

## Issue 288 (Callback::eq always true)

Separate mechanism, same family: a Computed over props whose only change is a new Callback stays equal,
so readers keep the first handler. Peers compare functions by identity (React's `Object.is` on props,
Solid's `===` in `createMemo`, Vue's `hasChanged` = `Object.is`). The candidate is `Rc::ptr_eq`. It is a
public API contract (`crates/gui/src/component.rs:88`, outside this task's claims) and changes how often
props Computeds fire (a props closure that makes a new Callback each run would then always change). It is
proposed to the architect (api-dx) rather than decided here.

## As built (2026-12-05)

- `Runtime::unmark_pending` (`crates/gui/src/reactive/runtime.rs`), called from `run`'s not-dirty branch.
  A tracker found clean retracts the pending its notification made: `AGAIN` alone while a commit is under
  way, otherwise `PENDING`, the count, the gate and the held runs (released into the running flush).
- D220 (architect): `Callback::eq` is `Rc::ptr_eq` on the handler (`crates/gui/src/component.rs`).
- Tests: the issue repros `dedup_*` and the seeded generator `generated_nests_over_equal_computeds_follow_the_state`
  (`crates/gui/src/component/control/tests.rs`); the class tests for a commit under way and disposal
  while pending (`crates/gui/src/reactive/tests.rs`); D220 in `component::callback_identity`.

Failure classes: 1 (panic part-way) is unchanged: a computed that panics in the check counts as dirty,
so the clean branch is not reached. 2 (re-entry: a watch writes a key source),
3 (disposal while pending), 7 (nesting), 9 (an equal re-run after mount) and 16 (a pending flag per
control node, released only for its own node) have tests. 11: the generator's referee works out the
texts from the state alone.

Chatcn workarounds that the fix makes removable (not edited here; port lane): render_tool_part's
watch-written name Signal (agents renderers.rs), artifact-panel caret write guard, artifact_layout's
narrow/wide flag, artifact_panel's `pictured` Signal, research source_document's shape Signal and the
eight Research elements' props conditions, agent-schedule's plain-closure condition, ci-checks /
test-results / findings-report / inline-hunk-review plain closures with `each` over full items, tool_call's
Deny note (issue 309); and for D220, reading props at call time instead of through a props Computed
(mention_menu and the callback sinks).
