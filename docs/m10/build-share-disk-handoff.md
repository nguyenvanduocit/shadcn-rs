# BUILD-SHARE-DISK handoff (B2 + B3a + B6 of docs/m10/build-speed-plan-2026-12-11.md)

Decision: D348 (the user un-parked BUILD-SPEED 966–971, 2026-12-11). Issues 968 (B2), 969 part (a) (B3a), 970 (B6).
Baseline: docs/m10/build-speed.tsv (BUILD-BENCH, fa009ed5): cold gui lib-test 62 s solo / 118 s with 2 builds;
incremental 13.5 s / 33 s; peak RSS 4.9 GB.

## B2: reviewers and the merger build in the engineer's dir (issue 968)

Today each reviewer builds gui cold in `REVIEW-<TASK>-<model>` (62 s and ~5 GB per reviewer, 2–3 cold gui
compiles per task). Under D340 the engineer has finished when review starts, so reviewers of task T may use
the engineer's dir: `SHADCN_RS_AGENT=<T>`. `tools/bin/cargo` already sets `CARGO_UNSTABLE_FINE_GRAIN_LOCKING`,
so two reviewers in one dir wait on each other only for the units they both rebuild.
- Edit the review skill (`.claude/skills/review/SKILL.md`) and `.claude/agents/reviewer.md` so the brief
  template says `SHADCN_RS_AGENT=<TASK>` (the task's own key), not `REVIEW-<TASK>-<you>`. Reviewer repro
  files stay their own test targets (`poc_<tag>_<you>.rs`), so they never collide by name.
- The merger: find how it picks its key (`.claude/guard/guard.py` merge path, `tools/check.sh`, and the
  merger prompt if one exists in `.claude/`) and make its gate build with the task's key too.
- An engineer of the next task starts while review runs (D340): it uses its own key, so no clash.

## B3a: nightly steps get the agent's own dir (part of issue 969)

`tools/check.sh` lines ~78–85 run `cargo +nightly-2026-09-07 test --doc`; `+toolchain` goes through
`tools/bin/cargo`? Check: if `+nightly` bypasses the wrapper or shares `target/`, give those steps
`CARGO_TARGET_DIR="$(tools/bin/target-dir)/nightly"` (and the same for `tools/public_api.py`'s rustdoc run),
so no step builds in the shared `target/` and takes its lock. Parts (b) and (c) of 969 are not in this task.

## B6: disk (issue 970)

- `guard.py done <TASK>` and a successful `guard.py merge` delete the task's `REVIEW-<TASK>-*` dirs (after B2
  there will be few) under the agents root; never another task's, never a dir whose name does not start with
  the exact prefix; print what it deleted. The agents root is `dirname "$(tools/bin/target-dir)"`.
- `tools/bin/cargo` prune age: 3 days → 1 day (`-mtime -3` → `-mtime -1`), same hourly stamp.
- The manual sweep is already done (2026-12-11, 98% → 72%, issue 938).

## Rules

- `.claude/` is not committed: for each `.claude/` edit leave a trail with
  `python3 .claude/guard/guard.py issue GUARD minor "<what changed>" --given … --when … --then …` and then
  `guard.py resolve N fixed "<note>"`. Run `python3 .claude/guard/guard.py selftest` after a guard.py edit:
  PASS, exit 0. `.claude/guard/guard.py` and `tools/guard_kanban.py` may hold another session's uncommitted
  kanban migration: keep your guard edit small and inside the done/merge functions.
- Edit with Edit/Write only. No git writes, no /tmp. Test only what you change (a dry check of the prune
  `find`, a guard selftest, `bash -n tools/bin/cargo tools/check.sh`). `tools/check.sh <your paths>` before
  handing back.
- Done when: the three parts are in, each with a check that shows it works (e.g. `guard.py done` on a fake
  `REVIEW-ZZTEST-x` dir it deletes and a `ZZOTHER` dir it keeps).

## As built (r1, 2026-12-11)

### B2 (issue 968)
- `.claude/skills/review/SKILL.md`: the brief template's read-only paragraph now says "Prefix every cargo
  command with `SHADCN_RS_AGENT=<TASK>` (this task's own key ...), never `REVIEW-<TASK>-<you>`"; a brief rule
  says how to fill it and to give each reviewer a distinct repro tag. `.claude/agents/reviewer.md` says the same.
- The merger: there is no merger prompt in the repo (it is a paseo agent launched by the orchestrator; it reads
  `guard.py merge-queue` on every wake). So the guard carries the key: `merge-queue` prints, under each open row,
  `gate: SHADCN_RS_AGENT=<TASK> tools/check.sh <paths>` (a batch of several tasks uses its first task's key),
  and the wake message sent to the merger names the same key. The orchestrator should tell the running merger
  once to use that gate line.
- Check: `guard.py merge-queue` runs (queue empty today, so the line shows on the next request); text only.

### B3a (part of issue 969)
- Finding: `cargo +nightly-2026-09-07` is rustup's nightly cargo
  (`~/.rustup/toolchains/nightly-2026-09-07-.../bin/cargo`), not `tools/bin/cargo`. It built in the repo's
  shared `target/` and, through `~/.cargo/config.toml` `build.build-dir`, in the machine-wide
  `/Volumes/Build/kiot-builds/cargo-intermediates/shared`: two shared locks.
- `tools/check.sh`: a `nightly()` function runs both nightly doctest steps with
  `CARGO_TARGET_DIR=$(tools/bin/target-dir)/nightly` and `CARGO_BUILD_BUILD_DIR=<that>/build`, as the wrapper
  sets both for the pinned toolchain. `tools/public_api.py`: `nightly_target_dir()` gives the rustdoc run the
  same environment and the JSON is read from `<agent>/nightly/<host>/doc/<crate>.json`, not `target/`.
- Check: `cargo +nightly-2026-09-07 metadata` printed `target/` before; with the function's and
  `nightly_target_dir()`'s environment both print target `/Volumes/Build/shadcn-rs/agents/BUILD-SHARE-DISK/nightly`
  and build dir `.../nightly/build`. `python3 tools/public_api.py` end to end: 67 s cold in the new dir, exit 0,
  the three JSON files in `.../nightly/aarch64-apple-darwin/doc/`. `bash -n tools/check.sh` OK.
- Not changed: `tools/test_public_api.py` fixtures still make temp dirs under `target/` (no cargo lock; not B3a).

### B6 (issue 970)
- `.claude/guard/guard.py`: `review_dirs()`/`drop_review_dirs()`. `done TASK` (after the ledger lock is released)
  and `merged N` delete the task's `REVIEW-<TASK>-*` dirs under `dirname $(tools/bin/target-dir)`, print them and
  log a `DISK` row. A dir belongs to the longest ledger task its name starts with (`REVIEW-<K>-`), so task `FIELD`
  never takes `REVIEW-FIELD-TYPES-x`; names are keyed as target-dir keys them; symlinks and files are skipped.
  Dirs with abbreviated task names (today `REVIEW-HSF-*`) do not match and go with the 1-day prune.
- `tools/bin/cargo`: prune age `-mtime -3` -> `-mtime -1`, same hourly stamp.
- Checks: a selftest case on `.claude/guard/.selftest-agents` (deletes `REVIEW-ZZTEST-x`, `REVIEW-ZZTEST-codex`;
  keeps `REVIEW-ZZTEST-LONG-y`, `REVIEW-ZZTESTX-z`, `ZZOTHER`, `REVIEW-ZZOTHER-x`, `ZZTEST`); `selftest: PASS`.
  Live on the real agents root: `REVIEW-ZZTEST-x`, `ZZOTHER`, `REVIEW-ZZOTHER-x` made, `drop_review_dirs("ZZTEST")`
  deleted only `REVIEW-ZZTEST-x` (the two others then removed by hand). Prune dry run with `-mtime -1` over the
  root: would prune three session dirs last used 2026-12-10 02:12–04:48, keeps the rest. `sh -n tools/bin/cargo` OK.
- GUARD trail: issues 980 (guard.py) and 981 (review skill, reviewer.md), resolved fixed.

## As built (r2, 2026-12-11): review r1 findings S1–S4 and issue 982

New claimed paths: `tools/test_cargo_prune.sh` (the S1/S2 regression check) and `tools/bin/target-dir`.
The r1 B6 text above on longest-prefix ownership is replaced by S3 below.

- **S1** (prune could delete a dir in use by a nightly step). `tools/bin/target-dir --used` makes the agent dir
  and touches its `.used`; check.sh's `nightly()` and public_api.py's `nightly_target_dir()` call it. The prune
  in `tools/bin/cargo` removes a dir only when `.used` and every top-level entry are over a day old
  (`find "$d" -mindepth 1 -maxdepth 1 -mtime -1` empty).
- **S2** (prune escaped the agents root). The prune runs only when `dirname $CARGO_TARGET_DIR`, resolved with
  `pwd -P`, equals the agents root `tools/bin/target-dir` keys into (also `pwd -P`); a hand-set
  CARGO_TARGET_DIR elsewhere sweeps nothing. Symlinked entries are skipped (`[ -L ]`).
- S1/S2 check: `bash tools/test_cargo_prune.sh` builds nothing (`cargo --version` through the wrapper on a
  sandbox root `target/prune-check`, then waits for the background prune). On the r1 tree it printed FAIL for
  6 of 7 lines (public_api and check.sh do not mark `.used`; the busy, marked and symlinked dirs were deleted,
  the symlink's target emptied through it; the explicit CARGO_TARGET_DIR's sibling deleted); only the positive
  control (a two-day-unused dir is removed) passed. After the fix: 7/7 ok, `prune check: PASS`.
- **S3** (`drop_review_dirs(FIELD)` took other tasks' dirs). It now deletes only the exact names
  `REVIEW-<TASK>-claude` and `REVIEW-<TASK>-codex` (any case, keyed as target-dir keys them), and nothing when
  that name passes target-dir's 40-character cut; legacy and abbreviated tags go with the prune. The ledger
  task list is no longer read. Selftest: FIELD deletes `REVIEW-FIELD-claude`, `REVIEW-FIELD-Codex`; keeps
  `REVIEW-FIELD-x`, `REVIEW-FIELD-TYPES-claude`, `REVIEW-FIELDX-claude`, `FIELD`, `ZZOTHER`,
  `REVIEW-ZZOTHER-claude`; a 30-character task keeps its two cut names. Live on the real root:
  `REVIEW-ZZTEST-claude` deleted, `REVIEW-ZZTEST-x` kept.
- **S4** (gate line split a path with a space). A merge request stores its paths with `shlex.join`;
  `merge-queue` prints `gate_line(task, row_paths(field))`, each path one shell word (`row_paths` reads older
  space-joined rows too). Selftest: `crates/gui/src/a b.rs` round-trips as one argument.
- **Issue 982** (shell rule missed `CARGO_BUILD_TARGET_DIR=`/`CARGO_BUILD_BUILD_DIR=`). `shell_source_write`
  now treats them like `CARGO_TARGET_DIR=` (same allowed value, the repo target/). SHELL_DENY +3 cases, SHELL_ALLOW
  +4 (incl. `CARGO_TARGET_DIR=target cargo build`, a grep of the variable, the check and the prune test).
- Selftest before the fixes: FAIL on the 3 new SHELL_DENY cases, both S3 cases and the S4 case; after: PASS, exit 0.
- GUARD trail: issue 982 re-homed to this task and resolved fixed; issue 983 (guard.py r2) resolved fixed.
- Prune dry run with the r2 rule over the real root: would prune the same three session dirs (last used
  2026-12-10), keeps the rest.
