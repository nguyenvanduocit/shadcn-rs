# GUI-FX-BLUR: handoff (engine lane, cap 3)

Owner: orchestrator. Engineer: Codex via paseo. Build key: `SHADCN_RS_AGENT=GUI-FX-BLUR`.

## Canonical design (wins over this brief)

The design is decision **D244** (the blur part) in docs/decisions.tsv and design note **§3c** in
docs/m10/design-2026-12-07-gui-gaps.md. Build §3c exactly:

- **Filter.** Add `Filter::Blur(sigma)`, the CSS `blur(r)`, where r is the standard deviation in logical px.
  - A node with a filter is already a layered group.
  - Its composite samples the layer through the **existing** separable blur passes that backdrop blur uses
    (`read.wgsl` `Step`, `gpu/contract.rs`), at sigma × scale.
  - Do not add a new blur mechanism.
- **Region and damage.** They grow by 3σ on each side, which is Chromium's `FilterOperations::MapRect` outset. That
  way blurred pixels are never clipped at the old edge.
- **Animation.**
  - `Pose.blur: Option<f32>` animates on the compositor.
  - Only the composite changes. The layer's content is kept, and is not redrawn per frame.
- **Signature hash.** The signature hash covers sigma.

## Issues

- **274** (blur filter).
- **653** (NaN scale makes the cold check report a difference, because `Painted` `PartialEq` sees NaN != NaN).
  - Fix this in the same place with one rule. Non-finite transform, scale and blur values are sanitized at the
    setter boundary, the same way for every float style value.
  - The library must not panic, and must not silently change a value without a named rule. Write the rule down.

## Rules (AGENTS.md engine lane)

1. **Research note.** Add a §3c note to docs/research-2026-12-07-gui-fx.md, using the Chromium files the design
   cites.
2. **Red tests first.** Write these tests and show them red before the fix:
   - blur pixels extend past the box edge by about 3σ;
   - damage grows correctly when a blurred node moves;
   - an animated `Pose.blur` keeps the layer content (draw count) and needs no UI work per frame;
   - sigma 0 is a no-op;
   - huge sigma is clamped by a named rule;
   - NaN or inf values behave per the issue 653 rule;
   - blur under transform and clip.
3. **Verdict.** Run verdict on any shadcn demo that uses blur. Check against the React reference for a blurred
   element if one exists.
4. **Generator.** Extend the paint or presence seeded generator with blur.
5. **Testing.**
   - Run filtered tests only, plain and with `GUI_COLD_CHECK=1`.
   - Run `tools/check.sh <claimed paths>`.
   - Update `docs/api/gui.txt`. LIST-PIN-MEASURE may also touch it, so regenerate it last.
6. **Claims and editing.**
   - Claimed:
     - `crates/gui/src/gpu/`
     - `crates/gui/src/paint.rs`
     - `crates/gui/src/value.rs`
     - `crates/gui/src/style.rs`
     - `crates/gui/src/styled.rs`
     - `crates/gui/src/effects.rs`
     - `crates/gui/src/motion.rs` and `crates/gui/src/motion/`
     - `crates/gui/src/compositor/`
     - `crates/gui/src/scene.rs`
   - Ask the orchestrator for more.
   - Edit only with file-edit tools. No /tmp. No commit.

## Report

Write a short report and add an "r1" section here. It should cover:
- what changed;
- red-before evidence;
- test counts in plain and cold;
- measures;
- the verdict;
- the check.sh result;
- every changed file.
