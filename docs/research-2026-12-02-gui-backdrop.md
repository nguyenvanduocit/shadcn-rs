# Animated modal backdrops

The scrim covers the window. On every presented frame its opacity interpolates between the page and the tinted, filtered page. Once its exit ends, the scrim stays at its terminal pose until presence drops the subtree. A sheet's panel can keep the subtree alive longer than its scrim.

## Chromium

`refx peers 'backdrop filter render surface damage' -a paint` located Chromium's render surface. Its owning effect supplies both the filter and its shape (references/chromium/cc/layers/render_surface_impl.cc:144–150). At composition the shared quad state carries draw opacity (line 604) and the render-pass quad carries the backdrop filters and bounds (line 668). This makes the filter an operation on the destination behind the surface. Surface opacity applies to the result.

Removal exposes the old rectangle. The damage tracker collects leftover rectangles, walks contributing surfaces back to front and expands intersecting damage for pixel-moving filters (references/chromium/cc/trees/damage_tracker.cc:194–229). A surface property change damages both the current surface and its old extent (lines 533–545). Chromium's cache test drives the dependency in both directions. Damage beneath and intersecting a backdrop invalidates the result, while a disjoint update preserves it (references/chromium/cc/trees/damage_tracker_unittest.cc:2279–2324). Its removal test checks exposure of the entire former extent (line 1257).

## Failures in gui

1. A retained child's exit becomes its animation in `component::leave_style`. At the finite deadline `motion::progress` returned no sample. Both `Motion::sample` and `Curves::at` then used the child's underlying opacity of one. A longer-lived sibling still owned time in the presence ledger. This reproduced on both samplers without a GPU. Holding the terminal sample until removal addresses that transition without discarding cached scene data.
2. `gpu::frame::effect_fx` isolated the overlapping backdrop and solid fill at partial opacity. `layer_op` cleared the surface to transparent, and `read_ops` sampled that transparent surface. At full opacity the pass changed to the canvas, producing the pop. A scrim made of a backdrop followed by a same-shape solid fill can draw both as one filtered read. The shader applies the fill over the filtered pixels and then the slot's animated opacity to that combined source. This keeps existing canvas damage expansion for the blur. Extra overlapping foreground, masking and transformation can still require an isolated surface. Such surfaces need destination-aware render passes to support the general Chromium contract.

The GPU referee compares retained output with a whole redraw and an independently calculated pixel on each of two alternating stripes. The presence generator samples a 64 ms scrim inside a 200 ms retained row between UI commits and checks the actual composed pixel against a linear fade. A discrepant pixel after removal would justify further investigation of damage and cache lifetime.

## Round 1 frame measurements

The app probe advanced by 33 ms at 1280 × 800. In the 230 × 400 background region at (12, 100), the row dialog, command dialog and notification sheet all produced the same opening sequence. Mean brightness went 243.7, 235.1, 226.1, 221.3, 219.5, 219.4. Horizontal edge energy went 478290, 322498, 143197, 58952, 31093, 29616. On close, energy rose through 178016, 357567, 442414 and 474590 to 478290, and stayed there through the end of every capture.

The docs Scenarios sampled the retained canvas and a whole capture every 33 ms for 23 frames in each direction. A 32 × 32 tile of page text behind each modal measured the following horizontal edge energies.

| Docs page | Closed | Open | First frame back at closed energy |
|---|---:|---:|---:|
| Dialog | 31440 | 1452 | 165 ms |
| Alert dialog | 31579 | 1342 | 165 ms |
| Sheet | 28289 | 2432 | 165 ms |
| Drawer | 26638 | 653 | 462 ms |

Each returned monotonically and held. On popover, hover-card, dropdown-menu and context-menu, a tile covered by the popup returned to baseline and held through 726 ms. Hover-card included its close delay. For the dropdown, the edge energy behind the popup rose from 0 to 8443, 18096, 22712, 24426 and finally 24632. The command docs page renders an inline palette with a blinking caret. The app's command dialog supplied the overlay measurement for that component.

