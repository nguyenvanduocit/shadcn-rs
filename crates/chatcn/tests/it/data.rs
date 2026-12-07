//! Scenario tests of the Data elements: what each page promises, plain and under `GUI_COLD_CHECK=1`.

use crate::support;
use support::*;

use std::cell::OnceCell;
use std::rc::Rc;

use chatcn::data::*;
use gui::{NamedKey, Signal};

type PivotSlot = Rc<OnceCell<Signal<PivotConfig>>>;

/// A pivot over fields `region` and `plan` whose placements the test holds, starting at `start`.
fn pivot_rig(start: PivotConfig) -> (gui::Scenario, PivotSlot) {
    let config: PivotSlot = Rc::new(OnceCell::new());
    let saved = config.clone();
    let s = mount(move || {
        let value = *saved.get_or_init(|| Signal::new(start));
        pivot_table(PivotTableProps::default().fields(vec![PivotField::new("region"), PivotField::new("plan")]))
            .value(value)
    });
    (s, config)
}

fn placed(s: &mut gui::Scenario, config: &PivotSlot) -> PivotConfig {
    s.read(|| config.get().map(|value| value.get())).unwrap_or_default()
}

#[test]
fn pivot_keyboard_grab_survives_moving_the_field_between_placements() {
    let (mut s, config) = pivot_rig(PivotConfig::default());
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Space);
    assert_eq!(placed(&mut s, &config).columns, vec!["region".to_owned()]);
}

#[test]
fn pivot_up_and_down_change_the_well_of_a_held_field_and_enter_picks_up_too() {
    let (mut s, config) = pivot_rig(PivotConfig::default());
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        placed(&mut s, &config).rows,
        vec!["region".to_owned()],
        "Down moves Fields → Rows"
    );
    // Fields holds `plan`, then Rows holds `region`: the second stop is `region`.
    let (mut s, config) = pivot_rig(PivotConfig::default().rows(vec!["region".into()]));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    press(&mut s, NamedKey::ArrowUp);
    press(&mut s, NamedKey::Space);
    let after = placed(&mut s, &config);
    assert!(
        after.rows.is_empty() && after.columns.is_empty(),
        "Up moves Rows → Fields: {after:?}"
    );
}

#[test]
fn pivot_left_and_right_reorder_a_held_field_inside_its_well() {
    let start = PivotConfig::default().rows(vec!["region".into(), "plan".into()]);
    let (mut s, config) = pivot_rig(start);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::Space);
    assert_eq!(
        placed(&mut s, &config).rows,
        vec!["plan".to_owned(), "region".to_owned()]
    );
}

#[test]
fn pivot_escape_puts_a_held_field_back_where_it_was() {
    let (mut s, config) = pivot_rig(PivotConfig::default());
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Escape);
    assert_eq!(placed(&mut s, &config), PivotConfig::default());
}

#[test]
fn pivot_delete_returns_a_placed_field_to_fields() {
    let (mut s, config) = pivot_rig(PivotConfig::default().rows(vec!["region".into()]));
    // Fields holds `plan` (Delete there does nothing), then Rows holds `region`.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Delete);
    assert_eq!(
        placed(&mut s, &config).rows,
        vec!["region".to_owned()],
        "an unplaced field stays"
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Delete);
    assert!(placed(&mut s, &config).rows.is_empty());
}

#[test]
fn pivot_a_dimension_in_values_counts_distinct_values() {
    let props = PivotTableProps::default()
        .fields(vec![PivotField::new("customer")])
        .data(vec![
            serde_json::json!({"customer":"a"}),
            serde_json::json!({"customer":"a"}),
            serde_json::json!({"customer":"b"}),
        ]);
    let config = PivotConfig::default().values(vec![PivotValue::new("customer", PivotAggregate::Count)]);
    let result = pivot_result(&props, &config);
    assert_eq!(
        result
            .rows
            .first()
            .and_then(|row| row.cells.get("0"))
            .and_then(serde_json::Value::as_u64),
        Some(2)
    );
}

