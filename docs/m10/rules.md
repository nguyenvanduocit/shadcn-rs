# SUPERSEDED (2026-11-30, D116): do not follow this file

The rules now live in the "Principles" section of AGENTS.md and in docs/release-standard.md. This file is kept for history only.
Several of its rules contradict the current ones (branch m10-style, scratch files in /tmp, agents do not commit).
See docs/m10/principles-audit.md §2.

# (old) Rules for every agent working on shadcn-rs

Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. The plan is docs/plan-2026-11-21.md: read the section "Sắp xếp lại ngày 2026-11-23" and your task's row. Read AGENTS.md for the project's principles.

## Hard rules
- **Edit source files only with the Edit and Write tools.** Never write repo files with python, sed, perl, awk, shell redirects (`>`, `>>`, `tee`), `cp` or `mv`. A previous agent destroyed a 5,400-line file with a shell rewrite.
- To revert-prove a test, revert your own lines with Edit, run the test, then restore them with Edit. Never copy files aside and back.
- Never run `cargo clean`. Never delete anything under target/ (it is a symlink to an external drive). Scratch files go in /tmp.
- Do not commit, and do not change git state (no stash, no checkout, no reset). The orchestrator commits.
- Other agents edit other files at the same time. Re-read a file before editing it, and keep edits targeted. If the build breaks in a file you don't own, wait a few minutes and retry. Don't fix other agents' files.
- If you add or change a workspace-wide thing (Cargo.toml, CI, lints), say so in your report.

## Principles (from the user)
- Build the final-shape design at once. No cheap version first, no backward compatibility, no shims (except the explicit migration path described in the plan for M11).
- Port core values, not CSS mechanics. Design like Compose and Flutter. Chrome is the reference, not the ceiling.
- Each rule lives in one place. Fix root causes, not symptoms.
- Every fix gets a test that fails without the fix, proven by a targeted revert.

## Checks before reporting (unless your brief narrows them)
- `cargo fmt --all --check` (run `rustfmt` only on the files you touched).
- `cargo clippy --workspace --all-targets -- -D warnings`
- The tests of every crate you touched: `cargo test -p gui` / `-p primitives` / `-p shadcn`.
- `GUI_COLD_CHECK=1 cargo test -p gui --lib` when you touched gui.
- Regression gates from docs/baseline-2026-11-24.md, when your change can move them:
  - `crates/shadcn/bench.sh` (allocation and instruction gate against the committed baseline);
  - stress `--run`, where `toasts` and `shuffle` are known red and must not get worse;
  - `crates/shadcn/verdict/run.sh <pages>` for the pages you could affect (per-demo floor).

## Report (your final message)
- What changed, per item, and why.
- For each test: its name, and whether it fails without the fix.
- The files touched.
- The result of each command.
- Anything left open, any approximation, and any limit, said plainly.

Two independent reviewers from different model families will review your work.
