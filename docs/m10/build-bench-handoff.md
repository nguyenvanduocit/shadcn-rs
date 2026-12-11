# BUILD-BENCH handoff (P0 of docs/m10/build-speed-plan-2026-12-11.md)

Decision: D348 (the user un-parked BUILD-SPEED 966–971, 2026-12-11). Issue 967.

## Task

Write `tools/buildbench.sh`: a harness that measures the build loop the plan's targets G1–G5 are judged by,
and appends rows to `docs/m10/build-speed.tsv`.

Cases (each solo, and with 2 background builds of `gui` in other agent dirs):
1. cold `gui` lib-test build: `cargo test -p gui --lib --no-run` in a fresh agent dir;
2. incremental `gui` lib-test after a one-line edit of one `gui` file (touch a comment, then restore it with
   the same tool; never leave the tree changed — prefer `touch` of the mtime if that is enough to make cargo
   rebuild, which it is for path deps);
3. `tools/check.sh <one gui file>`.

Columns: date, git sha, case, background (0/2), wall s, user+sys CPU s, peak RSS MB (`/usr/bin/time -l`),
swapouts delta (`vm_stat` "Swapouts" before/after), 1-min load at start, CPU count.

Rules:
- It runs only on request, never in check.sh. It refuses to start when the 1-minute load ≥ CPU count
  (prints the load and exits 2), unless `--force`.
- Agent dirs: use `SHADCN_RS_AGENT=BUILDBENCH-<case>-<n>` per run so each has its own dir under the build
  volume (`tools/bin/target-dir` prints it); background builders use their own keys. `--cold` deletes only
  the BUILDBENCH-* dirs it made (via the path `tools/bin/target-dir` prints), never another agent's.
- No /tmp; scratch goes in the agent dir. Edit source only with the edit tools; the script itself must not
  rewrite tracked source (touching an mtime is fine).
- Write the script with a `--dry-run` that prints the commands. Write it first; run the real measurement
  only when the orchestrator says the machine is quiet (reviewers are building now).

Done when: the script exists, `--dry-run` works, `bash -n` passes, shellcheck-clean if shellcheck is
installed, and (after the go) one full run's rows are in `docs/m10/build-speed.tsv` with a 5-line summary
in this file comparing to the plan's numbers (gui lib-test solo median 18 s, 6+ overlaps 184 s).

## Engineer notes (r1, 2026-12-11): script written, not yet run

- `tools/buildbench.sh` (`--help` prints the usage). Checked: `bash -n`, `--help`, `--dry-run --cleanup`
  (exit 0, prints every command, writes no row, makes no dir; since r2 it takes and releases the lock). shellcheck is not installed here. The
  process-group kill the background builders rely on (`set -m`, `kill -- -PGID`) was checked on macOS
  `/bin/bash` 3.2. `docs/m10/build-speed.tsv` holds the header only.
- How the brief's open points were settled:
  - incr: `touch` of the file's mtime, no content edit. Cargo rebuilds `gui` on the newer mtime; rustc's
    incremental cache then sees unchanged source, so the row is the floor of a one-line edit (a real edit
    also shifts spans). Note column says `touch <file>`.
  - check: `tools/check.sh` scopes itself by `git diff`, so a touched but unchanged file would skip almost
    every step. The case needs a gui file that already differs from HEAD (default: the first changed `.rs`
    under `crates/gui/src`, today `crates/gui/src/clock.rs`, a HEAD-SCROLL-FAILS file whose mtime only is
    touched); with none, the case is skipped and says so. `--file` overrides.
  - background (`--bg 2`): two loops in `BUILDBENCH-bg-1/2` run `cargo clean -p gui` then
    `cargo test -p gui --lib --no-run` until the measured command ends, so both compile `gui` the whole time.
    They start `--lead` (5 s) before the measured command and their process groups are killed right after it.
    The bg dirs are warmed once, unmeasured. Each loop logs iteration start/end epochs to
    `BUILDBENCH-scratch/bg-<k>.log`: an iteration much shorter than a `gui` compile means `cargo clean -p gui`
    did not clean the build dir, and the bg rows must be discarded.
  - `--cold` from the brief became: the cold case always deletes its own `BUILDBENCH-cold-<n>` before and
    after it (it serves no later case); `--cleanup` deletes every `BUILDBENCH-*` build dir this run made and
    keeps `BUILDBENCH-scratch` (logs only). Deletion refuses any key or dir name not starting with `BUILDBENCH-`.
  - Columns are the brief's plus `exit` (a failed build is fast and must not pass as a good time) and `note`.
    `load1` is read before the background builders start; `swapouts` is the machine-wide delta over the
    measured command only.
- Added guard: a real run exits 3 when the build volume has under 20 GiB free (`--force` overrides). Today
  it has 13 GiB free (98% used; issue 938), and a full run makes up to five dirs of ~2.5 GB each plus the
  check dir's clippy/check output, so the volume needs a sweep (B6) or `--case`/`--cleanup` limits first.