#[test]
fn pivot_numeric_groups_sort_by_value_and_keep_their_row_ids() {
    let records = |months: &[u64]| -> Vec<serde_json::Value> {
        months.iter().map(|m| serde_json::json!({"month": m, "n": 1})).collect()
    };
    let props = |months: &[u64]| {
        PivotTableProps::default()
            .fields(vec![PivotField::new("month"), PivotField::new("n").numeric(true)])
            .data(records(months))
    };
    let by_column = PivotConfig::default()
        .columns(vec!["month".into()])
        .values(vec![PivotValue::new("n", PivotAggregate::Sum)]);
    let heads: Vec<String> = pivot_result(&props(&[10, 9]), &by_column)
        .columns
        .iter()
        .map(|c| c.header.clone())
        .collect();
    assert_eq!(heads, vec!["Group", "9 · Sum n", "10 · Sum n"]);
    let by_row = PivotConfig::default()
        .rows(vec!["month".into()])
        .values(vec![PivotValue::new("n", PivotAggregate::Sum)]);
    let id_of = |months: &[u64], label: &str| {
        pivot_result(&props(months), &by_row)
            .rows
            .iter()
            .find(|r| r.cells.get("group").and_then(serde_json::Value::as_str) == Some(label))
            .map(|r| r.id)
    };
    let groups: Vec<String> = pivot_result(&props(&[10, 9]), &by_row)
        .rows
        .iter()
        .filter_map(|r| {
            r.cells
                .get("group")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .collect();
    assert_eq!(groups, vec!["Total", "9", "10"]);
    assert_eq!(
        id_of(&[9, 10], "10"),
        id_of(&[1, 9, 10], "10"),
        "a new group does not move another's id"
    );
}

#[test]
fn chart_spec_editor_draws_a_keyboard_readable_scatter_plot() {
    let mut s = mount(|| {
        chart_spec_editor(ChartSpecEditorProps::default().data(vec![
            serde_json::json!({"duration":10,"orders":3}),
            serde_json::json!({"duration":20,"orders":6}),
        ]))
        .default_spec(ChartSpec::new("duration", "orders").scatter(true))
    });
    assert!(has(&s, "chart-spec-editor-scatter"));
    tab_to(&mut s, "chart-spec-editor-scatter");
    press(&mut s, NamedKey::End);
    assert!(shows(&s, "20 · orders · 6"));
}

#[test]
fn ai_spreadsheet_only_mounts_its_row_window() {
    let rows = (0..5_000_u64)
        .map(|i| DataTableRow::new(i, serde_json::json!({"x": format!("Item {i:04}")})))
        .collect::<Vec<_>>();
    let mut s = mount(move || {
        ai_spreadsheet(
            AiSpreadsheetProps::default()
                .columns(vec![SheetColumn::new(DataTableColumn::new("x", "Item"))])
                .rows(rows)
                .max_height(160.0),
        )
    });
    assert!(shows(&s, "Item 0000"));
    assert!(!shows(&s, "Item 4999"));
    assert!(count(&s, "ai-spreadsheet-cell") < 50);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    let focused = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focused, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    let active = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == gui::Role::Grid)
        .and_then(|(_, node)| node.active_descendant());
    assert!(active.is_some());
}

#[test]
fn insight_card_only_mounts_the_query_while_disclosed() {
    let mut s = mount(|| {
        insight_card(
            InsightCardProps::default()
                .title("Orders rose".into())
                .confidence(InsightConfidence::Low)
                .query(Some("SELECT count(*) FROM orders".into())),
        )
    });
    assert!(!has(&s, "insight-card-source"));
    click(&mut s, "insight-card-query");
    assert!(has(&s, "insight-card-source"));
    click(&mut s, "insight-card-query");
    assert!(!has(&s, "insight-card-source"));
}

#[test]
fn chart_spec_editor_aggregates_the_selected_measure() {
    let props = ChartSpecEditorProps::default().data(vec![
        serde_json::json!({"week":"W1","orders":10}),
        serde_json::json!({"week":"W1","orders":18}),
        serde_json::json!({"week":"W2","orders":6}),
    ]);
    let spec = ChartSpec::new("week", "orders").aggregate(ChartSpecAggregate::Mean);
    let plot = chart_spec_projection(&props, &spec);
    assert_eq!(
        plot.data.first().and_then(|p| p.values.first().copied()).flatten(),
        Some(14.0)
    );
    let mut s = mount(move || chart_spec_editor(props).default_spec(spec));
    click(&mut s, "chart-spec-editor-control");
    assert!(shows(&s, "Type · Line"));
}

#[test]
fn chart_spec_editor_ignores_agent_answers_for_a_previous_spec() {
    let actions = Rc::new(OnceCell::new());
    let expected = actions.clone();
    let reply = Rc::new(OnceCell::new());
    let received = reply.clone();
    let mut s = mount(move || {
        chart_spec_editor(ChartSpecEditorProps::default().fields(vec![
            ChartSpecField::new("week", ChartSpecFieldKind::Temporal),
            ChartSpecField::new("orders", ChartSpecFieldKind::Quantitative),
        ]))
        .default_spec(ChartSpec::new("week", "orders"))
        .on_actions(move |actions| {
            let _stored = expected.set(actions);
        })
        .on_ask(move |request| {
            let _stored = received.set(request);
        })
    });
    act(&mut s, || {
        if let Some(actions) = actions.get() {
            actions.ask("Show an area chart");
        }
    });
    assert!(reply.get().is_some());
    click(&mut s, "chart-spec-editor-control");
    act(&mut s, || {
        if let Some(request) = reply.get().cloned() {
            let new = request.current.clone().kind(chatcn::generative_ui::ChartType::Area);
            request.finish(Ok(new));
        }
    });
    assert!(shows(&s, "Type · Line"));
}

#[test]
fn sql_result_opens_a_full_long_value_from_the_windowed_row() {
    let mut s = mount(|| {
        sql_result(
            SqlResultProps::default()
                .truncate_after(Some(8))
                .rows(vec![DataTableRow::new(
                    17,
                    serde_json::json!({"note":"Long cell contents that should remain intact"}),
                )]),
        )
    });
    assert!(!shows(&s, "Long cell contents that should remain intact"));
    click(&mut s, "data-table-full-cell");
    assert!(shows(&s, "Long cell contents that should remain intact"));
    press(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Long cell contents that should remain intact"));
}

#[test]
fn pivot_table_recomputes_the_weighted_average_and_preserves_empty_cells() {
    let props = PivotTableProps::default().data(vec![
        serde_json::json!({"group":"A","period":"Q1","amount":2}),
        serde_json::json!({"group":"A","period":"Q1","amount":10}),
        serde_json::json!({"group":"B","period":"Q1","amount":12}),
        serde_json::json!({"group":"B","period":"Q2","amount":8}),
    ]);
    let config = PivotConfig::default()
        .rows(vec!["group".into()])
        .columns(vec!["period".into()])
        .values(vec![PivotValue::new("amount", PivotAggregate::Average)]);
    let result = pivot_result(&props, &config);
    assert_eq!(
        result
            .rows
            .first()
            .and_then(|row| row.cells.get("0"))
            .and_then(serde_json::Value::as_f64),
        Some(8.0)
    );
    assert_eq!(
        result.rows.get(1).and_then(|row| row.cells.get("1")),
        Some(&serde_json::Value::Null)
    );
    let s = mount(move || pivot_table(props).default_value(config));
    assert!(shows(&s, "8.00"));
}

#[test]
fn nl_to_sql_applies_the_suggested_fix_to_the_statement_it_runs() {
    let seen = Rc::new(OnceCell::new());
    let record = seen.clone();
    let mut s = mount(move || {
        nl_to_sql(
            NlToSqlProps::default()
                .state(NlToSqlState::Error)
                .fix(Some("SELECT repaired".into())),
        )
        .default_sql("SELECT invalid")
        .on_run(move |sql| {
            let _recorded = record.set(sql);
        })
    });
    click(&mut s, "nl-to-sql-apply-fix");
    click(&mut s, "nl-to-sql-run");
    assert_eq!(seen.get().map(String::as_str), Some("SELECT repaired"));
}

#[test]
fn nl_to_sql_does_not_apply_a_late_repair_to_an_edited_draft() {
    let model = Rc::new(OnceCell::new());
    let live = model.clone();
    let mut s = mount(move || {
        let props = Signal::new(NlToSqlProps::default());
        let sql = Signal::new("SELECT invalid".to_owned());
        live.get_or_init(|| (props, sql));
        nl_to_sql(props).sql(sql).on_run(|_| {})
    });
    let (props, sql) = model.get().copied().expect("mounted SQL model");
    click(&mut s, "nl-to-sql-run");
    act(&mut s, || sql.set("SELECT updated".into()));
    act(&mut s, || {
        props.update(|p| p.error = Some(SqlResultError::new("Unknown column")));
    });
    act(&mut s, || {
        props.update(|p| {
            p.state = NlToSqlState::Error;
            p.fix = Some("SELECT repaired".into());
        });
    });
    click(&mut s, "nl-to-sql-apply-fix");
    assert_eq!(s.read(|| sql.get()), "SELECT updated");
    assert!(shows(&s, "Unknown column"));
    act(&mut s, || sql.set("SELECT invalid".into()));
    click(&mut s, "nl-to-sql-apply-fix");
    assert_eq!(
        s.read(|| sql.get()),
        "SELECT invalid",
        "restoring the text creates a new edit revision",
    );
}

#[test]
fn column_profile_counts_nulls_and_proposes_conversion_only_above_threshold() {
    let mut values = vec![serde_json::json!("2024-02-29"); 9];
    values.extend([serde_json::json!("2025-02-29"), serde_json::Value::Null]);
    let column = ProfileColumn::new("dates").values(values.clone());
    assert_eq!(profile_column(&column).conversion, Some((ProfileType::Date, 1)));
    assert_eq!(profile_column(&column).nulls, 1);
    values.push(serde_json::json!("invalid"));
    assert_eq!(
        profile_column(&ProfileColumn::new("bad dates").values(values)).conversion,
        None
    );
    let s = mount(move || column_profile(ColumnProfileProps::default().columns(vec![column])).on_fix_type(|_, _| {}));
    assert!(shows(&s, "Convert to Date (1 invalid)"));
}

#[test]
fn analysis_notebook_propagates_staleness_until_a_name_is_redefined() {
    let cells = vec![
        AnalysisCell::new("load", AnalysisCellKind::Code)
            .reads(vec!["source".into()])
            .defines(vec!["total".into()])
            .ran_with([("source".into(), 1)].into()),
        AnalysisCell::new("note", AnalysisCellKind::Note).reads(vec!["total".into()]),
        AnalysisCell::new("replace", AnalysisCellKind::Code).defines(vec!["total".into()]),
        AnalysisCell::new("new-note", AnalysisCellKind::Note).reads(vec!["total".into()]),
    ];
    let stale = analysis_stale_cells(&cells, &[AnalysisSource::new("source", 2)]);
    assert_eq!(
        stale.into_iter().map(|(id, _)| id).collect::<Vec<_>>(),
        ["load", "note"]
    );
    let s = mount(move || {
        analysis_notebook(
            AnalysisNotebookProps::default()
                .cells(cells)
                .sources(vec![AnalysisSource::new("source", 2)]),
        )
    });
    assert!(shows(&s, "2 stale cells"));
}

#[test]
fn notebook_cell_joins_stream_chunks_and_removes_collapsed_output() {
    let mut s = mount(|| {
        notebook_cell(NotebookCellProps::default().outputs(vec![
            NotebookOutput::Stream {
                stderr: false,
                text: "Orders: ".into(),
            },
            NotebookOutput::Stream {
                stderr: false,
                text: "128".into(),
            },
        ]))
    });
    assert!(shows(&s, "Orders: 128"));
    click(&mut s, "notebook-cell-output-toggle");
    assert!(!has(&s, "notebook-cell-output"));
    click(&mut s, "notebook-cell-output-toggle");
    assert!(shows(&s, "Orders: 128"));
}

#[test]
fn sql_result_exports_both_row_shapes_and_preserves_csv_escaping() {
    let props = SqlResultProps::default()
        .columns(vec![
            DataTableColumn::new("name", "Name"),
            DataTableColumn::new("value", "Value"),
        ])
        .rows(vec![
            DataTableRow::new(1, serde_json::json!(["A,\"B\"", null])),
            DataTableRow::new(2, serde_json::json!({"name": "Line\nTwo", "value": 12})),
        ]);
    assert_eq!(
        sql_result_to_csv(&props),
        "Name,Value\r\n\"A,\"\"B\"\"\",\r\n\"Line\nTwo\",12\r\n"
    );
    let s = mount(move || sql_result(props));
    assert!(shows(&s, "Query returned 2 rows"));
    assert!(shows(&s, "NULL"));
}

#[test]
fn data_table_selects_all_and_clears_through_the_header() {
    let mut s = mount(|| {
        data_table(
            DataTableProps::default()
                .selectable(true)
                .columns(vec![DataTableColumn::new("name", "Name")])
                .rows(vec![
                    DataTableRow::new(20, serde_json::json!({"name":"A"})),
                    DataTableRow::new(43, serde_json::json!({"name":"B"})),
                ]),
        )
    });
    click(&mut s, "data-table-select-all");
    assert!(shows(&s, "2 selected"));
    click(&mut s, "data-table-clear-selection");
    assert!(!shows(&s, "2 selected"));
}

#[test]
fn data_table_mounts_only_the_visible_windows_of_rows() {
    let rows = Rc::new(
        (0..5_000_u64)
            .map(|i| DataTableRow::new(i, serde_json::json!({"name": format!("Row {i:04}")})))
            .collect::<Vec<_>>(),
    );
    let mut s = mount(move || {
        data_table(
            DataTableProps::default()
                .columns(vec![DataTableColumn::new("name", "Name")])
                .rows(rows)
                .max_height(160.0),
        )
    });
    assert!(shows(&s, "Row 0000"));
    assert!(!shows(&s, "Row 4999"));
    assert!(count(&s, "table-row") < 50);
    click(&mut s, "data-table-sort");
    click(&mut s, "data-table-sort");
    assert!(shows(&s, "Row 4999"));
}

#[test]
fn data_table_resizes_and_resets_a_column_by_key() {
    let slot = Rc::new(OnceCell::new());
    let saved = slot.clone();
    let mut s = mount(move || {
        let widths = Signal::new(DataTableWidths::new());
        saved.get_or_init(|| widths);
        data_table(DataTableProps::default().columns(vec![DataTableColumn::new("name", "Name")])).column_widths(widths)
    });
    let focused = (0..5).any(|_| {
        press(&mut s, NamedKey::Tab);
        focused_role(&mut s).as_deref() == Some("Splitter")
    });
    assert!(focused);
    press(&mut s, NamedKey::ArrowRight);
    let width =
        |s: &mut gui::Scenario| s.read(|| slot.get().and_then(|widths| widths.with(|w| w.get("name").copied())));
    assert_eq!(width(&mut s), Some(160.0));
    press(&mut s, NamedKey::Home);
    assert_eq!(width(&mut s), Some(72.0));
    press(&mut s, NamedKey::Enter);
    assert_eq!(width(&mut s), None);
}

fn tenths() -> Vec<f64> {
    (0..=100_u32).map(|i| f64::from(i) / 10.0).collect()
}

#[test]
fn histogram_a_width_past_the_bin_cap_widens_instead_of_piling_into_the_last_bin() {
    let values = tenths();
    let bins = histogram_bins(&values, 0.001);
    assert!(bins.len() <= MAX_BINS, "{} bins", bins.len());
    assert_eq!(bins.iter().map(|b| b.count).sum::<usize>(), values.len());
    assert!(
        bins.iter().all(|b| b.count <= 1),
        "values 0.1 apart never share a widened bin"
    );
    assert_eq!(
        bins.last().map(|b| b.count),
        Some(1),
        "the last bin holds only the maximum"
    );
    let w = effective_bin_width(&values, 0.001);
    assert!(
        w > 0.001 && (w / 0.001 - (w / 0.001).round()).abs() < 1e-6,
        "a whole multiple: {w}"
    );
}

#[test]
fn histogram_mounted_with_a_fine_width_reads_true_counts() {
    let mut s =
        mount(|| histogram_chart(HistogramChartProps::default().values(tenths())).bin_width(Signal::new(Some(0.001))));
    tab_to(&mut s, "histogram");
    press(&mut s, NamedKey::End);
    let readout = texts(&s)
        .into_iter()
        .find(|t| t.contains(" values, "))
        .unwrap_or_default();
    assert!(readout.contains(": 1 values"), "{readout}");
}

#[test]
fn histogram_table_uses_the_chosen_bin_width() {
    let s = mount(|| {
        histogram_chart(HistogramChartProps::default().values(vec![0.5, 1.5, 2.5, 3.5]))
            .bin_width(Signal::new(Some(10.0)))
    });
    let table = text_in(&s, "histogram-chart-sr-table").unwrap_or_default();
    assert!(table.contains("4 100% 100%"), "one bin of every value: {table}");
}

#[test]
fn histogram_chart_mounts_its_bin_width_control() {
    let s = mount(|| histogram_chart(HistogramChartProps::default().values(vec![11.0, 17.0, 28.0, 34.0, 42.0])));
    assert!(has(&s, "histogram-chart-bins"));
}

#[test]
fn box_plot_detects_outliers_beyond_the_whiskers() {
    let stats = box_stats(&[1.0, 2.0, 3.0, 4.0, 5.0, 40.0]).unwrap_or_default();
    assert_eq!(stats.n, 6);
    assert_eq!(stats.outliers, vec![40.0]);
}

#[test]
fn forecast_chart_totals_only_the_selected_horizon() {
    let props = ForecastChartProps::default()
        .history(vec![HistoryPoint::new(0, 8.0)])
        .forecast(vec![
            ForecastPoint::new(1, 10.0, 9.0, 11.0, 8.0, 12.0),
            ForecastPoint::new(2, 20.0, 18.0, 22.0, 16.0, 24.0),
        ]);
    assert_eq!(forecast_total(&props, 1), Some((10.0, Some(8.0), 9.0, 11.0)));
}

#[test]
fn chart_annotation_selects_and_clears_detail_by_key() {
    let mut s = mount(|| {
        annotated_chart(
            AnnotatedChartProps::default()
                .data(vec![AnnotationPoint::new("Mon", 1.0), AnnotationPoint::new("Tue", 4.0)])
                .annotations(vec![
                    ChartAnnotation::new("start", "Mon", AnnotationKind::Event, "Deploy started"),
                    ChartAnnotation::new("spike", "Tue", AnnotationKind::Anomaly, "Traffic spike")
                        .detail(Some("Retries increased".into())),
                ]),
        )
    });
    let focus_label = |s: &mut gui::Scenario| {
        let focused = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focused, 1.0, "chatcn", &mut gui::text::TextSystem::new());
        tree.nodes
            .iter()
            .find(|(id, _)| *id == tree.focus)
            .and_then(|(_, n)| n.label().map(ToOwned::to_owned))
    };
    let reaches_callout = (0..8).any(|_| {
        press(&mut s, NamedKey::Tab);
        focus_label(&mut s).is_some_and(|label| label.contains("Deploy started"))
    });
    assert!(reaches_callout);
    press(&mut s, NamedKey::ArrowRight);
    assert!(focus_label(&mut s).is_some_and(|label| label.contains("Traffic spike")));
    press(&mut s, NamedKey::Enter);
    assert!(readout(&s, "chart-annotation").contains("Retries increased"));
    press(&mut s, NamedKey::Escape);
    assert!(!readout(&s, "chart-annotation").contains("Retries increased"));
}

/// Keep the first signal a mount closure makes (a cold rebuild runs the closure again).
fn keep<T: Clone + 'static>(slot: &Rc<OnceCell<T>>, make: impl FnOnce() -> T) -> T {
    slot.get_or_init(make).clone()
}

