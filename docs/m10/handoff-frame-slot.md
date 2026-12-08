# Handoff: FRAME-SLOT

This is an engine-lane task with a cap of 3 rounds. It covers issue 176. Read the full text with
`python3 .claude/guard/guard.py issues FRAME-SLOT`.

## Canonical design

The canonical design is **ADR-0046**
(docs/adr/0046-frame-entries-are-addressed-by-stable-slot.md, D247). It is approved by the
performance-dx-lead with conditions in **D260**. Those conditions are acceptance criteria. GUI-STICKY (ADR-0045,
D259) is built after this task, because it names the scroll container by frame slot.

## D260 acceptance criteria

1. **Before you write code**, record the ADR's first-step numbers in this file as the "before" row:
   - the one-row window shift;
   - the issue 176 and issue 249 repros at N = 4, 64, 1024 and 4096.
2. **Add a `FRAME-MEASURE` harness** to tools/measures.txt once its test passes.
   - It prints placements, hit-query visits and walk visits, and a rise in any of them blocks.
   - It checks within itself that a k-node insert costs k plus the same constant, with the same allocations, at
     N = 64, 1024 and 4096.
3. **Hot readers do no worse than today.**
   - Hit-query visits stay at or below today's count.
   - A steady frame does 0 walks and 0 allocations.
   - All 85 docs bench pages stay at 0 steady allocations.
4. **Slot types.**
   - `Option<Slot>` is 8 bytes, checked at compile time.
   - A slot whose generation would wrap is retired, not reused.
5. **Visibility.**
   - `Slot`, the links and the change log stay crate-private. `NodeRef` stays the only public handle.
   - Tests use `Frame::walk()`.
   - A Tab press does at most one walk.

## Process (engine lane)

1. Write `docs/research-2026-12-08-frame-slot.md` with peer citations. The ADR's peer section can be reused.
2. Write red failure-class tests first.
3. Extend the seeded structure and identity generator so every step matches a cold rebuild.
4. Prefix cargo with `SHADCN_RS_AGENT=FRAME-SLOT`. Run only filtered tests, plain and with `GUI_COLD_CHECK=1`. Then
   run `tools/check.sh <paths>`.
5. Append an "r1 engineering report" to this file. Do not commit.

## Before

Measured on the original dense frame with
`SHADCN_RS_AGENT=FRAME-SLOT cargo test --locked -p gui --lib frame_slot_before -- --nocapture`
and again with `GUI_COLD_CHECK=1`. The 176 fixtures insert or lift at the start
of a typed stack. The 249 fixture appends to an unstyled eager `each`. The
million-row fixture shifts down one row with a page and a layer after the list.
The exact interior shift warms row 512 and sets prefetch to zero so the
default prefetch hysteresis cannot hold the previous window. It asserts that
both window boundaries advance by one.
Each sample settles the scenario before making the edit. Frame allocations count
the scenario's frame call on the current thread, including reports and, for
the cold run, the referee. Record allocations count a separately warmed
`Painter::record` on the live frame, including its tables and commit preparation.
Hit visits count candidates weighed by one hover at (8, 8) after the edit.

The owner confirmed that D260's exact across-N allocation assertion covers
frame publication, including layout write, paint record, and table and index
updates. `FRAME-MEASURE` also reports whole-scenario frame allocations as an
ungated number. Compare it with the before observation at each N. Issue 643
tracks the N-dependent allocations in component build.

| Case | N | Placed (plain and cold) | Frame alloc (plain) | Frame alloc (cold) | Record alloc (plain and cold) | Hit visits (plain and cold) |
|---|---:|---:|---:|---:|---:|---:|
| 176 insert | 4 | 6 | 90 | 441 | 14 | 9 |
| 176 insert | 64 | 66 | 97 | 1060 | 17 | 74 |
| 176 insert | 1024 | 1026 | 102 | 9918 | 17 | 1099 |
| 176 insert | 4096 | 4098 | 104 | 37653 | 17 | 4377 |
| 176 lift | 4 | 6 | 55 | 382 | 5 | 9 |
| 176 lift | 64 | 66 | 71 | 994 | 5 | 74 |
| 176 lift | 1024 | 1026 | 87 | 9862 | 5 | 1099 |
| 176 lift | 4096 | 4098 | 95 | 37603 | 5 | 4377 |
| 249 append | 4 | 6 | 91 | 477 | 14 | 9 |
| 249 append | 64 | 66 | 96 | 1230 | 17 | 40 |
| 249 append | 1024 | 1026 | 100 | 11883 | 17 | 56 |
| 249 append | 4096 | 4098 | 102 | 45721 | 17 | 69 |
| Leading-edge window trial with default prefetch | 1000000 | 106 | 132 | 3087 | 21 | 34 |
| Interior window shift, 512..517 to 513..518 | 1000000 | 17 | 191 | 1012 | 34 | 21 |

