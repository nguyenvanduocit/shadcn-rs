# Handoff: LIST-COORDS

This is an engine-lane task with a cap of 3 rounds. It covers issue 721. It starts after FRAME-SLOT commits, and it must
land before RELEASE (release criterion R6).

## Canonical design

- **D266:** the design note `docs/m10/design-2026-12-09-list-coords.md`. It gives the contract, the six red tests, the
  four independent referees and the generator plan.
- **D267:** the performance-dx-lead's conditions, which are acceptance criteria:
  1. A one-row shift re-places the entering row plus at most 2 containers. This holds the same at windows of 5, 50 and
     500 rows, in both directions. It makes 0 offset writes. Accessibility sends only the entering row, the removal
     and the list container.
  2. `offset_writes`, `access_sent` and `rebases` join `FRAME_EXACT` in `tools/score.py`. Any rise is a REGRESS.
  3. The measured value replaces D263's ceiling of 17 placements.
  4. The harness runs with accessibility on and asserts the exact accessibility count.
  5. A new case scrolls within the window without crossing a row. It places at most 1, with 0 rebases.
  6. The shift cases show 0 rebases.
  7. The cost of a rebase frame and the message-scroller bench are recorded, not gated.

## Process (engine lane)

1. If the note's peer section is not enough, add to it in `docs/research-2026-12-09-list-coords.md`.
2. Write the red failure-class tests first. Extend the list-window seeded generator, so that every step matches a cold
   rebuild.
3. Prefix cargo with `SHADCN_RS_AGENT=LIST-COORDS`. Run only filtered tests, plain and with `GUI_COLD_CHECK=1`. Then
   run `tools/check.sh <paths>`.
4. Append an "r1 engineering report" to this file. Do not commit.
