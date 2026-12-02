# STY-FIELDS r1 review brief (one Codex review, IMPORTANT findings only, cap 3)

**Scope.** The uncommitted STY-FIELDS slice (D176, D177):
- the `crates/shadcn/src` diff (`git diff -- crates/shadcn/src`);
- `docs/api/shadcn.txt` (+93/-0);
- `docs/m10/styles-fields.md`;
- `crates/shadcn/verdict` changes.

Read `docs/m10/styles-brief.md`, ADR-0022 and `docs/research-2026-11-21-style.md` §3.8.

**Rules**
- Read-only: never edit a file in scope.
- No shell rewrites. No stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
- A PoC goes in a new `crates/shadcn/tests/poc_<tag>.rs` and is deleted before you report.
- Narrow tests only.

**IMPORTANT findings only.** Each needs a code path and a repro you ran. Probe:

1. **VEGA is unchanged.** Does every new field carry VEGA's previous value, so the touched demos render the same? Run `crates/shadcn/verdict/run.sh --style vega <a few touched pages>` and compare with `baseline/vega.tsv`.
2. **The fields are read live.** Does each new field reach its component through a binding, so a style switch at run time updates it with 0 renders? Is any value captured at setup instead (class 18 and class 27)? Prove one by switching `Design` in a Scenario.
3. **The completeness test.** Does it really fail when a const omits a field, or when a component ignores a field (class 28)? Show red and green.
4. **The fields match upstream.** Do the field names and per-style values in styles-fields.md match the upstream sheets in `.shadcn-vue` (pin d1bf1b3)? Check three fields against three styles.
5. **The API diff.** Is `docs/api/shadcn.txt` purely additive, does it follow D165 (`non_exhaustive`, `Default`, setters), and does it leak no private invariants?

**Verdict:** PASS or a list of IMPORTANT findings. Write it to `docs/m10/sty-fields-review-codex.md`.
