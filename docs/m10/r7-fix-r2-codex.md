# R7-FIX round 2 Codex verification

**PASS.** All round 1 cases are FIXED. Each reconstructed test produced the same values plain and with `GUI_COLD_CHECK=1`.

| Round 1 case | Result | Plain observation | Cold observation |
|---|---|---|---|
| Codex 197-1 · Focus A, then focus C, blur C and remove its parent in one callback | FIXED | Tab → D (655363) | Tab → D (655363) |
| Codex 197-2 and Claude 1 · Remove keyed rows 1 and 2 with focus on 2 | FIXED | Tab → row 3 (1114115) | Tab → row 3 (1114115) |
| Claude 1 · Repeat the same removal in a fresh scene, navigating backward | FIXED | Shift+Tab → row 0 (1114116) | Shift+Tab → row 0 (1114116) |
| Codex 206 · Activate a focusable label by pointer and by AccessKit Click | FIXED | Pointer and AT each recorded `[true, true]` | Pointer and AT each recorded `[true, true]` |

Rows 0–3 represent `[a, x, b, c]`, so the surviving neighbours are c forward and a backward. In the label trace, the first value comes from the label callback reading its own focus, and the second comes from the control's single activation.

The permanent tests `moved_blurred_and_removed`, `two_rows_removed` and `focusable_label` cover the original Codex cases. The reconstructed keyed-row test also asserted the exact backward case. The permanent `label_capability_follows_the_live_carrier` test observed Click support through enable, disable, re-enable, clear reference and restore reference as `[true, false, true, false, true]` in both modes.

I linked the reconstructed test with `rustc --test` against the current Cargo-built GUI library while the shared build directory was busy. All three tests passed in each mode. I deleted the temporary source and executable.

## Focus starting point

Moving focus to C records its published node immediately in the current window. Blurring C leaves that start in place through the rest of the callback. On a structural change, publication relocates the start before replacing the previous frame's tree. It walks up to a surviving parent and locates the gap using the nearest surviving earlier or later sibling. Tab inserts the gap into traversal order and steps in the requested direction. Each window keeps one start and one reusable buffer of node IDs and parent indices, bounded by the peak frame size. See `focus.rs:531,1008–1014,1065–1108,1133–1156,1558–1565,1933–1989`.

## Label activation

Pointer down and AccessKit Click use `apply_press_focus`. Pointer release and the AT pressed-label continuation both enter `activate_click` for the label callback. The shared app loop refreshes before resolving the control and again before delivering its click. Accessibility advertisement and dispatch both call `has_click_action`, which requires a live, enabled control when the label has no click handler. See `interact.rs:1619,2383,2479,2634–2688,4150–4158`, `app.rs:864–869` and `access.rs:1057`.

## Generator controls

On the current tree, all 8 tests in `r7_fix` and all 11 tests in `attr_label` passed in each mode, including both generators.

The focus generator removes two or three adjacent keyed rows, can replace the preceding row, and moves focus, blurs and edits the rows in one callback. Its oracle derives the neighbour from the old and surviving row keys. The label generator compares an AccessKit Click with a pointer click on the same label configuration in a fresh scene, including focus inside the callback. See `r7_fix.rs:181–266` and `attr_label.rs:591–640`.

I reran the cached pre-fix test binaries `r7_fix_r2_negative` and `attr_label_r2_negative` with `SEED=0 ITERATIONS=1`, plain and cold. Both generators failed in both modes. On step 0, focus landed on row 7 (65543) with row 0 (65536) expected. The AT callback recorded `["blurred label"]` and the pointer callback recorded `["focused label"]`. Both observations had the same remaining state `(false, false, true)`.
