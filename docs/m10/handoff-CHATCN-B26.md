Status: CODED

B26 adds source, gallery and scenario coverage for all 26 Settings entries. The files are unwired. No Cargo, tests, verdict or scoreboard commands ran. The gallery captures were available locally. The new UI has not been compared against rendered output.

## Wiring

Add these lines to `crates/chatcn/src/settings/mod.rs`.

```rust
mod parts;
mod settings_panel;
pub use settings_panel::{settings_panel, SettingsPanelProps, SettingsPane, SettingsGroup, SettingsRow};
mod memory_chip;
pub use memory_chip::{memory_chip, MemoryChipProps, MemoryChipKind, MemoryChipStatus, MemoryChipEntry};
mod memory_manager;
pub use memory_manager::{memory_manager, MemoryManagerProps, Memory};
mod temporary_chat;
pub use temporary_chat::{temporary_chat, TemporaryChatProps, TemporaryChatToggleVariant, TemporaryChatBannerVariant, TemporaryChatBannerProps, temporary_chat_banner};
mod custom_instructions;
pub use custom_instructions::{custom_instructions, CustomInstructionsProps, InstructionValues, InstructionPersonality};
mod connectors;
pub use connectors::{connectors, ConnectorsProps, Connector, ConnectorTool, ConnectorStatus, ConnectorPermission};
mod knowledge_base;
pub use knowledge_base::{knowledge_base, KnowledgeBaseProps, KnowledgeFile, KnowledgeFileStatus, KnowledgePickReply, KnowledgeUpload};
mod usage_meter;
pub use usage_meter::{usage_meter, UsageMeterProps, UsageMeterItem};
mod rate_limit_banner;
pub use rate_limit_banner::{rate_limit_banner, RateLimitBannerProps, RateLimitState, RateLimitVariant};
mod cost_display;
pub use cost_display::{cost_display, CostDisplayProps, CostDisplayVariant, CostLine, CostStat, format_cost};
mod model_status;
pub use model_status::{model_status, ModelStatusProps, ModelHealth, model_status_dot};
mod share_dialog;
pub use share_dialog::{share_dialog, ShareDialogProps, ShareFormat, ShareVisibility};
mod safety_notice;
pub use safety_notice::{safety_notice, SafetyNoticeProps, SafetyNoticeKind, SafetyAlternative};
mod tool_memory;
pub use tool_memory::{tool_memory, ToolMemoryProps, ToolMemoryAction};
mod agent_permissions_matrix;
pub use agent_permissions_matrix::{agent_permissions_matrix, AgentPermissionsMatrixProps, MatrixTool, MatrixColumn, PermissionMatrix, AgentPermissionsMatrixLabels};
mod api_keys;
pub use api_keys::{api_keys, ApiKeysProps, ApiKeyStatus, ApiKeyRecord, ApiKeyScope, ApiKeyExpiry, ApiKeyCreate, ApiKeyReveal, ApiKeysLabels};
mod key_reveal_once;
pub use key_reveal_once::{key_reveal_once, KeyRevealOnceProps, KeyRevealOnceLabels};
mod billing_overview;
pub use billing_overview::{billing_overview, BillingOverviewProps, BillingPlanStatus, BillingLineKind, BillingPlan, BillingLine, BillingInvoice, BillingPeriod, BillingUsage, BillingPayment, BillingOverviewLabels};
mod invoice_table;
pub use invoice_table::{invoice_table, InvoiceTableProps, Invoice, InvoiceStatus, InvoiceTableLabels};
mod usage_breakdown;
pub use usage_breakdown::{usage_breakdown, UsageBreakdownProps, UsageMetric, UsageDimension, UsageRecord, UsageBreakdownLabels};
mod seat_manager;
pub use seat_manager::{seat_manager, SeatManagerProps, SeatStatus, SeatMember, SeatRole, SeatManagerLabels};
mod spend_limits;
pub use spend_limits::{spend_limits, SpendLimitsProps, SpendLimitKind, SpendAtCap, SpendLimit, SpendLimitsLabels};
mod model_policy;
pub use model_policy::{model_policy, ModelPolicyProps, NewModelRule, PolicyProvider, ModelPolicyLabels};
mod default_models;
pub use default_models::{default_models, DefaultModelsProps, ModelTask, DefaultModelsLabels};
mod audit_log;
pub use audit_log::{audit_log, AuditLogProps, AuditActorKind, AuditActor, AuditChange, AuditCategory, AuditEvent, AuditLogLabels, audit_csv};
mod status_page;
pub use status_page::{status_page, StatusPageProps, StatusDay, StatusComponent, StatusUpdate, StatusIncident, StatusPageLabels};
```

The new `crates/chatcn/src/gallery/settings/mod.rs` declares the pages and includes their `PAGES` entries. Add `pub mod settings;` to `crates/chatcn/src/gallery/mod.rs` and add the following to its `PAGES`.

