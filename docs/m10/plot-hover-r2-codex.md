# PLOT-HOVER round 2 — FAIL on the non-drawing cost bound

All five round-one repros are FIXED. The remaining failure is item 4 of the verification brief. It concerns the work the compositor performs over an ordinary node when a new frame arrives.

| Round-one item | Observed plain and with `GUI_COLD_CHECK=1` |
|---|---|
| Overlay — FIXED | Moving the overlay from x=105 to x=0 while appending index 1 delivered exactly `[None]` to the previously hit plot. Pixel (80,60) was white. Uncovering delivered `Some(1)`. |
| Sibling — FIXED under D149 | Growing from 40 to 100 px delivered `[true]` at (75,55). Pixel (5,85) was white in the growth frame and black in the very next frame without motion. |
| Double leave — FIXED | Shrinking back to 40 px delivered exactly one `false`. The complete stream through settle was `[true, false]` and the swatch returned to white. |
| Scroll — FIXED | A 100 px wheel step at (60,55) delivered the first plot's leave and the second plot's index 0 at (65,0). The second plot received one callback through settle. |
| Ancestor clip — FIXED | Shrinking the clip to 40 px and appending under (80.5,60.5) left the log empty through settle and pixel (80,60) white. Reopening the clip delivered `Some(1)`. |

## Item 4 — NOT FIXED

`Shown::drawing` exits after its content-kind check on the UI side (`crates/gui/src/interact/shown.rs:470`). On the compositor side, `OnScreen::presented` compares `under` on both presentations (`crates/gui/src/compositor/mod.rs:1195`). Every successful window hit in `under` now calls `frame.drawings.get(&h.target.key)` (line 1076). Thus a presentation over the same ordinary node adds two B-tree lookups to the wake comparison. Both miss. The lookup cost depends on the number of interactive drawings in the window.

Repro run in both modes: `presented_plot_picture_change_wakes_only_the_pointer_over_it`, using its existing (125,60) case, plus the temporary `ordinary_target_in_wake_fixture` with the same scene. The latter confirmed a successful window hit with the hit key absent from the one-entry drawing table both before and after append. The wake test returned false as expected. The lookup count follows from the two unconditional calls on those frames. It is a code-path count, not a timing measurement.

The steady-frame test observed one cumulative plot query before and after the steady frame and zero paint recordings. Ordinary nodes retain their existing callback slot. The new picture and geometry records live in the sparse presented table.

## D149 and class 26

`Pipeline::rehover_shown` guards the presentation key before rehover. `hover_at` calls `locate` and `Shown::hit`, then queries only the winner using its presented picture, box, scale and mapping. The layout loop has no drawing-hover settlement. `commit_hover` writes the chain and drawing result together before dispatch. It compares identity and result before queuing a notification. The plot listener ignores boundary notifications.

Class 26 is recorded in `docs/failure-classes.md:138`. The seeded obstruction test covers overlay, clip, modal, inert, hidden, resize, leave and re-entry. Companion cases cover two-plot scroll, same-key and new-key replacement, feedback and queued movement under an older presentation. I checked the four recorded mutation failures against the assertions by reading, as requested. The recorded mismatches were a covered hit at x=69, anchor y=100, consecutive leaves, and a missed index 1 after append.

## Runs

Each mode passed all 14 `plot_marks`, 38 `--lib chunk`, 28 `shown_frames`, one `boxes_moving_under_a_resting_pointer`, and two ignored `content_measure` tests. The rebuilt repros, steady-frame check and compositor wake test also passed in both modes. The temporary repro file was removed.
