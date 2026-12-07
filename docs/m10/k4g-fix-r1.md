# [guard:K4g r1] K4g fix, round 1 (cap 3)

Both reviews FAILED.
- Codex: /tmp/m10/k4g-codex-r1.md. It has 8 findings with exact fixtures; see "Exact review fixtures" at its end.
- Opus: 2 IMPORTANT findings plus several minor ones, quoted below.

FIRST STEP: make every repro a permanent test, then show it failing. Put the port tests in port/tests.rs, the random tests in random.rs tests, and the lint tests in component_lints.rs fixtures.

## A. Port and spawn lifecycle (systemic)
1. **A check cancels a live job** (Codex 1).
   - `Task::cancel` (port.rs:238) writes the shared atomic (:215) without checking the fork state. ADR-0028 lists cancellation among the effects a fork discards.
   - Fix: inside a check, cancel is a no-op, or applies to the fork's copy only.
   - Repro `codex_cancel_inside_check`.
2. **Disposing the owner during delivery** (Codex 2).
   - `mailbox.rs:379` moves the receivers into a local vec. `retire` (:186) cannot reach them. `Sender::send` (:104) checks only disconnection, and the cancel guard (port.rs:273) waits for the receiver to drop.
   - Fix: closing and cancelling take effect at retirement even while delivery holds the receiver. For example, add a closed flag that the sender checks and that retire sets, and make retire cancel the job directly.
   - This also touches the filed issue "taken queues escape a close" (CLIP P1/K4d). Fix the K4g guarantees here and note how much of that issue is closed.
   - Repro `codex_dispose_during_delivery`.
3. **A panic in deliver leaves the queue, so a later post overtakes it** (Codex 4 = Opus 1).
   - Fix: keep the turn's panic handling around the whole drain, so the queued posts are delivered or deliberately dropped before the panic propagates. FIFO must hold.
   - Repros `codex_panic_fifo` and Opus `a_panic_in_deliver_leaves_the_queue_for_the_next_post`. Expected order: [1, 2, 3].
4. **A finished task reports cancelled** (Codex 5).
   - `CancelOnDrop` fires on normal disconnection after the answer ran (mailbox.rs:315 → port.rs:226).
   - Fix: separate completion from cancellation.
   - Repro `codex_completed_job_cancelled`.
5. **Port is Send, but a post from another thread is silently lost** (Codex 6 = Opus 2).
   - Fix: make `Port` `!Send`/`!Sync`, for example with a `PhantomData<Rc<()>>` marker. Add a compile-fail doctest. Off-thread code uses mailbox/Sender.
6. **NIT (Opus).** Each finished spawn keeps its MADE_IN entry and on_release box until its owner ends, about 30 B per job. Free them when the job completes.
   - One OS thread per job, with no pool: record it in the ADR as a known cost, with a revisit condition. Do not build a pool now.

## B. gui::random (Codex 3 = Opus plausible 2)
- If no seed is set, each check calls `fresh()` on its own (random.rs:38), so checks and the first live draw disagree.
- Fix: establish the initial seed once, before states can diverge. For example, seed when the engine is created or when the first engine point is reached, outside any fork.
- Repro `codex_first_draw`: (a, b) == (live, live).

## C. Lint false negatives (Codex 7 + Opus plausible 3, systemic)
- **Type walk.**
  - It misses use-renames (`Cell as Slot`). component_lints.rs:201.
  - It checks only the first segment, so `std::rc::Rc<std::cell::Cell<u32>>` passes (:353).
- **Clock visitor** (:542, :592). It misses:
  - aliases (`Instant as Clock; Clock::now()`);
  - `<Instant>::now()`;
  - `UNIX_EPOCH.elapsed()` and `SystemTime::UNIX_EPOCH.elapsed()`.
- Fix: resolve the `use` aliases of each file once, match on the last segment of fully qualified paths, and add the extra clock-read forms. Every spelling above becomes a fixture hit.
- Repro: `codex_lint_forms`, expecting (1, 1, 1), plus Opus's forms.
- **Clippy bans (Opus plausible 4).** Add the missing `std::fs` functions to both clippy.toml files: canonicalize, read_link, hard_link, soft_link, set_permissions, symlink_metadata, exists, and the DirBuilder type. Or ban `std::fs` wholesale if clippy supports module-level bans. Keep `the_clippy_bans_are_kept` in sync.

## D. Build with debug assertions off (Codex 8, minor)
- random.rs:121 calls the debug-only `testing::in_check`. Guard it as port/tests.rs does.
- access/bound.rs:426 and :441 have the same problem (`check_now`). They are K4b's, and the file is now under K4e's claim. Fix only the cfg guard there and log it in /tmp/m10/k4e-progress.txt; EM D029 covers this class.
- Check: `cargo rustc -p gui --locked --profile test --lib -- -C debug-assertions=no --emit=metadata` compiles.

## E. Also open from other agents' runs
- `process_state` fails on your entries: port.rs `Deliver`, random.rs `STATE`, and the primitives `State`/`Level`/`Bar`/`Nav` cells you changed. Give each a fork policy or a reviewed listing.
- Clippy errors in K4e's files (component/control/tests.rs:967 and interact.rs:4452) are K4e's. Leave them.
- K4e edited component.rs, app.rs and compositor/tests.rs, so re-read them before editing.

## Rules and checks
- Rules: edit only with Edit/Write. No git writes. CARGO_BUILD_JOBS=4, one cargo command at a time.
- Checks:
  - fmt;
  - clippy;
  - gui lib port:: random:: mailbox:: clipboard:: component::, plain and with GUI_COLD_CHECK=1;
  - component_lints, signatures, duplicate_keys, kept_closures, process_state, obligations, dispatch_kinds;
  - primitives;
  - shadcn lib;
  - the debug-assertions-off build above;
  - revert proofs for A1–A5, B and C.