```rust
Category {
    title: "Settings",
    pages: settings::PAGES,
},
```

Add `mod settings;` to `crates/chatcn/tests/it/main.rs`. The library already declares `pub mod settings;`.

## Elements

Each source file is under `crates/chatcn/src/settings/`. Its public items are listed in the wiring block. The gallery uses the corresponding filename under `crates/chatcn/src/gallery/settings/`. Scenario tests live in `crates/chatcn/tests/it/settings.rs`.

- `settings_panel.rs` runs `settings_panel_shows_active_pane`. Orientation is caller-selected. Automatic width observation, roving focus, slots, and segmented row support remain.
- `memory_chip.rs` runs `memory_chip_reveals_saved_text`. Status glyph transitions remain.
- `memory_manager.rs` runs `memory_manager_offers_undo_after_delete`. One undo window is kept. Group headers, focus restore and timer pause remain.
- `temporary_chat.rs` runs `temporary_chat_toggles_with_a_press`. Icon tooltip and dashed outline remain.
- `custom_instructions.rs` runs `custom_instructions_marks_suggestion_as_unsaved`. Save is a synchronous notification. Async completion and personality arrow navigation remain.
- `connectors.rs` runs `connectors_shows_connected_account`. The directory filters connected entries. Category filters, provider icons and a More menu remain.
- `knowledge_base.rs` runs `knowledge_base_shows_ready_token_count` and `knowledge_base_checks_file_metadata_before_adding`. File picking is host-owned. The reply checks size and extension before calling Add. Drag preflight remains.
- `usage_meter.rs` runs `usage_meter_warns_before_reaching_limit`. It shows relative time above one day.
- `rate_limit_banner.rs` runs `rate_limit_banner_names_reached_model`. The countdown is hidden from readers. Absolute reset time is not yet rendered.
- `cost_display.rs` runs `cost_display_opens_token_breakdown`. The popover has a windowed text breakdown. Chart palette segments and table roles remain.
- `model_status.rs` runs `model_status_shows_degraded_model`. External navigation is delegated to the app.
- `share_dialog.rs` runs `share_dialog_opens_snapshot`. Share and export results are app-owned. Inline pending and failure states remain.
- `safety_notice.rs` runs `safety_notice_reveals_sensitive_text`. Kind-specific motion needs follow-up.
- `tool_memory.rs` runs `tool_memory_labels_save_tool`. Tool call owns disclosure and lifecycle.
- `agent_permissions_matrix.rs` runs `agent_permissions_matrix_cycles_ask_to_deny`. Cells are virtualized as a list, with keyboard shortcuts per cell. Grid layout, roving focus, positional keys and async save remain.
- `api_keys.rs` runs `api_keys_opens_create_form`. The app supplies the result via reveal and its unique id. Relative status derivation, clipboard-confirmation walkthrough and inline async results remain.
- `key_reveal_once.rs` runs `key_reveal_once_confirms_uncopied_close`. Confirmation focus and overflow for very long secrets need visual verification.
- `billing_overview.rs` runs `billing_overview_announces_payment_failure`. Projection bar, elapsed period display and full localization remain.
- `invoice_table.rs` runs `invoice_table_keeps_past_due_invoice_when_filtered`. Uses windowed rows. Sort order announcements, table roles and full localization remain.
- `usage_breakdown.rs` runs `usage_breakdown_drills_into_model`. Trend sketches and localized number formatting remain. With no pinned date, range ends at the latest recorded day.
- `seat_manager.rs` runs `seat_manager_shows_seat_count`. Invites parse a delimited field. Chips, Enter/backspace handling, confirmation focus and async results remain.
- `spend_limits.rs` runs `spend_limits_warns_when_caps_exceed_budget`. The date forecast and currency-aware edit parsing remain.
- `model_policy.rs` runs `model_policy_shows_provider_terms`. Provider marks and full localization remain.
- `default_models.rs` runs `default_models_flags_blocked_default`. The existing picker has fixed options, so its subtree rebuilds when the option policy changes.
- `audit_log.rs` runs `audit_log_expands_changes`. CSV delivery is delegated to the app. Day sections, change table roles and fully localized labels remain.
- `status_page.rs` runs `status_page_reports_degraded_component`. Responsive reduction to 30 days and chevron motion remain.

## Engine gaps

- The current file-input helper supplies only the presentation. Knowledge base delegates the native picker to the host. Drag-over metadata and pre-drop feedback require a native drop boundary.
- Dialog open state and text input currently bind through signals. Share-dialog and memory-manager bridge external values through watches. Verify owner rejection and external writes during editing.
- The picker accepts fixed option lists. Default models rebuilds the picker when eligibility changes. Verify focus behaviour when workspace policy changes while the popup is open.