/// `s` with no-break spaces as plain ones.
fn plain(s: String) -> String {
    s.replace(['\u{a0}', '\u{202f}'], " ")
}

/// The readout of element `name`, spaces plain.
fn readout(s: &gui::Scenario, name: &str) -> String {
    plain(text_in(s, &format!("{name}-readout")).unwrap_or_default())
}

// ---- Sankey chart ----

fn sankey_props() -> SankeyChartProps {
    SankeyChartProps::default()
        .title("Support")
        .unit("chats")
        .nodes(vec![
            SankeyNode::new("web", "Web"),
            SankeyNode::new("ios", "iOS"),
            SankeyNode::new("bug", "Bug report"),
            SankeyNode::new("ai", "Answered by AI").tone(Some(DataTone::Good)),
            SankeyNode::new("left", "Left unanswered").tone(Some(DataTone::Bad)),
        ])
        .links(vec![
            SankeyLink::new("web", "bug", 1_380.0),
            SankeyLink::new("ios", "bug", 620.0),
            SankeyLink::new("bug", "ai", 1_240.0),
            SankeyLink::new("bug", "left", 760.0),
        ])
}

#[test]
fn sankey_chart_places_steps_by_longest_path() {
    let p = sankey_props().links(vec![
        SankeyLink::new("web", "bug", 10.0),
        SankeyLink::new("bug", "ai", 6.0),
        // A shortcut from a source straight to an outcome keeps the outcome in the last column.
        SankeyLink::new("web", "ai", 2.0),
        // A flow back closes a cycle and is left out, never looping.
        SankeyLink::new("ai", "web", 1.0),
    ]);
    let lay = sankey_layout(&p, 600.0, 300.0);
    assert_eq!(lay.columns, 3);
    let col = |id: &str| {
        let i = p.nodes.iter().position(|n| n.id == id).unwrap_or(usize::MAX);
        lay.nodes.iter().find(|n| n.node == i).map(|n| n.column)
    };
    assert_eq!(col("web"), Some(0));
    assert_eq!(col("bug"), Some(1));
    assert_eq!(col("ai"), Some(2));
    assert_eq!(lay.links.len(), 3);
    // Every ribbon runs left to right.
    for l in &lay.links {
        let (a, b) = (&lay.nodes[l.ends.0], &lay.nodes[l.ends.1]);
        assert!(a.rect.0 < b.rect.0);
    }
}

