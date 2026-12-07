//! Settings: the elements of chatcn's Settings category, laid out as [`crate::composer`] is.

mod parts;
mod settings_panel;
pub use settings_panel::{SettingsGroup, SettingsPane, SettingsPanelProps, SettingsRow, settings_panel};
mod memory_chip;
pub use memory_chip::{MemoryChipEntry, MemoryChipKind, MemoryChipProps, MemoryChipStatus, memory_chip};
mod memory_manager;
pub use memory_manager::{Memory, MemoryManagerProps, memory_manager};
mod temporary_chat;
pub use temporary_chat::{
    TemporaryChatBannerProps, TemporaryChatBannerVariant, TemporaryChatProps, TemporaryChatToggleVariant,
    temporary_chat, temporary_chat_banner,
};
mod custom_instructions;
pub use custom_instructions::{
    CustomInstructionsProps, InstructionPersonality, InstructionValues, custom_instructions,
};
mod connectors;
pub use connectors::{Connector, ConnectorPermission, ConnectorStatus, ConnectorTool, ConnectorsProps, connectors};
mod knowledge_base;
pub use knowledge_base::{
    KnowledgeBaseProps, KnowledgeFile, KnowledgeFileStatus, KnowledgePickReply, KnowledgeUpload, knowledge_base,
};
mod usage_meter;
pub use usage_meter::{UsageMeterItem, UsageMeterProps, usage_meter};
mod rate_limit_banner;
pub use rate_limit_banner::{RateLimitBannerProps, RateLimitState, RateLimitVariant, rate_limit_banner};
mod cost_display;
pub use cost_display::{CostDisplayProps, CostDisplayVariant, CostLine, CostStat, cost_display, format_cost};
mod model_status;
pub use model_status::{ModelHealth, ModelStatusProps, model_status, model_status_dot};
mod share_dialog;
pub use share_dialog::{ShareDialogProps, ShareFormat, ShareVisibility, share_dialog};
mod safety_notice;
pub use safety_notice::{SafetyAlternative, SafetyNoticeKind, SafetyNoticeProps, safety_notice};
mod tool_memory;
pub use tool_memory::{ToolMemoryAction, ToolMemoryProps, tool_memory};
mod agent_permissions_matrix;
pub use agent_permissions_matrix::{
    AgentPermissionsMatrixLabels, AgentPermissionsMatrixProps, MatrixColumn, MatrixTool, PermissionMatrix,
    agent_permissions_matrix,
};
mod api_keys;
pub use api_keys::{
    ApiKeyCreate, ApiKeyExpiry, ApiKeyRecord, ApiKeyReveal, ApiKeyScope, ApiKeyStatus, ApiKeysLabels, ApiKeysProps,
    api_keys,
};
mod key_reveal_once;
pub use key_reveal_once::{KeyRevealOnceLabels, KeyRevealOnceProps, key_reveal_once};
mod billing_overview;
pub use billing_overview::{
    BillingInvoice, BillingLine, BillingLineKind, BillingOverviewLabels, BillingOverviewProps, BillingPayment,
    BillingPeriod, BillingPlan, BillingPlanStatus, BillingUsage, billing_overview,
};
mod invoice_table;
pub use invoice_table::{Invoice, InvoiceStatus, InvoiceTableLabels, InvoiceTableProps, invoice_table};
mod usage_breakdown;
pub use usage_breakdown::{
    UsageBreakdownLabels, UsageBreakdownProps, UsageDimension, UsageMetric, UsageRecord, usage_breakdown,
};
mod seat_manager;
pub use seat_manager::{SeatManagerLabels, SeatManagerProps, SeatMember, SeatRole, SeatStatus, seat_manager};
mod spend_limits;
pub use spend_limits::{SpendAtCap, SpendLimit, SpendLimitKind, SpendLimitsLabels, SpendLimitsProps, spend_limits};
mod model_policy;
pub use model_policy::{ModelPolicyLabels, ModelPolicyProps, NewModelRule, PolicyProvider, model_policy};
mod default_models;
pub use default_models::{DefaultModelsLabels, DefaultModelsProps, ModelTask, default_models};
mod audit_log;
pub use audit_log::{
    AuditActor, AuditActorKind, AuditCategory, AuditChange, AuditEvent, AuditLogLabels, AuditLogProps, audit_csv,
    audit_log,
};
mod status_page;
pub use status_page::{
    StatusComponent, StatusDay, StatusIncident, StatusPageLabels, StatusPageProps, StatusUpdate, status_page,
};
