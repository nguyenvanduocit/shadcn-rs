# API round 2 verify (engine lane, cap 3)

Round 1 failed both reviews: Codex in `docs/m10/api-r1-codex.md`, and Claude's two IMPORTANT findings, which are quoted in `docs/m10/api-r2-brief.md`.

Round 2 fixed those findings and also implemented the following decisions (rows in `docs/decisions.tsv`):
- **D165:** growable props, options, config, theme and design structs are `#[non_exhaustive]` with `Default` or `new` plus same-name by-value setters. Closed values stay literal and go on an allowlist. Types with an invariant are opaque.
- **D166:** extends D165 to gui by category: (d) internal, (c) closed, opaque, (a) app-written, (b) engine-written and app-read.
- **D167:** the renderer extension chain stays public, `scene::Item` is `non_exhaustive`, and Motion and Oklch are opaque.
- **D168:** Curves is opaque.
- **The pre-existing `Default` clarification:** a (b) report gets no new `Default`, but keeps one it already had when the engine uses it.

Read the "Round 2" sections of `docs/m10/api-r1-report.md`: the main agent's, the D165 helper's (~line 133), the D166 helper's (~line 189), and the LAY-ORACLE step-0 notes.

All changes are uncommitted. LAY-ORACLE round 3's layout-engine bug work (issues 246 and 248) is in flight in `layout/engine`, `layout/referee*` and `patch.rs`. It is out of scope, except the 17 layout-type visibility changes (step 0).

This round verifies; do not hunt.

## Check

1. **Round 1 findings: FIXED or NOT FIXED.**
   - **Codex 1:** the snapshot records constructibility, `non_exhaustive` and variant fields. Codex's `Position` fixture fails on the change. The gate fails on an all-pub exhaustive struct that is not on `tools/api_closed_values.tsv`, in both compare and `--write` mode. It walks public paths, not rustdoc definition paths.
   - **Codex 2:** test counters and probes are gated behind `testing`. Sample `docs/api/*.txt` for `visits`, `work`, `kept_`, `held`, `passes` and `probe`.
   - **Claude 1:** CodeBlock's grammar assets are built once per process (`OnceLock`), not once per block. Rerun your n=1 vs n=20 rust-block allocation repro: allocations must be flat in N apart from per-block state. The new ratchet fails when the fix is reverted (class 28).
   - **Claude 2:** `tools/check.sh` runs the snapshot compare and `tools/test_public_api.py`, plus the ten error-code doctests under the pinned nightly. It fails, without skipping, when the toolchain is missing. `score.py --release` R8 fails on a stale snapshot. Show red with a throwaway `pub fn`, then remove it.
2. **D165–D168 applied correctly.**
   - Sample 15 types across the three crates and check each one's category against the rules.
   - Check that no closed value hides an invariant and no opaque type is literal-constructible.
   - Check that setters are by-value and same-name, and collide with no trait or inherent method, such as `default`.
   - Sample about 10 ported callers in the docs pages, examples and tests.
3. **Behaviour unchanged.**
   - **flow_form:** the `FieldStack` no longer restyles `FieldError` (the issue 236 fault exposed it). Is that the right fix, or a special case that hides a real bug?
   - **Issue 247 (M4 GPU = CPU):** the shared phase quantity is used on both sides, and the fixed regression fails without the fix.
   - The `Styled` input signatures are unchanged.
   - `score.py --measure`: no gated counter rises.
4. **The NITs:**
   - doctests mount;
   - the `testing` probe doesn't change the release build;
   - one `Rng` (SplitMix64), one `below`;
   - `stream.rs` is incremental and its fence keyed by index;
   - trybuild has moved to `compile_fail,E0277` doctests;
   - `.gitignore` has `tools/__pycache__`.
   Any that are left undone must have a reason in the report.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a repro that was run.
- Give FIXED or NOT FIXED for each round 1 finding, then PASS or FAIL.
- Codex writes `docs/m10/api-r2-codex.md`. Claude replies in text.
