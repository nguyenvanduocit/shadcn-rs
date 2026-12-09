# Handoff: SCROLL-SPACE

This is an engine-lane task with a cap of 3 rounds. It covers issue 730. It starts after LIST-COORDS commits, and it
blocks RELEASE.

## Canonical design

- **ADR-0048** (`docs/adr/0048-boxes-under-a-scroller-stay-in-its-content-space.md`, D272).
  - Boxes under a scroller stay in its content space.
  - The offset lives only on the scroller's scroll entry and on its content transform's `scroll` field.
  - The render thread resolves the on-screen offsets on commit apply.
  - Pointer hits, AccessKit, anchors, the caret and sticky read through that transform.
  - `Frame::to_window` is the single UI-side conversion.
- **Earlier decisions:** D270 split this out of LIST-COORDS, and D271 moved D267(c) here.
- **D273** gives the performance-dx-lead's conditions, which are acceptance criteria. All gates are FRAME_EXACT, with
  accessibility on.

## D273 gates

1. `wheel_in_window_visible`, `wheel_plain` and `wheel_nested_outer` must give:
   - `placed` == 1, `offset_writes` == 1, `access_sent` == 1, `rebases` == 0;
   - `prop_writes` == 1 with the thumb hidden (a thumb-shown case gives 2);
   - `chunks_recorded` == 0, `table_walks` == 0, `interest_moves` == 0.
2. `scroll_through_plain`: `interest_moves` <= ceil(travel/4000) + 1, and `placed` == 1 per step.
3. `wheel_anchored_popover`: `anchored_placed` equals the layer subtree size when the anchor's scroller moved, and 0
   otherwise. The one-commit lag is ungated.
4. `resolve_visits` is EXACT. It equals the transform entries in the moved scroller's subtree, found through the
   children index. It matches at 1e3 and 1e6 rows. A `wheel_plain_10k` case stays at or below the entries inside the
   interest band. `totals()` (`compose.rs:296`) must not run on commit apply.
5. `resolve_us` is recorded with a target of 0.5 ms or less at 1e4 entries. A miss, or a rise above 20%, is filed.

## Process (engine lane)

1. Use the ADR's peer section, adding to it in `docs/research-2026-12-09-scroll-space.md` if needed.
2. Write red failure-class tests first, for the classes the ADR lists. Extend the layout and list-window generators
   with scroll steps, including nested scrollers, so that every step matches a cold rebuild through both referees.
3. Prefix cargo with `SHADCN_RS_AGENT=SCROLL-SPACE`. Run only filtered tests, plain and with `GUI_COLD_CHECK=1`. Then
   run `tools/check.sh <paths>`.
4. Append an "r1 engineering report" to this file. Do not commit.

## r1 engineering report

The first red run reproduced 53 placements for the 4 px in-window list wheel. The nested wheel changed the
leaf's laid y from 0 to −4 while its paint-space y stayed at 0. ADR-0048's Chromium, Flutter and Floem sections
cover the peer rules used here.

Placement keeps descendant boxes in layout space and stores the nearest scroller's generation-checked slot.
The compositor keeps the committed layout properties and resolves the moved content transform's descendants
through its index on apply. It sums snapped device pixels before converting the sum to a logical translation.
Property topology changes rebuild the children index. An independent cold parent-chain walk checks the
committed properties. Scroll-only publication keeps the hit
Arc and the focus order and nominates the edited scroll-table indices. AccessKit sends the scroller's transform
and compensates its own bounds. Anchors, diagnostic geometry and testing helpers map through the frame's scroll
chain. The existing IME path uses the presented geometry when available. Menu reveal now compares its measured
item box with the scrollport expressed in the same content space.

The nested generator compares every frame entry with its original entry after removing each node's own
`Scroll` payload. Wheels and seeded jumps exercise the three ancestor levels. A test-side parent chain predicts
the leaf's window position and the topmost hits under an overlay and nested clips. AccessKit rectangles come
from its consumer. The list generator adds small wheel deltas and pans an enclosing scroller while retaining
its existing fling, jump, resize, splice and aligned-opening operations. Dedicated cases exercise overflow
changes, replacement in a retired slot, RTL at 1.5×, reuse of glyph recordings and 10,000 resolved commits.

### D273 measurements

