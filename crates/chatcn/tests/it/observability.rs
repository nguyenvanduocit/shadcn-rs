//! Observability elements, as a user meets them: uptime strips, budget guards, latency histograms, cost and token
//! charts, routing flows, trace waterfalls, span details, trace graphs, run scrubbers, replays and diffs, log tails,
//! error groups, guardrail logs, graph state, checkpoints, traces to datasets and trigger builders.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use chatcn::observability::*;
use gui::component::once;
use gui::prelude::*;
use gui::{Modifiers, NamedKey, Signal};
use support::*;

/// `make(signal)` mounted in a `width`×`height` window, with the signal of `initial` the test drives (the first
/// instance's: a cold rebuild runs the closure again).
fn rig<T: Clone + PartialEq + 'static, E: IntoElement>(
    width: u32,
    height: u32,
    initial: T,
    make: impl Fn(Signal<T>) -> E + Clone + 'static,
) -> (gui::Scenario, Signal<T>) {
    let slot: Rc<OnceCell<Signal<T>>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(width, height, move || {
        once::component(move || {
            let v = Signal::new(initial.clone());
            slot.get_or_init(|| v);
            gui::div().width(pct(100.0)).padding(16.0).child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// What a callback heard, shared with the test.
type Log<T> = Rc<RefCell<Vec<T>>>;

#[test]
fn error_groups_normalize_dynamic_details_and_report_status_changes() {
    let changes: Log<(String, ErrorGroupStatus)> = Rc::default();
    let heard = changes.clone();
    let mut s = mount_sized(900, 650, move || {
        let errors = (1..=3_u64)
            .map(|id| ErrorEvent {
                kind: "Timeout".to_owned(),
                sample: ErrorSample {
                    trace_id: format!("trace-{id}"),
                    message: format!("Lookup {id} failed at https://orders.invalid/{id}"),
                    at_ms: id.saturating_mul(1000),
                },
                stack: None,
            })
            .collect::<Vec<_>>();
        let groups = group_errors(&errors, 5_000);
        error_groups(
            ErrorGroupsProps::default()
                .groups(groups)
                .now(Some(5_000))
                .on_status_change(move |id, status| heard.borrow_mut().push((id, status))),
        )
    });
    assert_eq!(count(&s, "error-groups-group"), 1);
    let sorted: Vec<_> = with_role(&mut s, "ColumnHeader")
        .into_iter()
        .filter_map(|h| h.sort)
        .collect();
    assert_eq!(sorted, ["Descending"], "one header says the sort, by aria-sort");
    assert!(label_of(&mut s, "Image", "3 events in the last 24 hours").is_some());
    click(&mut s, "error-groups-disclose");
    click(&mut s, "error-groups-status");
    assert_eq!(
        changes.borrow().first().map(|(_, status)| *status),
        Some(ErrorGroupStatus::Resolved)
    );
}

#[test]
fn error_groups_merge_messages_with_different_urls_in_parentheses() {
    let events = ["east", "west"].map(|region| ErrorEvent {
        kind: "Timeout".to_owned(),
        sample: ErrorSample {
            trace_id: region.to_owned(),
            message: format!("Fetch timed out (https://{region}.example.com/orders)"),
            at_ms: 1,
        },
        stack: None,
    });
    let groups = group_errors(&events, 1);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups.first().expect("grouped timeout").count, 2);
}

#[test]
fn guardrail_log_validates_key_submission_and_reports_only_one_release() {
    let releases: Log<(String, String)> = Rc::default();
    let heard = releases.clone();
    let mut s = mount_sized(900, 650, move || {
        guardrail_log(
            GuardrailLogProps::default()
                .entries(vec![GuardrailEntry {
                    id: "block".to_owned(),
                    excerpt: "Private value".to_owned(),
                    rule: "Private value".to_owned(),
                    ..GuardrailEntry::default()
                }])
                .on_override(move |id, reason| heard.borrow_mut().push((id, reason))),
        )
    });
    click(&mut s, "guardrail-log-override");
    click(&mut s, "guardrail-log-reason");
    s.press(NamedKey::Enter, Modifiers::default().control(true));
    assert!(releases.borrow().is_empty());
    type_text(&mut s, "The reference is public.");
    s.press(NamedKey::Enter, Modifiers::default().control(true));
    ok(s.settle());
    assert_eq!(
        *releases.borrow(),
        [("block".to_owned(), "The reference is public.".to_owned())]
    );
    assert!(!has(&s, "guardrail-log-form"));
    assert!(!has(&s, "guardrail-log-override"));
}

#[test]
fn run_diff_aligns_a_retry_without_changing_the_following_steps() {
    let s = mount_sized(900, 650, || {
        let steps = vec![
            RunStep::new("lookup", RunStepKind::Tool, "Lookup", 0.0, 80.0),
            RunStep::new("answer", RunStepKind::Answer, "Reply", 200.0, 80.0),
        ];
        let mut next = steps.clone();
        next.insert(1, RunStep::new("retry", RunStepKind::Tool, "Retry", 100.0, 60.0));
        run_diff(
            RunDiffProps::default()
                .a(RunDiffRun {
                    steps,
                    ..RunDiffRun::default()
                })
                .b(RunDiffRun {
                    steps: next,
                    ..RunDiffRun::default()
                }),
        )
        .default_only_changes(true)
    });
    assert!(shows(&s, "Added · Retry"));
    assert_eq!(count(&s, "run-diff-row"), 3);
    assert!(!shows(&s, "Changed · Reply"));
}

#[test]
fn log_tail_windows_a_long_stream_and_holds_lines_while_paused() {
    let make = |index: u32| LogLine {
        id: format!("log-{index}"),
        message: format!("Processed order {index}"),
        ..LogLine::default()
    };
    let initial = (0..4_000_u32).map(make).collect::<Vec<_>>();
    let (mut s, lines) = rig(900, 600, initial, |lines| {
        log_tail(move || LogTailProps::default().height(168.0).lines(lines.get()))
    });
    assert!(count(&s, "log-tail-line") < 40);
    click(&mut s, "log-tail-pause");
    act(&mut s, || lines.update(|lines| lines.push(make(4_000))));
    assert!(shows(&s, "Jump to live · 1 new"));
    assert!(!shows(&s, "Processed order 4000"));
    click(&mut s, "log-tail-live");
    assert!(shows(&s, "Processed order 4000"));
}

#[test]
fn log_tail_keeps_the_scrolled_view_when_the_retention_window_rolls_over() {
    let make = |index: u32| LogLine {
        id: format!("log-{index}"),
        message: format!("Processed order {index}"),
        ..LogLine::default()
    };
    let (mut s, lines) = rig(900, 600, (0..30).map(make).collect::<Vec<_>>(), |lines| {
        log_tail(move || LogTailProps::default().height(168.0).max_lines(30).lines(lines.get()))
    });
    click(&mut s, "log-tail-scroll");
    key(&mut s, NamedKey::Home);
    assert!(shows(&s, "Processed order 0"));
    act(&mut s, || lines.update(|lines| lines.extend((30..60).map(make))));
    assert!(shows(&s, "Processed order 0"));
    assert!(shows(&s, "Jump to live · 30 new"));
    click(&mut s, "log-tail-live");
    assert!(shows(&s, "Processed order 59"));
}

#[test]
fn log_tail_does_not_count_a_replacement_for_the_same_id_as_new() {
    let make = |index: u32| LogLine {
        id: format!("log-{index}"),
        message: format!("Processed order {index}"),
        ..LogLine::default()
    };
    let (mut s, lines) = rig(900, 600, (0..30).map(make).collect::<Vec<_>>(), |lines| {
        log_tail(move || LogTailProps::default().height(168.0).max_lines(30).lines(lines.get()))
    });
    click(&mut s, "log-tail-pause");
    act(&mut s, || {
        lines.update(|lines| {
            lines.push(LogLine {
                message: "Updated order 12".to_owned(),
                ..make(12)
            });
        })
    });
    assert!(shows(&s, "Jump to live · 0 new"));
    click(&mut s, "log-tail-live");
    assert!(shows(&s, "Updated order 12"));
}

#[test]
fn run_replay_releases_tool_results_at_completion_and_pause_stops_time() {
    let mut s = mount_sized(900, 650, || {
        run_replay(RunReplayProps::default().steps(vec![
            RunStep::new("lookup", RunStepKind::Tool, "Lookup", 0.0, 300.0).output(Some("Found order".to_owned())),
            RunStep::new("answer", RunStepKind::Answer, "Reply", 600.0, 400.0),
        ]))
        .default_speed(ReplaySpeed::One)
    });
    assert!(!shows(&s, "Found order"));
    click(&mut s, "run-replay-toggle");
    step(&mut s, 400);
    assert!(shows(&s, "Found order"));
    click(&mut s, "run-replay-toggle");
    let time = text_in(&s, "run-scrubber-time");
    step(&mut s, 500);
    assert_eq!(text_in(&s, "run-scrubber-time"), time);
}

#[test]
fn run_scrubber_reclamps_a_mounted_playhead_and_seeks_by_key() {
    let (mut s, duration) = rig(900, 400, 1_000.0, |duration| {
        run_scrubber(move || RunScrubberProps::default().duration_ms(duration.get())).default_value(900.0)
    });
    assert_eq!(text_in(&s, "run-scrubber-time").as_deref(), Some("900 ms"));
    act(&mut s, || duration.set(400.0));
    assert_eq!(text_in(&s, "run-scrubber-time").as_deref(), Some("400 ms"));
    click(&mut s, "run-scrubber-slider");
    assert_eq!(text_in(&s, "run-scrubber-time").as_deref(), Some("200 ms"));
    key(&mut s, NamedKey::Home);
    key(&mut s, NamedKey::ArrowRight);
    assert_eq!(text_in(&s, "run-scrubber-time").as_deref(), Some("4 ms"));
    let track = bounds(&s, "run-scrubber-slider").expect("the timeline track");
    let y = track.y + track.height / 2.0;
    s.drag((track.x + track.width * 0.25, y), (track.x + track.width * 0.75, y));
    ok(s.settle());
    assert_eq!(text_in(&s, "run-scrubber-time").as_deref(), Some("300 ms"));
}

#[test]
fn trace_graph_merges_siblings_and_expands_on_model_change() {
    let (mut s, mode) = rig(900, 650, TraceGraphMode::Aggregated, |mode| {
        trace_graph(TraceGraphProps::default().spans(vec![
            TraceSpan::new("parent", "Run", SpanKind::Agent, 0.0, 80.0),
            TraceSpan::new("first", "Lookup", SpanKind::Tool, 3.0, 12.0).under("parent"),
            TraceSpan::new("second", "Lookup", SpanKind::Tool, 22.0, 8.0).under("parent"),
        ]))
        .mode_model(mode)
    });
    assert_eq!(count(&s, "graph-state-viewer-node"), 2);
    act(&mut s, || mode.set(TraceGraphMode::Expanded));
    assert_eq!(count(&s, "graph-state-viewer-node"), 3);
}

#[test]
fn span_detail_shows_the_controlled_tab_and_reads_failed_scores_as_words() {
    let (mut s, tab) = rig(900, 650, SpanDetailTab::Input, |tab| {
        let mut score = SpanScore::new("Relevance", 0.35);
        score.threshold = Some(0.80);
        span_detail(
            SpanDetailProps::default().span(Some(
                TraceSpan::new("trace", "Lookup", SpanKind::Tool, 0.0, 48.0)
                    .input(Some(serde_json::json!({"id": 104})))
                    .scores(vec![score]),
            )),
        )
        .tab_model(tab)
    });
    assert!(shows(&s, "id: 104"));
    act(&mut s, || tab.set(SpanDetailTab::Scores));
    assert!(shows(&s, "Relevance · 35% · Failed"));
    assert!(label_of(&mut s, "Meter", "Relevance").is_some());
}

#[test]
fn trace_waterfall_windows_thousands_of_spans_and_can_pick_the_last() {
    let picked: Log<Option<String>> = Rc::default();
    let heard = picked.clone();
    let mut s = mount_sized(900, 650, move || {
        let spans = (0..4_000_u32)
            .map(|index| {
                TraceSpan::new(
                    format!("span-{index}"),
                    format!("Lookup {index}"),
                    SpanKind::Tool,
                    f64::from(index),
                    5.0,
                )
            })
            .collect();
        trace_waterfall(TraceWaterfallProps::default().spans(spans).max_height(192.0))
            .on_select(move |id| heard.borrow_mut().push(id))
    });
    assert!(count(&s, "trace-waterfall-row") < 40);
    click_nth(&mut s, "trace-waterfall-row", 0);
    key(&mut s, NamedKey::End);
    key(&mut s, NamedKey::Enter);
    assert_eq!(picked.borrow().last().and_then(Option::as_deref), Some("span-3999"));
    assert!(count(&s, "trace-waterfall-row") < 40);
}

#[test]
fn trace_waterfall_drops_selection_actions_while_loading() {
    let selected: Log<Option<String>> = Rc::default();
    let heard = selected.clone();
    let (mut s, loading) = rig(900, 650, false, move |loading| {
        let heard = heard.clone();
        trace_waterfall(move || {
            TraceWaterfallProps::default()
                .spans(vec![TraceSpan::new("request", "Request", SpanKind::Tool, 0.0, 5.0)])
                .loading(loading.get())
        })
        .selected_id(None::<String>)
        .on_select(move |id| heard.borrow_mut().push(id))
    });
    click(&mut s, "trace-waterfall-row");
    key(&mut s, NamedKey::Enter);
    assert_eq!(selected.borrow().len(), 2);
    selected.borrow_mut().clear();
    act(&mut s, || loading.set(true));
    assert!(!has(&s, "trace-waterfall-row"));
    key(&mut s, NamedKey::Enter);
    assert!(selected.borrow().is_empty());
}

#[test]
fn trace_waterfall_live_axis_covers_recorded_spans_and_advances_past_them() {
    let mut s = mount_sized(900, 650, || {
        let running = TraceSpan::new("running", "Active request", SpanKind::Tool, 0.0, 0.0)
            .duration_ms(None)
            .status(SpanStatus::Running);
        let recorded = TraceSpan::new("recorded", "Completed request", SpanKind::Tool, 0.0, 2_000.0);
        trace_waterfall(TraceWaterfallProps::default().spans(vec![running, recorded]).live(true))
    });
    assert!(shows(&s, "2 spans · 2 s"), "{:?}", texts(&s));
    step(&mut s, 1_100);
    assert!(shows(&s, "2 spans · 2 s"));
    step(&mut s, 2_000);
    assert!(!shows(&s, "2 spans · 2 s"));
    assert!(bounds(&s, "trace-waterfall-bar").expect("running span bar").width > 50.0);
}

#[test]
fn traces_to_dataset_skips_incomplete_cases_before_saving() {
    let saved: Log<Vec<DatasetCase>> = Rc::default();
    let heard = saved.clone();
    let mut s = mount_sized(900, 700, move || {
        traces_to_dataset(
            TracesToDatasetProps::default()
                .traces(vec![
                    DatasetTrace {
                        id: "one".to_owned(),
                        fields: serde_json::json!({"input": "hi", "review": "hello"}),
                        meta: None,
                    },
                    DatasetTrace {
                        id: "two".to_owned(),
                        fields: serde_json::json!({"input": "bye"}),
                        meta: None,
                    },
                ])
                .datasets(vec!["Support".to_owned()])
                .default_mapping(DatasetMapping {
                    input: Some("input".to_owned()),
                    expected: Some("review".to_owned()),
                })
                .on_add(move |request| {
                    heard.borrow_mut().push(request.cases.clone());
                    request.finish(Ok(()));
                }),
        )
    });
    click(&mut s, "traces-to-dataset-all");
    assert!(shows(&s, "1 ready · 1 skipped"));
    click(&mut s, "traces-to-dataset-add");
    assert_eq!(
        saved
            .borrow()
            .first()
            .and_then(|cases| cases.first())
            .map(|case| case.trace_id.as_str()),
        Some("one")
    );
}

#[test]
fn checkpoint_travel_shows_parent_changes_and_fork_errors() {
    let mut s = mount_sized(900, 650, || {
        checkpoint_travel(
            CheckpointTravelProps::default()
                .checkpoints(vec![
                    Checkpoint {
                        id: "first".to_owned(),
                        node: "First".to_owned(),
                        state: serde_json::json!({"status": "open"}),
                        ..Checkpoint::default()
                    },
                    Checkpoint {
                        id: "fork".to_owned(),
                        node: "Reroute".to_owned(),
                        state: serde_json::json!({"status": "assigned", "owner": "pat"}),
                        parent_id: Some("first".to_owned()),
                        branch: Some("Second".to_owned()),
                        ..Checkpoint::default()
                    },
                ])
                .on_fork(|request| {
                    let message = format!("Refused {}", request.id);
                    request.finish(Err(message));
                }),
        )
        .default_value("fork".to_owned())
    });
    assert!(shows(&s, "Added owner · Changed status"));
    click(&mut s, "checkpoint-travel-fork");
    assert!(shows(&s, "Refused fork"));
    click_nth(&mut s, "checkpoint-travel-checkpoint", 0);
    key(&mut s, NamedKey::ArrowDown);
    assert!(shows(&s, "Added owner · Changed status"));
}

#[test]
fn graph_state_viewer_names_repeated_visits_and_updates_the_current_node() {
    let (mut s, failed) = rig(900, 650, false, |failed| {
        graph_state_viewer(move || {
            GraphStateViewerProps::default()
                .nodes(vec![GraphStateNode {
                    id: "plan".to_owned(),
                    label: "Plan".to_owned(),
                }])
                .edges(vec![GraphStateEdge {
                    source: "plan".to_owned(),
                    target: "plan".to_owned(),
                }])
                .path(vec!["plan".to_owned(), "plan".to_owned()])
                .running(!failed.get())
                .failed(failed.get())
        })
    });
    assert_eq!(count(&s, "graph-state-viewer-node"), 1);
    assert!(shows(&s, "Plan · 2 visits · Now"));
    act(&mut s, || failed.set(true));
    assert!(shows(&s, "Plan · 2 visits · Failed"));
}

#[test]
fn model_routing_flow_keeps_names_separate_across_columns() {
    let s = mount_sized(900, 600, || {
        model_routing_flow(ModelRoutingFlowProps::default().flows(vec![
            RoutingFlow {
                feature: "Shared".to_owned(),
                model: "Shared".to_owned(),
                outcome: "Completed".to_owned(),
                requests: 1_200,
            },
            RoutingFlow {
                feature: "Shared".to_owned(),
                model: "Shared".to_owned(),
                outcome: "Failed".to_owned(),
                requests: 12,
            },
        ]))
    });
    assert_eq!(count(&s, "sankey-chart-node"), 4);
    assert!(shows(&s, "1,212"));
    assert!(shows(&s, "Shared to Shared to Failed: 12 requests"));
}

#[test]
fn trigger_builder_matches_list_fields_and_keeps_unresolved_placeholders() {
    let payload = serde_json::json!({"tags": ["travel", "expense"], "receipt": {"id": 104}});
    let mut filter = TriggerFilter {
        path: "tags".to_owned(),
        value: "travel".to_owned(),
        ..TriggerFilter::default()
    };
    assert!(evaluate_filter(&filter, &payload));
    filter.operator = TriggerOperator::IsNot;
    assert!(!evaluate_filter(&filter, &payload));
    filter.operator = TriggerOperator::Contains;
    filter.value = "pense".to_owned();
    assert!(evaluate_filter(&filter, &payload));
    assert_eq!(
        render_input("Receipt {{receipt.id}} {{ unknown }}", &payload),
        "Receipt 104 {{ unknown }}"
    );
}

#[test]
fn trigger_builder_announces_late_payload_changes_in_read_only_mode() {
    let (mut s, payload) = rig(900, 600, None, |payload| {
        trigger_builder(
            TriggerBuilderProps::default()
                .read_only(true)
                .events(vec![TriggerEventType {
                    id: "receipt".to_owned(),
                    label: "Receipt".to_owned(),
                    sample: serde_json::json!({"id": 104}),
                    ..TriggerEventType::default()
                }])
                .agents(vec![TriggerAgent {
                    id: "sort".to_owned(),
                    name: "Sort receipts".to_owned(),
                    detail: None,
                }]),
        )
        .default_value(TriggerRule {
            event_id: "receipt".to_owned(),
            agent_id: "sort".to_owned(),
            input: "Receipt {{id}}".to_owned(),
            ..TriggerRule::default()
        })
        .test_payload_model(payload)
    });
    assert_eq!(
        text_in(&s, "trigger-builder-verdict").as_deref(),
        Some("Would run Sort receipts\nReceipt 104")
    );
    act(&mut s, || payload.set(Some("{".to_owned())));
    assert!(shows(&s, "Enter a valid JSON event."));
}

#[test]
fn trigger_builder_adds_filters_and_reads_mounted_filter_updates() {
    let initial = TriggerRule {
        event_id: "receipt".to_owned(),
        filters: vec![TriggerFilter {
            id: 7,
            path: "route".to_owned(),
            value: "travel".to_owned(),
            ..TriggerFilter::default()
        }],
        ..TriggerRule::default()
    };
    let (mut s, rule) = rig(920, 650, initial, |rule| {
        trigger_builder(TriggerBuilderProps::default().events(vec![TriggerEventType {
            id: "receipt".to_owned(),
            label: "Receipt".to_owned(),
            sample: serde_json::json!({"route": "travel"}),
            fields: vec![TriggerField {
                path: "route".to_owned(),
                label: "Route".to_owned(),
            }],
            ..TriggerEventType::default()
        }]))
        .model(rule)
    });
    assert!(shows(&s, "Pass · travel"));
    click(&mut s, "trigger-builder-add-filter");
    assert_eq!(count(&s, "trigger-builder-filter"), 2);
    act(&mut s, || {
        rule.update(|rule| {
            if let Some(first) = rule.filters.first_mut() {
                first.value = "office".to_owned();
            }
        })
    });
    assert!(shows(&s, "Fail · travel"));
}

fn key(s: &mut gui::Scenario, key: NamedKey) {
    s.press(key, Modifiers::default());
    s.settle().expect("settled");
}

fn label_of(s: &mut gui::Scenario, role: &str, starts: &str) -> Option<String> {
    with_role(s, role)
        .into_iter()
        .filter_map(|h| h.label)
        .find(|l| l.starts_with(starts))
}

fn is_pressed(s: &mut gui::Scenario, label: &str) -> bool {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .any(|(_, node)| node.label() == Some(label) && node.toggled() == Some(gui::Toggled::True))
}

fn hover(s: &mut gui::Scenario, name: &str, nth: usize) {
    let b = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some(name))
        .nth(nth)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("a node to point at");
    s.hover(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
}

fn click_nth(s: &mut gui::Scenario, name: &str, nth: usize) {
    let b = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some(name))
        .nth(nth)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("a node to click");
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
}

// --- uptime strip ------------------------------------------------------------------------------------------------

fn uptime_days(n: u32) -> Vec<UptimeDay> {
    (0..n)
        .map(|i| {
            let day = format!("2026-08-{:02}", i.saturating_add(1));
            match i {
                3 => UptimeDay::new(day, UptimeStatus::Degraded)
                    .uptime(99.3)
                    .incident("Slow tools")
                    .latency(1_300.0),
                6 => UptimeDay::new(day, UptimeStatus::Outage)
                    .uptime(96.2)
                    .incident("Provider down")
                    .latency(900.0),
                _ => UptimeDay::new(day, UptimeStatus::Operational)
                    .uptime(100.0)
                    .latency(700.0),
            }
        })
        .collect()
}

#[test]
fn uptime_strip_names_every_day_and_lists_incidents_newest_first() {
    let mut s = mount_sized(800, 400, || {
        uptime_strip(UptimeStripProps::new("Support agent", uptime_days(10)))
    });
    assert_eq!(count(&s, "uptime-strip-day"), 10);
    assert!(shows(&s, "Operational"));
    let summary = text_in(&s, "uptime-strip-summary").expect("a summary");
    assert!(summary.contains("99.55% uptime, 2 incidents"), "{summary}");
    let days: Vec<String> = with_role(&mut s, "Image").into_iter().filter_map(|h| h.label).collect();
    assert!(
        days.iter()
            .any(|d| d == "Aug 4: Degraded, 99.30% up, 1.3 s, Slow tools"),
        "{days:?}"
    );
    assert!(days.iter().any(|d| d.starts_with("Aug 1: No incidents, 100.00% up")));
    let incidents = texts(&s);
    let provider = incidents.iter().position(|t| t == "Provider down").expect("listed");
    let slow = incidents.iter().position(|t| t == "Slow tools").expect("listed");
    assert!(provider < slow, "newest first");
    // An outage day is shorter than an operational one, so the strip reads without hue.
    let tall = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("uptime-strip-day"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE).height)
        .collect::<Vec<_>>();
    let outage = tall.get(6).expect("the outage day");
    let degraded = tall.get(3).expect("the degraded day");
    let healthy = tall.first().expect("a healthy day");
    assert!(outage < degraded && degraded < healthy, "{tall:?}");
}

#[test]
fn uptime_strip_arrows_through_days_and_shows_the_card() {
    let mut s = mount_sized(800, 400, || {
        uptime_strip(UptimeStripProps::new("Support agent", uptime_days(10)))
    });
    assert!(!has(&s, "uptime-strip-card"));
    click(&mut s, "uptime-strip-days");
    key(&mut s, NamedKey::End);
    assert!(has(&s, "uptime-strip-card"));
    assert!(text_in(&s, "uptime-strip-card").expect("a card").contains("Aug 10"));
    key(&mut s, NamedKey::Home);
    assert!(text_in(&s, "uptime-strip-card").expect("a card").contains("Aug 1"));
    key(&mut s, NamedKey::ArrowRight);
    key(&mut s, NamedKey::ArrowRight);
    key(&mut s, NamedKey::ArrowRight);
    let card = text_in(&s, "uptime-strip-card").expect("a card");
    assert!(card.contains("Aug 4") && card.contains("Slow tools"), "{card}");
    key(&mut s, NamedKey::Escape);
    assert!(!has(&s, "uptime-strip-card"));
}

#[test]
fn uptime_strip_keeps_the_active_day_by_date_when_a_day_arrives() {
    let (mut s, n) = rig(800, 400, 10_u32, |n| {
        uptime_strip(move || UptimeStripProps::new("Agent", uptime_days(n.get())))
    });
    click(&mut s, "uptime-strip-days");
    key(&mut s, NamedKey::End);
    key(&mut s, NamedKey::ArrowLeft);
    assert!(text_in(&s, "uptime-strip-card").expect("a card").contains("Aug 9"));
    s.hover(4.0, 390.0);
    act(&mut s, || n.set(12));
    assert_eq!(count(&s, "uptime-strip-day"), 12);
    assert!(
        text_in(&s, "uptime-strip-card").expect("a card").contains("Aug 9"),
        "the card follows its date"
    );
}

#[test]
fn uptime_strip_compact_is_one_line_and_says_no_checks_without_days() {
    let mut s = mount_sized(800, 300, || {
        gui::div()
            .child(uptime_strip(
                UptimeStripProps::new("Ticket triage", uptime_days(10)).variant(UptimeVariant::Compact),
            ))
            .child(uptime_strip(UptimeStripProps::new("Refund agent", Vec::new())))
    });
    assert_eq!(text_in(&s, "uptime-strip-percent").as_deref(), Some("99.55%"));
    assert!(bounds(&s, "uptime-strip").expect("a strip").height <= 40.5);
    assert!(shows(&s, "No checks yet"));
    assert!(label_of(&mut s, "Group", "Ticket triage:").is_some());
}

// --- budget guard ------------------------------------------------------------------------------------------------

#[test]
fn budget_guard_running_hot_spells_out_the_run_out_date_in_a_live_region() {
    let mut s = mount_sized(480, 400, || {
        budget_guard(BudgetGuardProps::new(1_940.0, 2_800.0, 19, 31).period_start(Some("2026-10-01".to_owned())))
    });
    assert!(shows(&s, "$1,940"));
    assert_eq!(
        text_in(&s, "budget-guard-projected").as_deref(),
        Some("On pace for $3,165")
    );
    let status = label_of(&mut s, "Status", "At this pace").expect("a live forecast");
    assert_eq!(
        status,
        "At this pace the budget runs out on Oct 28, 4 days before the period ends."
    );
    let meter = with_role(&mut s, "Meter");
    assert_eq!(meter.len(), 1);
    assert_eq!(
        meter.first().and_then(|meter| meter.label.as_deref()),
        Some("Budget used")
    );
    assert!(!has(&s, "budget-guard-edit"), "Change cap only with a handler");
}

#[test]
fn budget_guard_pause_is_controlled_and_changes_the_forecast() {
    let (mut s, pause) = rig(480, 420, true, |pause| {
        budget_guard(BudgetGuardProps::new(2_800.0, 2_800.0, 26, 31)).pause_at_cap_model(pause)
    });
    assert!(
        label_of(&mut s, "Status", "Cap reached")
            .expect("a forecast")
            .contains("paused")
    );
    click(&mut s, "budget-guard-pause");
    assert!(!s.read(|| pause.get()));
    assert!(
        label_of(&mut s, "Status", "Cap reached")
            .expect("a forecast")
            .contains("keep running")
    );
    act(&mut s, || pause.set(true));
    assert!(
        label_of(&mut s, "Status", "Cap reached")
            .expect("a forecast")
            .contains("paused")
    );
}

#[test]
fn budget_guard_change_cap_calls_the_handler_its_props_hold() {
    let heard: Log<u32> = Rc::default();
    let h = heard.clone();
    let (mut s, which) = rig(480, 420, 1_u32, move |which| {
        let h = h.clone();
        budget_guard(move || {
            let h = h.clone();
            let w = which.get();
            BudgetGuardProps::new(820.0, 2_800.0, 12, 31).on_edit_cap(move || h.borrow_mut().push(w))
        })
    });
    act(&mut s, || which.set(2));
    click(&mut s, "budget-guard-edit");
    assert_eq!(*heard.borrow(), [2]);
}

// --- latency histogram -------------------------------------------------------------------------------------------

fn latency_samples(n: u32) -> Vec<LatencySample> {
    (1..=n)
        .map(|i| LatencySample::new(format!("r{i}"), f64::from(i) * 50.0))
        .collect()
}

#[test]
fn latency_histogram_states_percentiles_and_the_share_over_target() {
    let mut s = mount_sized(800, 500, || {
        latency_histogram(
            LatencyHistogramProps::new(latency_samples(100))
                .target(Some(4_000.0))
                .bins(10),
        )
    });
    assert!(label_of(&mut s, "Group", "p50 2.5 s, p90 4.5 s, p99 5.0 s").is_some());
    assert!(
        text_in(&s, "latency-histogram-over")
            .expect("the share over")
            .contains("20% over the 4.0 s target")
    );
    let bins = with_role(&mut s, "Button");
    let named: Vec<&str> = bins.iter().filter_map(|b| b.label.as_deref()).collect();
    assert!(
        named.iter().any(|l| l.ends_with("4.6 s and slower, 9 requests")),
        "{named:?}"
    );
    assert_eq!(count(&s, "latency-histogram-bin"), 10);
}

#[test]
fn latency_histogram_picks_a_bin_by_key_and_lists_it_slowest_first() {
    let opened: Log<String> = Rc::default();
    let o = opened.clone();
    let mut s = mount_sized(800, 700, move || {
        latency_histogram(
            LatencyHistogramProps::new(latency_samples(100))
                .bins(10)
                .on_open(move |id| o.borrow_mut().push(id)),
        )
    });
    click_nth(&mut s, "latency-histogram-bin", 0);
    assert!(has(&s, "latency-histogram-requests"));
    key(&mut s, NamedKey::End);
    key(&mut s, NamedKey::Enter);
    let listed = text_in(&s, "latency-histogram-requests").expect("a list");
    assert!(listed.starts_with("r100"), "slowest first: {listed}");
    click_nth(&mut s, "latency-histogram-request", 0);
    assert_eq!(*opened.borrow(), ["r100".to_owned()]);
    key(&mut s, NamedKey::Escape);
    assert!(!has(&s, "latency-histogram-requests") || count(&s, "latency-histogram-request") > 0);
}

#[test]
fn latency_histogram_compact_carries_its_percentiles_in_its_name() {
    let mut s = mount_sized(600, 200, || {
        latency_histogram(
            LatencyHistogramProps::new(latency_samples(100))
                .variant(LatencyVariant::Compact)
                .max_ms(Some(10_000.0)),
        )
    });
    assert!(label_of(&mut s, "Image", "Latency: p50 2.5 s").is_some());
    assert_eq!(
        text_in(&s, "latency-histogram-compact-text").as_deref(),
        Some("2.5 s \u{b7} 5.0 s")
    );
    assert!(bounds(&s, "latency-histogram").expect("a strip").height <= 24.5);
}

#[test]
fn latency_histogram_points_at_a_bin_for_its_card() {
    let mut s = mount_sized(800, 500, || {
        latency_histogram(LatencyHistogramProps::new(latency_samples(100)).bins(10))
    });
    hover(&mut s, "latency-histogram-bin", 9);
    let card = text_in(&s, "latency-histogram-card").expect("a card");
    assert!(
        card.contains("and slower") && card.contains("100% at least this fast"),
        "{card}"
    );
}

// --- cost explorer -----------------------------------------------------------------------------------------------

fn spend(day: u32, model: &str, user: &str, cost: f64) -> CostRecord {
    CostRecord::new(format!("2026-10-{day:02}"), model, user, "chat", cost, 10)
}

fn spend_week() -> Vec<CostRecord> {
    let mut out = Vec::new();
    for d in 1..=7 {
        out.push(spend(d, "Sonnet", "ana", 10.0));
        out.push(spend(d, "Haiku", "li", 2.0));
        out.push(spend(d, "Llama", "ana", 1.0));
    }
    out
}

#[test]
fn cost_explorer_states_the_total_its_change_and_a_row_per_group() {
    let mut s = mount_sized(900, 700, || {
        cost_explorer(
            CostExplorerProps::new(spend_week())
                .previous_records(Some(vec![spend(1, "Sonnet", "ana", 70.0)]))
                .max_series(2),
        )
    });
    assert_eq!(text_in(&s, "cost-explorer-total").as_deref(), Some("$91.00"));
    assert_eq!(text_in(&s, "cost-explorer-change").as_deref(), Some("+30.0%"));
    assert_eq!(count(&s, "cost-explorer-row"), 3, "two groups and Other");
    assert!(shows(&s, "Other") && shows(&s, "1 more"));
    assert!(shows(&s, "New"), "Haiku had no spend before");
    let radios = with_role(&mut s, "RadioButton");
    assert_eq!(radios.len(), 3, "the breakdown switch is a radio group");
    assert_eq!(count(&s, "stack-column"), 7);
}

#[test]
fn cost_explorer_switches_dimension_by_key_and_tells_the_caller() {
    let heard: Log<CostDimension> = Rc::default();
    let h = heard.clone();
    let mut s = mount_sized(900, 700, move || {
        cost_explorer(CostExplorerProps::new(spend_week())).on_dimension_change(move |d| h.borrow_mut().push(d))
    });
    click_nth(&mut s, "segmented-option", 0);
    key(&mut s, NamedKey::ArrowRight);
    assert_eq!(*heard.borrow(), [CostDimension::User]);
    assert!(shows(&s, "ana") && shows(&s, "li"));
    assert_eq!(count(&s, "cost-explorer-row"), 2);
}

#[test]
fn cost_explorer_lights_a_row_by_click_and_arrows_through_days() {
    let mut s = mount_sized(900, 700, || {
        cost_explorer(CostExplorerProps::new(spend_week()).daily_budget(Some(12.0)))
    });
    click_nth(&mut s, "cost-explorer-toggle", 1);
    assert!(is_pressed(&mut s, "Light Haiku"));
    assert!(texts(&s).iter().any(|t| t == "Budget $12/day"));
    click(&mut s, "cost-explorer-plot");
    key(&mut s, NamedKey::Home);
    let card = text_in(&s, "stack-card").expect("a day card");
    assert!(card.contains("Oct 1") && card.contains("$13.00"), "{card}");
    key(&mut s, NamedKey::End);
    assert!(text_in(&s, "stack-card").expect("a day card").contains("Oct 7"));
    assert!(
        label_of(&mut s, "ListItem", "Oct 3: $13.00").is_some(),
        "a hidden list gives spend per day"
    );
}

#[test]
fn cost_explorer_shows_loading_at_size_and_says_when_empty() {
    let s = mount_sized(900, 600, || {
        gui::div()
            .child(cost_explorer(CostExplorerProps::default().loading(true)))
            .child(cost_explorer(CostExplorerProps::default()))
    });
    assert!(bounds(&s, "cost-explorer-loading").expect("a skeleton").height >= 220.0);
    assert!(shows(&s, "No spend in this period"));
}

#[test]
fn cost_explorer_follows_currency_and_uses_its_minor_units() {
    let (mut s, currency) = rig(900, 600, "USD", |currency| {
        cost_explorer(move || {
            CostExplorerProps::new(vec![spend(1, "Sonnet", "ana", 12.346)]).currency(currency.get().to_owned())
        })
    });
    assert_eq!(text_in(&s, "cost-explorer-total").as_deref(), Some("$12.35"));
    act(&mut s, || currency.set("JPY"));
    assert_eq!(text_in(&s, "cost-explorer-total").as_deref(), Some("¥12"));
}

// --- token breakdown chart ---------------------------------------------------------------------------------------

fn usage() -> Vec<TokenUsage> {
    vec![
        TokenUsage::new("Oct 15", 600_000, 200_000, 100_000, 20_000),
        TokenUsage::new("Oct 16", 500_000, 300_000, 120_000, 30_000),
        TokenUsage::new("Oct 17", 400_000, 400_000, 110_000, 40_000),
    ]
}

#[test]
fn token_breakdown_chart_states_the_total_and_the_cached_share() {
    let mut s = mount_sized(800, 600, || {
        token_breakdown_chart(TokenBreakdownChartProps::new(usage()))
    });
    assert_eq!(text_in(&s, "token-breakdown-total").as_deref(), Some("2.8M"));
    assert_eq!(text_in(&s, "token-breakdown-cached").as_deref(), Some("38% cached"));
    assert!(shows(&s, "Oct 15 to Oct 17"));
    let pills: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|b| b.label)
        .collect();
    assert!(pills.iter().any(|p| p == "Cached input 900K"), "{pills:?}");
    assert_eq!(count(&s, "stack-column"), 3);
}

#[test]
fn token_breakdown_chart_keeps_a_kind_lit_and_shows_every_number_as_a_table() {
    let mut s = mount_sized(800, 600, || {
        token_breakdown_chart(TokenBreakdownChartProps::new(usage()))
    });
    click_nth(&mut s, "token-breakdown-pill", 2);
    assert!(is_pressed(&mut s, "Output 330K"));
    click(&mut s, "token-breakdown-table-toggle");
    assert_eq!(count(&s, "token-breakdown-table-row"), 3);
    assert!(shows(&s, "600,000") && shows(&s, "40,000"));
    assert!(!has(&s, "token-breakdown-plot"));
}

#[test]
fn token_breakdown_chart_context_fills_its_window_and_walks_kinds_by_key() {
    let mut s = mount_sized(800, 400, || {
        token_breakdown_chart(
            TokenBreakdownChartProps::new(vec![TokenUsage::new("chat", 22_000, 96_000, 4_000, 12_000)])
                .variant(TokenVariant::Context)
                .context_window(Some(200_000)),
        )
    });
    assert_eq!(text_in(&s, "token-breakdown-full").as_deref(), Some("67% full"));
    assert!(shows(&s, "of 200K tokens"));
    let free = bounds(&s, "token-breakdown-free").expect("free space").width;
    let bar = bounds(&s, "token-breakdown-context").expect("a bar").width;
    assert!(free > bar * 0.25 && free < bar * 0.4, "{free} of {bar}");
    click(&mut s, "token-breakdown-context");
    key(&mut s, NamedKey::Home);
    key(&mut s, NamedKey::ArrowRight);
    assert!(
        text_in(&s, "token-breakdown-context-card")
            .expect("a card")
            .starts_with("Cached input: 96,000 tokens, 48%")
    );
}

#[test]
fn token_breakdown_chart_share_stacks_each_day_to_the_top() {
    let s = mount_sized(800, 600, || {
        gui::div()
            .child(token_breakdown_chart(
                TokenBreakdownChartProps::new(usage()).variant(TokenVariant::Share),
            ))
            .child(token_breakdown_chart(
                TokenBreakdownChartProps::new(usage()).layout(TokenLayout::Horizontal),
            ))
    });
    let cols: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("stack-column"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    assert_eq!(cols.len(), 3);
    for column in cols {
        assert!(column.height > 0.0);
        assert!(
            s.last().nodes.iter().any(|node| {
                if node.name != Some("stack-segment") {
                    return false;
                }
                let segment = node.bounds(gui::inspect::OUTSIDE);
                (segment.x - column.x).abs() < 0.5 && (segment.y - column.y).abs() < 0.5
            }),
            "each day's stack reaches the top of its column"
        );
    }
    assert_eq!(count(&s, "token-breakdown-row"), 3);
}

#[test]
fn token_breakdown_chart_keeps_the_cached_share_above_u32() {
    let (mut s, data) = rig(800, 600, Vec::new(), |data| {
        token_breakdown_chart(move || TokenBreakdownChartProps::new(data.get()))
    });
    assert!(has(&s, "token-breakdown-empty"));
    act(&mut s, || {
        data.set(vec![TokenUsage::new("Month", 9_000_000_000, 6_000_000_000, 0, 0)]);
    });
    assert_eq!(text_in(&s, "token-breakdown-cached").as_deref(), Some("40% cached"));
}

// --- review round 2 ----------------------------------------------------------------------------------------------

#[test]
fn latency_histogram_a_pick_keeps_its_range_or_goes_when_new_samples_move_the_scale() {
    let (mut s, samples) = rig(800, 700, latency_samples(100), |samples| {
        latency_histogram(move || LatencyHistogramProps::new(samples.get()).bins(10))
    });
    click_nth(&mut s, "latency-histogram-bin", 0);
    let before = text_in(&s, "latency-histogram-requests").expect("a list");
    act(&mut s, || {
        samples.update(|v| {
            v.extend((1..=100).map(|i| LatencySample::new(format!("late{i}"), 5_000.0 + f64::from(i) * 50.0)));
        });
    });
    match text_in(&s, "latency-histogram-requests") {
        None => {}
        Some(after) => assert_eq!(after, before, "a kept pick still lists the same requests"),
    }
}

#[test]
fn budget_guard_one_run_out_date_gives_one_count_of_days_left() {
    let a = BudgetGuardProps::new(1_940.0, 2_800.0, 19, 31).period_start(Some("2026-10-01".to_owned()));
    let b = BudgetGuardProps::new(1_000.0, 2_760.0, 10, 31).period_start(Some("2026-10-01".to_owned()));
    assert_eq!(a.run_out_day(), b.run_out_day());
    assert_eq!(a.forecast(true), b.forecast(true));
    assert_eq!(
        b.forecast(true),
        "At this pace the budget runs out on Oct 28, 4 days before the period ends."
    );
}

#[test]
fn budget_guard_a_cap_of_zero_is_reached_not_forecast() {
    let p = BudgetGuardProps::new(100.0, 0.0, 5, 30);
    assert_eq!(p.state(), BudgetState::AtCap);
    assert!(!p.forecast(true).contains("runs out"), "{}", p.forecast(true));
}

#[test]
fn uptime_strip_an_outage_without_a_share_does_not_read_as_full_uptime() {
    let p = UptimeStripProps::new(
        "Agent",
        vec![
            UptimeDay::new("2026-08-01", UptimeStatus::Operational),
            UptimeDay::new("2026-08-02", UptimeStatus::Outage).incident("Provider down"),
        ],
    );
    assert_eq!(p.uptime(), None);
    assert_eq!(p.summary(), "Uptime not known, 1 incident");
}
