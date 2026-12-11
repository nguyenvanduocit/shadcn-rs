# CHECK-SLIM handoff (issue 969 parts b and c)

Decisions: D374 (engineering-manager: b approved in principle, c approved), D378 (architect: b's exact triggers,
supersedes D377). Plan: docs/m10/build-speed-plan-2026-12-11.md B3. Target G3: merger gate on a gui change ≤ 8 min.

## (b) tools/check.sh skips chatcn in its workspace check unless a trigger fires (D378)

Check chatcn (as today) under `--full`, or when any of:
- (a) a path under `crates/chatcn/` changed;
- (b) `docs/api/*.txt` differs from HEAD (whole working tree, not only the claimed paths);
- (c) any `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` or `.cargo/config.toml` changed;
- (d) a touched crate is gui-display, gui-tls or gui-telemetry;
- (e) a changed `.rs` file in gui, primitives or shadcn contains `#[macro_export]` (grep at check time);
- (f) a changed or added line in a gui/primitives/shadcn `.rs` file (`git diff -U0 HEAD` plus untracked files)
  matches `must_use` or `deprecated`.
Otherwise run `cargo check -q --workspace --exclude chatcn --locked` and print `skip "check chatcn" "<reason>"`.
Nothing else in check.sh changes for (b).

## (c) the merger reuses a passing check (D374)

When `tools/check.sh <paths>` passes, record a stamp: the hash of the content of the claimed paths (tracked and
untracked, `git hash-object` per file, sorted) plus the hash of tools/check.sh itself, keyed by the agent key, in
the agent's own target dir (`tools/bin/target-dir`), not in the repo. When check.sh runs again with the same key,
the same paths and both hashes equal, it skips the build/clippy/test steps, prints that it reused the stamp
(with the stamp's time), and still runs the scoreboard ratchets. Any difference → full scoped run. HEAD moving
under the same paths must also invalidate it (include `git rev-parse HEAD` in the stamp), because other tasks'
merged changes can break the same files.

## Checks
- (b): a dry/fast mode or a function test showing each trigger turns chatcn on and a plain gui .rs change keeps
  it off (a small shell test script in tools/, like tools/test_cargo_prune.sh, that calls the trigger function
  on fixture inputs — no cargo build).
- (c): run check.sh twice on one unchanged path set: the second prints the reuse; touch content → full run.
- `bash -n tools/check.sh`; then one real `tools/check.sh <your paths>`.

## As built (CHECK-SLIM r1)

- tools/check.sh: `api_snapshot_changed`, `added_lines` and `chatcn_reason` (the D378 triggers, in the order a-f; prints
  the reason) sit before the argument parsing, with `stamp_hash` and `stamp_file`. `CHECK_SH_LIB=1` makes check.sh
  return after defining them, so tools/test_check_triggers.sh can source it (25 fixture cases, no cargo). The
  workspace check runs `--exclude chatcn` and prints `skip "check chatcn"` unless a trigger fires or `--full`.
- The build, lint, test, fmt, edgescan and deny steps moved into `run_steps()`; the scoreboard ratchets stay outside.
- Stamp (D374): `<tools/bin/target-dir>/check-stamp`, line 1 = hash of HEAD, the path arguments, the hash of
  tools/check.sh and the content hash (or `deleted`) of every changed file in scope; line 2 = time. Written only on
  PASS and never under `--full`. `--flows` shares the stamp with the plain run (they differ only in the scoreboard
  step). The stamp covers the files in scope only: another task's dirty files outside the claimed paths can change
  the workspace check without changing the stamp (as D374 specifies; HEAD moving does invalidate it).
- Checked: `bash -n`; test_check_triggers.sh PASS; check.sh run twice on the same paths printed the reuse on the
  second; an edit to this file made the next run a full scoped run again.
- (b) skips only the workspace `cargo check`; clippy and tests stay scoped to touched crates as before.

## As built (CHECK-SLIM r2, findings K1-K5 in review-check-slim-r1-findings.md)

- K1: `workspace_plan` (all with reason, exclude, none) decides the workspace check; a fired trigger runs it with
  chatcn even when no crate is touched. Cases drive `workspace_plan` for root Cargo.toml, Cargo.lock,
  rust-toolchain.toml and .cargo/config.toml.
- K2: `scope_files` lists with `git diff --name-only --no-renames`, so a rename shows both ends; a case renames a
  chatcn file out in a scratch repo under target/ and expects the trigger.
- K3: every list loop reads lines (`while IFS= read -r`) or uses arrays (macro_export scan, added_lines, rustfmt
  arguments); names print unquoted (`core.quotePath=false`). `CHECK_LIB_RE` lets the test point the lib filter at
  fixture files with a space in the name.
- K4: the stamp reads `$files` by line; one deleted `gone x` and two deleted names hash apart; a content change of
  a file with a space changes the stamp. Path arguments are hashed one per line.
- K5: the raw `SHADCN_RS_AGENT` (or PASEO/Claude key) is in the stamp hash; `review.a` and `review_a` differ.

Rules: AGENTS.md; Edit/Write only; no git writes; no /tmp; SHADCN_RS_AGENT=CHECK-SLIM. Paths: tools/check.sh,
a new tools/test_check_triggers.sh, this handoff. Append as-built notes, report, stop.
