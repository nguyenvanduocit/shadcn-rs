//! Observability: the elements of chatcn's Observability category, laid out as [`crate::composer`] is. Callers write
//! `chatcn::observability::trace_waterfall(...)`.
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

mod model_routing_flow;
pub(crate) mod parts;
mod stack;
pub use model_routing_flow::{ModelRoutingFlowProps, RoutingFlow, model_routing_flow};
mod graph_state_viewer;
pub use graph_state_viewer::{GraphStateEdge, GraphStateNode, GraphStateViewerProps, graph_state_viewer};
mod checkpoint_travel;
pub use checkpoint_travel::{Checkpoint, CheckpointFork, CheckpointTravel, CheckpointTravelProps, checkpoint_travel};
mod traces_to_dataset;
pub use traces_to_dataset::{
    DatasetAdd, DatasetCase, DatasetMapping, DatasetTrace, TracesToDatasetProps, traces_to_dataset,
};
mod trace_waterfall;
pub use trace_waterfall::{TraceWaterfall, TraceWaterfallProps, WaterfallColumns, WaterfallLabels, trace_waterfall};
mod span_detail;
pub use span_detail::{SpanDetail, SpanDetailProps, SpanDetailTab, SpanDetailVariant, SpanDetailView, span_detail};
mod trace_graph;
pub use trace_graph::{TraceGraph, TraceGraphMode, TraceGraphProps, trace_graph};
mod run_scrubber;
pub use run_scrubber::{RunScrubber, RunScrubberProps, run_scrubber};
mod run_replay;
pub use run_replay::{ReplaySpeed, RunReplay, RunReplayProps, run_replay};
mod run_diff;
pub use run_diff::{RunDiff, RunDiffProps, RunDiffRun, run_diff};
mod log_tail;
pub use log_tail::{LogLevel, LogLine, LogStatus, LogTail, LogTailProps, log_tail};
mod error_groups;
pub use error_groups::{
    ErrorEvent, ErrorGroup, ErrorGroupSort, ErrorGroupStatus, ErrorGroups, ErrorGroupsProps, ErrorSample, error_groups,
    error_signature, group_errors,
};
mod guardrail_log;
pub use guardrail_log::{
    GuardrailAction, GuardrailDirection, GuardrailEntry, GuardrailFilter, GuardrailLog, GuardrailLogProps,
    GuardrailOverride, guardrail_log,
};
mod trigger_builder;
pub use trigger_builder::{
    TriggerAgent, TriggerBuilder, TriggerBuilderProps, TriggerEventType, TriggerField, TriggerFilter, TriggerOperator,
    TriggerRule, evaluate_filter, render_input, trigger_builder,
};

mod uptime_strip;
pub use uptime_strip::{UptimeDay, UptimeStatus, UptimeStripProps, UptimeVariant, uptime_strip};
mod budget_guard;
pub use budget_guard::{BudgetGuard, BudgetGuardProps, BudgetState, budget_guard};
mod latency_histogram;
pub use latency_histogram::{LatencyHistogramProps, LatencySample, LatencyVariant, latency_histogram};
mod cost_explorer;
pub use cost_explorer::{
    CostDimension, CostExplorer, CostExplorerProps, CostGroup, CostRecord, CostVariant, cost_explorer,
};
mod token_breakdown_chart;
pub use token_breakdown_chart::{
    TokenBreakdownChartProps, TokenKind, TokenLayout, TokenUsage, TokenVariant, token_breakdown_chart,
};

pub use parts::{
    KeyframeKind, RunKeyframe, RunStep, RunStepKind, RunStepStatus, SpanError, SpanEvent, SpanKind, SpanRequest,
    SpanRow, SpanScore, SpanStatus, SpanTokens, TraceSpan, format_span_ms, format_usd, keyframes_from_steps, span_rows,
    step_at,
};
