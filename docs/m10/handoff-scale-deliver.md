# SCALE-DELIVER round 1

Issues 784 and 803 follow SCALE-HIT (`6c165d4c`). RESIZE-SYNC released the compositor transport after `c07bee81`. The peer note covers per-recipient transforms and pointer-transparent hit exclusion. [SCALE-DELIVER research](../research-2026-12-09-scale-deliver.md)

## Rule and change

The frame that picked the child also supplies the rectangle, transform and text for the ancestor that receives the event. The painter previously recorded this data only for nodes that take the pointer. When a transparent ancestor ran a handler, `Anchor::of` therefore fell back to another node's space.

The painter now retains a separate, node-key-sorted table for shown pointer-transparent recipients. Each entry carries its own border box in paint space, placed transform ID, target identity and optional shown text. `Commit::{tables,clear,is_empty}`, `Compositor::apply_at` and `Presented::take_tables` carry replacements and retain unchanged tables. The hit and wheel indices continue to index `hits`. `Anchor::of` tries the recipient's presented record and validates its node and instance before trying ancestors. The same text record path gives a focused transparent input its painted IME caret area. The `shown_frames` fixtures construct empty presentations through `Presented::default()` so the new table stays private.

## Failure evidence

- `scaled_pass_through_handler_gets_its_own_coordinates` failed plain and cold with `(20, 30)` instead of `(40, 60)`. It stamps the press with the half-scale presentation while the current layout is quarter-scale. The parent-only point stays a miss.
- `scaled_pass_through_field_keeps_its_presented_ime_caret` failed plain and cold. The IME area was the field's entire `100 × 40` border box. The scenario now checks a caret-height area and its geometry after scaling.
- Seed `0x603` in `the_index_finds_what_a_walk_of_the_table_finds` failed at step 1 plain and cold with recipient coordinates `(11, 6)` instead of `(22, 12)`. It drives actual dispatch under seeded scale and rotation edits, includes a singular pose, verifies the parent-only miss for both presses and fresh wheel gestures, and checks the table allocations. It also resizes only the recipient and routes through both the new and retained snapshots. Its broken variant drops just the recipient table and the same referee rejects delivery even though the child is still hit.

## Verification

All five `scaled_` presentation scenarios, the extended dispatch generator and the four updated `shown_frames` fixtures passed plain and with `GUI_COLD_CHECK=1`. The cold scene comparison also checks recipient identities, rectangles and property values independently of the retained transform IDs. The test steps start a fresh notched wheel gesture for the parent-only probe, since at small scales the two points fall within the same gesture's latch radius.

The Cargo commands used `SHADCN_RS_AGENT=SCALE-DELIVER CARGO_INCREMENTAL=0`. The red tests used the exact names and the cold run used the resulting binary. The final focused runs used the Cargo-reported binaries in the SCALE-DELIVER target directory.

```sh
export SHADCN_RS_AGENT=SCALE-DELIVER CARGO_INCREMENTAL=0
cargo test --locked -p gui --test presented_routing scaled_pass_through_handler_gets_its_own_coordinates -- --exact
cargo test --locked -p gui --test presented_routing scaled_pass_through_field_keeps_its_presented_ime_caret -- --exact
cargo test --locked -p gui --lib the_index_finds_what_a_walk_of_the_table_finds
cargo test --locked -p gui --lib --test presented_routing --no-run
fixtures=(a_dispatch_that_unwinds_leaves_the_frame_on_screen
  a_move_that_unwinds_leaves_hover_and_its_key_together
  a_hover_handler_that_panics_leaves_hover_state_whole
  a_converge_whose_hover_handler_panics_hovers_on_the_next)
cargo test --locked -p gui --test shown_frames -- --exact "${fixtures[@]}"

build_root=$(tools/bin/target-dir)/build/debug/build/gui
routing="$build_root/a81ab3f2b294a51e/out/presented_routing-a81ab3f2b294a51e"
unit="$build_root/7491faa9980e49d3/out/gui-7491faa9980e49d3"
shown_frames="$build_root/0e620ef701d86dcb/out/shown_frames-0e620ef701d86dcb"
GUI_COLD_CHECK=1 "$routing" scaled_pass_through_handler_gets_its_own_coordinates --exact
GUI_COLD_CHECK=1 "$routing" scaled_pass_through_field_keeps_its_presented_ime_caret --exact
"$routing" scaled_
GUI_COLD_CHECK=1 "$routing" scaled_
"$unit" clip::tests::the_index_finds_what_a_walk_of_the_table_finds --exact
GUI_COLD_CHECK=1 "$unit" clip::tests::the_index_finds_what_a_walk_of_the_table_finds --exact
GUI_COLD_CHECK=1 "$shown_frames" --exact "${fixtures[@]}"

cargo clippy -q --locked -p gui --lib --test shown_frames --test presented_routing -- -D warnings
tools/check.sh crates/gui/src/compositor/mod.rs crates/gui/src/paint.rs \
  crates/gui/src/interact/shown.rs crates/gui/src/interact.rs crates/gui/src/clip.rs \
  crates/gui/tests/presented_routing.rs crates/gui/tests/shown_frames.rs \
  docs/research-2026-12-09-scale-deliver.md docs/m10/handoff-scale-deliver.md
```

