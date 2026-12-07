You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. A second reviewer from another model family reviews the same change.

STRICTLY READ-ONLY:
- Do not edit files or change git state.
- You may run narrow tests (`cargo test -p gui --lib layout::tests`, `cargo test -p gui --test binding_alloc`). Never run `cargo clean`.
- Other agents are editing gpu/, compositor/, window.rs, paint.rs, motion.rs, app.rs and crates/primitives, crates/shadcn. Ignore those.

## Change: task K1, binding allocations
Plan row K1 is in docs/plan-2026-11-21.md (M11). It also folds in the binding items of docs/open-issues-2026-11-23-wave-c.md §7.

Files:
- crates/gui/src/value.rs
- crates/gui/src/layout/binding.rs
- crates/gui/src/layout/tests.rs
- crates/gui/tests/binding_alloc.rs (new)

Use `git diff` against HEAD (1010dd0).

The implementer reports:
- `IntoValue::into_setting` (doc-hidden) keeps `F` until it builds `BoundWrite<F, W, T>`. `W` is now generic, no longer a fn pointer.
- The type is erased once per definition as a stateless `Rc<dyn Bound>`.
- The comparison cell is owned per mount: `Mount<F, W, T> { def, last: Option<T> }`, boxed once as `Box<dyn Mounted>` in `BoundRun`.
- A rebuilt element with a new closure rebinds through one downcast and keeps its cell.
- Allocations: before, 2 per definition and 1 per mount; after, 1 and 1.
- Bench: 0 SLOWER. Stress: only `shuffle` is red, same as baseline.
- The §7 items were already fixed in wave C. The duplicate overlap checks are merged into `Bindings::fixed` via `owned()`.

## Check at least
1. **Soundness of per-mount state.**
   - Can two nodes, or a live node and its cold build, ever share a `last` cell?
   - Is a rebind (`m.rebind(def)`) correct when the new definition has the same type but different captured state? Must it force a re-run?
   - Is it correct when `T` is the same but `W` differs?
   - Is a stale `last` ever written after the write it compared against changed?
2. **Skip logic.** "If every closure gave its previous value and base is the same, the stored style is returned." Can a change be missed?
   - ops reordered with the same `Rc`;
   - a replay that read a signal;
   - an unbound write turned bound;
   - `runs` longer than `ops` (stale runs past the end).
3. **Panics.** A closure that panics leaves its mount empty and re-runs. No tracker leaks. Unwinding through `eval` with the mount taken out.
4. **API.** Is the doc-hidden `into_setting` the right shape? Does it leak into the public API or force K2 or K4b into a rewrite? Is the generic `W` monomorphization cost acceptable for compile time and binary size? Check per setter.
5. **Tests.**
   - Do the tests prove each claim? Each was revert-proved by the implementer.
   - Is `binding_alloc.rs` a robust allocation count, given the global allocator, threads and test harness noise?
6. **Wave C §7.** Is the claim that it was already fixed true? Check open-issues §7.

Classify each finding as systemic, architectural, long-term or minor, with a root cause for the systemic and architectural ones.
Final: PASS or FAIL, then findings ranked important / nit, each with file:line and a failure scenario. Be concise.

