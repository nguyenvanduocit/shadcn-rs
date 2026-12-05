//! Data pages. One `pub mod` and one `PAGES` line per element.

use gui::prelude::*;
use gui::{Div, div};

use super::Page;

pub mod ai_spreadsheet;
pub mod analysis_notebook;
pub mod box_plot;
pub mod chart_annotation;
pub mod chart_spec_editor;
pub mod charts;
pub mod column_profile;
pub mod data_table;
pub mod forecast_chart;
pub mod histogram_chart;
pub mod insight_card;
pub mod nl_to_sql;
pub mod notebook_cell;
pub mod pivot_table;
pub mod sankey_chart;
pub mod sql_result;

/// A column with `gap` between its children.
pub(crate) fn stack(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("sankey-chart", sankey_chart::render, sankey_chart::script),
    Page::new("heatmap-chart", charts::heatmap_render, charts::heatmap_script),
    Page::new("treemap-chart", charts::treemap_render, charts::treemap_script),
    Page::new("cohort-table", charts::cohort_render, charts::cohort_script),
    Page::new("funnel-chart", charts::funnel_render, charts::funnel_script),
    Page::new(
        "candlestick-chart",
        charts::candlestick_render,
        charts::candlestick_script,
    ),
    Page::new("histogram-chart", histogram_chart::render, histogram_chart::script),
    Page::new("box-plot", box_plot::render, box_plot::script),
    Page::new("chart-annotation", chart_annotation::render, chart_annotation::script),
    Page::new("forecast-chart", forecast_chart::render, forecast_chart::script),
    Page::new("data-table", data_table::render, data_table::script),
    Page::new("sql-result", sql_result::render, sql_result::script),
    Page::new("notebook-cell", notebook_cell::render, notebook_cell::script),
    Page::new(
        "analysis-notebook",
        analysis_notebook::render,
        analysis_notebook::script,
    ),
    Page::new("nl-to-sql", nl_to_sql::render, nl_to_sql::script),
    Page::new("column-profile", column_profile::render, column_profile::script),
    Page::new("pivot-table", pivot_table::render, pivot_table::script),
    Page::new("ai-spreadsheet", ai_spreadsheet::render, ai_spreadsheet::script),
    Page::new("insight-card", insight_card::render, insight_card::script),
    Page::new(
        "chart-spec-editor",
        chart_spec_editor::render,
        chart_spec_editor::script,
    ),
];