#[test]
fn sankey_chart_reads_a_step_and_its_flows_by_key() {
    let mut s = mount_sized(900, 700, || sankey_chart(sankey_props()));
    assert_eq!(readout(&s, "sankey-chart"), "Point at a step or a flow");
    // The table switch, then the chart: focus reads out the first step.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    assert!(
        readout(&s, "sankey-chart").starts_with("Web: 1,380"),
        "{}",
        readout(&s, "sankey-chart")
    );
    press(&mut s, NamedKey::ArrowDown);
    assert!(readout(&s, "sankey-chart").starts_with("iOS: 620"));
    press(&mut s, NamedKey::ArrowRight);
    assert!(readout(&s, "sankey-chart").starts_with("Bug report: 2,000"));
    press(&mut s, NamedKey::Escape);
    assert_eq!(readout(&s, "sankey-chart"), "Point at a step or a flow");
}

#[test]
fn sankey_chart_reads_the_flow_under_the_pointer() {
    let mut s = mount_sized(900, 700, || sankey_chart(sankey_props()));
    let b = bounds(&s, "sankey-chart-plot").expect("plot");
    // Halfway between the first and second columns, through the thick Web ribbon near its source.
    let lay = sankey_layout(&sankey_props(), b.width, 320.0);
    let web = &lay.links[0];
    let a = &lay.nodes[web.ends.0];
    let x = a.rect.0 + a.rect.2 + 12.0;
    let y = web.y.0 + web.width / 2.0;
    s.hover(b.x + x, b.y + 22.0 + y);
    s.settle().expect("settled");
    let r = readout(&s, "sankey-chart");
    assert!(r.starts_with("Web to Bug report: 1,380"), "{r}");
    assert!(r.contains("100% of Web"), "{r}");
}