| Case | Placed | Offset writes | Access sent | Rebases | Property writes | Chunks recorded | Table walks | Interest moves | Resolve visits |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Visible in-window wheel, 1,000 rows | 1 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 1 |
| Visible in-window wheel, 1,000,000 rows | 1 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 1 |
| Plain wheel, 50 children | 1 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 1 |
| Plain wheel, thumb shown | 1 | 1 | 1 | 0 | 2 | 0 | 0 | 0 | 1 |
| Plain wheel, 10,000 children | 1 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 1 |
| Outer wheel, three nested scrollers | 1 | 1 | 1 | 0 | 1 | 0 | 0 | 0 | 3 |

The 16,000 px scroll-through placed one node per step and moved the interest band three times against a bound
of five. Each band move recorded 500 chunks. The anchored popover placed its two-node subtree plus the scroller
when the anchor moved 4 px. The settled sample placed zero nodes. The first list wheel originally read 54 frame
entries to initialize the input index. The final wheel fixtures read zero frame entries after switching that
index to the existing scroller projection. A tracked handle still collects its owner-facing layout snapshot
from the mounted children. The optimized commit-apply benchmark sampled
128 commits with 10,000 transform visits each. Median `resolve_us` was 67 µs against the 500 µs target. The
one-minute macOS loads before and after the run were 6.42 and 6.54 on 10 CPUs.

### Verification

The plain and cold runs covered FRAME-MEASURE, the list fling disposal and late-commit regressions,
item-aligned opening, the scaled-layer GPU hit test, caret reveal, text-range hits and menu highlight reveal.
The extended virtual-list generator passed both modes. A temporary fault that discarded the committed scroll
translation initially exposed a nested probe that could complete without moving. The probe now requires a
committed translation before comparing geometry. The fault failed both the exact transform assertion and
the independent cold parent-chain check. The restored code passed the targeted tests, including the final
zero-walk wheel assertions.

The release timing harness runs as a filtered integration test.
Issue 740 records the pre-existing debug-only calls that prevent the optimized GUI library-test target
from compiling. The deterministic measure commands ran directly and are registered with the scoreboard.
The final scoped `tools/check.sh` passed motion, API snapshots, doctests, workspace type-checking, formatting,
strict all-target Clippy and the scoreboard ratchets. The scoreboard printed its engine-debt warning.

Issue 743 asks the architect to settle the public `on_measured` coordinate contract. Placement supplies
layout-space boxes. The context-menu outside-click veto compares that cached box with a window-space pointer,
and the element API still documents window bounds. This is a code-path finding. The scoped menu test covers
highlight reveal.

Additional claims were `gui/src/{app,devtools,effects,focus,inspect,overlay,scene,testing}.rs`,
`gui/src/layout/{changes,mod,tests}.rs`, `gui/src/interact/shown.rs`, `gui/src/gpu/clips.rs`,
`gui/tests/scroll_space_resolve.rs` and `primitives/src/menu.rs`, all under `crates/`.

## r1 continuation

D275 changes `on_measured` to receive a copyable `Placed` with layout-space bounds.
Scroll-only placement emits no measurement. `Placed::to_window()` reads the current
committed scroll chain through `Frame::to_window` without tracking a signal. The mapping
checks the measured node and its scroller by generation. The engine's fresh-frame
registry scopes a handle to the published frame around measurement, input and
post-layout callbacks. The layout tree keeps one frame allocation and writes its
entries in place.

The context-menu and navigation-menu vetoes, tooltip trigger lookup and Select drag
release map their cached measurements when input arrives. Pointer and drag events
expose the sampled window point alongside the existing layout-space coordinates.
The Select test helpers now map the measured row and viewport before comparing their
on-screen positions. Size consumers read `Placed::bounds`. GUI and shadcn API snapshots
include the new signature and the window-point fields.

The scrolled context-menu regression failed before the fix in both modes. The second
right-click reopened the menu instead of receiving the outside-dismiss veto. The test
asserts the veto outcome and checks that the open menu moves to the new pointer position.
The frame regression covers a scroll without measurement callbacks on either node, a
lazy read of the updated window box, and expiration through removal and slot reuse.

Issue 743 is fixed. The plain and cold runs passed the scrolled veto regression, the
measurement lifetime scenario, the seeded nested-scroller fixture, the D273 exact
counters and the focused menu, Select and tooltip tests. The separate process-state
audit found 20 declarations already present at `d6fff50c`. Issue 745 records the
audit failure.

The cold list generator reduced a coverage failure to starting with eight rows,
setting prefetch to zero, scrolling to row two and inserting before the anchor.
The painted first row started at 0.59375 px because the committed scroll offset
floors to a device pixel. The fixed-input regression failed plain and cold. The
generator now checks viewport coverage in logical space, as it already did for
alignment, and asserts that the paint correction is below one device pixel at 1×.
The minimized case and all 150 cases from seed `10656579052911650083` passed
plain and with `GUI_COLD_CHECK=1` after this change.

