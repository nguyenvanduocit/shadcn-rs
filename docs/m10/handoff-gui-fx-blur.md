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

## r1

- Implemented D244 §3c for issues 274 and 653. Foreground blur uses the backdrop Gaussian passes in
  premultiplied colour with transparent surroundings. The compositor samples `Pose.blur`. Damage
  includes the old and new 3σ bounds, and blur changes keep the source raster. The documented
  identity rule normalizes non-finite paint inputs. Foreground sigma is capped at 128 physical pixels.
- All six initial regressions failed with the placeholder API before implementation. The
  independent Gaussian referee expected channel 251 at the halo sample and saw white. The added
  nesting regression first failed because the parent layer cut off its child's halo.
- Seven focused tests passed plain and seven passed with `GUI_COLD_CHECK=1`. The retained-frame
  generator compares 24 seeded movement and sigma edits against whole captures. The shared
  read-pass, shader layout and backdrop pixel tests also passed.
- Across four compositor ticks, there were zero setups, unmounts, bindings, layout runs, paint
  recordings or source-layer redraws. The same source layer was reused on all four ticks.
- `verdict/run.sh --style maia dialog` scored 100/100 across four Vue reference comparisons.
  The comparison captures show dialog triggers. Foreground blur is covered by the GPU pixel tests.
- Scoped `tools/check.sh` passed the motion walk, API validation, doctests, workspace check,
  formatting and all-target GUI clippy. It exited 1 because the scoreboard counted two
  `Rendered` strings in ChatCN gallery copy as legacy API sites. Guard issue 674 tracks
  the false positives.
- The standalone all-target clippy check reported arithmetic in the concurrent list test.
  LIST-PIN-MEASURE fixed it, the scoped clippy step passed, and guard closed issue 675.
- Regenerated the GUI API snapshot. Its generated diff also picks up the already-landed
  `run_until_closed` from PR #4.

### Changed files under `crates/gui/src/`

- `compositor/compose.rs`, `compositor/mod.rs`
- `gpu/contract.rs`, `gpu/contract/tests.rs`, `gpu/filter.wgsl`, `gpu/frame.rs`, `gpu/read.rs`,
  `gpu/read.wgsl`, `gpu/record.rs`, `gpu/shaders.wgsl`, `gpu/tests.rs`
- `motion.rs`, `motion/referee.rs`, `paint.rs`, `scene.rs`, `style.rs`, `styled.rs`

### Changed documentation

- `docs/api/gui.txt`, `docs/m10/handoff-gui-fx-blur.md`, `docs/research-2026-12-07-gui-fx.md`
- Guard recorded and resolved the verification finding in `docs/issues.tsv` and
  `.claude/guard/log.tsv`.

## r2

- Opacity folding uses each blurred subtree's 3σ output bound, including nested halos.
  Changes to a descendant's blur recheck fading ancestors. Only branches with blur
  enter the layer planner's separate bounds walk.
- Static zero blur avoids a layer or pass of its own, and the window clear colour
  stays independent of the filter. An active blur curve can keep its source at zero.
  Colour filters run in declared order at every sigma. Colours after the last
  effective blur stay in the composite, preserving colour-only sampling and
  avoiding extra scratch passes. Sigma up to 0.05 physical pixels has
  no representable off-centre Gaussian weights and skips the convolution.
- Backdrop blur and saturation normalize non-finite values to zero and one.
  Pose setters, keyframe construction and playback normalize public-field inputs.
- Red plain and cold both reproduced the opacity sample at 105 versus 128, the
  rounded-root corner at 255 versus 0, and the final colour filter missing at
  zero sigma. Invalid backdrop data survived the setter and failed the cold
  check. The standalone raw keyframe test also failed before normalization.
- The retained-frame generator covers 16 parent-opacity blur edits against a
  forced-group capture and 16 colour-chain edits across zero. It also compares
  each result against a whole capture.
- Thirteen focused tests passed plain and cold. The playback probe again
  registered four retained source-layer composites and zero source redraws,
  setups, unmounts, bindings, layout runs, or paint recordings.
- Six related GPU checks passed plain and cold. The scoped check passed all
  eight overlay motion tests, formatting, GUI clippy and the GUI API snapshot.
  The overall command exited 1 during the concurrent Select migration. Its
  primitives snapshot was out of date, and the shadcn Select callers failed to
  compile during workspace, doctest and scoreboard checks. Issues 677 and 678
  track those failures under SELECT-WINDOW.
- The filtered Vega verdict scored 100/100 overall across 18 React demos.
  Four Item demos scored 99.6–99.8 against a committed baseline of 100.0,
  producing exit 1. Their scores were the same across both colour paths,
  and three of the four rendered PNGs were identical. Issue 679 records
  the baseline discrepancy.

### Files changed in r2

- `crates/gui/src/effects.rs`, `crates/gui/src/motion.rs`, `crates/gui/src/paint.rs`,
  `crates/gui/src/scene.rs`, `crates/gui/src/style.rs`, `crates/gui/src/styled.rs`
- `crates/gui/src/gpu/frame.rs`, `crates/gui/src/gpu/read.rs`,
  `crates/gui/src/gpu/record.rs`, `crates/gui/src/gpu/shaders.wgsl`, `crates/gui/src/gpu/tests.rs`
- `docs/m10/handoff-gui-fx-blur.md`, `docs/research-2026-12-07-gui-fx.md`
- Guard recorded verification findings in `docs/issues.tsv` and `.claude/guard/log.tsv`.