#[test]
fn sankey_chart_follows_props_that_change_while_mounted() {
    let slot = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 700, move || {
        let p = keep(&kept, || Signal::new(sankey_props()));
        sankey_chart(move || p.get())
    });
    let p = *slot.get().expect("mounted");
    assert!(has(&s, "sankey-chart-plot"));
    act(&mut s, || p.update(|p| p.chart.loading = true));
    assert!(has(&s, "sankey-chart-loading"));
    assert!(!has(&s, "sankey-chart-plot"));
    act(&mut s, || {
        p.update(|p| {
            p.chart.loading = false;
            p.chart.error = Some("Failed".into());
        });
    });
    assert!(has(&s, "sankey-chart-error"));
    assert!(!has(&s, "sankey-chart-retry"), "no handler, no Retry");
    act(&mut s, || p.set(sankey_props().links(Vec::new())));
    assert!(has(&s, "sankey-chart-empty"));
    act(&mut s, || p.set(sankey_props()));
    assert_eq!(count(&s, "sankey-chart-node"), 5);
}

#[test]
fn sankey_chart_calls_the_retry_handler_its_props_hold_when_pressed() {
    let slot = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 700, move || {
        let (p, hits) = keep(&kept, || (Signal::new(0_u32), Signal::new(Vec::<u32>::new())));
        sankey_chart(move || {
            let which = p.get();
            sankey_props()
                .error(Some("Failed".into()))
                .on_retry(move || hits.update(|h| h.push(which)))
        })
    });
    let (p, hits) = *slot.get().expect("mounted");
    act(&mut s, || p.set(1));
    click(&mut s, "sankey-chart-retry");
    assert_eq!(s.read(|| hits.get()), vec![1]);
}

