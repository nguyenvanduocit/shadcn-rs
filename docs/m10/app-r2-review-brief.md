# APP r2 review brief (port lane, one Codex review, IMPORTANT findings only)

The engineer's round 2 of the sample app is uncommitted on master.

**Scope**
- `crates/shadcn/examples/app/**` (untracked; read everything)
- the `[[example]] app` hunk in `crates/shadcn/Cargo.toml`
- `tools/measures.txt` and `docs/m10/measures.tsv` (the APP-MEASURE registration)
- `docs/m10/app-notes.md` ("0.1 re-check (APP r2)", field recording, APP-MEASURE, round 2 verification)

The task is in `docs/m10/app-r2-brief.md`.

**Rules**
- Read-only. Never edit a tracked file or any file in the scope.
- Edit nothing with shell rewrites. No stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
- Put any PoC in a new file `crates/shadcn/examples/app/poc_<tag>.rs` or `crates/shadcn/tests/poc_<tag>.rs`, and delete it before you report.
- Run narrow tests only (D106). Disk is tight: check `df -h /Volumes/Build` before building, and stop if free space is below 3 GiB.

**Report IMPORTANT findings only.** An IMPORTANT finding needs a code path and a PoC or repro that you ran. Without a run repro, mark it PLAUSIBLE. Probe these:

1. Does every brief item hold? Check that bound props replaced the remounts, the field recording is wired the way an app author would wire it, and the flows have scenarios that pass plain and with `GUI_COLD_CHECK=1`.
2. Do the APP-MEASURE assertions lock their properties (failure class 28)? These are: no shell remount on navigation, typing runs only its field's bindings, the table does no per-row work, and a steady frame has 0 bindings. Pick at least one and show it goes red when broken.
3. The field replay test uses a test-only fault probe in the submit handler. Can it leak into the normal app, either in a run or in `--smoke`? Does the replay test really prove "reproduced"?
4. Each test should check its behaviour, not just pass trivially. Look for tests that wait on wall-clock time or depend on order, and for tests that fail when run in parallel (class 25).
5. Do the filed POST-RELEASE issues 251–257 (`docs/issues.tsv`) describe real gaps, and does the app's workaround for each one hold up?

**Verdict:** PASS, or a list of IMPORTANT findings (CONFIRMED with the PoC output, or PLAUSIBLE). Write the report to `docs/m10/app-r2-review-codex.md`.