- Caveat to confirm on the first run: CPU and peak RSS come from `wait4` rusage of the measured process
  tree. If Forge ran rustc outside that tree (a daemon), CPU would read low; the plan's BUILD-DIAG numbers
  (114 s CPU, 3.7 GB) are the sanity check.

## First run (2026-12-11, fa009ed5, `tools/buildbench.sh --cleanup`, load 4.95/10, 155 GiB free)

Rows in `docs/m10/build-speed.tsv` (one sample each, so no p90 yet). Summary against the plan:
1. Cold `gui` lib-test, solo: 62.4 s wall / 97.1 s CPU / 4.9 GB peak RSS (BUILD-DIAG: 80 s / 114 s / 3.7 GB). With 2 background `gui` builds: 117.8 s / 135.8 s / 4.1 GB.
2. Incremental (touch `crates/gui/src/lib.rs`), solo: 13.5 s wall / 11.5 s CPU (plan's `cargo test -p gui` solo median 18 s); with 2 background builds 33.2 s wall, 15.4 s CPU: 2.5x the wall for 1.3x the CPU, so the time is spent waiting for the machine. G1 (p90 ≤ 60 s with two others) holds on this one sample; the plan's 3-overlap median was 42 s and 6+ was 184 s.
3. Swapouts +0 in all four rows: two background builds (about 3.3–4.9 GB each) fit in 16 GiB; the plan's 6+ overlap numbers come from swap, which this run did not reach.
4. Check case skipped: no gui file differs from HEAD, and `tools/check.sh` scopes itself by `git diff`, so it would skip almost everything. To measure it (and B3), check.sh needs a way to scope to a crate without a diff (for example a `--crate gui` mode, B3's file), or the bench must run while a gui file is dirty.
5. Forge caveat cleared: `ps` during the cold run showed rustc as `time → forge → cargo → forge rustc wrapper → rustc`, all in the measured process group, so rusage includes it; peak RSS (4.9 GB) is above BUILD-DIAG's 3.7 GB, not low. The background loops' iteration logs were deleted by `--cleanup` in this run (fixed: scratch is now kept), so whether the background builds were busy the whole time is shown only indirectly, by the 1.9x and 2.5x wall times.

## r2 (2026-12-11): Codex r1 findings F1, F2, F3, F5 fixed (F4 is the wrapper's prune, B6)

Every check below used `--dry-run` or `--selftest-bg` (`sleep` stand-ins); no `gui` build ran. `bash -n` passes.
- F1 background builders survive: `bg_stop` now TERMs every recorded process group first, waits up to 5 s
  per group (`pgrep -g P .`: macOS pgrep needs a pattern, which r1's code would have lacked), then KILLs
  the rest, and writes the stop file only best-effort (`|| true`); it never fails and forgets the groups
  only when done, so the EXIT, INT and TERM traps can run it again. A signal that lands between launching a
  loop and recording its PID (or between taking the lock and recording it) is held (`crit`/`pending`) and
  handled right after. Proof: `--selftest-bg` starts both loops with an unwritable stop file
  (`BUILDBENCH-scratch/selftest-missing` is never created), TERMs itself after 3 s, exits 143; from
  outside, `ps -g` showed both groups (`bash` + `sleep 1`) before the TERM and `pgrep -g` found neither
  after.
- F2 concurrent runs: one run at a time through `mkdir <agents root>/BUILDBENCH-lock` (pid inside), removed
  by the traps only by the run that made it. Proof: while `--selftest-bg` held it, a second run printed
  `another run holds .../BUILDBENCH-lock (pid 99627, running)` and exited 4; after, a run took it again and
  released it. A stale lock (dead pid) is reported with the path to remove, not taken over (two runs taking
  over at once could both win).
- F3 inherited Cargo overrides: `CARGO_TARGET_DIR`, `CARGO_BUILD_TARGET_DIR`, `CARGO_BUILD_BUILD_DIR` and
  `SHADCN_RS_PLAIN_CARGO` are unset at the top (each named when dropped), so `tools/bin/cargo` derives every
  dir from `SHADCN_RS_AGENT`. Proof: a dry run with the last three set printed the three `dropping` lines
  and every command on its own `BUILDBENCH-*` dir. The guard blocks any command with a literal
  `CARGO_TARGET_DIR=`, so that one variable was not set in a test; it goes through the same loop. The
  guard does not block the other two, filed as issue 982 (owner GUARD).
- F5 roots: the agents root (parent of `tools/bin/target-dir`'s output) must be absolute and exist, and is
  resolved with `pwd -P`; `/`, `/tmp`, `/private/tmp`, the temp dirs and anything in the checkout are
  refused (exit 1) before the lock or any write. Every deletion goes through `own KEY`, which requires a
  `BUILDBENCH-` key of `[A-Za-z0-9_-]` that `target-dir` maps to exactly `<agents root>/KEY`. Proof: roots
  `/tmp`, `/private/tmp`, the checkout, `crates/`, `relative/dir` and `/` were all refused, and nothing was
  created under `/tmp` or the checkout.
