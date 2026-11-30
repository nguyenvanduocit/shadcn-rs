# FOCUS-CHAIN r2: fix brief (orchestrator, 2026-11-30)

Round 1 failed both reviews: `docs/m10/focus-chain-r1-codex.md` (1 IMPORTANT) and `docs/m10/focus-chain-r1-claude.md` (2 IMPORTANT).

This is an engine-lane task, cap 3, now in round 2. Fix each item at the root, and give each fix a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

The three FOCUS-CHAIN findings share one root: a settle treats the scopes that open and close together as an unordered batch, read against the focus from before the settle. Fix that rule once, not three patches:
- each opening scope captures the focus that the scopes below it, opened in the same pass, left;
- each closing scope restores only if focus was inside its own subtree.

## 1. Sibling scopes closing together restore by declaration order (Codex, class 4)

**Code path:**
- The close loop at `focus.rs:1450` visits scopes in stack order.
- `:1459` only checks whether the focused node disappeared.
- `:1479`: the first scope restores its target, and the next one skips.

**Rule:** among scopes closing in the same settle, the one that contained the focused node restores. Scopes that did not contain focus do not move it.

**Test:** Codex's `closing_siblings_restores_the_focused_scopes_trigger`, in both declaration orders.

## 2. Nested scopes opening in one settle capture the pre-settle focus (Claude 1, class 7)

**Code path:** `opening_focus = focused_now()` is read once (around `:1448`), and the opened pass at `:1510-1515` uses it for every scope.

**Rule:** process opening scopes outermost first. Each inner scope's chain starts from the focus the outer scope just took, with the outer scope as its parent.

**Test:** outer and inner scopes open together, then only the inner one closes. Focus must go to the outer button, both modal and non-modal.

## 3. The chain grows without bound when A is replaced by B in the same settle (Claude 2, class 13)

**Code path:** the `inherited` build at `:1537-1549`.

**Fix:**
- When building a chain, drop handles that have no node, so the length is bounded by the live nesting depth.
- Replace the quadratic duplicate scan.

**Test:** 1,200 chained swaps. The chain length and the bytes per swap settle stay flat, early versus late.

## 4. Moved from LAYER-POLICY r2 (Codex LP-1): releasing a focus scope clears region focus

**Code path:** `patch.rs:770` drops the region's implicit handle, then `focus.rs:1344` clears focus.

**Rule:** a policy edit never moves or clears focus. A region that holds fallback focus keeps it when its scope is released.

**Test:** `removing_scope_preserves_region_focus` in `docs/m10/layer-policy-r1-codex.md`.

**Claims:** this item needs only `focus.rs`. If the fix needs `patch.rs`, which LAYER-POLICY holds, ask me.

## 5. Moved from LAYER-POLICY r2 (Codex LP-2): a changed `return_to` must rebuild the chain head

**Code path:**
- `focus.rs:1458` updates the retained scope but keeps its saved chain.
- Closing reads that saved chain at `:1444`.

**Rule:** a policy edit that changes the explicit `return_to` replaces the chain's explicit head and keeps the inherited tail.

**Test:** `changed_restore_target_is_used_on_close` in `docs/m10/layer-policy-r1-codex.md`.

## 6. Generator edit (required, NIT from Claude)

Extend the `focus_chain.rs` generator and its history referee to cover:
- scopes that open together and nest;
- siblings that close together;
- independent sibling return targets;
- the same logical item focused before each permutation closes.

The referee must catch findings 1 to 3 on the broken variant.

## Also check (PLAUSIBLE)

`publish` overwrites `prior_scope` each time it runs (around `:1035`). Confirm that a frame published twice keeps the closing-scope link, or fix it with a test.

## Rules

- Put the tests for items 4 and 5 in `crates/gui/tests/focus_chain.rs`. Do not edit `layer_policy.rs`.
- Run only what you touched, plain and cold:
  - `focus_chain`, `layers`, `layers_alloc`;
  - `flow_menu`'s acceptance test;
  - then `python3 tools/score.py --measure`.
- Do not commit.
- Add a "Round 2" section to `docs/m10/focus-chain-r1-report.md`, then reply in a few lines.
