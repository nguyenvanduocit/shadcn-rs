# SELECT-OPEN-ALLOC round 1 · Codex

**Verdict — FAIL.** The first-open allocation budget passes. Two repros fail the scratch-lifetime and panic-recovery checks in the brief.

## IMPORTANT · A picture panic leaves the old empty display on screen

`recovered_picture_frame_shows_black_at_center` settled a 40×40 white window with an empty custom `Picture`. A signal changed the picture to a black rectangle. Its `draw` appended the rectangle and panicked once. The scenario caught the unwind and requested another frame. In the plain run, pixel (20, 20) stayed white, RGBA (255, 255, 255, 255). In debug with `GUI_COLD_CHECK=1`, the retry failed the paint comparison on frame 2 with “1 chunks shown against 2”.

`Painter::chunk` updates the retained input with `in_space_into` before calling the app's `Picture::draw`. The panic skips publication of the replacement display. The cache now pairs the new input with the old empty display, so even a full resend can reuse it. A second repro, `retry_after_picture_panic_matches_fresh_recording`, forced that resend and counted zero black rectangles against one from a fresh painter on the same frame, plain and cold. The input-update order predates this diff and also affects the changed scratch path for previously empty chunks. See `crates/gui/src/paint.rs` lines 3441, 3493, 3515, 3554 and 4436.

## IMPORTANT · A one-frame font fallback list sets the text system's retained heap

`one_large_family_stack_is_reclaimed_after_64_normal_frames` used one `TextSystem` and a static slice containing repetitions of one missing font name. It measured a one-character label with 1, 2,048, then 32,768 names. Each pulse was followed by 64 frames measuring an ordinary one-character label and calling `end_frame`. A final one-name pulse and another 64 ordinary frames tested recovery. Both plain and cold runs returned the same live-byte counts.

| After 64 ordinary frames | Live heap | Increase over baseline |
|---|---:|---:|
| Warm one-name control | 591,089 B | 0 B |
| 2,048 names | 689,297 B | 98,208 B |
| 32,768 names | 2,163,857 B | 1,572,768 B |
| Back to one name | 2,163,857 B | 1,572,768 B |

`family` clears and refills the new `TextSystem::family_names` vector for each style. Its capacity follows the largest stack ever shaped. `end_frame` trims the other drawing buffers and leaves this one at peak capacity. The previous implementation dropped the family vector after pushing the property. The static input and single missing face keep the test independent of allocations for constructing names or loading distinct fonts. See `crates/gui/src/text/mod.rs` lines 505, 713–730, 992 and 3066–3079.

## Other checks

- **Budget.** The isolated release test measured 1,879 allocations at 1k and 1,877 at 10k, plain and with `GUI_COLD_CHECK=1`. Both used nine bindings, zero setups and zero unmounts. One combined release run measured 1,878 at 10k, also within budget. The fixture settles a fresh closed scene for each size, opens it, measures that first frame and checks for a presented layer. The isolated debug cold run measured 19,979 and 37,982. The aligned open/close and seeded cluster tests also passed in both modes.
- **Reversals.** The release assertion covers the interval from one allocation through each ceiling. The handoff's text reversal exceeds both ceilings by 24 allocations and its paint reversal exceeds both by 141. I checked those values against the assertion. The reversal measurements come from the engineer's runs.
- **Text values.** Parley 0.13.0 resolves properties synchronously in both `RangedBuilder::push_default` and `push` (`src/builder.rs` lines 55–75). A separate probe alternated Inter and Geist Mono between paragraph and run, including a missing first choice. The full-run advance matched the independently measured face in both directions, and reused-system geometry matched fresh-system geometry, plain and cold.
- **Empty displays.** On a completed recording, reuse requires zero new items, an empty old display and equal sites. The retained entry still refreshes its properties and text pins. Painter scratch ages through `reclaim` and `trim_recording`. The cold checker compares recipient and hit tables and catches the missing visible rectangle above. Its visible-item comparison skips empty displays, so it cannot establish their profiling-site identity (`crates/gui/src/paint.rs` lines 3530 and 4700).
- **NIT · Generator coverage.** The RTL generator adds a missing face before the same bundled sans face. It exercises different list lengths, but selecting the paragraph's face for the run can give the same glyphs. A pair of bundled faces with different advances makes that mistake observable (`crates/gui/src/text/tests/cluster.rs` line 373).

All test commands used `SHADCN_RS_AGENT=SOA-REVIEW-codex` and explicit filters. The temporary repro file was removed.
