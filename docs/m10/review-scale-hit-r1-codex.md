# SCALE-HIT round 1 Codex review

**Verdict FIX**

## IMPORTANT

**A secondary click opens a context menu away from the pointer on a scaled trigger.** Dispatch maps the event into the trigger's layout space. The context-menu primitive then adds the measured rectangle's scroll displacement, which cannot convert a scaled or rotated point to the window. The menu needs the original window-space point from the event. See [interact.rs:2757](../../crates/gui/src/interact.rs#L2757), [context_menu.rs:128](../../crates/primitives/src/context_menu.rs#L128), [context_menu.rs:184](../../crates/primitives/src/context_menu.rs#L184), and [frame.rs:44](../../crates/gui/src/layout/frame.rs#L44).

Repro `scale_hit_review_context_menu_anchors_at_the_window_pointer` mounts a 100 × 100 px context-menu area under a half-scale parent at (40, 30), with a top-left transform origin. It secondary-clicks at window point (70, 50) and observes `ContextMenu::positioning()`. The menu's documented 2 px side offset gives expected placement (72, 50).

**An anchored layer can open against the trigger's unscaled edge.** Layer layout resolves the anchor using the declarer's `window_rect`. That helper accounts for scroll and sticky positioning. The anchor passed to `place_layer` excludes the affine transform, including for the explicit part lookup used by a popover. See [write.rs:503](../../crates/gui/src/layout/write.rs#L503), [layers.rs:156](../../crates/gui/src/layout/layers.rs#L156), [layers.rs:582](../../crates/gui/src/layout/layers.rs#L582), [frame.rs:1266](../../crates/gui/src/layout/frame.rs#L1266), and [popover.rs:166](../../crates/primitives/src/popover.rs#L166).

Repro `scale_hit_review_anchored_layer_uses_the_visible_trigger_edge` mounts a 30 × 30 px deferred layer with bottom/start placement and zero offset inside a 100 × 100 px declarer at (40, 30). The declarer is at half scale around its top-left corner. It measures the layer's committed window bounds. The trigger's visible bottom is y=80.

## PLAUSIBLE

**An unfocused version thumbnail can register window-wide shortcuts.** Removing the inert gate makes the preview's listener eligible for the window subscriber walk. That walk accepts a shown, enabled listener outside the focused control's ancestry and stops at the first handler that consumes the key. An interactive preview needs a keyboard boundary for shortcuts when focus belongs to the host app. See [version_timeline.rs:196](../../crates/chatcn/src/app_builder/version_timeline.rs#L196), [frame.rs:1791](../../crates/gui/src/layout/frame.rs#L1791), and [interact.rs:4035](../../crates/gui/src/interact.rs#L4035).

The probe mounted a thumbnail and a host sibling, each with an F2 window listener. The fixture's host-focus assertion failed before it sent F2 in either run, so this is a code-path finding only. The disabled DeviceSwitcher fixture mounted a preview with the same listener and confirmed that pressing F2 did not run it.

## Repro commands

I ran `crates/chatcn/tests/repro_scale_hit_review_codex.rs` as a temporary integration target and removed its source after the runs. The cold run reused the plain binary.

~~~sh
export SHADCN_RS_AGENT=SCALE-HIT-REVIEW-CODEX
cargo test --locked -p chatcn --test repro_scale_hit_review_codex scale_hit_review_ -- --nocapture
review_target=$(tools/bin/target-dir)
GUI_COLD_CHECK=1 "$review_target/build/debug/build/chatcn/a7fdc6749462a58a/out/repro_scale_hit_review_codex-a7fdc6749462a58a" scale_hit_review_ --nocapture
~~~

Both runs produced the following results.

~~~text
scale_hit_review_anchored_layer_uses_the_visible_trigger_edge ... FAILED
  left: (40.0, 130.0)
 right: (40.0, 80.0)
scale_hit_review_context_menu_anchors_at_the_window_pointer ... FAILED
  left: Some(At { x: 102.0, y: 70.0 })
 right: Some(At { x: 72.0, y: 50.0 })
scale_hit_review_thumbnail_does_not_consume_host_shortcut ... FAILED
  assertion failed: s.read(|| host.focused())
scale_hit_review_disabled_device_preview_does_not_take_shortcut ... ok
scale_hit_review_hover_leaves_as_scale_shrinks_under_a_still_pointer ... ok
scale_hit_review_nested_rotated_field_keeps_text_selection ... ok
test result: FAILED. 3 passed; 3 failed
~~~

The still-pointer probe retargeted a 200 ms linear scale from 1.0 to 0.2 and checked that hover cleared during the transition. The nested selection probe compared the selection from an ordinary drag with the selection from analytically mapped points after combining inner 2× scale and 90° rotation with outer x=0.5 and y=0.75 scales.

## Existing coverage

I ran the round 1 binaries from the `SCALE-HIT` target directory. The following filters passed in both modes.

| Binary | Filter | Plain | `GUI_COLD_CHECK=1` |
| --- | --- | --- | --- |
| `presented_routing` | `scaled_hit_` | 2 passed | 2 passed |
| GUI library tests | `clip::tests::the_index_finds_what_a_walk_of_the_table_finds --exact` | 1 passed | 1 passed |
| chatcn `it` | `app_builder::scaled_preview_control_in_` | 2 passed | 2 passed |

The GUI scenarios cover presented pointer coordinates, wheel routing, cursor and hover, collapsed-scale rejection, the focus ring, caret geometry, captured drag, and committed accessibility bounds. Accessibility uses the animation destination as its stable geometry. See [presented_routing.rs:25](../../crates/gui/tests/presented_routing.rs#L25), [presented_routing.rs:114](../../crates/gui/tests/presented_routing.rs#L114), and [access.rs:2233](../../crates/gui/src/access.rs#L2233).

The seeded check calculates the expected local point in double precision from the declared pivot, angle and scale. It uses the declared child rectangle to decide containment. The stripped-matrix snapshot misses the control at the same fixed point the retained snapshot hits. The loop checks local coordinates, retains the old frame through later edits, and confirms pointer identity of the hit table across matrix changes. See [clip.rs:2842](../../crates/gui/src/clip.rs#L2842).

The index caches by hit-table allocation and refits per transform space on a new presentation. A shared scale change over rows in the same space leaves their layout-space row index intact. Directly adding or removing a transform space can change the table. I checked these paths by inspection and used the seeded table-identity check for the stable matrix case. See [clip.rs:711](../../crates/gui/src/clip.rs#L711), [clip.rs:833](../../crates/gui/src/clip.rs#L833), and [paint.rs:2640](../../crates/gui/src/paint.rs#L2640).

## Round 2

**Verdict PASS**

| Round 1 repro | Result | Observed plain and cold |
| --- | --- | --- |
| Scaled context-menu trigger | **FIXED** | A secondary click at `(70, 50)` placed the menu at `(72, 50)` with the 2 px side offset. |
| Bottom-anchored layer | **FIXED** | The layer opened at `(40, 80)`, the bottom-left corner of the painted trigger. |
| Version thumbnail intercepting the host shortcut | **FIXED** | With the host focused, F2 reached the host once and the thumbnail zero times. |

The shortcut repro uses explicit focus handles and asserts that the host click establishes focus before sending F2. Programmatic focus and Tab left the thumbnail unentered. A click on the scaled control focused it and enabled its F2 listener. Clicking the host again restored host-only delivery for that key.

**API assessment.** `Node::pointer_focus_scope` is a sound opt-in for embedded previews with pointer-driven entry. It places the boundary on the subtree and gives the engine one scope identity for focus requests, Tab and window-key dispatch. A preview can take pointer input immediately and its shortcut eligibility follows focus. See [element.rs:2363](../../crates/gui/src/element.rs#L2363), [focus.rs:1028](../../crates/gui/src/focus.rs#L1028), [focus.rs:1427](../../crates/gui/src/focus.rs#L1427), and [interact.rs:4058](../../crates/gui/src/interact.rs#L4058).

I ran the three cases in a temporary integration target and removed its source after verification.

~~~sh
SHADCN_RS_AGENT=SCALE-REVIEW-CODEX cargo test --locked -p chatcn --test repro_scale_hit_review_codex scale_hit_review_ -- --nocapture
SHADCN_RS_AGENT=SCALE-REVIEW-CODEX GUI_COLD_CHECK=1 cargo test --locked -p chatcn --test repro_scale_hit_review_codex scale_hit_review_ -- --nocapture
~~~

Both runs reported the same results.

~~~text
bottom-anchored layer origin (40.0, 80.0)
context menu placement Some(At { x: 72.0, y: 50.0 })
F2 while host holds focus (host, preview) (1, 0)
test result: ok. 3 passed; 0 failed
~~~

Issue 784 remains open and outside the round 2 verdict.

## Round 3

**Verdict PASS**

| Repro | Result | Observed plain and cold |
| --- | --- | --- |
| Scaled context-menu trigger | **FIXED** | A secondary click at `(70, 50)` placed the menu at `(72, 50)`. |
| Bottom-anchored layer | **FIXED** | The layer opened at `(40, 80)`. It moved to `(40, 55)` on the first quarter-scale frame and to `(40, 110)` on the first frame after the trigger moved. |
| Version thumbnail intercepting the host shortcut | **FIXED** | With the host focused, F2 reached the host once and the thumbnail zero times. Clicking the thumbnail enabled its listener. Returning focus to the host disabled the thumbnail's listener again. |

I reran the round 2 fixtures and extended the anchor fixture to read placement on the first frame after each pose change. The thumbnail fixture exercised the shortcut during pointer entry and return to the host. Dialog-driven focus restoration was outside this rerun. I removed the temporary integration source after both runs.

~~~sh
SHADCN_RS_AGENT=SCALE-REVIEW-CODEX cargo test --locked -p chatcn --test repro_scale_hit_review_codex scale_hit_review_ -- --nocapture
SHADCN_RS_AGENT=SCALE-REVIEW-CODEX GUI_COLD_CHECK=1 cargo test --locked -p chatcn --test repro_scale_hit_review_codex scale_hit_review_ -- --nocapture
~~~

~~~text
context menu placement Some(At { x: 72.0, y: 50.0 })
bottom-anchored layer origins [(40.0, 80.0), (40.0, 55.0), (40.0, 110.0)]
F2 while host holds focus (host, preview) (1, 0)
test result: ok. 3 passed; 0 failed
~~~
