# R7-FIX round 2: fix brief (engine lane, cap 3)

Round 1 failed both reviews:
- Codex (`docs/m10/r7-fix-r1-codex.md`): 2 IMPORTANT, with runnable repros.
- Claude, quoted below: 1 IMPORTANT, which overlaps with Codex 197-2.

Issue 37 passed both reviews. Rebuild each repro as a real test in `r7_fix.rs` and show it fails before you fix anything.

## Fix

### 1. Issue 197: the starting point is a stale snapshot

Codex rates this architectural.

**The fault.** `focus.rs:1836-1847` stores, for each enclosing parent, only the one sibling just before the focused branch, and only for a node that still has focus at settle. That position goes stale in two ways.

- **Several siblings removed together** (Claude 1, Codex 197-2). Take `[a, x, b, c]` with focus on b, and remove both x and b. Tab must go to c and Shift+Tab to a; today the results are reversed. The same happens when rows 1 and 2 of 0–3 are removed with focus on 2.
- **Focus moved, blurred and the parent removed in one callback** (Codex 197-1). Take stops A–D with focus on A. In one callback, focus C, blur C and remove C's parent. Tab must go to D; today it goes to A. The blur saves C's id, but the ancestor positions still describe A.

**The fix.** Model the starting point as Blink does: a live range that collapses on removal and is resolved by direction at Tab time. Record the position whenever the starting point moves, including a blur inside a callback, not only at settle. After a removal, the gap sits after the nearest surviving earlier sibling, or before the nearest surviving later one. Either record enough of each level, or keep the boundary up to date when children are removed.

**Generator.** Add steps that remove several adjacent siblings in one update, that replace the previous sibling, and that do focus, blur and remove in one callback. The referee computes the surviving neighbour on its own.

### 2. Issue 206: a focusable label sees different focus under AT (Codex)

A pointer press focuses a focusable label before its `on_click` runs (`interact.rs:2376-2381, 2454-2455`). The AT path (`interact.rs:4095-4101` → `press` at 4066) skips that focus transition.

**Fix.** The AT Click on a label goes through the same focus-then-callback sequence as the pointer path, as one shared path (class 26). Extend the `attr_label` generator to compare pointer and AT activation of the same label, focusable or not, including what its own callback observes.

### 3. NITs

- **An inert Click is advertised** (Claude, class 26). A label whose control is disabled or unresolvable, and which has no `on_click`, should not advertise Click. Advertising and dispatch share `has_click_action`, so fix it there.
- **Research citations** (Claude). Claude could not find the Blink `document.cc` and `html_label_element.cc` under `references/chromium/third_party/blink/renderer/core`. Find where they really are with `refx` or `find references -name document.cc`, then fix the paths, or drop the citation and cite what exists.
- **The Tab filter** (Claude, PLAUSIBLE). `tab()` now filters with `stack.untabbable`, while the order was built with the tab-link `untabbable` flag. Use one source, or show that the two cannot differ.

## Run

- `r7_fix` and `attr_label` (all tests), plus the focus tests that touch focus.rs (`tab_after`, `focus_chain`, `cold_focus_within`), plain and with `GUI_COLD_CHECK=1`.
- `score.py --measure`.
- `tools/check.sh` once the tree is settled.

Add a "Round 2" section to `docs/m10/r7-fix-r1-report.md`. Don't commit.

## Claude's finding, quoted

> Tab goes the wrong way when the focused node and the sibling just before it are removed together. With `[a, x, b, c]`, focus on b, and one update removing x and b, Tab goes to a and Shift+Tab goes to c. The cause is `focus.rs:1836-1847` (`settle` stores only the sibling just before the focused branch), then `focus.rs:1903-1908` (`tab` sets `previous` to `None` once that sibling is gone), then `focus.rs:1500-1505` (`tab_order_from` puts the gap at the parent's first slot). The suggested fix is to fall back to the nearest surviving earlier sibling, as a collapsing live range does.