#[test]
fn sankey_chart_shows_every_flow_as_a_table() {
    let mut s = mount_sized(900, 700, || sankey_chart(sankey_props()));
    assert!(
        has(&s, "sankey-chart-sr-table"),
        "a screen reader table is always there"
    );
    click(&mut s, "sankey-chart-table-toggle");
    assert!(has(&s, "sankey-chart-table"));
    assert!(!has(&s, "sankey-chart-plot"));
    let t = plain(text_in(&s, "sankey-chart-table").unwrap_or_default());
    assert!(t.contains("Web Bug report 1,380 chats"), "{t}");
    assert!(t.contains("Bug report Left unanswered 760 chats"), "{t}");
}

/// The role the reader hears on the focused node.
fn focused_role(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .map(|(_, n)| format!("{:?}", n.role()))
}

/// Focus the element's plot (an image, or the cohort grid) by Tab, past the controls before it.
fn tab_to(s: &mut gui::Scenario, plot: &str) {
    let reached = (0..8).any(|_| {
        press(s, NamedKey::Tab);
        matches!(focused_role(s).as_deref(), Some("Image" | "Grid"))
    });
    assert!(reached, "{plot} never took focus");
}

// ---- Heatmap chart ----

fn heat() -> HeatmapChartProps {
    HeatmapChartProps::default()
        .title("Load")
        .unit("req")
        .x(vec!["00".into(), "01".into(), "02".into()])
        .y(vec!["Mon".into(), "Tue".into()])
        .values(vec![
            vec![Some(10.0), Some(40.0), None],
            vec![Some(20.0), Some(30.0), Some(5.0)],
        ])
}

#[test]
fn heatmap_chart_reads_the_peak_on_focus_and_walks_by_key() {
    let mut s = mount_sized(800, 600, || heatmap_chart(heat()));
    tab_to(&mut s, "heatmap-chart-plot");
    let r = readout(&s, "heatmap-chart");
    assert!(r.starts_with("Mon, 01: 40 req"), "{r}");
    assert!(r.contains("row average 25 req"), "{r}");
    press(&mut s, NamedKey::ArrowRight);
    assert!(
        readout(&s, "heatmap-chart").starts_with("Mon, 02: no data"),
        "missing reads as no data"
    );
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Home);
    assert!(readout(&s, "heatmap-chart").starts_with("Tue, 00: 20 req"));
}

