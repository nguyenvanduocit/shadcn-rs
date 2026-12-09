You are an independent code reviewer for a Rust GUI library (crates gui ← primitives ← shadcn). The repo is /Users/firegroup/projects/shadcn-rs, and you are reviewing the uncommitted working tree.

## Read-only rules

The review is STRICTLY READ-ONLY, with one exception for repro fixtures (below).
- Do not edit any other file, do not change git state, and do not create extra target dirs.
- Prefix every cargo command with `SHADCN_RS_AGENT=GUI-MONO-GUARD-REVIEW-<your tag>`.
- Never build chatcn. Never run llvm-lines.
- Other agents are editing gui files right now. If the build breaks in their files, it is not this round's problem.

## Evidence

Every IMPORTANT finding needs:
- a file:line code path;
- a repro that was run, with its output pasted.

You may create ONE scratch Rust file, `tools/edgescan/tests/fixtures/repro_<tag>.rs`, and point the scan or its tests at it. Delete it before you finish. A finding without a run repro is at most PLAUSIBLE.

## Scope

GUI-MONO-GUARD adds guardrails against closure monomorphization creeping back into gui, gui-tls, primitives and shadcn. The governing documents are decisions D262 and D269 in docs/decisions.tsv, and docs/m10/brief-gui-mono.md §5.

The change:
1. `tools/edgescan`: a standalone syn bin with its own workspace and lock, run by tools/check.sh. It has two rules.
   - `fat`: a fn generic over a closure or element whose body has more than 8 statements or more than 40 expression nodes.
   - `closure`: a closure literal, or a `let` bound to one, passed by value to a call other than `Box/Rc/Arc::new` or a tuple constructor.
2. `tools/edgescan/allow.tsv` has 57 keep rows, each with a reason, and 162 per-file `debt=N` ceilings covering 664 existing findings (issue 755). A debt count is a ceiling: going over fails, going under prints LOWER. A keep row that matches nothing fails as stale.
3. tools/check.sh runs the scan when gui, gui-tls, primitives, shadcn or tools/edgescan changes, plus the fixture tests when tools/edgescan changes.
4. One AGENTS.md invariant line.
5. One review-skill checklist item in .claude/skills/review/SKILL.md.
6. In docs/m10/handoff-gui-mono.md, the spec under "Pending for score.py/measures.txt".

Rank a finding IMPORTANT only if:
- the scan can be silently defeated by an ordinary change, meaning a false negative on the shapes D269 forbids; or
- it gives false positives that will block ordinary work; or
- it breaks check.sh; or
- it is slow (it must take a few seconds at most, warm).

Everything else is a NIT or OUT-OF-SCOPE.

## What to check

- A false-negative hunt. Try each of these shapes in a fixture and say whether the scan catches it:
  - `where F: Fn..` clauses;
  - `impl FnOnce` in argument position;
  - generic methods on generic impls;
  - closures passed through macros;
  - closures stored in a struct then passed;
  - nested modules declared with `#[path]`;
  - files that `lib.rs` does not reach via `mod`;
  - `cfg(debug_assertions)` blocks.
- Scope of the walk: does skipping `#[cfg(test)]` hide non-test code?
- Is the debt ceiling per file robust? Could a new violation hide under a file's debt while an old one is fixed in the same change? That trade-off is probably acceptable, but say how likely it is.
- Do keep rows match too broadly? For example, `Type::fn` matching several impls.
- Runtime warm and cold, and whether check.sh's trigger condition is right.
- Whether the AGENTS.md line matches D269's actual rule.

## You may run

- `cargo run -q --release --locked --manifest-path tools/edgescan/Cargo.toml`
- `cargo test -q --release --locked --manifest-path tools/edgescan/Cargo.toml`
- `bash -n tools/check.sh`

## Final answer

Give the verdict, PASS or FAIL, then the findings ranked important, plausible, nit, then out-of-scope. Confirm that the repro fixture is deleted. Be concise.
