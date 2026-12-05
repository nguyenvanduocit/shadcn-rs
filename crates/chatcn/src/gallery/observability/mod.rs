//! Observability pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod budget_guard;
/// Saved-state branches and fork actions.
pub mod checkpoint_travel;
pub mod cost_explorer;
/// Repeated errors and trace samples.
pub mod error_groups;
/// A state graph with a repeated transition.
pub mod graph_state_viewer;
/// Captured text and operator overrides.
pub mod guardrail_log;
pub mod latency_histogram;
/// A windowed log stream.
pub mod log_tail;
/// Request routing through models and outcomes.
pub mod model_routing_flow;
/// A side-by-side comparison of recordings.
pub mod run_diff;
/// Playback of a recorded run.
pub mod run_replay;
/// Timeline markers and seeking.
pub mod run_scrubber;
/// Payload and score inspection.
pub mod span_detail;
pub mod token_breakdown_chart;
/// Aggregated and expanded span graphs.
pub mod trace_graph;
/// Span timelines and nesting.
pub mod trace_waterfall;
/// Evaluation case mapping.
pub mod traces_to_dataset;
/// Trigger conditions and test events.
pub mod trigger_builder;
pub mod uptime_strip;

/// A label over its example.
pub(crate) fn labelled(label: &'static str, body: impl gui::IntoElement) -> gui::Div {
    use gui::prelude::*;
    let c = crate::theme::use_chatcn();
    gui::div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .min_width(0.0)
        .child(
            gui::text(label)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_muted),
        )
        .child(body)
}

/// A steady wobble in 0..1 for sample `i` of series `seed`: the pages' data, the same every run.
pub(crate) fn wobble(seed: u32, i: u32) -> f64 {
    let mut x = seed.wrapping_mul(0x9e37_79b9) ^ i.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    f64::from(x % 10_000) / 10_000.0
}

/// A sample figure as a count (rounded; below 0 is 0).
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "sample data: finite, rounded, the cast saturates"
)]
pub(crate) fn count(v: f64) -> u64 {
    v.max(0.0).round() as u64
}

/// The ISO date `n` days after 2026-08-01 (the pages' calendar; no month here has more than 31 days).
pub(crate) fn day_after_aug_1(n: u32) -> String {
    const MONTHS: [(u32, u32); 5] = [(8, 31), (9, 30), (10, 31), (11, 30), (12, 31)];
    let mut left = n;
    for (m, len) in MONTHS {
        if left < len {
            return format!("2026-{m:02}-{:02}", left.saturating_add(1));
        }
        left = left.saturating_sub(len);
    }
    "2026-12-31".to_owned()
}

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("trigger-builder", trigger_builder::render, trigger_builder::script),
    Page::new(
        "model-routing-flow",
        model_routing_flow::render,
        model_routing_flow::script,
    ),
    Page::new(
        "graph-state-viewer",
        graph_state_viewer::render,
        graph_state_viewer::script,
    ),
    Page::new(
        "checkpoint-travel",
        checkpoint_travel::render,
        checkpoint_travel::script,
    ),
    Page::new(
        "traces-to-dataset",
        traces_to_dataset::render,
        traces_to_dataset::script,
    ),
    Page::new("trace-waterfall", trace_waterfall::render, trace_waterfall::script),
    Page::new("span-detail", span_detail::render, span_detail::script),
    Page::new("trace-graph", trace_graph::render, trace_graph::script),
    Page::new("run-scrubber", run_scrubber::render, run_scrubber::script),
    Page::new("run-replay", run_replay::render, run_replay::script),
    Page::new("run-diff", run_diff::render, run_diff::script),
    Page::new("log-tail", log_tail::render, log_tail::script),
    Page::new("error-groups", error_groups::render, error_groups::script),
    Page::new("guardrail-log", guardrail_log::render, guardrail_log::script),
    Page::new("uptime-strip", uptime_strip::render, uptime_strip::script),
    Page::new("budget-guard", budget_guard::render, budget_guard::script),
    Page::new(
        "latency-histogram",
        latency_histogram::render,
        latency_histogram::script,
    ),
    Page::new("cost-explorer", cost_explorer::render, cost_explorer::script),
    Page::new(
        "token-breakdown-chart",
        token_breakdown_chart::render,
        token_breakdown_chart::script,
    ),
];
