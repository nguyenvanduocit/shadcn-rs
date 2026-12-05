//! Data: the elements of chatcn's Data category, laid out as [`crate::composer`] is. Callers write
//! `chatcn::data::sankey_chart(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

// Shared with other categories (evals, observability) that draw charts and cards the same way.
#[macro_use]
pub(crate) mod parts;

mod ai_spreadsheet;
pub use ai_spreadsheet::{
    AiSheetCell, AiSheetCells, AiSpreadsheet, AiSpreadsheetProps, SheetAddress, SheetCellStatus, SheetColumn,
    SheetFillScope, SheetProgress, SheetPrompt, ai_spreadsheet,
};

mod analysis_notebook;
pub use analysis_notebook::{
    AnalysisCell, AnalysisCellKind, AnalysisNotebook, AnalysisNotebookProps, AnalysisSource, analysis_notebook,
    analysis_stale_cells,
};

pub use parts::{
    ChartCommon, ChartHeadline, DataTone, DataValueFormat, compact, format_amount, format_share, group_number,
};

mod box_plot;
pub use box_plot::{
    BoxPlot, BoxPlotGroup, BoxPlotProps, BoxPlotReference, BoxPlotSort, BoxPlotVariant, BoxPlotView, BoxStats,
    box_plot, box_stats, swarm_offsets,
};

mod candlestick_chart;
pub use candlestick_chart::{
    Candle, CandleEvent, CandlestickChart, CandlestickChartProps, CandlestickVariant, candlestick_chart,
};

mod chart_annotation;
mod chart_spec_editor;
pub use chart_annotation::{
    AnnotatedChart, AnnotatedChartProps, AnnotationKind, AnnotationPoint, ChartAnnotation, LabelPlace, LabelRequest,
    annotated_chart, place_labels,
};
pub use chart_spec_editor::{
    ChartSpec, ChartSpecActions, ChartSpecAggregate, ChartSpecEditor, ChartSpecEditorProps, ChartSpecField,
    ChartSpecFieldKind, ChartSpecRequest, chart_spec_editor, chart_spec_projection,
};

mod cohort_table;
mod column_profile;
pub use cohort_table::{
    Cohort, CohortMetric, CohortTable, CohortTableLabels, CohortTableProps, cohort_average, cohort_table,
};
pub use column_profile::{
    ColumnProfile, ColumnProfileProps, ProfileBucket, ProfileColumn, ProfileStats, ProfileType, column_profile,
    profile_column,
};

mod data_table;
mod forecast_chart;
pub use data_table::{
    DataTable, DataTableColumn, DataTableDensity, DataTableDirection, DataTableKind, DataTableProps, DataTableRow,
    DataTableSort, DataTableWidths, data_table,
};
pub use forecast_chart::{
    ForecastChart, ForecastChartProps, ForecastPoint, ForecastVariant, HistoryPoint, forecast_chart, forecast_total,
    short_date,
};

mod funnel_chart;
pub use funnel_chart::{FunnelChartProps, FunnelStep, FunnelVariant, funnel_chart};

mod heatmap_chart;
pub use heatmap_chart::{HeatmapChartLabels, HeatmapChartProps, HeatmapVariant, heatmap_chart};

mod treemap_chart;
pub use treemap_chart::{
    TreemapChartProps, TreemapColorBy, TreemapGroupBox, TreemapIncrease, TreemapItem, TreemapTile, squarify,
    treemap_chart,
};

mod histogram_chart;
mod insight_card;
pub use histogram_chart::{
    HistogramBin, HistogramChart, HistogramChartProps, HistogramMarker, HistogramTarget, HistogramVariant, MAX_BINS,
    TargetSide, effective_bin_width, histogram_bins, histogram_chart, kernel_density, quantile, round_width,
    round_widths, sorted_values, statistic,
};
pub use insight_card::{InsightCard, InsightCardProps, InsightConfidence, InsightNumber, insight_card};

mod pivot_table;
mod sankey_chart;
pub use pivot_table::{
    PivotAggregate, PivotConfig, PivotField, PivotTable, PivotTableProps, PivotValue, pivot_result, pivot_table,
};
mod nl_to_sql;
mod notebook_cell;
pub use nl_to_sql::{NlToSql, NlToSqlProps, NlToSqlState, NlToSqlTable, nl_to_sql};
pub use notebook_cell::{NotebookCell, NotebookCellProps, NotebookOutput, NotebookStatus, notebook, notebook_cell};
mod sql_result;
pub use sankey_chart::{
    SankeyChartLabels, SankeyChartProps, SankeyFlow, SankeyHit, SankeyLayout, SankeyLink, SankeyLinkColor, SankeyNode,
    SankeyNodeValue, SankeyPlacedLink, SankeyPlacedNode, sankey_chart, sankey_layout,
};
pub use sql_result::{SqlResult, SqlResultError, SqlResultProps, SqlResultState, sql_result, sql_result_to_csv};
