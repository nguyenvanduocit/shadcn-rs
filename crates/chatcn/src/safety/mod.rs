//! Safety: the elements of chatcn's Safety category, laid out as [`crate::composer`] is. Callers write
//! `chatcn::safety::risk_badge(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

// The four setters of a value an element keeps or its caller keeps (`gui::Bind`), on an element builder whose
// field `$field` holds the `Bind`.
macro_rules! bind_setters {
    ($field:ident: $ty:ty, $model:ident, $value:ident, $default:ident, $change:ident) => {
        #[doc = concat!("The ", stringify!($field), " is the caller's, both ways.")]
        pub fn $model(mut self, model: impl Into<gui::Model<$ty>>) -> Self {
            self.$field = self.$field.with_model(model);
            self
        }

        #[doc = concat!("The ", stringify!($field), " is the caller's, shown as given; a change is only told.")]
        pub fn $value<M>(mut self, value: impl gui::value::IntoValue<$ty, M>) -> Self {
            self.$field = self.$field.with_value(value);
            self
        }

        #[doc = concat!("The ", stringify!($field), " starts at `value`, kept by the element.")]
        pub fn $default(mut self, value: $ty) -> Self {
            self.$field = self.$field.with_default(value);
            self
        }

        #[doc = concat!("Hears every change of the ", stringify!($field), ".")]
        pub fn $change(mut self, f: impl Fn($ty) + 'static) -> Self {
            self.$field = self.$field.on_change(gui::Callback::new(f));
            self
        }
    };
}

mod glyphs;
mod parts;
pub use parts::Reply;
mod risk_badge;
pub use risk_badge::{
    DRAIN_MS, RiskBadge, RiskBadgeProps, RiskBadgeVariant, RiskFactor, RiskGateLabels, RiskGateProps, RiskGateStatus,
    RiskLevel, RiskMeterProps, RiskSize, marker_at, risk_badge, risk_gate, risk_meter,
};
mod undo_window;
pub use undo_window::{UndoReply, UndoSize, UndoState, UndoVariant, UndoWindowProps, seconds_left, undo_window};
mod stop_all;
pub use stop_all::{
    KeptChange, RunningAgent, StopAllLabels, StopAllPhase, StopAllProps, StopAllResult, StopAllSize, StopAllVariant,
    StopReply, stop_all,
};
mod access_scope;
pub use access_scope::{
    AccessScope, AccessScopeProps, AccessScopeSize, Grant, Reach, RevokeReply, access_scope, reach_summary,
};
mod why_card;
pub use why_card::{
    WhyCard, WhyCardProps, WhyEvidence, WhyInstruction, WhyLabels, WhyRule, WhySize, WhyVariant, why_card,
};
mod refusal_message;
pub use refusal_message::{
    AlternativeReply, RefusalAlternative, RefusalMessageProps, RefusalPartial, RefusalVariant, refusal_message,
};
mod content_gate;
pub use content_gate::{
    ContentGate, ContentGateLabels, ContentGateProps, ContentGateSize, ContentGateState, REVEAL, content_gate,
};
mod ai_label;
pub use ai_label::{
    AiAttribution, AiAttributionProps, AiAuthor, AiDetails, AiKind, AiLabelProps, AiSegment, AiSize, ai_attribution,
    ai_label, model_share, split_percent,
};
mod pii_chip;
pub use pii_chip::{
    PiiChip, PiiChipProps, PiiDecision, PiiItem, PiiKind, PiiLabels, PiiProvider, PiiProviderProps, PiiStatus,
    PiiSummaryProps, decide, kinds_line, pii_chip, pii_provider, pii_summary, status_of,
};
mod report_dialog;
pub use report_dialog::{
    ReportCategory, ReportDialog, ReportDialogProps, ReportReceipt, ReportReply, ReportRequest, clamp_note,
    default_categories, report_dialog,
};
