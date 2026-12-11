# BUILD-SHARE-DISK r1: findings to fix (Codex FAIL, docs/m10/review-build-share-disk-r1-codex.md)

S1 The 1-day prune can delete an active dir: the nightly steps (check.sh `nightly()`, public_api.py
   `nightly_target_dir()`) bypass tools/bin/cargo and never touch `<agent dir>/.used`. Fix: both touch the
   agent dir's `.used` when they start (and the prune keeps any dir whose `.used` OR newest top-level entry is
   under 1 day old, so a long rustdoc/test run is not swept mid-write).
S2 The prune root is `dirname "$CARGO_TARGET_DIR"`, so an explicit CARGO_TARGET_DIR elsewhere sweeps its siblings.
   Fix: prune only the canonical agents root (the dir `tools/bin/target-dir` keys into when CARGO_TARGET_DIR is
   not set by hand), resolved with `pwd -P`; skip when the derived root differs; skip symlinked entries
   (`[ -L ]`).
S3 `drop_review_dirs(FIELD)` deletes `REVIEW-FIELD-x` that belongs to an active task's legacy reviewer (and the
   40-char key case). Fix: delete only exact reviewer dirs of this task: `REVIEW-<TASK>-claude` and
   `REVIEW-<TASK>-codex` (case-insensitive, keyed the way target-dir keys them), nothing else; legacy and
   abbreviated names are left to the prune. Selftest cases: FIELD done keeps `REVIEW-FIELD-x` and
   `REVIEW-FIELD-TYPES-claude`, deletes `REVIEW-FIELD-claude`.
S4 The merge-queue gate line joins paths unquoted; a path with a space splits. Fix: `shlex.quote` each path.

Each fix gets a check that fails without it (selftest case for S3/S4; a dry run of the prune for S1/S2).