For the app Account dropdown and the dashboard Activity context menu, the probe read the retained canvas alone. The sample covered the entire settled panel and an eight-pixel margin for the shadow. On close, the sum of absolute grayscale differences against the final closed image fell from 330440 to 228837, 91496, 26506, 2026 and 0 for Account. For the context menu it fell from 398622 to 255145, 99199, 28943, 2396 and 0. Both the panel region and its margin stayed equal to the closed image from 165 ms through 528 ms.

The no-scrim regression keeps the UI commit fixed and advances the compositor through a 100 ms fade and zoom on a deferred popup with a shadow. Substituting the old terminal-fill rule made the test fail at 100 ms. With the fix, the retained canvas matched the entire pre-open image at 100, 133, 166 and 250 ms. This scheduling case exposes the same exit bug even when the popup is the only child leaving.

## Menu comparison with the fix disabled and enabled

The same executable ran the Account dropdown, dashboard Activity context menu and docs dropdown against both engine behaviors. A temporary switch restored the old exit fill and disabled the combined backdrop/tint draw. The probe used the example bodies at commit `0d98b444` while APP-DOCS moved those files. It captured the retained GPU canvas at 0, 1, 8, 16, 33, 66, 99, 132, 149, 150, 151, 165, 198, 231 and 330 ms after each interaction. Each menu ran once with a UI frame at every timestamp and once with only compositor frames after the initial commit. The probe and switch were then removed.

**Opening.** All 90 paired opening frames were pixel-identical between behaviors. The entire frame at 0 ms equaled the pre-click frame for each menu. At 1 ms the greatest channel change inside the panel was 1/255, followed by 9/255 at 8 ms and 26/255 at 16 ms. The shadow sample below the panel remained unchanged at 1 and 8 ms. At 0, 8 and 33 ms the compositor sampled opacity 0, 0.0361 and 0.3410, with scale 0.9500, 0.9518 and 0.9670. The first box was at (1064, 39.5) for Account, (414.43, 586) for the context menu, and (32, 120) for the docs dropdown. Each moved the declared eight pixels away from its anchor into the settled position. The samples showed neither an origin flash nor a shadow or fully opaque popup ahead of the opening animation.

**Closing.** Sampling the exact deadline exposed the frame missed by the original 33 ms cadence. With a UI frame at every timestamp, all three old menus were clear at 149 ms, reappeared at 150 ms, and were clear again at 151 ms. At 150 ms the sum of absolute RGB differences from the final closed panel plus eight-pixel margin was 930261 for Account, 1211760 for the dashboard context menu and 3130446 for the docs dropdown. With the fix each sum was zero.

With the UI held after the initial close commit, the old menus returned to opacity 1 and scale 1 at the deadline and remained visible through 330 ms. With the fix they held opacity 0 and scale 0.95. For every menu the entire fixed canvas at 149, 165 and 330 ms was identical, and the settled panel interior already matched the pre-open image. This reproduces the reported menu ghost through the shared terminal exit sampler.

## A delayed exit with zero duration

A black scrim has a 25 ms delay and a zero-duration fade beside a sibling with a 200 ms exit. Before the round 2 fix, the pixel at (4, 4) stayed black at 0, 24, 25, 26 and 80 ms on both a compositor advancing from the close commit and a Scenario taking UI frames. The same assertion failed plain and cold. Presence had installed the exit with the correct deadline. `Playing::ended` discarded its curve immediately, and `progress` skipped its endpoint because the duration was zero.

Curve selection, stage reporting and both samplers now use `Animation::phase`. Playback waits through the delay and reaches the retained terminal keyframe at the deadline. The regression samples a nanosecond before and after 25 ms as well as exactly at 25 ms. The seeded presence test exercises both this step and a continuous fade, applying each UI commit to a separate compositor for future frame samples. The paint generator also varies opacity inside a 32 × 32 region on a 64 × 64 canvas and checks the damaged frame against a whole redraw.