The scoped `tools/check.sh` passed the motion tests, API snapshot checks,
doctests and scoreboard ratchets. Workspace type-checking reported 20 errors
from stale `on_measured` callers in uncommitted Chatcn batch files.
Issue 744 records the owning batches and a reproduction. Strict Clippy
reported 26 missing documentation diagnostics in the concurrent
`GUI-MONO-ROWS` edit of `gui/src/component/control.rs`, recorded in issue 746.
The same check found a redundant binding in `LayoutTree::take_frame`, which
was removed. The follow-up all-target Clippy run reported a redundant clone in
the concurrent `mono_erasure.rs` edit, recorded in issue 747. The all-target
diagnostic for gui-pbt, primitives and shadcn passed with default warning
levels. Formatting and whitespace checks on the claimed files passed.

### Additional claims for D275

- `Cargo.lock`, `crates/gui/Cargo.toml`, and `docs/api/{gui,shadcn}.txt`.
- `crates/gui/src/{element,events,lib}.rs`, `crates/gui/src/component/control/tests.rs`,
  `crates/gui/src/list/columns.rs`, `crates/gui/src/text/tests.rs`, and
  `crates/gui/tests/{dispatch_kinds,dispatch_turn,k4d_gate}.rs`.
- `crates/primitives/src/{carousel,context_menu,drawer,navigation_menu,scroll_area,select,splitter,tabs,tooltip}.rs`
  and `crates/primitives/tests/{menus,select_lists}.rs`.
- `crates/shadcn/src/{button,chart,select,sonner}.rs`.

Tracked downstream claims under `crates/chatcn/src/` were

- `agents/{agent_fleet,agent_heartbeat,agent_kanban}.rs`
- `app_builder/{annotation_pins,db_schema_diagram,device_switcher,layers_panel,version_timeline}.rs`
- `apps_sdk/{chess_board,fullscreen_widget,kanban_widget,list_map_widget,pip_widget,simulation_widget,stock_quote,widget_display_modes}.rs`
- `billing/{first_run_tour,limit_paywall}.rs`
- `chat_layouts/{canvas_chat,copilot_drawer,launcher_widget,mini_chat,split_threads,threaded_chat,tree_chat}.rs`
- `composer/region_capture.rs`
- `conversation/{answer_tabs,artifact_card_inline,compare_responses,long_message_collapse,quote_reply,sources_first_answer,structured_answer}.rs`
- `data/{cohort_table,parts,pivot_table}.rs`
- `evals/{calibration_chart,eval_run_progress,score_delta}.rs`
- `knowledge/{embedding_map,entity_card,knowledge_graph,pdf_viewer,retrieval_debugger}.rs`
- `marketing/{api_snippet,hero_ascii,hero_composer,hero_live_chat,hero_prompt_to_image,hero_terminal_agent,hero_voice,pipeline_diagram,section,sticky_device_story,use_case_switcher}.rs`
- `planning/{plan,queued_messages,workflow}.rs`
- `playground/{eval_results,prompt_template,response_compare,retrieved_chunks}.rs`
- `research/{canvas,document_viewer,research_report,selection_toolbar}.rs`
- `voice/{camera_voice_view,stipple_orb}.rs`
- `workspace/{artifact_panel,resizable,web_preview}.rs`
- `writing/{deck_generator,tone_controls}.rs`

### Chatcn caller migration for issue 744

Each changed line destructures the measurement argument as `gui::Placed`
and binds its `bounds` field to the name already used by the callback body.
The authorized edits below were made without claiming the batch files.

