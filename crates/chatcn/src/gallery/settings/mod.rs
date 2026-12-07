//! Settings gallery pages.
use super::Page;
pub mod agent_permissions_matrix;
pub mod api_keys;
pub mod audit_log;
pub mod billing_overview;
pub mod connectors;
pub mod cost_display;
pub mod custom_instructions;
pub mod default_models;
pub mod invoice_table;
pub mod key_reveal_once;
pub mod knowledge_base;
pub mod memory_chip;
pub mod memory_manager;
pub mod model_policy;
pub mod model_status;
pub mod rate_limit_banner;
pub mod safety_notice;
pub mod seat_manager;
pub mod settings_panel;
pub mod share_dialog;
pub mod spend_limits;
pub mod status_page;
pub mod temporary_chat;
pub mod tool_memory;
pub mod usage_breakdown;
pub mod usage_meter;

/// The Settings pages.
pub const PAGES: &[Page] = &[
    Page::new("settings-panel", settings_panel::render, settings_panel::script),
    Page::new("memory-chip", memory_chip::render, memory_chip::script),
    Page::new("memory-manager", memory_manager::render, memory_manager::script),
    Page::new("temporary-chat", temporary_chat::render, temporary_chat::script),
    Page::new(
        "custom-instructions",
        custom_instructions::render,
        custom_instructions::script,
    ),
    Page::new("connectors", connectors::render, connectors::script),
    Page::new("knowledge-base", knowledge_base::render, knowledge_base::script),
    Page::new("usage-meter", usage_meter::render, usage_meter::script),
    Page::new(
        "rate-limit-banner",
        rate_limit_banner::render,
        rate_limit_banner::script,
    ),
    Page::new("cost-display", cost_display::render, cost_display::script),
    Page::new("model-status", model_status::render, model_status::script),
    Page::new("share-dialog", share_dialog::render, share_dialog::script),
    Page::new("safety-notice", safety_notice::render, safety_notice::script),
    Page::new("tool-memory", tool_memory::render, tool_memory::script),
    Page::new(
        "agent-permissions-matrix",
        agent_permissions_matrix::render,
        agent_permissions_matrix::script,
    ),
    Page::new("api-keys", api_keys::render, api_keys::script),
    Page::new("key-reveal-once", key_reveal_once::render, key_reveal_once::script),
    Page::new("billing-overview", billing_overview::render, billing_overview::script),
    Page::new("invoice-table", invoice_table::render, invoice_table::script),
    Page::new("usage-breakdown", usage_breakdown::render, usage_breakdown::script),
    Page::new("seat-manager", seat_manager::render, seat_manager::script),
    Page::new("spend-limits", spend_limits::render, spend_limits::script),
    Page::new("model-policy", model_policy::render, model_policy::script),
    Page::new("default-models", default_models::render, default_models::script),
    Page::new("audit-log", audit_log::render, audit_log::script),
    Page::new("status-page", status_page::render, status_page::script),
];
