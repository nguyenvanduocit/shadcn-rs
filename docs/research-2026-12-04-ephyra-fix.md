# EPHYRA-FIX: a computed that panicked, and forced writes (2026-12-04)

Two reactive defects the ephyra properties found (issues 434, 435). The
contract: ADR-0012 (alien-signals on an arena); failure class 1 (app code
panics part-way) of `docs/failure-classes.md`. Peers read: alien-signals (our
base), Vue 3.5 (`references/vuejs`) and Vue 3.6 (`references/vue-minor`, Vue's
port of alien-signals, the closest peer).

## 1. A computed whose run panicked

- **alien-signals** `updateComputed` (`references/alien-signals/src/index.ts:241-263`):
  sets `Mutable | RecursedCheck`, and its `finally` clears only `RecursedCheck`
  and purges the deps past `depsTail`. A throw leaves the node neither `Dirty`
  nor `Pending`: the next read (`computedOper`, `:334-366`) returns the old
  value. Our `update_computed` and `RunGuard::drop` copied this exactly; that is
  issue 434.
- **Vue 3.5** `refreshComputed` (`references/vuejs/packages/reactivity/src/effect.ts:376-430`):
  the `catch` bumps `dep.version` (`:421-423`) so readers see a change, but
  `globalVersion` is stored before the run (`:390`), so a re-read with no write
  in between takes the fast path (`:387-389`) and returns the stale value too.
- **Vue 3.6** (`references/vue-minor/packages/reactivity/src/computed.ts`): a
  `FAILED` flag (`:23`) set in `update`'s `catch` (`:209-211`); the next
  successful run counts as changed (`:203-205`). The getter links the reader
  in its `catch` too, "so the reader hears about the next change" (`:147-161`).
  On a re-read with no write in between it still serves the old value. That
  is the same gap.

**Rule adopted:** Vue 3.6's `FAILED` and link-on-throw, plus a rule no peer
has. A `FAILED` computed computes again on its next read or check, not only
after its deps change (`refresh_computed`, `check_dirty`). That is our
contract (`a_panicking_computed_computes_again_when_read`). `FAILED` does not
stop a propagation as `DIRTY`/`PENDING` do, so the readers of a failed
computed still hear the writes that reach it.

**The gap no peer covers:** a panic raised while a reader is being checked
(`checkDirty` runs the computed's getter). In alien-signals and Vue 3.6 the
nodes on the check's descent stay `Pending`, and the effect being checked
stays un-`Watching`, because `notify` cleared that. A pending node stops the
next propagation (`propagate`'s "already pending" branch). So after one panic
in a check, the effect never runs again. Our `CheckGuard` (runtime.rs) ends a
check that unwinds: the computeds it descended into, and the node it checked
if that is a computed, become `FAILED` instead of `PENDING`. An effect or
render it checked watches again. The seeded generator caught this as soon as
it ran (an effect on a computed stuck after its check panicked). `DIRTY` is
cleared there as well. A check's `shallowPropagate` can mark the checked
computed dirty when it shares the changed dep with the computed that
panicked, and a dirty node stops a propagation too. Ephyra found that case
(seed 33): mirrors (effects that write signals) made a computed panic only
for a moment in the middle of one flush. The generator now builds mirrors as
well, and it catches that variant.

### Round 2 (review decisions A–C)

- **A. A check does not decide a panic.** `update_in_check` catches the
  panic of a dep computed (`engine::attempt`, no allocation when nothing
  panics). That computed stays `FAILED` and counts as changed, so the reader
  is dirty and runs. Its own read runs the computed again inside the reader,
  and the reader's `catch_unwind` (or none) decides. A panic that app code
  catches never reaches the writer. This replaces round 1's "effect watches
  again" rule. `CheckGuard` is kept only for a check that unwinds for
  another reason: a signal's `PartialEq` that panics, which is hostile code.
  No peer does this. alien-signals and Vue 3.6 let the check's throw go up
  to the writer.
- **B.** The link-on-panic (`FollowOnPanic`) keeps the whole `NodeId` and
  links only a live node. Without this, a read of a disposed handle links to
  whatever node reuses its slot.
- **C. Recovery is a write.** A computed that was `FAILED` and now computes
  cleanly propagates to all its readers (`propagate` + `shallow_propagate`,
  `recovered`), the way a source write does. That includes clean readers
  that cached a fallback. A batch held over each computed run (`RunBatch`)
  makes the effects it queues run once the outermost computing ends, never
  inside a getter. A read holds that batch until its reader has linked the
  computed (`refresh_computed` hands it to `Computed::with`). Flushed
  earlier, inside the read, a queued mirror effect wrote a signal the
  computed reads. The write stopped at the computed, which had no link to
  the reader yet, and the reader kept the old value. The seeded generator
  found this at seed 505 of 3000
  (`an_effect_queued_by_a_recovery_reaches_the_reader_that_caused_it`). A
  read of an up-to-date computed opens no batch.

## 2. Forced writes (`trigger`, `update`, `replace`)

- **alien-signals** `trigger` (`references/alien-signals/src/index.ts:212-237`)
  and **Vue 3.6** `triggerRef` (`references/vue-minor/packages/reactivity/src/ref.ts:233-248`),
  `triggerDep` (`dep.ts:61-`): `propagate(subs)` and then `shallowPropagate(subs)`.
  The readers are made dirty at once, and the source keeps no mark.
- **Ours, before:** a `forced` bit in the signal's slot, cleared only by the
  signal's `check`. That check runs only when a reader checks the signal, and
  it was not even installed (`n.check`) until the first `set`. A trigger with
  no reader, or one whose reader was woken directly, left the bit set. A later
  batch that wrote a value and wrote it back then woke readers (issue 435).

**Rule adopted:** the peers' rule. `Runtime::forced_signal` propagates and
then shallow-propagates, the signal's own dirty state and `before` stay as
they were, and the `forced` field is gone. The force ends with its own
propagation, so no later check can see it. The free `reactive::trigger`
already worked this way (`runtime.rs`, `trigger`).
