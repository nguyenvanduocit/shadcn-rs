# K8 round 1: review brief (engine lane, cap 3; this round hunts)

K8 deletes the legacy render path and settles the contracts that the deletion exposed.

## Read first

- `docs/m10/k8-r1-brief.md`;
- `docs/m10/k8-r1-report.md`;
- `docs/research-2026-12-01-k8.md`;
- D151–D157 in `docs/decisions.tsv`;
- the ADR-0026 amendment (D153 text), and ADR-0013, now superseded.

The diff is large. Use `git diff --stat` and focus on the contracts below. Other agents may edit other files, so look only at K8's claimed paths. The guard shows them: `python3 .claude/guard/guard.py status`.

## Check

1. **D151, the root runs once.**
   - Does any root caller still read a signal at mount and expect updates, so that a migrated fixture now asserts stale values? Sample about 10 migrated fixtures in `crates/gui/tests` and `crates/shadcn/tests`.
   - Is a missed migration caught, by the scenario assertion or the cold rebuild? Check the broken variant.
   - After a panic during mount, does the window stay empty and the root remount on the next turn? Does a panic after mount keep the last output?
2. **D152, decoration.** Toggling client or fullscreen keeps app state. Nothing remounts.
3. **D153, component ranges.**
   - Placement: a component rooted in `show`, `each` or `dynamic_view` places its items as direct flex or grid children, and absolute items against the parent.
   - Identity through a reorder, an opening branch or a sibling insert keeps ids, scroll, motion and a11y.
   - `restyle` on a range root faults and names the component.
   - Hunt the nested-range edge cases: a component inside a control inside a component, an empty range, and a range that flips between 0 and N.
4. **D154 and D155, virtual row roles.**
   - Cases: one root, zero roots, two roots (fault), decorative rows.
   - Counting with `item_count`/`item_position`, and the mismatch fault.
   - No per-row work on scroll.
5. **Deletions.**
   - Is every one of the 13 retired tests truly legacy-only? Name any whose behaviour still exists on run-once.
   - Was any assertion weakened in a migrated test?
   - Is there any dead legacy code left, such as `Rendered`, `Why`, `store_quiet` or `leaving_copy` uses that only legacy needed?
6. **Issues.** Every issue K8 owned is fixed with a test, removed by the deletion, or rehomed with a reason. Check this against `guard.py issues K8`.
7. **Performance.** No rise in setups, unmounts or bindings. The `Collection::item_bound` equality change and the members projection add no per-member allocation.

## Rules

- Read-only on source.
- PoC files: `crates/gui/tests/poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying.
- Narrow tests only, each plain and with `GUI_COLD_CHECK=1`. No `cargo test --workspace`.
- An IMPORTANT finding needs a code path and a repro that was run. Anything bridge-only no longer exists after K8.
- File out-of-scope findings with `guard.py issue`.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/k8-r1-codex.md`.
