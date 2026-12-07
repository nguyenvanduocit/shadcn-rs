# [guard:K4g r3] Review brief: K4g round 3

The rules, claims and hunt list are the same as in /tmp/m10/k4g-review-r1-brief.md, so read that first. The round-1 changes are in /tmp/m10/k4g-review-r2-brief.md. Put repro files in crates/gui/tests/repro_k4g3_<you>.rs and delete them when done.

## Round-2 changes, as claimed (fix brief: /tmp/m10/k4g-fix-r2.md)
- **A. Finished and cancelled jobs free their mailbox.**
  - When a job's last sender drops, it rings its mailbox once.
  - That delivery finds no senders left and frees every entry: OPEN, BOXES, BELLS and MADE_IN.
  - This also holds through `deliver_one`, and when the job never sent anything.
  - A mailbox that is already closed or released rings nothing.
  - The ring goes through `engine::Ending`/`Ends`. A live sender dropped inside a check rings only after the switch back to live.
  - The `on_release` closure, about 16–27 B per job, stays until its owner ends. That is filed against K4d.
- **B. No nested runs.** A `deliver` from inside a handler returns false, and so does a `run_post` called inside a post. The outer loop runs the next item only after the current one returns.
- **C. Idle delivery costs n log n.** A test bounds 8k mailboxes at under 24× the cost of 1k.
- **D. `Port::is_open` reads the live port registry**, also inside a check.
- **E. Lints.**
  - `use` aliases are scoped to their module.
  - Relative paths are resolved, and `use crate::tabs::State` picks the right definition.
  - These are now caught: jiff `now()`, `.elapsed()`, a renamed Signal, OnceLock/LazyLock/LazyCell, `Rc::downgrade`, a plain move, closures in trait default methods, per-scope shadowing, and a renamed clock called inside a macro.
  - `std::os::unix::fs::symlink` is banned.
  - 22 new Signal-holds-cell sites are on the allowlist, with reasons.
  - What the lints still miss is documented in the component_lints module doc.
