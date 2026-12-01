# PLOT-HOVER round 3 — PASS

The round-two cost finding is fixed. Paint sets `Hit::drawing` from the target's content when it builds the hit record (`crates/gui/src/paint.rs:1802`). For each ordinary hit in the compositor's wake comparison, `Presented::drawing_for_hit` reads that flag and returns before the search counter and the drawing-table lookup.

| Check | Observed plain and with `GUI_COLD_CHECK=1` |
|---|---|
| Ordinary box | Presenting a second frame with the pointer at (16,16) in a 32 × 32 box recorded zero drawing-table searches across both frames. |
| Plot and ordinary parent | Appending a bar recorded two searches at (80,60) over the plot and woke the UI. Over its parent at (125,60), the same presentation recorded zero searches and zero wakes. Outside the window both counts were also zero. |
| Hit size | A temporary probe compared the prior field declaration with the current `Hit` in the same build. Both measured 120 bytes on arm64 macOS. The probe was removed. |

All requested tests passed in each mode: 14 in `plot_marks`, 28 in `shown_frames`, and 38 selected by `--lib chunk`. These include the presented scroll anchor, the callback after appending under a resting pointer, and hover routed against an older presented picture.
