# SLUG-ARENA round 1 Codex review

**FAIL. One IMPORTANT finding in #1032.**

## #1032 selects samples from the wrong page when a label contains `@`

`ComponentElement::named` accepts a static string, and `SiteName::name` returns that label verbatim. The telemetry collector joins those names with `>` for a site page. For example, distinct labels `Ops::Queue` and `Ops::Queue@night` can produce `App>Ops::Queue` and `App>Ops::Queue@night`. The profiler takes everything before the first `@` as the label for both filtering and display. That attributes samples from the night queue to a query for the other queue. [Component labels](../../crates/gui/src/component.rs#L565) · [Site display name](../../crates/gui/src/profile/site.rs#L130) · [Collector page path](../../crates/gui-telemetry/src/window.rs#L306) · [Filter and display](../../tools/field_profile.py#L1137)

**Repro run.** I loaded the existing `a-logs.json` fixture and assigned the two identities above to its two populated page IDs. Calling `samples_from_profiles([session], "Ops::Queue")` returned sample tags from **both** pages. Rendering a frame from the night queue printed `FRAME   1 Ops::Queue causes Mount`. With the qualified fixture form `App>Ops::Queue@night@app::panel::{{closure}}`, filtering by its declared label `Ops::Queue@night` returned zero samples, while its full identity selected samples. The repro failed plain and cold and was removed.

The controls covered two sites genuinely labelled `Ops::Queue` under different parents. The shared label selected both and either full identity selected its own samples. An unlabelled site emitted with the short name `panel` also remained selectable. The regression test needs both the literal and qualified forms of a label containing `@`, with assertions on sample identities and the printed frame label. A change from first to last `@` alone would still truncate the current collector’s literal label.

## #1136 glyph arena

The six scoped Slug tests passed plain and cold on macOS, as did both existing Python page fixtures. The seeded burst test kept one and then three glyphs drawing. It checked identical capture pixels, unchanged encoding counts, exactly one buffer replacement per burst, return to 256 KiB, and one final glyph deadline. The staggered-rest test separately checked that expiry leaves no further deadline.

Compaction allocates a fresh destination and submits all survivor copies to the same queue as prior draws. Already submitted work retains its source resources through wgpu’s submission tracker. Subsequent draws read the relocated range from the cache and bind the new buffer generation. Frame, overlay and capture preparation age the cache before emitting the drawing operations that use those offsets. [Arena compaction](../../crates/gui/src/gpu/arena.rs#L86) · [Instance offset](../../crates/gui/src/gpu/frame.rs#L3339) · [Bind group invalidation](../../crates/gui/src/gpu/frame.rs#L3439)

The 25% shrink threshold and capacity of at least twice the surviving texel count leave room for subsequent growth. Compaction runs only after releasing a glyph range. A steady frame before expiry takes the existing early return, and compaction schedules no additional wake. The tested bound is on retained capacity after a burst expires. Peak storage during an active burst still depends on the distinct live glyphs. [Expiry sweep and wake](../../crates/gui/src/gpu/slug.rs#L121)
