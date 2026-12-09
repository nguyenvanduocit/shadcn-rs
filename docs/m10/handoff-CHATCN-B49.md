Status: CODED

# CHATCN-B49 · Microinteractions 4

The batch contains 19 component modules, 19 gallery pages, and 40 headless scenarios. Direct `rustfmt --check` and the inventory audit passed. Compilation, scenario execution, gallery playback, and visual verdict are pending verification under D252.

## Wiring after B48

Append to `crates/chatcn/src/microinteractions/mod.rs`.

```rust
mod artifact_expand;
pub use artifact_expand::{artifact_expand, ArtifactExpandProps};
mod redact_sweep;
pub use redact_sweep::{redact_sweep, RedactSweepProps, RedactSweepPart};
mod result_flip_grid;
pub use result_flip_grid::{result_flip_grid, ResultFlipGridProps, ResultFlipCase, ResultFlipStatus};
mod rank_climb;
pub use rank_climb::{rank_climb, RankClimbProps, RankClimbRow};
mod fan_out_merge;
pub use fan_out_merge::{fan_out_merge, FanOutMergeProps, FanOutLane};
mod plug_connect;
pub use plug_connect::{plug_connect, PlugConnectProps, PlugConnectStatus};
mod word_swap;
pub use word_swap::{word_swap, WordSwapProps, WordSwapState};
mod file_to_context;
pub use file_to_context::{file_to_context, FileToContextProps};
mod thinking_handoff;
pub use thinking_handoff::{thinking_handoff, ThinkingHandoffProps};
mod drop_refuse;
pub use drop_refuse::{drop_refuse, DropRefuseProps};
mod model_divider;
pub use model_divider::{model_divider, ModelDividerProps};
mod approve_cascade;
pub use approve_cascade::{approve_cascade, ApproveCascadeProps, ApproveCascadeItem};
mod prompt_weight;
pub use prompt_weight::{prompt_weight, PromptWeightProps, weighted_prompt};
mod cell_fill_wave;
pub use cell_fill_wave::{cell_fill_wave, CellFillWaveProps, CellFillColumn, CellFillRow, CellFillAddress};
mod slot_drop;
pub use slot_drop::{slot_drop, SlotDropProps, SlotDropEvent, SlotDropTone};
mod route_draw;
pub use route_draw::{route_draw, RouteDrawProps, RouteStop};
mod cart_fly;
pub use cart_fly::{cart_fly, CartFlyProps, CartFlight, fly_to_cart, cart_button};
mod gen_cancel;
pub use gen_cancel::{gen_cancel, GenCancelProps, GenCancelStatus};
mod agent_wake;
pub use agent_wake::{agent_wake, AgentWakeProps};
```

Append the modules to `crates/chatcn/src/gallery/microinteractions/mod.rs`.

```rust
pub mod artifact_expand;
pub mod redact_sweep;
pub mod result_flip_grid;
pub mod rank_climb;
pub mod fan_out_merge;
pub mod plug_connect;
pub mod word_swap;
pub mod file_to_context;
pub mod thinking_handoff;
pub mod drop_refuse;
pub mod model_divider;
pub mod approve_cascade;
pub mod prompt_weight;
pub mod cell_fill_wave;
pub mod slot_drop;
pub mod route_draw;
pub mod cart_fly;
pub mod gen_cancel;
pub mod agent_wake;
```

Append these entries to `PAGES` in the same gallery category file.

```rust
    Page::new("artifact-expand", artifact_expand::render, artifact_expand::script),
    Page::new("redact-sweep", redact_sweep::render, redact_sweep::script),
    Page::new("result-flip-grid", result_flip_grid::render, result_flip_grid::script),
    Page::new("rank-climb", rank_climb::render, rank_climb::script),
    Page::new("fan-out-merge", fan_out_merge::render, fan_out_merge::script),
    Page::new("plug-connect", plug_connect::render, plug_connect::script),
    Page::new("word-swap", word_swap::render, word_swap::script),
    Page::new("file-to-context", file_to_context::render, file_to_context::script),
    Page::new("thinking-handoff", thinking_handoff::render, thinking_handoff::script),
    Page::new("drop-refuse", drop_refuse::render, drop_refuse::script),
    Page::new("model-divider", model_divider::render, model_divider::script),
    Page::new("approve-cascade", approve_cascade::render, approve_cascade::script),
    Page::new("prompt-weight", prompt_weight::render, prompt_weight::script),
    Page::new("cell-fill-wave", cell_fill_wave::render, cell_fill_wave::script),
    Page::new("slot-drop", slot_drop::render, slot_drop::script),
    Page::new("route-draw", route_draw::render, route_draw::script),
    Page::new("cart-fly", cart_fly::render, cart_fly::script),
    Page::new("gen-cancel", gen_cancel::render, gen_cancel::script),
    Page::new("agent-wake", agent_wake::render, agent_wake::script),
```

Append to `crates/chatcn/tests/it/main.rs`.

```rust
mod microinteractions_b49;
```

The Microinteractions category entry in `crates/chatcn/src/gallery/mod.rs` is supplied by B46. The batch imports shared functions from B46 through B48.

## Files and scenarios

The components are under `crates/chatcn/src/microinteractions/`. Each has a same-named file under `crates/chatcn/src/gallery/microinteractions/` with `render` and `script`. The scenarios live in `crates/chatcn/tests/it/microinteractions_b49.rs`.

