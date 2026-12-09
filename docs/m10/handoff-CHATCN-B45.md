Status: CODED

# CHATCN-B45 · Adapters

The four manifest entries have source modules, gallery pages, and coverage in `crates/chatcn/tests/it/adapters.rs`. The files are unwired. Standalone rustfmt and a manifest inventory are the only checks run during coding. Build, clippy, scenarios, cold runs and gallery frames are pending verifier execution.

## Wiring

Add to `crates/chatcn/src/adapters/mod.rs`:

```rust
#[path = "adapters.rs"]
mod overview;
pub use overview::{
    AdapterActions, AdapterCapabilities, AdapterCommand, AdapterFile, AdapterRun, AdapterRuntime,
    AdapterStatus, AdapterToolOutput, ai_sdk_adapter_actions,
};
#[cfg(feature = "gallery")]
pub(crate) use overview::tool_actions;

mod ag_ui;
pub use ag_ui::{
    AgUiInterrupt, AgUiRequest, AgUiState, ag_ui_actions, ag_ui_reducer, ag_ui_resume_payload,
    answer_ag_ui_interrupt, apply_json_patch, create_ag_ui_state, from_ag_ui_messages,
    reduce_ag_ui_events, rewind_ag_ui_state, stop_ag_ui_run, to_ag_ui_resume, use_chatcn_ag_ui,
};

mod langgraph;
pub use langgraph::{
    LANGGRAPH_STREAM_MODES, LangGraphInterrupt, LangGraphRequest, LangGraphResume, LangGraphState,
    from_langgraph_messages, langgraph_actions, langgraph_reducer, use_chatcn_langgraph,
};

mod assistant_ui;
pub use assistant_ui::{
    AssistantUiPartComponents, AssistantUiRequest, AssistantUiToolRenderer, assistant_ui_request,
    create_chatcn_part_components, to_chatcn_message, to_chatcn_tool_part, use_chatcn_assistant_ui_actions,
};
```

The new `crates/chatcn/src/gallery/adapters/mod.rs` contains the four page declarations and their `PAGES`. The overview file is registered as `overview` to avoid a module named `adapters::adapters`.

Add `pub mod adapters;` to `crates/chatcn/src/gallery/mod.rs` and add this entry to its `PAGES`:

```rust
Category {
    title: "Adapters",
    pages: adapters::PAGES,
},
```

Add `mod adapters;` to `crates/chatcn/tests/it/main.rs`.

## Per element

The wiring block lists all public items. Each file below has a corresponding `render` and `script` under `crates/chatcn/src/gallery/adapters/`.

### `adapters.rs`

The native overview steps through a windowed AG-UI event log. AI SDK actions bridge the existing `workspace::ChatcnActions`, which sends text only.

- `adapters_expose_only_supported_actions`

### `ag_ui.rs`

Check argument chunks without IDs, transactional patches, interrupted snapshots, batch resume, and the recorded host's Allow path.

- `ag_ui_interleaved_text_and_chunk_arguments_keep_their_own_identity`
- `ag_ui_patches_are_atomic_and_support_json_pointer_escapes`
- `ag_ui_snapshot_keeps_interrupts_and_resume_waits_for_every_answer`
- `ag_ui_activity_and_attributed_subagent_events_do_not_overwrite_the_parent`
- `ag_ui_history_maps_multimodal_sources_and_parses_tool_output`
- `ag_ui_runtime_stop_and_restart_drop_stale_transport_events`
- `ag_ui_frontend_results_resume_once_after_the_last_tool`

### `langgraph.rs`

Check message and subgraph envelopes, authoritative args, and the three resume payload forms. An app with a custom checkpoint shape can override input and resume serialization.

- `langgraph_history_keeps_one_assistant_turn_and_tool_errors`
- `langgraph_subgraph_chunks_replace_partial_args_with_final_args`
- `langgraph_waits_for_a_mixed_interrupt_batch`
- `langgraph_actions_omit_forking_and_stop_cancels_unfinished_calls`

### `assistant_ui.rs`

Check live custom renderer identity, denied versus cancelled versus failed tool state, approval options, and separate human-Tool and approval dispatch.

- `assistant_ui_maps_all_supported_parts_and_preserves_partial_arguments`
- `assistant_ui_routes_review_and_human_interrupt_to_distinct_calls`
- `assistant_ui_custom_tool_receives_live_data_without_remount`
- `assistant_ui_native_allow_is_reported_once_until_snapshot_changes`
- `assistant_ui_accepts_a_new_gate_on_the_same_tool_after_holding_duplicates`

## Engine gaps and verifier notes

- The Rust hooks take host-owned typed requests and decoded JSON events. They do not link the JavaScript HttpAgent, LangGraph SDK, or assistant-ui provider. The AG-UI and LangGraph gallery hosts replay recorded events through the same generation-gated `AdapterRun` interface. An app supplies its SSE decoder or SDK bridge, sends events on the GUI thread, and owns network cancellation.
- The generic ToolCall approval presentation has a fixed Allow/Deny and Always layout. Hosts can persist an accepted Always decision or route it to the available assistant-ui option. Provider-specific option labels, Agent Inbox edit forms, and arbitrary questions are host renderer territory. For an unsupported action the host can withhold the corresponding capability.
- The generic conversation has no per-message runtime transport. The adapters expose their actions as optional native callbacks and the gallery uses Conversation and MessageParts directly. Existing AI SDK controls remain usable through the bridge.
- Host graph envelopes are `{ event, data }` with `messages|namespace` for subgraphs. Run lifecycle and checkpoint identity are supplied by the host. Verify a real SDK fixture for providers that vary the shape of Inbox decisions or graph subgraph envelopes.
- Primary wire references consulted for interoperability details. [AG-UI events](https://docs.ag-ui.com/concepts/events), [AG-UI messages](https://docs.ag-ui.com/concepts/messages), [LangGraph streaming](https://docs.langchain.com/oss/javascript/langgraph/streaming), [assistant-ui approvals](https://www.assistant-ui.com/docs/tools/tool-approvals).

## Self-check

- Matched the 10 owned Rust files against the GUI, primitives, shadcn, and chatcn source signatures. Checked port callback ownership, runtime dispatch matches, conversation renderer bounds, and the scenario support imports.
- Corrected AG-UI and LangGraph imports and runtime references to use the `overview` alias specified in the wiring above. Simplified assistant-ui renderer captures around the copyable row handle.
- Standalone rustfmt passed. Cargo and scenarios remain pending verifier execution.
