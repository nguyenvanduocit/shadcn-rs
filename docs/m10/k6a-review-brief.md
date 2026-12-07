You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. A second reviewer from another model family reviews the same change.

STRICTLY READ-ONLY:
- Do not edit files or change git state.
- You may run `cargo test -p shadcn --test parts_need_roots` and narrow tests.
- Never run `cargo clean`.
- Other agents are editing crates/gui/src/{value.rs,layout/,gpu/,window.rs,clock.rs,motion.rs,paint.rs,app.rs}. Ignore those files.

Task K6a (plan row K6a in docs/plan-2026-11-21.md) was to classify every `use_context` call and change only the places where a part requires its parent, so that a missing parent is a clear error. Each changed place must have a test.

The implementer reports:
- 52 calls: (a) 16 have a default by design and are unchanged; (b) 30 require a parent and now go through `primitives::context::use_root(part, root)`; (c) 6 are other.
- A missing root is a reported error, not a panic, because library code denies panics. The part then renders without behaviour.
- New API: `primitives::context::missing_roots()`.
- Tests: crates/shadcn/tests/parts_need_roots.rs, 61 tests.
- The table is in docs/k6a-use-context-2026-11-24.md.
- Changed files: crates/primitives/src/context.rs and the crates/shadcn/src files listed in `git status`.

Check at least:
1. Classification correctness: sample-check each class. Is any (a) actually a part that requires its parent, or any (b) actually a part with a valid default? A wrong (b) breaks a valid standalone use.
2. Behaviour preserved for correct usage: nothing changes when the parent exists. Look for any changed fallback value or type.
3. Shared parts report the wrong names, e.g. a context-menu item reports `dropdown_menu_item`. Is that acceptable, or easy to fix right?
4. Is `missing_roots()` a sound reporting channel? Thread-local, cleared between tests, unbounded growth in a long-running app?
5. Do the tests actually prove each place, and not just that some report exists?

Classify each finding as systemic, architectural, long-term or minor, and give a root cause for systemic and architectural findings.
Final answer: PASS or FAIL, then findings ranked important / nit, each with file:line and a failure scenario. Be concise.

