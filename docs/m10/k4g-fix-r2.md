# [guard:K4g r2] K4g fix, round 2 (cap 3)

## Results of the round-2 review
- **Kept Codex:** 7 FIXED, 1 CHANGED (finding 7, lint alias scope). /tmp/m10/k4g-codex-r2.md
- **Fresh Codex:** FAIL, 5 findings. /tmp/m10/k4g-codexh-r2.md (repro code is at the end)
- **Fresh Opus:** FAIL, 1 IMPORTANT, 1 PLAUSIBLE and nits; quoted below.
- **Kept Opus:** see the section appended at the end if present.

FIRST STEP: make every repro a permanent test and show it failing.

## A. The mailbox drain cannot say "delivered and finished" (fresh Codex 1 + fresh Opus PLAUSIBLE 2; systemic)
- **What goes wrong:**
  - mailbox.rs:349: the drain sees disconnection after consuming a value, but returns `Some(true)`.
  - `run` (:477) reads that as progress only, so `Lent` reinstalls the drain (:420) and keeps the bell.
  - The handler and its captures live on. Retiring the owner (:223) then marks an already answered task as cancelled.
- **The platform path is worse.** `deliver_one` (app.rs:1537, window.rs:180) takes one value and returns early at :332 or :337, never reaching the disconnected branch. A cancelled job sends nothing, so its bell never rings. In a real window, each job's OPEN/BOXES/BELLS/MADE_IN entries and its unrun `then` closure stay until the owner ends.
- **Fix:**
  - The drain's result type expresses "delivered N" and "finished (disconnected)" separately. Both `run` and `deliver_one` act on "finished" by retiring the mailbox at once.
  - A cancelled or completed job frees its mailbox without needing a wake. For example, the job's completion or cancellation removes the entries directly on the UI thread, or the sender's drop rings the bell once.
  - Prove all of this on the `deliver_one` path, not only the Scenario path.
- **Repros:**
  - `one_frame_does_not_release_disconnected_handler`: the handler capture's strong count must be 1.
  - `owner_after_answer`: disposing the owner after the answer must not mark it cancelled.
  - Opus's `deliver_one` test (port/tests.rs): spawn, wait, call `deliver_one` once, then expect `registry_summary()` to show boxes 0 and made_in 0.
  - The same check for a cancelled job.

## B. A nested `run_post` runs the next hook before the current one returns (fresh Codex 2; systemic)
- **Path:** component.rs:2927-2952. A nested `run_post` pops the next pending hook while the outer one is still running.
- **Fix:** hooks claimed by an outer drain are reserved. A nested drain does not take them, either because it is a no-op while a drain is running or because it drains only hooks queued after it began. The pending hooks must stay reachable for window-close cancellation (the CLIP P1 fix must hold). Apply the same rule to the mailbox `run`'s re-entry.
- **Repro:** `recursive_layout`. Expected order: [A started, A finished, B].

## C. Idle frames scan the mailboxes in quadratic time (fresh Codex 3; architectural, perf)
- **Path:** mailbox.rs:436 collects the ids, then :465 and :420 search the vector linearly for each lend and restore. Measured: 8,000 idle mailboxes take 258 ms per frame.
- **Fix:** keyed lookup (id to slot) for lend and restore, iteration in creation order, and O(N) or better per drain with nothing to do. Better still: drain only mailboxes whose bell rang, with no per-frame sweep of idle ones.
- **Proof:** a test or bench showing linear or constant cost: 1k, 2k, 4k and 8k idle mailboxes, with per-frame cost not growing quadratically.

## D. Inside a check, `Port::is_open` says an open port is closed (fresh Opus 1)
- **Path:** `PORTS` is `[Fresh]` (port.rs:82), so `is_open` (:233) returns false in a fork. Mailboxes use `[Fork(log)]` for OPEN.
- **Fix:** whether a port is open is readable in a check (logged or shared read). Only delivery is held back. ADR-0028 rule 5: a check reads live state, and only effects are held back.
- **Repro:** `a_check_sees_a_live_port_as_open`.

## E. Lint scope and paths (kept Codex 7 CHANGED + fresh Codex 4, 5 + Opus nits; systemic)
- **Aliases are scoped per module** (component_lints.rs:193, :220, :243). A sibling module's `use X as Clock` must not hide another module's alias. Repro: `codex_7_sibling_import` and `sibling_import_hides_clock` give 1 hit.
- **Relative module paths resolve to crate definitions** (:300-309). Repro: `relative_module_hides_signal_cell` gives 1 hit for `Signal<model::State>`.
- **Opus nits to fold in** (each gets a fixture):
  - `jiff::Timestamp::now()` and `jiff::Zoned::now()`;
  - `.elapsed()` on a kept Instant or SystemTime;
  - `use crate::tabs::State` resolved through the `use` to the right one of 17 `State` types;
  - a renamed `Signal` (`use gui::Signal as S`);
  - OnceLock, LazyLock and LazyCell counted as cells;
  - `Rc::downgrade(&cell)` and a plain move `let b = a;` reaching a closure;
  - closures in trait default methods;
  - shadowing: per-scope names, so a shadowed `x` is not flagged.
- **Scope.** If doing all of these properly means writing a name resolver, stop at the reasonable line: module-scoped aliases, `crate`/`self`/`super`/relative paths, the listed spellings, and per-block shadowing. Record what the lint deliberately does not catch in its doc comment, and in ADR-0026's lint section via a note to K4e (who holds the ADR).

## Out of scope, already filed
- The `std::net` and `env::set_var` bans (K4g → M15).
- About 16 B per job in on_release (K4d).

## Rules
- K4d has staged edits to component.rs and control.rs that wait for you to close; K4e is in fix round 1. Re-read shared files before editing.
- Edit only with Edit/Write. CARGO_BUILD_JOBS=4. One cargo command at a time.

## Checks
- fmt; clippy;
- gui lib port:: mailbox:: component:: random::, plain and with GUI_COLD_CHECK=1;
- component_lints, process_state, obligations, signatures, kept_closures, dispatch_kinds;
- primitives; shadcn lib;
- revert proofs for A, B, C and D.
