# BUILD-BENCH r1: findings to fix (Codex FAIL, docs/m10/review-build-bench-r1-codex.md)

F1 Background builders can survive: `bg_stop` writes the stop file before TERM, and under `set -e` a failed
   write (full volume) exits before any kill; a TERM between launching a loop and recording its PID leaves it
   running. Fix: kill the recorded process groups first, write the stop file best-effort (`|| true`), record
   each PID before anything else can fail, and make the EXIT/INT/TERM trap idempotent.
F2 Concurrent runs collide (same BUILDBENCH-cold-1 dir, same timing file and log). Fix: one run at a time —
   take an exclusive lock (`mkdir "$root/BUILDBENCH-lock"`, removed in the trap) and refuse with a message when
   it is held.
F3 An inherited CARGO_TARGET_DIR / CARGO_BUILD_BUILD_DIR points every build (and `cargo clean -p gui`) at another
   agent's dir. Fix: `unset CARGO_TARGET_DIR CARGO_BUILD_BUILD_DIR` at the top, so tools/bin/cargo derives each
   dir from SHADCN_RS_AGENT.
F5 SHADCN_RS_AGENT_ROOT override lets scratch go to /tmp and deletion run inside the checkout. Fix: the root
   must be `dirname "$(tools/bin/target-dir)"` resolved to an absolute path that is not under /tmp, /private/tmp
   or the repo; the deletion guard checks the full path is `$root/BUILDBENCH-*`, not only the basename.

Not a bench bug: F4 (the cargo wrapper's prune removes a sibling dir unused for N days) is the wrapper's design
(B6 changes N to 1 day in BUILD-SHARE-DISK).