- `crates/chatcn/src/blocks/agent_ops.rs:538`
- `crates/chatcn/src/blocks/ai_pricing.rs:278`
- `crates/chatcn/src/blocks/app_builder.rs:939`
- `crates/chatcn/src/blocks/coding_agent.rs:614`
- `crates/chatcn/src/blocks/faq.rs:861`
- `crates/chatcn/src/blocks/research_agent.rs:895`
- `crates/chatcn/src/effects/ascii_heading.rs:183`
- `crates/chatcn/src/effects/batch_progress_grid.rs:340`
- `crates/chatcn/src/effects/gallery_view_transition.rs:350`
- `crates/chatcn/src/effects/highlight_sweep.rs:282`
- `crates/chatcn/src/effects/iris_reveal.rs:152`
- `crates/chatcn/src/frames/annotated_screenshot.rs:338`
- `crates/chatcn/src/frames/device_tilt.rs:122`
- `crates/chatcn/src/frames/editor_window.rs:603`
- `crates/chatcn/src/frames/paper_frame.rs:196`
- `crates/chatcn/src/frames/plain_screen.rs:419`
- `crates/chatcn/src/frames/spatial_window.rs:114`
- `crates/chatcn/src/frames/touch_playback.rs:178`
- `crates/chatcn/src/frames/zoom_inset.rs:233`
- `crates/chatcn/src/gallery/adapters/adapters.rs:100`
- `crates/chatcn/src/gallery/microinteractions/cart_fly.rs:50`
- `crates/chatcn/src/image_studio/upscale_compare.rs:203`
- `crates/chatcn/src/media/image_compare.rs:217`
- `crates/chatcn/src/media/image_loader.rs:421`
- `crates/chatcn/src/media/media_gallery.rs:431`
- `crates/chatcn/src/media/style_picker.rs:357`
- `crates/chatcn/src/microinteractions/artifact_expand.rs:113`
- `crates/chatcn/src/microinteractions/artifact_expand.rs:156`
- `crates/chatcn/src/microinteractions/cart_fly.rs:190`
- `crates/chatcn/src/microinteractions/cart_fly.rs:210`
- `crates/chatcn/src/microinteractions/fan_out_merge.rs:106`
- `crates/chatcn/src/microinteractions/fan_out_merge.rs:171`
- `crates/chatcn/src/microinteractions/file_to_context.rs:165`
- `crates/chatcn/src/microinteractions/file_to_context.rs:197`
- `crates/chatcn/src/microinteractions/file_to_context.rs:259`
- `crates/chatcn/src/microinteractions/gen_cancel.rs:248`
- `crates/chatcn/src/microinteractions/route_draw.rs:173`
- `crates/chatcn/src/microinteractions/wave_volume.rs:121`

The workspace check passed without diagnostics using
`SHADCN_RS_AGENT=SCROLL-SPACE cargo check -q --workspace --locked`.
Issue 744 is fixed.

## r2 engineering report

Three focused cases failed before the fixes, plain and with
`GUI_COLD_CHECK=1`. The live scroll table kept the hidden thumb after it was
enabled, and the cold paint comparison counted one chunk against two. A
6,000 px wheel exposed the black background in the compositor-only frame.
When an older presentation had no hit box for the node, the event point
was 24 px above its expected location in layout space.

Placement and paint now share the scroll configuration comparison. Only
offset, applied translation, exact position and interest may differ on the
scroll fast path. The seeded nested fixture toggles the inner thumb and
resizes the overflowing content during scroll. It compares the committed
thumb, range and generation with layout and checks each step cold. The
measurement callback still skips changes confined to the scroll entry,
including a program jump that increments its generation.

Paint publishes the offset range for which the recorded band covers the
scrollport, rounded inward to the device grid. The compositor clamps the
drawn position to that range and any built-row limits. The UI still takes
the full target. A list's recording covers its built window so the band
does not hold motion that the list already has rows for. Nested recording
reserves the full travel between both edges of each inner band. Wheels
and flings already request a commit for motion.
A glide requests one when a presented sample hits the recording limit,
even before its endpoint. The large-impulse test checks the pixels before
the wheel, on the compositor-only frame, after the first commit and after
settling without more input.

The unshown-node fallback uses the laid scroll translation in both
directions. Click and pointer event documentation describes layout-space
coordinates.

The 19 filtered GUI tests passed plain and cold, including the D273 exact
gates, the delayed-UI list test and the built-edge press and fling tests.
The two filtered gui-pbt list tests passed in both modes with seed
`10656579052911650083`, covering the 150 mixed-height cases and million-row
rebases.

The strengthened impulse test passed in both modes. It observed 4,000 px
on the compositor-only frame and 6,000 px on the next commit, with every
viewport row covered throughout. `cargo check -q --workspace --locked`
passed with missing documentation warnings in the concurrent
`GUI-MONO-ROWS` edit.

The scoped `tools/check.sh` passed the motion referee, API snapshots,
doctests, workspace type-checking, formatting, the scoreboard ratchets
and strict Clippy for gui, gui-pbt, primitives and shadcn. Its exit status
was 1 because Chatcn strict Clippy reported the 184 batch diagnostics
already tracked in issue 729.