- `artifact_expand.rs`. Live title, kind, preview, and panel content. Native local focus handles restore focus on Escape or close. Scenarios `artifact_expand_renders_initial_state`, `artifact_expand_escape_closes_and_restores_keyboard_trigger`.
- `redact_sweep.rs`. The sweep draws over labelled placeholders. A pointer or keyboard hold mounts the secret until release, blur, invalidation, or cancellation. Scenarios `redact_sweep_renders_initial_state`, `redact_sweep_releases_keyboard_peek_and_redacts_accessible_text`.
- `result_flip_grid.rs`. The summary uses latest results by case ID. Tiles turn edge-on in projection, switch faces, and expose names via tooltips and accessibility. Scenarios `result_flip_grid_renders_initial_state`, `result_flip_grid_counts_live_cases_by_id`.
- `rank_climb.rs`. Rows use stable IDs and score ordering. Movement and score interpolation are finite, and unknown scores follow numeric entries. Scenarios `rank_climb_renders_initial_state`, `rank_climb_tracks_movement_for_the_same_identity`.
- `fan_out_merge.rs`. Each visible branch draws independently. The join reports waiting, completion, or failed lanes. Scenarios `fan_out_merge_renders_initial_state`, `fan_out_merge_waits_for_all_lanes_to_finish`.
- `plug_connect.rs`. Idle, connecting, connected, and refused are live states. The cable only marches during the handshake. Scenarios `plug_connect_renders_initial_state`, `plug_connect_reports_refusal_and_retries_with_the_live_handler`.
- `word_swap.rs`. The existing prompt diff supplies hunks. Each decision uses the live callback and is reported at most once per edit and pending state. Scenarios `word_swap_renders_initial_state`, `word_swap_reports_one_decision_and_applies_the_host_result`.
- `file_to_context.rs`. Keyboard and click add, motion uses pointer drags with a claim threshold, and a rejected drop returns to its source. Removal and controlled updates use path identity. Scenarios `file_to_context_renders_initial_state`, `file_to_context_keyboard_add_and_remove_share_the_same_value`, `file_to_context_drag_lands_only_inside_the_composer`.
- `thinking_handoff.rs`. Thinking shows its latest steps and a timer. The answer switches to a labelled disclosure for the complete reasoning. Scenarios `thinking_handoff_renders_initial_state`, `thinking_handoff_freezes_elapsed_and_keeps_steps_reopenable`.
- `drop_refuse.rs`. A typed file channel applies the existing file rules. Accepted files reach the host while refusals remain visible for five seconds. Scenarios `drop_refuse_renders_initial_state`, `drop_refuse_rejects_invalid_files_and_clears_the_status_after_deadline`.
- `model_divider.rs`. The separator has a combined accessible name, independent model bindings, and a settled history mode. Scenarios `model_divider_renders_initial_state`, `model_divider_labels_the_switch_in_history_mode`.
- `approve_cascade.rs`. Selection is keyboard-operable and controlled or local. Approval follows the spine and unselected rows say Skipped. Scenarios `approve_cascade_renders_initial_state`, `approve_cascade_keyboard_toggle_keeps_skipped_rows_in_the_batch`.
- `prompt_weight.rs`. Per-word sliders support wheel, drag, arrow keys, and reset. The serializer preserves punctuation and spacing. Scenarios `prompt_weight_renders_initial_state`, `prompt_weight_keyboard_changes_and_resets_only_words`.
- `cell_fill_wave.rs`. Windowed table rows retain structured cell identity with separate headers, working indication, landing, and count. Scenarios `cell_fill_wave_renders_initial_state`, `cell_fill_wave_exposes_headers_and_updates_the_status_in_place`.
- `slot_drop.rs`. Calendar events retain ID when they change time. The new event and moved event have separate motion timelines. Scenarios `slot_drop_renders_initial_state`, `slot_drop_reports_a_booking_and_the_existing_events_new_time`.
- `route_draw.rs`. The route's travelled distance governs reveal timing. The live summary appears on arrival and the path settles without a running clock. Scenarios `route_draw_renders_initial_state`, `route_draw_announces_only_after_plan_is_committed`, `route_draw_settled_map_has_no_binding_or_paint_work`.
- `cart_fly.rs`. Window-relative bounded flights use a landing callback, with independent identity for concurrent requests. Cart count and price follow the host. Scenarios `cart_fly_renders_initial_state`, `cart_fly_reports_landing_once_then_rolls_the_count`.
- `gen_cancel.rs`. The cancelled image and progress freeze on a retained frame. A live caller can retry or finish, with an optional progressive image payload. Scenarios `gen_cancel_renders_initial_state`, `gen_cancel_freezes_progress_despite_late_host_updates_and_allows_retry`.
- `agent_wake.rs`. The wake sequence plays once on entry. The running clock stops when the host goes back to sleep. Scenarios `agent_wake_renders_initial_state`, `agent_wake_reads_live_activity_and_returns_to_schedule`.

## Engine gaps

- Drop refuse consumes the repository's existing `FileDrop` channel. The host supplies file metadata and forwards native drops or picker results. A drop has no pointer position on that channel, so the refusal card starts at the composer edge.
- GUI's pose supports 2D transforms. Result flip grid narrows the projected face and switches at the edge of the turn. Cart flight arcs use flat translation and scale, and artifact expansion measures the inline card and the local panel.
- Cart flight uses a caller-provided request ID and `on_land` for completion on the GUI clock. The gallery shows a themed tile when no decoded thumbnail is supplied.

Verify focus restoration after panel exit, held-key redaction, measured file drop targets, and the steady-frame route scenario when wiring the batch.