#[test]
fn heatmap_chart_summarises_range_and_peak_for_a_screen_reader() {
    let mut s = mount_sized(800, 600, || heatmap_chart(heat()));
    let img = with_role(&mut s, "Image");
    let label = img.iter().find_map(|h| h.label.clone()).unwrap_or_default();
    let label = plain(label);
    assert!(label.contains("from 5 req to 40 req"), "{label}");
    assert!(label.contains("highest 40 req at Mon, 01"), "{label}");
}

#[test]
fn heatmap_chart_draws_a_large_grid_as_one_chunk_without_a_node_per_cell() {
    let big = || {
        let x: Vec<String> = (0..200).map(|i| i.to_string()).collect();
        let y: Vec<String> = (0..100).map(|i| i.to_string()).collect();
        let values = (0..100)
            .map(|r| (0..200).map(|c| Some(f64::from(r * c))).collect())
            .collect();
        HeatmapChartProps::default().x(x).y(y).values(values).height(400.0)
    };
    let s = mount_sized(900, 700, move || heatmap_chart(big()));
    assert_eq!(count(&s, "heatmap-chart-value"), 0);
    assert!(s.last().nodes.len() < 2_000, "{} nodes", s.last().nodes.len());
}

// ---- Treemap chart ----

fn tree() -> TreemapChartProps {
    TreemapChartProps::default().title("Spend").unit("$").data(vec![
        TreemapItem::group(
            "eng",
            "Engineering",
            vec![
                TreemapItem::leaf("agent", "Agent", 60.0),
                TreemapItem::leaf("review", "Review", 20.0),
            ],
        ),
        TreemapItem::group("support", "Support", vec![TreemapItem::leaf("chat", "Chat", 20.0)]),
    ])
}

#[test]
fn treemap_chart_squarifies_into_the_whole_area() {
    let r = squarify(&[6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0], 0.0, 0.0, 600.0, 400.0);
    let area: f32 = r.iter().map(|r| r.2 * r.3).sum();
    assert!((area - 240_000.0).abs() < 1.0, "{area}");
    for (x, y, w, h) in r {
        assert!(x >= -0.01 && y >= -0.01 && x + w <= 600.01 && y + h <= 400.01);
        assert!(w.max(h) / w.min(h).max(0.01) < 4.0, "near square");
    }
}

#[test]
fn treemap_chart_looks_inside_a_group_and_back_by_key() {
    let mut s = mount_sized(800, 640, || treemap_chart(tree()));
    let h = plain(text_in(&s, "treemap-chart-headline").unwrap_or_default());
    assert!(h.starts_with("100"), "{h}");
    tab_to(&mut s, "treemap-chart-plot");
    let r = readout(&s, "treemap-chart");
    assert!(r.starts_with("Agent: 60 $, 75% of Engineering, 60% of all"), "{r}");
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "treemap-chart-back"), "the breadcrumb shows inside a group");
    assert_eq!(count(&s, "treemap-chart-tile"), 2);
    let h = plain(text_in(&s, "treemap-chart-headline").unwrap_or_default());
    assert!(h.contains("in Engineering, 80% of all"), "{h}");
    press(&mut s, NamedKey::Backspace);
    assert!(!has(&s, "treemap-chart-back"));
    assert_eq!(count(&s, "treemap-chart-tile"), 3);
}

#[test]
fn treemap_chart_drops_a_zoom_on_a_group_the_data_lost() {
    let slot = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(800, 640, move || {
        let p = keep(&kept, || Signal::new(tree()));
        treemap_chart(move || p.get())
    });
    let p = *slot.get().expect("mounted");
    tab_to(&mut s, "treemap-chart-plot");
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "treemap-chart-back"));
    act(&mut s, || p.update(|p| p.data.retain(|g| g.id != "eng")));
    assert!(!has(&s, "treemap-chart-back"));
    assert_eq!(count(&s, "treemap-chart-tile"), 1);
}

// ---- Cohort table ----

fn cohort_props() -> CohortTableProps {
    CohortTableProps::default().cohorts(vec![
        Cohort::new("Feb 2", 100, vec![1.0, 0.5, 0.4]),
        Cohort::new("Feb 9", 300, vec![1.0, 0.7]),
    ])
}

#[test]
fn cohort_table_weighs_the_average_by_size() {
    let avg = cohort_average(&cohort_props().cohorts);
    assert_eq!(avg.len(), 3);
    assert!((avg[1] - 0.65).abs() < 1e-9, "{avg:?}");
    assert!((avg[2] - 0.4).abs() < 1e-9, "only the cohort that reached it");
}

#[test]
fn cohort_table_compares_a_cell_with_the_average_by_key() {
    let mut s = mount_sized(800, 600, || cohort_table(cohort_props()));
    // Two periods have not happened for Feb 9: the triangle has 3 + 2 + 3 cells with values.
    assert_eq!(count(&s, "cohort-table-cell"), 9);
    tab_to(&mut s, "cohort-table-grid");
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowRight);
    let line = plain(text_in(&s, "cohort-table-line").unwrap_or_default());
    assert!(line.starts_with("Feb 9, Period 1: 70%, 210 people"), "{line}");
    assert!(line.contains("5 points above the average 65%"), "{line}");
    let cells = with_role(&mut s, "Button");
    assert!(
        cells
            .iter()
            .any(|h| h.label.as_deref() == Some("Feb 9, Period 2: not yet"))
    );
}

