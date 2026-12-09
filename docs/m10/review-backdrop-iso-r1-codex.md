# BACKDROP-ISO round 1 Codex review

**Verdict FIX** for D282, issue 268. The isolated group now reads the parent in the covered fixtures. Two Metal repros show wrong pixels where the parent read meets the viewport or a capture band boundary.

## IMPORTANT · Isolation changes the backdrop at the viewport edge

A half-opacity panel on solid red crosses the left edge of the window. It blurs and desaturates the red. Adding a 4 × 4 child inside the panel triggers isolation and changes the color at a remote point on the viewport edge. A constant, opaque backdrop should stay constant through the blur. The folded path produces the expected 50% mix of red with its Rec. 709 luminance.

The folded read clips its filter grid to the visible target before blurring, so the blur mirrors the visible red at the viewport edge. The isolated path keeps a larger layer-local grid and clips only the parent copy. The map pass reads zero alpha outside that copy, then the Gaussian blends the zeros into visible pixels. The composite consequently leaves more red visible. Preserve the backdrop edge rule when the panel is promoted to a layer. [Layer read target](../../crates/gui/src/gpu/frame.rs#L2520), [read grid](../../crates/gui/src/gpu/read.rs#L394), [parent copy bounds](../../crates/gui/src/gpu/read.rs#L125), [transparent taps and mirroring](../../crates/gui/src/gpu/read.wgsl#L45).

## IMPORTANT · A headless capture band cuts the blur in two

A half-opacity isolated panel straddles a black-white edge in a 64 px wide scene. Moving the edge and panel together to the first capture-band boundary turns the blurred transition into a hard edge. This affects captures taller than the GPU's texture limit.

Capture builds and encodes one external target per nonoverlapping band. The isolated layer sets its parent read bounds to that band's viewport. The copy intersects those bounds before the Gaussian, so the first band cannot sample the white rows and the next band cannot sample the black rows. Each band needs the parent input that influences its output, including samples across internal band boundaries. [Capture loop](../../crates/gui/src/gpu/frame.rs#L2350), [layer parent bounds](../../crates/gui/src/gpu/frame.rs#L2532), [parent copy bounds](../../crates/gui/src/gpu/read.rs#L125).

## Verification

The five task fixtures passed on Metal with cold checking off and with `GUI_COLD_CHECK=1`. The three isolated-backdrop fixtures reported 3 passed in each run. The seeded test and motion-tick test each reported 1 passed in each run. The nested fixture checks the updated parent color independently and confirms that the next unchanged frame submits nothing. The new damage scan is skipped when the damage list is empty. The seeded fixture's whole capture uses the same renderer, while its analytic stripe blend is independent and the test verifies that clearing ownership fails that referee. The stripe check exercises the original self-read defect. Both boundary failures reproduce even with cold checking enabled. [Damage guard](../../crates/gui/src/gpu/frame.rs#L2017), [mutated ownership check](../../crates/gui/src/gpu/tests.rs#L2395), [nested update and steady frame](../../crates/gui/src/gpu/tests.rs#L2524).

```sh
SHADCN_RS_AGENT=BACKDROP-REVIEW-CODEX cargo test --locked -p gui --lib gpu::tests::an_isolated_backdrop -- --nocapture
# On the unit binary printed by Cargo, run each filter with GUI_COLD_CHECK=0 and =1.
# gpu::tests::an_isolated_backdrop
# gpu::tests::seeded_backdrop_frames_mix_the_filtered_page_and_drop_removed_effects
# gpu::tests::motion_tick_matches_folded_and_isolated_backdrop_composition
```

## Repro commands and output

The temporary integration file was `crates/gui/tests/backdrop_review_repro.rs`. Each command exited 101. Repeating each with `GUI_COLD_CHECK=1` produced the same pixel values and exit status.

```sh
SHADCN_RS_AGENT=BACKDROP-REVIEW-CODEX WGPU_BACKEND=metal cargo test --locked -p gui --test backdrop_review_repro viewport_edge_is_invariant_under_isolation -- --exact --nocapture
SHADCN_RS_AGENT=BACKDROP-REVIEW-CODEX WGPU_BACKEND=metal cargo test --locked -p gui --test backdrop_review_repro capture_band_is_invariant_under_translation -- --exact --nocapture
```

```text
scale 1: folded [155, 27, 27, 255], isolated [200, 15, 15, 255]
scale 1.5: folded [155, 27, 27, 255], isolated [202, 15, 15, 255]
test viewport_edge_is_invariant_under_isolation ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1 filtered out

limit 16384: unbanded [[58, 58, 58, 255], [197, 197, 197, 255]], banded [[0, 0, 0, 255], [255, 255, 255, 255]]
test capture_band_is_invariant_under_translation ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1 filtered out
```

### Temporary test source

```rust
use gui::prelude::*;
use gui::Color;

fn edge_pixel(overlap: bool, scale: f32) -> [u8; 4] {
    let mut s = gui::Scenario::measuring(
        move || {
            let panel = gui::div()
                .position(Position::Absolute)
                .top(8.0)
                .left(-16.0)
                .width(64.0)
                .height(48.0)
                .opacity(0.5)
                .backdrop(gui::Backdrop::new(4.0).saturate(0.0));
            let panel = if overlap {
                panel.child(
                    gui::div()
                        .position(Position::Absolute)
                        .top(2.0)
                        .left(30.0)
                        .size(4.0)
                        .background(Color::BLACK),
                )
            } else {
                panel
            };
            gui::div().size(64.0).background(Color::hex(0xff0000)).child(panel)
        },
        64,
        64,
        scale,
    )
    .expect("scenario");
    s.settle().expect("paint");
    s.shot(false).expect("capture").pixel(0, 32).expect("pixel")
}

#[test]
fn viewport_edge_is_invariant_under_isolation() {
    let samples = [1.0, 1.5].map(|scale| {
        let folded = edge_pixel(false, scale);
        let isolated = edge_pixel(true, scale);
        eprintln!("scale {scale}: folded {folded:?}, isolated {isolated:?}");
        (folded, isolated)
    });
    assert!(samples.into_iter().all(|(folded, isolated)| {
        folded.iter().zip(isolated).all(|(a, b)| a.abs_diff(b) <= 1)
    }));
}

fn seam_pixels(height: u32, split: u32) -> [[u8; 4]; 2] {
    let split_y = split as f32;
    let mut s = gui::Scenario::measuring(
        move || {
            gui::div()
                .width(64.0)
                .height(height as f32)
                .background(Color::WHITE)
                .child(
                    gui::div()
                        .position(Position::Absolute)
                        .top(0.0)
                        .left(0.0)
                        .width(64.0)
                        .height(split_y)
                        .background(Color::BLACK),
                )
                .child(
                    gui::div()
                        .position(Position::Absolute)
                        .top(split_y - 16.0)
                        .left(16.0)
                        .size(32.0)
                        .opacity(0.5)
                        .backdrop(gui::Backdrop::new(4.0))
                        .child(
                            gui::div()
                                .position(Position::Absolute)
                                .top(2.0)
                                .left(2.0)
                                .size(4.0)
                                .background(Color::BLACK),
                        ),
                )
        },
        64,
        height,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("paint");
    let pixels = s.shot(false).expect("capture");
    [split - 1, split].map(|y| pixels.pixel(32, y).expect("pixel"))
}

#[test]
fn capture_band_is_invariant_under_translation() {
    let adapter = pollster::block_on(wgpu::Instance::default().request_adapter(&Default::default()))
        .expect("adapter");
    let max = adapter.limits().max_texture_dimension_2d;
    let unbanded = seam_pixels(64, 32);
    let banded = seam_pixels(max + 32, max);
    eprintln!("limit {max}: unbanded {unbanded:?}, banded {banded:?}");
    assert_eq!(banded, unbanded);
}
```

## Round 2

**Verdict PASS.** Both Round 1 repros and all eight handoff tests passed on Metal with `GUI_COLD_CHECK=0` and `GUI_COLD_CHECK=1`. The two repros used the source above verbatim. The temporary integration file was removed.

**FIXED · Viewport edge color.** The folded and isolated samples differ by one 8-bit red-channel value at both device scales, within the original repro's tolerance. Both runs produced the same output. [Parent read crop](../../crates/gui/src/gpu/read.rs#L118).

```text
scale 1: folded [155, 27, 27, 255], isolated [154, 27, 27, 255]
scale 1.5: folded [155, 27, 27, 255], isolated [154, 27, 27, 255]
test viewport_edge_is_invariant_under_isolation ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out
```

**FIXED · Headless capture band seam.** The two pixels at the old seam exactly match the unbanded reference in both runs. [Capture band selection](../../crates/gui/src/gpu/frame.rs#L834).

```text
limit 16384: unbanded [[58, 58, 58, 255], [197, 197, 197, 255]], banded [[58, 58, 58, 255], [197, 197, 197, 255]]
test capture_band_is_invariant_under_translation ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out
```

The focused GUI build exited 0 and emitted a shared-tree dead-code warning for `EndJumps::begin` and `EndJumps::commit` at `crates/gui/src/list/virtual_list.rs:937`. Each filter ran directly on its Cargo-reported executable with `--exact` and `WGPU_BACKEND=metal`, once per cold-check setting. The integration repros also used `--nocapture`.

```sh
SHADCN_RS_AGENT=BACKDROP-REVIEW-CODEX WGPU_BACKEND=metal GUI_COLD_CHECK=0 cargo test --locked -p gui --lib --test backdrop_review_repro --no-run
```

All eight exact unit filters printed `ok` in both modes. Each invocation reported `1 passed; 0 failed; 0 ignored; 0 measured; 1934 filtered out`.

```text
test gpu::tests::an_isolated_backdrop_filters_the_parent_at_half_opacity ... ok
test gpu::tests::an_isolated_backdrop_distinguishes_a_group_from_its_descendant ... ok
test gpu::tests::an_isolated_backdrop_reads_its_nested_parent_through_the_layer_transform ... ok
test gpu::tests::seeded_backdrop_frames_mix_the_filtered_page_and_drop_removed_effects ... ok
test gpu::tests::motion_tick_matches_folded_and_isolated_backdrop_composition ... ok
test gpu::tests::an_isolated_backdrop_mirrors_at_its_parents_edge ... ok
test gpu::tests::an_isolated_backdrop_blurs_across_capture_bands ... ok
test gpu::tests::a_banded_backdrop_keeps_its_downsample_grid ... ok
```
