# K8 round 2 Codex verification

**PASS.** All three round 1 Codex repros are fixed. I rebuilt them as a temporary GUI integration test and ran 16 targeted tests per mode, once plain and once with `GUI_COLD_CHECK=1`. All passed. The temporary test file was removed.

## Round 1 repros

| Finding | Verdict | Observed in both modes |
| --- | --- | --- |
| Decorated first-mount panic | FIXED | With client chrome enabled, the first frame raised the app panic and contained zero nodes. The next frame showed “mounted”. The tuple (first frame empty, app calls, mounted text visible) was `(true, 2, true)`. |
| Decorative note | FIXED | A one-row model with item count 0 and position `None` produced zero row faults. The AccessKit tree contained the authored `Note` and zero options. |
| Nested option in a faulted row | FIXED | A row with two outer options and an option nested inside the first produced one row fault. AccessKit exposed exactly one option, the wrapper at position 1 of 1. The labelled nested node was generic. The permanent fault/recovery test also restored its authored role when the second outer item disappeared. |

## D159 retained rich text

The keyed insertion and seeded edit tests delivered queued clicks to the original span key after insertion. Fresh clicks reached the new first span. Editing the bound paragraph preserved its NodeId and measured one node resolved and one paragraph shaped. A source panic retained the last good text and click handler. Its diagnostic included the component name, the call site in `shown_frames.rs` and the original panic. Both static append forms faulted, including an empty iterator passed to `spans`.

`text_bound(f)` directly calls `text_spans(move || vec![span(f())])` at `crates/gui/src/element.rs:2463`. Both use the same paragraph binding in `crates/gui/src/layout/patch.rs:1028`. The span-style test also changed hit geometry while the paragraph source's live evaluation count stayed at one.

## Five stale-read fixes

| Fixture | Reactive read and retained assertion verified in both modes |
| --- | --- |
| `shown_frames::a_click_queued_under_a_picks_the_span_a_showed` | A text-size binding reads `wide`. The queued click selects span 2 and a fresh click at the same coordinates selects span 1. |
| `interaction::a_handle_a_render_makes_starts_as_its_node_is` | A `dynamic_view` reads the generation. The replacement handle has a different ID, starts hovered and clears when the pointer leaves. |
| `dispatch_turn::a_hooks_panic_before_a_renders_stays_first` | A `show` source reads the switch set by the layout hook. The later source reaches its panic and the caller receives the earlier hook panic. |
| `layout::tests::keyed_layers_reordered_pass_the_cold_check_with_their_own_ids` | The keyed list reads the order switch and each layer's position binding reads its row index. The two layers exchange x positions and retain their IDs. |
| `component::once::tests::a_body_runs_once` | The parent's width binding reads the tick. After the write and settle, the child's setup counter remains one. |

This verdict covers the round 2 verification brief. D158 requires the separate SNAPSHOT-READ workspace sweep to report zero remaining hits before K8 closes.
