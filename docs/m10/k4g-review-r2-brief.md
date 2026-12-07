# [guard:K4g r2] Review brief: K4g round 2

The rules, claims and hunt list are the same as /tmp/m10/k4g-review-r1-brief.md. Read that first. Repro files go in crates/gui/tests/repro_k4g2_<you>.rs and are deleted afterwards.

## Round-1 changes, as claimed (fix brief: /tmp/m10/k4g-fix-r1.md)

**A1.** `Task::cancel` does nothing inside a fork (port.rs:262).

**A2. Closing a mailbox:**
- Each mailbox carries a closed flag (mailbox.rs:37).
- `retire` sets the flag even while a delivery holds the receiver (:223).
- `send` answers Closed when the flag is set (:111).
- A job's Cancel is the same flag, wired through `closed_by` (:283).

**A3.** `Port::post` drains under one `Gather` (port.rs:201): queued posts are delivered in order, then the first panic propagates.

**A4.** `CancelOnDrop` is gone. A mailbox with no senders left drops its MADE_IN record (mailbox.rs:349).

**A5.** `Port` is `!Send`/`!Sync` via `PhantomData<Rc<()>>`, enforced by a compile-fail doctest.

**B.** `gui::random`: with no seed set, the first draw makes one process-wide seed through a `OnceLock` (random.rs:24).

**C. Lints (component_lints.rs):**
- `use` aliases are resolved per file (`Aliases` :188).
- Fields are read in their defining file (`cell_path` :288).
- The clock visitor covers `<Instant>::now()` (:713) and `UNIX_EPOCH.elapsed()` (:732).
- The stricter walk found 4 new sites, now listed.
- Clippy bans cover the rest of `std::fs` and the `Path` methods that touch the filesystem.

**D.** Debug-only tests are guarded under `#[cfg(debug_assertions)]`.

**E.** process_state entries were updated. The stale virtual_list `State` entry was removed.

**CLIP P1, closed:**
- `run_post` (component.rs:2918, `POST_NEXT` :1120, `queue_post` :3044) and the mailbox `run` (`Lent` :408) drain one item at a time, in place, up to the last item queued when the run began.
- A close made by an earlier item cancels the closed window's later items in its own turn.
- Tests:
  - `a_hook_a_run_has_not_reached_is_cancelled_in_its_windows_close`;
  - `a_mailbox_a_delivery_has_not_reached_is_retired_in_its_windows_close` (not run against the old code).