## ADR-0046 amendment: before() cost

The owner approved a linked comparison in r1. `Frame::before(a, b)` costs
O(depth + sibling distance) and is reserved for rare diagnostics, including
duplicate-NodeRef reports. Tab ordering uses at most one ordered walk per
press. Hot readers do not call `before()`; the frame has no order labels.

## ADR-0046 amendment (D268)

The compositor hit table is slot-identified and rebuilt in walk order at
publication. `Painter::tables` fills reused buffers with one counted walk
through the frame's links. The published `Arc<[Hit]>` retains its paint
sequence, so the spatial index still prunes and selects by the hit's `u32`
table position. A hit names a `NodeKey` and a generation-checked slot. A hit
from a retired slot resolves to no target, including when the same layout
node is shown again. A steady frame skips the tables walk.
[D268](../decisions.tsv#L269).

## D260 amendment: window-shift gate moved to LIST-COORDS (721)

D263 moves the stable list paint-coordinate contract and its O(row size)
window-shift budget to LIST-COORDS. FRAME-SLOT still records the interior
window shift in `FRAME-MEASURE`. Its placement count is an EXACT key and
must stay at or below 17. The harness asserts zero placements for the page
and layer after the list. It records whole-frame allocations per N, which
must stay at or below the before row. The rest of D260 applies to FRAME-SLOT,
including at most one walk per Tab press.
[D263](../decisions.tsv#L264).

## Additional claim request

The ADR lists one external frame reader. The current tree also reads the dense
frame through `Scenario::last()` in components, demos and tests. The paths below
are the additional claim requested for direct dense readers found in the tree.
GUI-INTRINSIC's held paths are excluded from this request.

### crates/chatcn

- `crates/chatcn/examples/gallery/main.rs`
- `crates/chatcn/src/gallery/agents/trace_group.rs`
- `crates/chatcn/src/gallery/code/agent_commits.rs`
- `crates/chatcn/src/gallery/composer/multimodal_tray.rs`
- `crates/chatcn/src/gallery/mod.rs`
- `crates/chatcn/src/gallery/research/research_report.rs`
- `crates/chatcn/tests/it/agents.rs`
- `crates/chatcn/tests/it/app_builder.rs`
- `crates/chatcn/tests/it/blocks.rs`
- `crates/chatcn/tests/it/chat_layouts.rs`
- `crates/chatcn/tests/it/code.rs`
- `crates/chatcn/tests/it/commerce.rs`
- `crates/chatcn/tests/it/composer.rs`
- `crates/chatcn/tests/it/composer/composites.rs`
- `crates/chatcn/tests/it/composer/pickers.rs`
- `crates/chatcn/tests/it/computer_use.rs`
- `crates/chatcn/tests/it/content.rs`
- `crates/chatcn/tests/it/conversation.rs`
- `crates/chatcn/tests/it/data.rs`
- `crates/chatcn/tests/it/evals/review.rs`
- `crates/chatcn/tests/it/evals/scores.rs`
- `crates/chatcn/tests/it/generative_ui.rs`
- `crates/chatcn/tests/it/knowledge/notebook.rs`
- `crates/chatcn/tests/it/knowledge/search.rs`
- `crates/chatcn/tests/it/marketing.rs`
- `crates/chatcn/tests/it/microinteractions_b50.rs`
- `crates/chatcn/tests/it/observability.rs`
- `crates/chatcn/tests/it/planning.rs`
- `crates/chatcn/tests/it/playground.rs`
- `crates/chatcn/tests/it/research.rs`
- `crates/chatcn/tests/it/runs.rs`
- `crates/chatcn/tests/it/support/mod.rs`
- `crates/chatcn/tests/it/workspace.rs`

### crates/gui-pbt

- `crates/gui-pbt/tests/keyed_each.rs`
- `crates/gui-pbt/tests/virtual_list.rs`

### crates/gui

- `crates/gui/src/access/bound.rs`
- `crates/gui/src/access/tests.rs`
- `crates/gui/src/chunk/tests.rs`
- `crates/gui/src/component/control/tests.rs`
- `crates/gui/src/component/once.rs`
- `crates/gui/src/component/presence/k4d.rs`
- `crates/gui/src/component/slice_tests.rs`
- `crates/gui/src/component/tests.rs`
- `crates/gui/src/engine/verify.rs`
- `crates/gui/src/focus_selector_tests.rs`
- `crates/gui/src/gpu/tests.rs`
- `crates/gui/src/layout/phases.rs`
- `crates/gui/src/list/view.rs`
- `crates/gui/src/list/virtual_list.rs`
- `crates/gui/src/text/tests.rs`
- `crates/gui/src/value/rebind_panic_tests.rs`
- `crates/gui/src/window/decoration.rs`
- `crates/gui/tests/cold_focus_within.rs`
- `crates/gui/tests/components.rs`
- `crates/gui/tests/compose_alloc.rs`
- `crates/gui/tests/content.rs`
- `crates/gui/tests/dispatch_turn.rs`
- `crates/gui/tests/dumps.rs`
- `crates/gui/tests/interaction.rs`
- `crates/gui/tests/k4d_presence.rs`
- `crates/gui/tests/k4d_r1.rs`
- `crates/gui/tests/k4d_r2.rs`
- `crates/gui/tests/k4green_identity.rs`
- `crates/gui/tests/lay_dirty.rs`
- `crates/gui/tests/layer_policy.rs`
- `crates/gui/tests/plot_marks.rs`
- `crates/gui/tests/preset.rs`
- `crates/gui/tests/relocate.rs`
- `crates/gui/tests/restyle.rs`
- `crates/gui/tests/seeded.rs`
- `crates/gui/tests/shown_frames.rs`
- `crates/gui/tests/sources.rs`
- `crates/gui/tests/span_measure.rs`
- `crates/gui/tests/text_input_mode.rs`
- `crates/gui/tests/typed_elements.rs`
- `crates/gui/tests/window_owns_work.rs`

### crates/primitives

- `crates/primitives/tests/blocks.rs`
- `crates/primitives/tests/form_controls.rs`
- `crates/primitives/tests/menus.rs`
- `crates/primitives/tests/overlays.rs`
- `crates/primitives/tests/select_lists.rs`
- `crates/primitives/tests/slice.rs`
- `crates/primitives/tests/structure.rs`

### crates/shadcn-blocks

- `crates/shadcn-blocks/tests/blocks.rs`

### crates/shadcn

- `crates/shadcn/examples/docs/docs/mod.rs`
- `crates/shadcn/examples/docs/motion_check.rs`
- `crates/shadcn/examples/docs/pages/breadcrumb.rs`
- `crates/shadcn/examples/docs/pages/calendar.rs`
- `crates/shadcn/examples/docs/pages/carousel.rs`
- `crates/shadcn/examples/docs/pages/chart.rs`
- `crates/shadcn/examples/docs/pages/checkbox.rs`
- `crates/shadcn/examples/docs/pages/code_block.rs`
- `crates/shadcn/examples/docs/pages/code_block/stream.rs`
- `crates/shadcn/examples/docs/pages/combobox.rs`
- `crates/shadcn/examples/docs/pages/demo_chat.rs`
- `crates/shadcn/examples/docs/pages/dialog.rs`
- `crates/shadcn/examples/docs/pages/form.rs`
- `crates/shadcn/examples/docs/pages/form_stepper.rs`
- `crates/shadcn/examples/docs/pages/input_otp.rs`
- `crates/shadcn/examples/docs/pages/item.rs`
- `crates/shadcn/examples/docs/pages/message.rs`
- `crates/shadcn/examples/docs/pages/number_field.rs`
- `crates/shadcn/examples/docs/pages/pin_input.rs`
- `crates/shadcn/examples/docs/pages/prompt_input.rs`
- `crates/shadcn/examples/docs/pages/questionnaire.rs`
- `crates/shadcn/examples/docs/pages/radio_group.rs`
- `crates/shadcn/examples/docs/pages/range_calendar.rs`
- `crates/shadcn/examples/docs/pages/reasoning.rs`
- `crates/shadcn/examples/docs/pages/resizable.rs`
- `crates/shadcn/examples/docs/pages/sidebar.rs`
- `crates/shadcn/examples/docs/pages/slider.rs`
- `crates/shadcn/examples/docs/pages/switch.rs`
- `crates/shadcn/examples/docs/pages/table.rs`
- `crates/shadcn/examples/docs/pages/tags_input.rs`
- `crates/shadcn/examples/docs/pages/thread.rs`
- `crates/shadcn/examples/docs/pages/toggle.rs`
- `crates/shadcn/examples/docs/pages/toggle_group.rs`
- `crates/shadcn/examples/docs/record.rs`
- `crates/shadcn/examples/docs/showcase_tests.rs`
- `crates/shadcn/examples/docs/verdict.rs`
- `crates/shadcn/src/accordion.rs`
- `crates/shadcn/src/alert_dialog.rs`
- `crates/shadcn/src/attachment.rs`
- `crates/shadcn/src/avatar.rs`
- `crates/shadcn/src/badge.rs`
- `crates/shadcn/src/button.rs`
- `crates/shadcn/src/calendar.rs`
- `crates/shadcn/src/card.rs`
- `crates/shadcn/src/chart.rs`
- `crates/shadcn/src/code_block.rs`
- `crates/shadcn/src/command.rs`
- `crates/shadcn/src/design.rs`
- `crates/shadcn/src/design/lyra.rs`
- `crates/shadcn/src/design/maia.rs`
- `crates/shadcn/src/design/mira.rs`
- `crates/shadcn/src/design/nova.rs`
- `crates/shadcn/src/dialog.rs`
- `crates/shadcn/src/drawer.rs`
- `crates/shadcn/src/field.rs`
- `crates/shadcn/src/input.rs`
- `crates/shadcn/src/input_group.rs`
- `crates/shadcn/src/label.rs`
- `crates/shadcn/src/message_scroller.rs`
- `crates/shadcn/src/native_select.rs`
- `crates/shadcn/src/navigation_menu.rs`
- `crates/shadcn/src/popover.rs`
- `crates/shadcn/src/radio_group.rs`
- `crates/shadcn/src/select.rs`
- `crates/shadcn/src/slider.rs`
- `crates/shadcn/src/sonner.rs`
- `crates/shadcn/src/spinner.rs`
- `crates/shadcn/src/toggle.rs`
- `crates/shadcn/src/trace.rs`
- `crates/shadcn/tests/base_measure.rs`
- `crates/shadcn/tests/calendar_heading.rs`
- `crates/shadcn/tests/content_measure.rs`
- `crates/shadcn/tests/data_measure.rs`
- `crates/shadcn/tests/flow_content.rs`
- `crates/shadcn/tests/flow_data.rs`
- `crates/shadcn/tests/flow_form.rs`
- `crates/shadcn/tests/flow_overlay.rs`
- `crates/shadcn/tests/maia_item.rs`
- `crates/shadcn/tests/menu_measure.rs`
- `crates/shadcn/tests/slice.rs`
- `crates/shadcn/tests/slice_measure.rs`
- `crates/shadcn/tests/small_switch.rs`
- `crates/shadcn/tests/style_residuals.rs`
- `crates/shadcn/tests/support/field_submission.rs`
- `crates/shadcn/tests/support/scheme.rs`
- `crates/shadcn/tests/theme_groups.rs`
- `crates/shadcn/tests/theme_reactive.rs`

## r1 engineering report

The research note compares Chromium's retained paint clients and Flutter's
linked children. The before table above records the original dense frame.
The red tests reproduced the suffix placement cost, addresses aliasing
replacements, a rebuild across a post-layout hook, and one unnecessary
placement each in the page and layer after the list.

The layout node now owns a generation-checked frame slot. The frame
stores nodes in a slab with parallel behaviour and separate parent,
child and sibling links. Compile-time assertions pin `Option<Slot>` to
8 bytes and the five links to 40 bytes. Reconciliation retires removed
and offstage addresses and links the affected entries. Retained nodes
keep their slot through moves. The frame log carries inserts, removals, moves
and writes to individually paced readers. The frame report keeps its
first old box and repaint information through a trim and through
multiple passes in the same frame.

The painter records changed slots and affected property subtrees. It
reuses unaffected chunks and publishes their order by stable chunk ID.
The compositor materializes the renderer's ordered chunk vector from
those IDs. D268 keeps the hit sequence in the published array. Frame
slots travel with hit and wheel targets, and disposal or hiding
invalidates the old generation. The hit-index pruning rule is the
existing array-order rule.

Accessibility updates the children of the parents named by structural
edits. The caller sweep uses Frame::walk() and the existing ancestry
readers. The public snapshot gains Frame::walk() and loses Frame.nodes.
Tab verifies at most one ordered walk, and the steady measurement
reports zero engine walk visits and zero publication allocations.

The typed layout setter still writes Taffy's Layout.order. The engine
uses the moved flag to place geometry, and the layout-to-paint path
takes order from the frame's links. A source audit found no reader
that derives painting or geometry from Layout.order. The order-only
repro first placed three overlapping siblings. It now changes their
paint order and selects the topmost hit without placing their boxes.
Its cold-scene check runs with and without GUI_COLD_CHECK.

The seeded structure generator changes keyed children across nested
page and layer branches. Its declared-order model and cold scene run
after each edit. The identity referee sizes address-indexed scratch
by slot capacity and visits the live entries. The broken generation
and backward-link variants are still detected.

### FRAME-MEASURE

The exact insertion gates measure the Scenario's own layout write,
paint record and table and index updates on its live publication path.
The whole Scenario frame is reported separately and compared with the
matching before row, per D263. It includes the Scenario's reports and, when enabled, the cold
referee. The steady gate measures publication. LIST-COORDS owns the
four retained rows whose paint-space boxes change during the shift.

| Case | Placements | Hit visits | Walk visits | Publication allocations | Whole frame alloc, plain | Whole frame alloc, cold |
|---|---:|---:|---:|---:|---:|---:|
| Insert before 64 | 2 | 74 | 330 | 19 | 95 | 1,027 |
| Insert before 1,024 | 2 | 1,099 | 5,130 | 19 | 100 | 9,889 |
| Insert before 4,096 | 2 | 4,377 | 20,490 | 19 | 102 | 37,618 |
| Interior window shift | 14 | 21 | 113 | 14 | 154 | 970 |
| Steady | 0 | 4 | 0 | 0 | 19 | 278 |

The page and layer after the window were each placed zero times. The
published hit visits match the corresponding before rows.

The 14 filtered FRAME-SLOT tests, the seeded structure generator, the
frame report diff tests, the accessibility child-list delta, the span
hit and anchor repro, and the external Tab target repro passed plain
and with `GUI_COLD_CHECK=1`.

### D260 condition 3: 85-page B0 deferred to RELEASE per D238; 4-page substitute results

The release docs example ran the four named pages twice on macOS under
the quiet-machine limit (1-minute loads 4.53 and 6.92 on 10 CPUs). Both
runs reported the same allocation counts. The bench reports
the median process allocations per sampled frame and a separate maximum
for the compositor commit, which includes drawing.

| Page | Median allocations | Peak commit allocations | Bench cap | Bench grade |
|---|---:|---:|---:|---|
| select | 13 | 10 | 10 | Pass |
| message-scroller | 25 | 657 | 24 | Fail |
| popover | 1 | 2 | 2 | Pass |
| card | 1 | 0 | 0 | Pass |

The four-page zero-allocation condition remains open. The already-built
SELECT-ALIGN and GUI-INTRINSIC release binaries reproduced the same
medians and peak commits of 10, 653, 2 and 0 on the same four pages.
Message-scroller exceeds its cap in both earlier binaries and its
current peak is four allocations higher. The baseline comparison found
zero pages slower by the bench's comparison rule. The allocation finding
is recorded in issue 723 for RELEASE, alongside the moving-frame and
wgpu attribution work in issue 645.

### Scoped repository check

`SHADCN_RS_AGENT=FRAME-SLOT tools/check.sh` passed workspace library
and binary compilation, the eight overlay motion referee tests, the
public API snapshots and fixtures, and the scoped doctests. The scoreboard
reported no ratchet failure and printed the existing engine-debt warning.
The shared tree check exited with formatting failures in Chatcn batch work and
a strict Clippy failure in GUI-MONO-1B's `value.rs`. A diagnostic Clippy
run also reached a GUI-MONO-1B test that uses a denied `expect`. Issues
724–728 record the paths and owners. Rustfmt passed for the FRAME-SLOT files
checked individually, excluding the shared reader-only and
constructor-only hunks.

### Shared Chatcn hunks

- `crates/chatcn/src/gallery/mod.rs`, old lines 333–334, new line 333.
- `crates/chatcn/tests/it/blocks.rs`, line 114.
- `crates/chatcn/tests/it/microinteractions_b50.rs`, line 401.

Each of these hunks changes only the Frame.nodes read to Frame::walk().
The former SELECT-INSET and GUI-INTRINSIC readers released to this task
are migrated.

### Additional reader claims

- `crates/gui/tests/sources.rs` uses Frame::walk() in its named lookup.
- `crates/gui/tests/chrome_layout.rs` projects Frame::walk() into the
  fixture's diagnostic slice, remapping parent and clipper positions.
- `crates/gui/src/value/rebind_panic_tests.rs` walks the frame and resolves
  behaviour by the live entry's address.
- `crates/gui/src/overlay.rs` takes a Frame and walks it when emitting
  debug outlines.
- `crates/gui/src/effects.rs` takes an iterator for subtree_region. The
  iterator preserves the existing union and clip calculations without
  allocating a copy.
- The HitTarget constructor edits in `crates/gui/src/compositor/thread.rs`
  and `crates/gui/src/compositor/scroll.rs` supply the D268 address.
- `crates/gui/src/layout/engine/typed.rs` updates the geometry-moved flag
  independently of the solver's Layout.order field.

## r2 engineering report

The modal regression reproduced with both top modals at ordinal 3. After
two lower layers closed, the warm accessibility delta omitted the retained
layer entirely. A fresh tree included the retained layer with its hidden
bit set. Accessibility now compares each surviving root's last published
hidden bit with its new modal membership. A removal record whose parent
has retired no longer counts as a root edit. Paragraph work on a delta is
nominated by the log and emitted nodes, including when the roots change.
The seeded edits cover this modal transition, retained subtree reorders,
and hiding and reshowing a retained subtree with a new slot generation.

The red `relocate` compilation reported its removed `FrameNode.layer`
field. The hand-edited API snapshot records `Frame::layer_of` and the
publication cache's `!Freeze` marker. The all-target compile also found dense readers in the
navigation menu and content tests. Those readers and the layout-dirty
fixture now use the walk. The relocated panel, menu and component test
helpers resolve actual frame addresses.

The red insert fixture visited 330 entries for 64 siblings. The slot links
now produce one ordered address projection, normally while focus publishes
before post-layout hooks. That same pass collects the sparse layer-policy,
scroller and caret entries. Stack refresh, scroll mounts and caret setup
consume those lists. Paint records chunks and hit entries together from
the saved order after layout hooks settle, when the property state for
each node is available. This phase still reads the ordered addresses once
to emit both tables. It does not traverse the links again. Accessibility
uses the local change log for regular updates. Initial and lagged access
readers still rebuild their own tree. Cold checks and explicit diagnostic
walks retain independent iteration.

`FRAME-MEASURE` now asserts `N + 2` visits for an eager insert and publishes
the count as the EXACT key `insert_walk_visits`. The two extra entries are
the parent and the inserted node. The harness inherits the caller's agent
environment. Exhausting the slot index returns `SlotExhausted`, and layout
reports a named `frame-slot-exhausted` incident.

| Eager siblings | r1 walk visits | r2 walk visits | Placements | Publication allocations |
|---:|---:|---:|---:|---:|
| 64 | 330 | 66 | 2 | 19 |
| 1,024 | 5,130 | 1,026 | 2 | 19 |
| 4,096 | 20,490 | 4,098 | 2 | 19 |

Plain and cold counts match for walk visits, placements and publication
allocations. Hit visits remained 74, 1,099 and 4,377. The interior shift
recorded 14 placements and 33 walk visits, with zero placements in the
following page and layer. A steady frame still recorded zero placements,
walk visits and publication allocations. Whole-frame allocation counts
remain below the corresponding dense-frame baselines.

The one-page message-scroller run reproduced a commit peak of 653 in
the existing GUI-INTRINSIC release binary. The instrumented r2 release
reproduced 657, split into 10 allocations applying the commit, 50 ticking
and composing, and 597 drawing and presenting. The process median was
25 allocations in both runs. The 1-minute loads were 5.75 and 6.75 on
10 CPUs. The baseline binary exposes only the total, so this split
locates costs in r2 without attributing the four-allocation difference to
FRAME-SLOT. Issue 723 retains that difference. The diagnostic counters
were removed after measurement.

The 16 FRAME-SLOT tests, the extended seeded generator, the relocated
panel and navigation viewport regressions, and the focused content
and layout-dirty tests passed plain and with `GUI_COLD_CHECK=1`. The
all-target type check passed for `gui`, `shadcn` and `primitives` after
the build volume gained free space.

The final `tools/check.sh` run over the r2 paths passed, including the
API snapshot and strict all-target Clippy for its touched crates. The
broader r1-plus-r2 path run reached formatting and Clippy failures in
concurrent Chatcn batches, recorded in issues 724–726 and 729.
