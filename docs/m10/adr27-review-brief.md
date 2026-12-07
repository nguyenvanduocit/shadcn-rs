You are an independent design reviewer. Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. A second reviewer from another model family reviews the same documents.

STRICTLY READ-ONLY:
- Do not edit files or change git state.
- You may run narrow tests or node scripts read-only. Never run `cargo clean`.
- Other agents are editing gpu/, compositor/, window.rs, paint.rs, motion.rs, app.rs, value.rs, layout/binding.rs, layout/row.rs, leaf.rs and engine/. Ignore that churn.

## Review: ADR-0027 and the L1 Chrome fixtures
- ADR: docs/adr/0027-a-typed-container-lays-out-in-one-pass.md, "typed one-pass layout", plan M12 row L1.
- Fixtures: crates/gui/tests/chrome_one_pass/ (17 fixtures, Chrome 145).
- Fixture generator: crates/shadcn/verdict/one-pass.mjs.

Context:
- The plan: docs/plan-2026-11-21.md M12 (L0–L3) and the section "Sắp xếp lại ngày 2026-11-23".
- docs/review-2026-11-23.md §5 and §16.
- ADR-0014 (layout), ADR-0026 (component runs once; it leaves the layout-params API for rows under a boxless `each` to ADR-0027), ADR-0028.
- The code: crates/gui/src/layout/ (engine/, row.rs, leaf.rs, place.rs).
- The user's taste:
  - port the value, not CSS-forced engineering;
  - Chrome is the reference, not the ceiling;
  - build the final-shape design now.

The author's key decisions:
- `r.fill()` has min 0.
- One pass is promised for row/column with fixed/hug/fill slots.
- `flex()`, `css_grid()` and block/inline keep CSS.
- gui owns its engine; Taffy is pinned to 0.15.1 as vocabulary and a fixture net.
- Rows under a boxless `each` receive the container's scope: `r.each(items, key, |r, row| r.hug(…))`.

The author found 2 fixtures where today's engine differs from Chrome: `fill_in_hug_row` and `percent_indefinite`.

## Check at least
1. **The fixtures.**
   - Do they really capture Flexbox §4.5 and the listed behaviours?
   - Is the generator correct, given the `overflow-wrap` rule difference from layout.mjs?
   - Can L3 consume them?
2. **`fill()` with min 0.**
   - Does it break any current shadcn layout? Grep the call sites that rely on the automatic minimum: text truncation, ellipsis, scroll shells.
   - Is it the better design, not just a cheaper one?
3. **The one-pass promise.** Is it actually achievable with today's engine structure, and is the "two layouts" exception complete? Look for cases that would force a second pass: baseline alignment, stretch of a hug child, aspect ratio, wrap.
4. **The boxless `each` API.**
   - Does it work with ADR-0026's run-once model (scope, bindings, windowed list)?
   - Does it force a rewrite of S8 components?
   - Does it handle `show` and `dynamic_view` too?
5. **Contradictions** with ADR-0014, 0026 and 0028, the plan's L2/L3 rows, or AGENTS.md.
6. **The two Chrome differences.** Are they real engine bugs? Name the root cause if you can.

Classify each finding as systemic, architectural, long-term or minor, with a root cause for the systemic and architectural ones.

Final: PASS or FAIL, then findings ranked important / nit / out-of-scope, each with section or file:line and a concrete failure scenario. Be concise.