The targeted strict Clippy command passed. The scoped check's last retry passed the component lints, motion walks, API, doctests, locked workspace check, formatting, generic-edge scan and scoreboard ratchets. The all-target Clippy step reported three denied `expect_used` calls in RESIZE-SYNC-FOLLOW's `crates/gui/tests/resize_measure.rs` at lines 37, 38 and 53. Issue 831 tracks the shared-tree diagnostics. The earlier transient `Profiler::inner` and `note_chart_upload` build errors cleared on retry, and issues 828 and 830 are resolved.

Issues 784 and 803 are resolved. The work is uncommitted for Round 1 review.

## Round 2

The cold scene comparison now reads the recipient's node key, rectangle, matrix chain and text. The live dispatch check still validates the retained slot and owner. For text, the cold referee compares the field's scroll displacement and the text values with the per-painter scroll ID cleared, including the caret and selection. The IME scenario now moves the caret from Home to End before scaling.

The structural extension to `compare_scale_edits` drives twelve seeded keyed rotations, unmounts and remounts under `each`, then hides and remounts the list under `show`. Its expected key and local point come from the declared row order and pose. The three permanent `rows_scenario` cases cover a late press after unmount, a stale press before remount, and queued delivery across a keyed reorder and a later scale change. On the Round 1 implementation, the generator and all three row cases passed plain and failed cold with `recipient geometry differs` on the first structural edit.

The painter now keeps a bounded queue of retired recipient tables and reuses a buffer after the commit and presentation readers release it. Replacing a table with a different row count drops the old capacity class. Width edits keep sharing the unchanged hit table, and matrix-only edits keep both current tables. The warmed direct-painter reproduction measured `[1, 1, 1, 1, 1, 0]` allocations for recipient width edits and the final steady frame before the fix, with `[0, 0, 0, 0, 0, 0]` in the passive control. Matrix-only edits already matched the control. Both modes reproduced the same counts.

Recipient equality checks for a shared text record before comparing its contents. The invalidation comment records how placed-transform and text changes reach the publisher when the border box holds still. The `pass_through_all` cost remains unmeasured and is filed as issue 833 with the keyboard and IME constraints.

After the fixes, the seeded dispatch generator and nine filtered presentation tests passed plain and cold. The allocation test observed `[0, 0, 0, 0, 0, 0]` for both active and passive recipients in both modes of the width probe, and the matrix probe stayed at zero.

```sh
export SHADCN_RS_AGENT=SCALE-DELIVER CARGO_INCREMENTAL=0
cargo test --locked -p gui --lib --test presented_routing --no-run
build_root=$(tools/bin/target-dir)/build/debug/build/gui
routing="$build_root/a81ab3f2b294a51e/out/presented_routing-a81ab3f2b294a51e"
unit="$build_root/7491faa9980e49d3/out/gui-7491faa9980e49d3"
for cold in 0 1; do
  GUI_COLD_CHECK=$cold "$unit" --exact clip::tests::the_index_finds_what_a_walk_of_the_table_finds
  GUI_COLD_CHECK=$cold "$routing" scaled_ transparent_row recipient_width_edit_keeps_paint_allocation_count
done
tools/check.sh crates/gui/src/compositor/mod.rs crates/gui/src/paint.rs \
  crates/gui/src/interact/shown.rs crates/gui/src/interact.rs crates/gui/src/clip.rs \
  crates/gui/tests/presented_routing.rs crates/gui/tests/shown_frames.rs \
  docs/research-2026-12-09-scale-deliver.md docs/m10/handoff-scale-deliver.md
```

The Round 2 scoped run passed the component lints, motion walks, API check, shadcn doctests and formatting. In-flight FIELD-WIRE edits blocked the primitives doctests, locked workspace typecheck, all-target Clippy and scoreboard build. Issue 834 records the `Default` derive failure on the new 38-entry count array. Issue 835 records the generic-edge and reactive runtime diagnostics in the same claim. The focused binaries compiled and passed before those edits reached the shared build.