#[test]
fn cohort_table_switches_to_people() {
    let mut s = mount_sized(800, 600, || cohort_table(cohort_props()));
    assert!(shows(&s, "50%"));
    let b = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("cohort-table-metric"))
        .nth(1)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("the people switch");
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
    assert!(shows(&s, "210"), "{:?}", texts(&s));
    assert!(!shows(&s, "50%"));
}

// ---- Funnel chart ----

fn funnel() -> FunnelChartProps {
    FunnelChartProps::default()
        .title("Activation")
        .unit("people")
        .steps(vec![
            FunnelStep::new("Started", 1_000.0).previous(Some(900.0)),
            FunnelStep::new("Verified", 800.0).previous(Some(700.0)),
            FunnelStep::new("Connected", 300.0).previous(Some(270.0)),
            FunnelStep::new("Paid", 240.0).previous(Some(180.0)),
        ])
}

#[test]
fn funnel_chart_marks_the_biggest_drop() {
    let p = funnel();
    assert_eq!(p.biggest_drop(), Some(2));
    let mut s = mount_sized(800, 600, move || funnel_chart(funnel()));
    let drops: Vec<String> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("funnel-chart-drop"))
        .count()
        .to_string()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(drops, vec!["3".to_owned()]);
    assert!(
        texts(&s).iter().any(|t| plain(t.clone()) == "-62% biggest drop"),
        "{:?}",
        texts(&s)
    );
    let h = plain(text_in(&s, "funnel-chart-headline").unwrap_or_default());
    assert!(h.starts_with("24%"), "{h}");
    assert!(h.contains("+4.0 pts on last period"), "{h}");
    let _ = with_role(&mut s, "Image");
}

#[test]
fn funnel_chart_walks_the_steps_by_key() {
    let mut s = mount_sized(800, 600, || funnel_chart(funnel()));
    tab_to(&mut s, "funnel-chart-plot");
    assert!(readout(&s, "funnel-chart").starts_with("Started: 1,000 people, 100% of the first"));
    press(&mut s, NamedKey::End);
    let r = readout(&s, "funnel-chart");
    assert!(
        r.starts_with("Paid: 240 people, 24% of the first, -20% from the step before"),
        "{r}"
    );
    press(&mut s, NamedKey::Home);
    assert!(readout(&s, "funnel-chart").starts_with("Started"));
    press(&mut s, NamedKey::Escape);
    assert_eq!(readout(&s, "funnel-chart"), "Point at a step");
}

// ---- Candlestick chart ----

fn days(n: usize) -> CandlestickChartProps {
    let candles = (0..n)
        .map(|i| {
            let o = 10.0 + f64::from(u32::try_from(i).unwrap_or(0));
            Candle::new(format!("d{i}"), o, o + 2.0, o - 1.0, o + 1.0).volume(Some(1_000.0))
        })
        .collect();
    CandlestickChartProps::default()
        .symbol("TST".into())
        .value_format(DataValueFormat::Currency("USD".into()))
        .candles(candles)
        .events(vec![CandleEvent::new("d3", "Launch")])
        .ranges(vec![("1W".into(), 5), ("All".into(), n)])
}

#[test]
fn candlestick_chart_reads_a_day_and_its_event_by_key() {
    let mut s = mount_sized(800, 640, || candlestick_chart(days(10)).default_range("1W"));
    let h = plain(text_in(&s, "candlestick-chart-headline").unwrap_or_default());
    assert!(h.starts_with("$20.00"), "the last close: {h}");
    tab_to(&mut s, "candlestick-chart-plot");
    assert!(readout(&s, "candlestick-chart").starts_with("d9: open $19.00"));
    press(&mut s, NamedKey::Home);
    let r = readout(&s, "candlestick-chart");
    assert!(r.starts_with("d5: open $15.00"), "Home is the range's first day: {r}");
    press(&mut s, NamedKey::ArrowLeft);
    assert!(
        readout(&s, "candlestick-chart").starts_with("d5"),
        "the range bounds the walk"
    );
}

#[test]
fn candlestick_chart_changes_range_and_drops_a_day_outside_it() {
    let mut s = mount_sized(800, 640, || candlestick_chart(days(10)).default_range("All"));
    tab_to(&mut s, "candlestick-chart-plot");
    press(&mut s, NamedKey::Home);
    let r = readout(&s, "candlestick-chart");
    assert!(r.starts_with("d0"), "{r}");
    click(&mut s, "candlestick-chart-range");
    assert!(!readout(&s, "candlestick-chart").starts_with("d0"), "d0 is outside 1W");
}

#[test]
fn candlestick_chart_names_an_event_on_its_day() {
    let mut s = mount_sized(800, 640, || candlestick_chart(days(10)).default_range("All"));
    tab_to(&mut s, "candlestick-chart-plot");
    press(&mut s, NamedKey::Home);
    for _ in 0..3 {
        press(&mut s, NamedKey::ArrowRight);
    }
    let r = readout(&s, "candlestick-chart");
    assert!(r.starts_with("d3") && r.ends_with(". Launch"), "{r}");
}
