# BACKDROP-ISO round 1 Claude review

**Verdict: FIX** (saved by the orchestrator from the reviewer's reply).

## IMPORTANT

**I1. An isolated group's backdrop is wrong at the parent's edge, where the folded path is right** (failure class 26, a
second path to one judgement: `read_ops` already decides where a backdrop read may look; `ParentRead` decides again with a
different edge rule).

Code path: `gpu/read.rs:401` `within(window, target.visible)` clips the read area to the layer's own region, which can
extend past the parent (off-screen). `gpu/read.rs:127-131` `ParentRead::new` cuts the parent rectangle to `input.bounds`
but `valid` stays `[0,0,w,h]` and the step covers the whole layer-space `area`. `read.wgsl:47-52` `texel()` returns
`vec4(0)` outside `valid`; mode 4 (`read.wgsl:77-80`) copies that transparency into the grid; the blur (mode 0) mirrors at
the area's edge past the parent, so it blurs transparent pixels in. The folded path clips to the canvas and mirrors there.
Chromium does as the folded path: `references/chromium/components/viz/service/display/skia_renderer.cc:3275-3281`
intersects `backdrop_rect` with the render pass output rect in content space, then crops with `SkTileMode::kMirror` at
`:3317`.

Repro (ran; file `crates/gui/tests/repro_backdrop_iso_claude.rs`, deleted):

```rust
#[test]
fn repro_offscreen_edge_isolated_vs_folded() {
    let mut out = Vec::new();
    for isolated in [false, true] {
        let mut s = gui::Scenario::measuring(move || {
            let panel = gui::div().position(Position::Absolute).left(-16.0).top(16.0)
                .width(48.0).height(32.0).opacity(0.5)
                .backdrop(Some(Backdrop::new(4.0).saturate(0.0)));
            // An 8x8 black child at local (40,24) forces isolation, away from the sampled row y=24.
            let panel = if isolated { panel.child(square(40.0, 24.0)) } else { panel };
            gui::div().size(64.0).position(Position::Relative).background(Color::hex(0xff0000)).child(panel)
        }, 64, 64, 1.0).expect("scenario");
        s.settle().expect("settle");
        let shot = s.shot(false).expect("shot");
        out.push([0_u32, 1, 2, 4, 8, 16].map(|x| shot.pixel(x, 24).expect("px")));
    }
    assert_eq!(out[0], out[1]); // within 3 levels in the run
}
```

```
isolated false: [[155,27,27,255], [155,27,27,255], [155,27,27,255], [155,27,27,255], [155,27,27,255], [155,27,27,255]]
isolated true:  [[200,15,15,255], [190,18,18,255], [181,20,20,255], [167,24,24,255], [156,27,27,255], [154,27,27,255]]
```

Expected 155 at every x (mirror at the canvas edge); actual 200 at x=0, up to 45 levels off. Users see a pop when a partly
off-screen or rotated fade reaches opacity 1 and leaves its layer. Same cause: a nested group whose footprint passes its
parent layer, and a whole-page band capture (seam at the band edge).

Suggested fix: map the parent bounds back through the inverse of `map`, take the enclosing rect, intersect the read
`area` with it before building the read (Chromium's `MapEnclosingClippedRect`), so mirroring happens at the readable
edge. Add a seeded step with a partly off-screen or rotated group checked against the folded / opacity-1 rendering.

## NITs

1. A root-level group that reads its parent redraws with its read whenever damage reaches it, even for an opacity-only
   change (`frame.rs` `layer_op`, `kept = backdrop.is_none() && …`), so a fade redraws the layer each frame.
2. Damage touching only the area above such a group grows to its whole input plus output (`backdrop_damage`).
3. `backdrop_damage` walks `plan.layers` on every damaged frame even with nothing blurred (O(layers), damaged frames only).
4. The seeded test's whole-capture referee shares the parent-read code; only the 2-pixel analytic pair is independent, so
   mapping/bounds errors away from the centre are invisible (I1 is one).

## Probed clean (repros ran)

Device scale 2 with a rotated isolated group; page changes under, over and far from an isolated group (kept canvas equals
whole capture each step); group nested in a group; group plus descendant with its own backdrop; a rotating isolated group
moved by the compositor (ticks 16-200 ms). By reading: pass suspension and recursion, damage, cache keys, no new panics.

## Round 2 (verify only): PASS

I1 FIXED: an isolated group's own backdrop now clips its read to the parent's readable region and mirrors at that edge,
and capture band cuts keep neighbour-band samples. The round-1 repro (off-screen edge, isolated vs folded) agrees within
the threshold. No new IMPORTANT findings.
