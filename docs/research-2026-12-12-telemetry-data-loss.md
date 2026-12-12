# Research: a definition lost with its carrier (TELEMETRY-DATA-LOSS, issue 901)

Contract: gui-telemetry sends a session's name definitions (pages, sites, signal names: window.rs `Names`) and RUM
views once, and later frames and actions refer to them by id. A definition counts as sent once the spool admits the
group that carries it. A group can still be lost after admission (`Spool::make_room`, a 400/413 in
`Worker::apply_group`), and the definition goes with it. Goal (handoff): a definition whose carrier is lost before
delivery is offered again with the next group. If it cannot be offered again, it is counted as dropped. A delivered
definition is never sent twice.

The task brief names OpenTelemetry, Sentry and Datadog, but `references/` holds none of them. The two closest peers
that do send a definition once and refer to it by id afterwards:

## Perfetto interned data (through Mesa's data source)

- `references/mesa/src/util/perf/u_perfetto_renderpass.h:33-66`: each packet sequence keeps an *incremental state*
  that says which definitions it has emitted (`debug_markers`, `named_objects`). When Perfetto loses state, the
  state is recreated with `was_cleared = true`. The producer then emits every setup and definition packet again
  before any packet that refers to one.
- `:157-186` (`debug_marker_stage`): a definition is emitted the first time it is interned in the current state,
  and never again while that state lives.
- `:226-236` (`RefreshSetDebugUtilsObjectNameEXT`): before emitting a reference, the producer checks the current
  state and emits the definition again if it is missing.
- Failure it avoids: a reference whose definition the reader never got. The reader drops references on a sequence
  that needs incremental state until the state is cleared.
- What it costs: any loss resets the **whole** state, so every definition is sent again, including the ones that
  were delivered. D328 already turned down a dictionary that spans units for this reason ("Perfetto incremental
  state and Tracy break on lost units").

## WebRender interner and data store

- `references/webrender/gfx/wr/webrender/src/intern.rs:300-356` (`Interner::intern`): an item is inserted once.
  The insertion is queued in `update_list` for the data store, and later interning returns the existing handle
  without a new insertion.
- `:403-424` (`reconcile_datastore`), a bug fix: a capture saved the data store one scene build behind the
  interner. The insertion was "sent" (in the interner's map) but never applied. Re-interning returned the handle and
  left the store slot empty. The fix rebuilds the missing slots from the producer's own map
  (`render_backend.rs:151-153`, `:2665`).
- Failure it avoids: the producer's "already sent" mark outliving the message that carried the insertion. This is
  issue 901's state transition exactly.
- What it costs: reconciling reads the consumer's state. The Datadog intake is write-only, so we cannot read it.

## Rule adopted

The producer keeps the definitions (as WebRender's interner keeps its map). The "sent" mark is tied to the fate of
the carriers, not to the moment of admission:

1. Each definition counts the admitted groups that still carry it (`window.rs Ledger::holders`; for RUM views,
   `Rum::admitted_views` becomes a count per view). Admission adds one for each definition the admitted prefix
   carried.
2. Every loss after admission (spool eviction or retirement, a permanent refusal, a cut in `submit` or
   `repair_oversized`) reads the lost lines and subtracts one for each definition they carried. At zero, the
   definition goes back on the offer list. The next window's names delta carries it, or the next view snapshot.
3. A delivered group is never subtracted, so a definition that reached the intake keeps its count above zero and
   is not sent again. This is the gap Perfetto leaves open, since it resends everything on any loss.
4. A lost definition that no ledger of this worker holds (another run's session, or a view no longer retained) is
   counted under its class: `dropped.pending_names` for names, and `dropped.rum` for the view line (already counted
   by `Counters::lose`). `pending_names` stays an upper bound on unresolved ids.

The gap neither peer covers: no reset of the whole dictionary (Perfetto) and no read of the consumer (WebRender).
Re-offering is exact per definition, because the producer counts carriers.

## Issue 900 (the daily ledger)

Spec rule: a shared counter keyed by an epoch must be monotonic in its key. The class 43 rule ("floor at the
record") applies: a worker whose clock reads an earlier day than the ledger's charges the ledger's day. It does not
reset the ledger to its own day.

Round 2 (Claude r1 I1, new class 48): the floor is bounded by the skew it absorbs. The ledger's day is kept only
when it is today or tomorrow; a day further ahead was written by a clock that jumped, and the ledger resets to
today. Without the bound a ledger dated a year ahead refused every log of the install for a year.

## Issue 1078 (spool locks and spawned children), round 2

The spool's locks are `flock` locks (std `File::try_lock`/`lock`). A `flock` lock belongs to the open file
description, which a child spawned on another thread shares until it execs; closing our descriptor does not
release it while the child's copy is open. The next `try_lock` then failed, and `take_day` dropped a log as volume.

- Mesa's cache DB releases every `flock` explicitly before it closes the file (`LOCK_UN`, then close:
  `references/mesa/src/util/mesa_cache_db.c:140-145`, and on the error path `:129-131`).
- Mesa's Fossilize DB takes a contended `flock` with a bounded wait, not a refusal: a nonblocking try retried every
  millisecond up to a timeout (`references/mesa/src/util/fossilize_db.c:194-209`, called with 100 ms and 1 s at
  `:224` and `:673`).

Rule adopted: every spool lock is a `Lock` that unlocks before its descriptor closes (the claim sidecars, the day's
ledger, the carry), and the day's ledger waits out another holder's turn for up to 100 tries a millisecond apart.
Only a holder stopped past that, or an I/O error, denies admission. The unlock alone fixes the spawn case (proved by
running the tests with the wait off); the wait covers two live workers admitting at once.

## Round 2: losses after admission (Codex r1 findings 1-4, Claude r1 P2, N1)

- A loss is counted, and what it carried handed back, only once the spool change that makes it a loss is durable
  (a rewrite or retirement the disk took). A refused rewrite leaves the group whole, to be tried again.
- A retirement counts another session's definitions in its own commit (`dropped.pending_names` in the carry), where
  a restart finds them; this session's own are offered again from memory, as every in-memory count of a live
  session is kept (#1081 records the crash window).
- A repair that cuts a names table off a line that goes on loses those definitions like a lost line's.
- A RUM group's refused or cut head that held the only admitted snapshot of a view its kept rest needs: the rest gets a
  fresh snapshot before the action (D327), or the action is held back and counted in `dropped.rum`.
- A lost group takes one count off each view it held, as admission added one (one per view per group).
- Delivery after a refused rewrite of a split group's rest is at least once: the original replays the delivered
  head, which the investigator drops by its event key (`tools/field_profile.py` `Store.fresh`). Counts are never
  taken twice.
