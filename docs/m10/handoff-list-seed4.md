# Handoff: LIST-SEED4

This is an engine-lane task with a cap of 3 rounds. It covers issue 754.

`list_anchor_seeded_opens_with_mixed_heights` fails at `SEED=4 ITERATIONS=1`, before the overlay step. The
selected-part centre is at y=138.64063 instead of within 0.5 of y=138, plain and cold. The default seeds 0–2 do not
cover it.

## Canonical rules

- **Item alignment:** D254–D257 (the selected part centred on the trigger on the first frame, with bounded alignment).
- **List coordinates:** D266, D270 and D274. Rows sit at 1/64 px positions, and the drawn offset is clamped to the
  built bounds.
- **Overlay depths:** D277, read at placement.

## Work

1. Reproduce. Find the state transition that leaves 0.64 px. The candidates are:
   - LIST-COORDS 1/64 quantization of the target;
   - the device-pixel snap of the drawn offset;
   - the bounded-alignment tolerance in D256/D257;
   - mixed-height measurement.

   Name the root cause with file:line.
2. Fix it at the root.
   - If the rule says 0.64 px is expected, for example because the target is legitimately quantized, take it to the
     architect: tighten the rule or the assertion with a cited reason. Do not just widen the tolerance.
3. Add seed 4, and any other failing seed you find in 0–31, to the generator's default set. Extend the generator if
   the failing shape is not covered.
4. Prefix cargo with `SHADCN_RS_AGENT=LIST-SEED4`. Run only filtered tests, plain and with `GUI_COLD_CHECK=1`. Then
   run `tools/check.sh <paths>`.
5. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

Seed 4 reproduced plain and cold on the third opening, at selected row 252.
The unscrolled part begins at y=18797.640625 and is 16 px high. Subtracting
the committed scroll offset of 18667.640625 places its centre at exactly
y=138 before presentation. Placement floors the applied offset to 18667 at
scale 1, so the rendered centre is y=138.640625.
[`layout/place.rs:893`](../../crates/gui/src/layout/place.rs#L893),
[`geometry.rs:494`](../../crates/gui/src/geometry.rs#L494)

The generator applied the superseded D256 half-pixel threshold to the
presented frame. The architect's D257 amendment already defines that
frame's bound as one device pixel, with one additional f32 step when the
window-local offset reaches 2²². The shared opening fixture checks D257.
The generator computes its expected centre with the existing row-height
referee and clamps the trigger centre to the modelled viewport's content
edges, accounting for the selected part and zero overlay depth. It checks
the committed unsnapped centre within half a pixel of that independent
expectation and verifies that the presented frame applies the scale-1
floor. The fix is confined to the test oracle.
[D257 tolerance](handoff-list-align.md#d256-amendment-d257),
[ADR-0020](../adr/0020-gui-snaps-to-pixels-only-under-translation-and-scale.md)

The old oracle failed on seeds 4, 7, 9, 17, 18, 20, 25, 26 and 27 in the
0–31 sweep. Each failure opened near the tail and passed exact alignment
before device snapping. All nine seeds join 0–2 in the default set.

The architect confirmed that the existing D257 ruling governs the
presented frame and approved the independent unsnapped check.
The generator runs at scale 1. The local-extent boundary test exercises
the same D257 opening check at scales 1, 0.75 and 2.

As a broken variant, flooring the logical offset in `ListState::align`
preserved the presented frame and its D257 bound. The independent check
failed plain and cold on seed 4 with an unsnapped centre of y=138.640625
against the model's y=138. The variant was removed after the repro.

With the normal offset restored, the filtered generator passed seeds
0–31 plain and with `GUI_COLD_CHECK=1`. The local-extent boundary and
between-device-offset tests also passed in both modes. Scoped
`tools/check.sh` passed. Guard recorded issue 754 as fixed. The changes are
uncommitted.
