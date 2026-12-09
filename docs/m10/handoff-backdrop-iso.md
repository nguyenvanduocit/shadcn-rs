# BACKDROP-ISO r1

Issue 268 and D282.

Before the fix, overlap selected isolation at `crates/gui/src/gpu/frame.rs:851-853`.
The layer pass cleared its surface to transparent at `frame.rs:2501-2511`.
The only source for a backdrop read was the active target at
`frame.rs:3266-3273`, so the scrim sampled its own cleared pixels.

The group's own backdrop sees the parent as it was immediately before
the group. A descendant in that isolated group sees its current layer.
Paint records the owner chunk on the effect node. The parent suspends its
pass at the composite, and the layer samples the parent's bounded input
through the layer transform. The existing backdrop shader applies the
shape and tint. The existing composite applies the output clip, mask,
filters and opacity. Canvas damage expands to hold the sampled region and
visible output in one part. Parent-dependent layers redraw when reached
by damage, and a steady frame issues no read or draw.
Their texture allocations can be reused. Their contents carry no ordinary
layer cache key, so removing backdrop ownership cannot reuse pixels drawn
from the parent.

Implementation entry points are `crates/gui/src/paint.rs:2708`,
`crates/gui/src/gpu/frame.rs:1840`, `frame.rs:2488`, `frame.rs:3236`,
and `crates/gui/src/gpu/read.rs:120`.

The initial Metal repro produced channel 0 on the black stripe, against
48 from the independent blur, tint, and half-opacity calculation. The
first seeded overlap extension also failed at frame 4. Seed 9 now adds,
moves, and removes overlapping corners, changes the opacity, and alternates
a parent patch, including edits confined to that patch. It compares each
retained frame with a whole capture and an analytic stripe pair. It also
clears the owner on a copy of an isolated frame to confirm the analytic
referee rejects a read from the cleared layer.

The other fixtures cover the high-level owner and descendant paths,
an isolated layer nested inside another layer, a reflected transform,
an output clip and half-alpha mask, an incremental parent edit, and
an unchanged frame. The motion fixture now checks that both the fused
draw and separated draws through an isolated layer apply opacity once.

The filtered Metal run passed all five tests with
`SHADCN_RS_AGENT=BACKDROP-ISO cargo test --locked -p gui --lib -- --exact`
and these filters:

- `gpu::tests::an_isolated_backdrop_filters_the_parent_at_half_opacity`
- `gpu::tests::an_isolated_backdrop_distinguishes_a_group_from_its_descendant`
- `gpu::tests::an_isolated_backdrop_reads_its_nested_parent_through_the_layer_transform`
- `gpu::tests::seeded_backdrop_frames_mix_the_filtered_page_and_drop_removed_effects`
- `gpu::tests::motion_tick_matches_folded_and_isolated_backdrop_composition`

The same five filters passed on Metal with `GUI_COLD_CHECK=1` on the
resulting test binary.

The scoped `SHADCN_RS_AGENT=BACKDROP-ISO tools/check.sh` run exited 1.
Workspace compilation, GUI Clippy, scoped formatting, the generic edge
scan, the eight overlay motion tests, and the scoreboard ratchets passed.
The scoreboard emitted the shared engine-debt warning. The public API step
saw in-flight Command snapshot changes and failed to document shadcn on
the concurrent `DuplicateKey` construction error. The shadcn doctest
build then saw an unresolved `report_ambiguous_key` import. Both failures
were in CMD-KEY paths, tracked by issues 775 and 776.

Chromium and WebRender references are in
[the research note](../research-2026-12-09-backdrop-iso.md).
Logical root selection for descendant reads through folded opacity or
transform-only wrappers is tracked separately as issue 774.

## Round 2

The blur used the isolated layer's full read rectangle as its mirror
domain, even when the parent's readable region ended inside that rectangle.
The scratch copy stopped at the parent edge, which left transparent inputs
inside the Gaussian's domain. Capture bands also cut the readable input
at an artificial row boundary. The folded path reproduced that seam too.

The shared read crop now maps the parent bounds into the filter's grid
before allocating the scratch read. The affine copy clamps fractional
edge taps to the copied texels. Actual transparency within those texels
is preserved. Chromium uses the same ordering of the bounds crop and
mirror filter at
`references/chromium/components/viz/service/display/skia_renderer.cc:3275-3281,3317`.
The crop is in `crates/gui/src/gpu/read.rs:118` and the band selection
is in `crates/gui/src/gpu/frame.rs:834`.

Tall captures keep connected read domains together when they fit a GPU
texture. Readable bands overlap, and only the rows assigned to each band
are returned. Domains taller than one texture get guard rows for the
filter taps and retain the original downsample phase. Capture returns
unavailable if the conservative guard cannot fit on the device.

The three reviewer and generator regressions failed on Metal before the
fix. At the viewport and nested parent edges, the isolated sample was
`[200,15,15,255]` at scale 1 and `[202,15,15,255]` at 1.5, versus
`[155,27,27,255]` folded. Across the old band seam, both paths returned
black and white where the unbanded rendering returned 58 and 197.
Seed 9 now also varies off-screen placement, scale, and nesting and
compares edge pixels with the folded renderer. Its first edge step failed
against the original code.

All eight focused Metal tests passed plain and with `GUI_COLD_CHECK=1`.
Round 2 adds `an_isolated_backdrop_mirrors_at_its_parents_edge`,
`an_isolated_backdrop_blurs_across_capture_bands`, and
`a_banded_backdrop_keeps_its_downsample_grid` to the five filters above.

The scoped `SHADCN_RS_AGENT=BACKDROP-ISO tools/check.sh` run exited 1 and passed
formatting, the generic edge scan, the overlay motion checks, public API
snapshots and fixtures, and the shadcn doctests. The primitives doctest
build, workspace compilation, GUI Clippy, and the scoreboard's design
fixture build hit the concurrent
`END_JUMPS` type error in `crates/gui/src/list/virtual_list.rs:918`.
MSG-SCROLL tracks the shared-tree blocker as issue 786.

Review NITs 1–3 are deferred. Opacity-only damage still redraws a
parent-dependent layer. Damage expansion still uses a conservative union
of each relevant input and output. Collecting those boxes on a damaged
frame still walks the planned layers. The edge referee covers NIT 4.
