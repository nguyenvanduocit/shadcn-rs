//! Generative UI scenarios: each widget driven through the states, keys and promises its page lists, and the
//! renderer turning specs (whole, streaming, broken, A2UI) into them.

#![expect(clippy::expect_used, reason = "a scenario that cannot take its step fails")]
#![expect(
    clippy::disallowed_types,
    reason = "each RefCell is a log of calls owned by its one test"
)]

use crate::support;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use gui::component::once;
use gui::{IntoElement, NamedKey};

use chatcn::generative_ui as g;
use support::*;

// ---------------------------------------------------------------- stat card

#[test]
fn stat_card_delta_says_up_or_down_in_words_and_reads_its_target_as_a_meter() {
    let mut s = mount(|| {
        g::stat_card(
            g::StatCardProps::new("Inference spend", 1850.0)
                .format(g::NumberFormat::Currency)
                .delta(Some(g::StatDelta::new(-0.31)))
                .good_direction(g::GoodDirection::Down)
                .target(Some(
                    g::StatTarget::new(2500.0).label(Some("October budget".to_owned())),
                )),
        )
    });
    assert!(shows(&s, "$1,850"));
    let heard = heard(&mut s);
    assert!(
        heard.iter().any(|h| h.label.as_deref() == Some("Down 31%")),
        "{heard:?}"
    );
    let meter = with_role(&mut s, "Meter");
    assert_eq!(meter.len(), 1);
    assert!(shows(&s, "74% of $2,500 October budget"));
}

#[test]
fn stat_card_follows_its_props_while_mounted_and_keeps_its_footprint_while_loading() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount(move || {
        once::component(move || {
            let (value, loading) = *keep.get_or_init(|| (gui::Signal::new(121.0), gui::Signal::new(false)));
            g::stat_card(move || {
                g::StatCardProps::new("p95 latency", value.get())
                    .unit(Some("ms".to_owned()))
                    .loading(loading.get())
                    .trend(vec![3.0, 2.0, 1.0])
            })
        })
    });
    let (value, loading): (gui::Signal<f64>, gui::Signal<bool>) = *slot.get().expect("mounted");
    assert!(shows(&s, "121") && shows(&s, "ms"));
    assert!(has(&s, "stat-card-trend"));
    act(&mut s, || value.set(98.0));
    assert!(shows(&s, "98") && !shows(&s, "121"));
    act(&mut s, || loading.set(true));
    assert!(has(&s, "stat-card-loading") && !shows(&s, "98"));
    act(&mut s, || loading.set(false));
    assert!(shows(&s, "98"));
}

#[test]
fn stat_card_streams_without_a_value_as_a_skeleton_and_hides_the_sparkline_behind_a_sentence() {
    let mut s = mount(|| {
        g::stat_card_group([
            g::stat_card(g::StatCardProps::default().label("Tokens".to_owned()).streaming(true)),
            g::stat_card(g::StatCardProps::new("Runs", 10.0).trend(vec![1.0, 4.0])),
        ])
    });
    assert!(has(&s, "stat-card-value-skeleton"));
    assert_eq!(count(&s, "stat-card-cell"), 2);
    let img = with_role(&mut s, "Image");
    assert!(
        img.iter()
            .any(|h| h.label.as_deref() == Some("Trend from 1 to 4 over 2 points"))
    );
}

// ---------------------------------------------------------------- chart

fn bars() -> g::ChartProps {
    g::ChartProps::new(
        g::ChartType::Bar,
        vec![
            g::ChartDatum::one("#1187", 268.0),
            g::ChartDatum::one("#1188", 251.0),
            g::ChartDatum::one("#1189", 240.0),
        ],
    )
    .title(Some("CI build time".to_owned()))
    .unit(Some("s".to_owned()))
}

#[test]
fn chart_arrows_step_categories_into_the_tooltip_home_end_jump_and_escape_hides_it() {
    let mut s = mount(|| g::chart(bars()));
    assert!(!has(&s, "chart-tooltip"));
    click(&mut s, "chart-plot");
    press(&mut s, NamedKey::Home);
    assert_eq!(text_in(&s, "chart-tooltip-label").as_deref(), Some("#1187"));
    assert_eq!(text_in(&s, "chart-tooltip-values").as_deref(), Some("268 s"));
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(text_in(&s, "chart-tooltip-label").as_deref(), Some("#1188"));
    press(&mut s, NamedKey::End);
    assert_eq!(text_in(&s, "chart-tooltip-label").as_deref(), Some("#1189"));
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(
        text_in(&s, "chart-tooltip-label").as_deref(),
        Some("#1189"),
        "stops at the end"
    );
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "chart-tooltip"));
}

#[test]
fn chart_plot_is_labelled_with_a_summary_and_a_real_table_is_always_there() {
    let mut s = mount(|| g::chart(bars()));
    let img = with_role(&mut s, "Image");
    assert!(
        img.iter().any(|h| h
            .label
            .as_deref()
            .is_some_and(|l| l.contains("Range 240 s (#1189) to 268 s (#1187)"))),
        "{img:?}"
    );
    assert_eq!(with_role(&mut s, "Table").len(), 1, "the hidden table is read");
    assert_eq!(count(&s, "chart-table-row"), 3);
    assert!(has(&s, "chart-table-hidden"));
}

#[test]
fn chart_table_toggle_shows_the_table_and_reports_the_view() {
    let views = Rc::new(RefCell::new(Vec::new()));
    let log = views.clone();
    let mut s = mount(move || g::chart(bars()).on_view_change(move |v: g::ChartView| log.borrow_mut().push(v)));
    click(&mut s, "chart-table-toggle");
    assert!(has(&s, "chart-table") && !has(&s, "chart-table-hidden"));
    assert!(!has(&s, "chart-tooltip"));
    assert_eq!(views.borrow().as_slice(), [g::ChartView::Table]);
    click(&mut s, "chart-table-toggle");
    assert!(has(&s, "chart-table-hidden"));
}

#[test]
fn chart_error_keeps_its_frame_and_offers_the_data_as_a_table_and_loading_is_a_skeleton() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount(move || {
        once::component(move || {
            let state = *keep.get_or_init(|| gui::Signal::new(0_u8));
            g::chart(move || match state.get() {
                0 => bars().error(Some("props.data.2.value: Expected number".to_owned())),
                1 => bars().loading(true),
                _ => bars(),
            })
        })
    });
    let state: gui::Signal<u8> = *slot.get().expect("mounted");
    assert!(shows(&s, "props.data.2.value: Expected number"));
    assert!(has(&s, "chart-table"), "the data that came, as a table");
    assert!(shows(&s, "CI build time"), "the frame stays");
    act(&mut s, || state.set(1));
    assert!(has(&s, "chart-loading"));
    act(&mut s, || state.set(2));
    assert!(has(&s, "chart-plot") && !has(&s, "chart-loading"));
}

#[test]
fn chart_donut_centre_shows_the_total_then_the_share_pointed_at() {
    let mut s = mount(|| {
        g::chart(
            g::ChartProps::new(
                g::ChartType::Proportion,
                vec![g::ChartDatum::one("Frontier", 60.0), g::ChartDatum::one("Fast", 40.0)],
            )
            .format(g::NumberFormat::Currency)
            .proportion_style(g::ProportionStyle::Donut),
        )
    });
    assert!(shows(&s, "$100") && shows(&s, "Total"));
    click(&mut s, "chart-plot");
    press(&mut s, NamedKey::End);
    assert!(shows(&s, "$40") && shows(&s, "40%"));
}

#[test]
fn chart_streams_into_reserved_slots_without_rescaling() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount(move || {
        once::component(move || {
            let n = *keep.get_or_init(|| gui::Signal::new(1_usize));
            g::chart(move || {
                let data = (0..n.get()).map(|i| g::ChartDatum::one(format!("p{i}"), 2.0)).collect();
                g::ChartProps::new(g::ChartType::Line, data)
                    .domain(Some((0.0, 6.0)))
                    .expected_count(Some(6))
            })
        })
    });
    let n: gui::Signal<usize> = *slot.get().expect("mounted");
    let ticks = texts(&s).into_iter().filter(|t| t == "6" || t == "0").count();
    act(&mut s, || n.set(5));
    let after = texts(&s).into_iter().filter(|t| t == "6" || t == "0").count();
    assert_eq!(ticks, after, "the axis holds while points arrive");
    assert!(bounds(&s, "chart-plot").is_some());
}

// ---------------------------------------------------------------- comparison table

fn hosts() -> g::ComparisonTableProps {
    g::ComparisonTableProps::new(
        vec![
            g::ComparisonOption::new("neon", "Neon")
                .value("price", 19.0)
                .value("branching", true)
                .recommended(true),
            g::ComparisonOption::new("rds", "RDS")
                .value("price", 31.0)
                .value("branching", false),
        ],
        vec![
            g::ComparisonAttribute::new("price", "Monthly price")
                .kind(g::AttributeType::Currency)
                .better(Some(g::Better::Lower)),
            g::ComparisonAttribute::new("branching", "Database branching").kind(g::AttributeType::Boolean),
        ],
    )
    .title(Some("Postgres".to_owned()))
}

#[test]
fn comparison_table_marks_the_best_value_with_a_word_and_reads_booleans_as_yes_or_no() {
    let mut s = mount_sized(800, 480, || g::comparison_table(hosts()));
    assert_eq!(count(&s, "comparison-table-best"), 1);
    assert!(shows(&s, "Lowest") && shows(&s, "$19") && shows(&s, "Recommended"));
    let cells = with_role(&mut s, "Cell");
    assert!(
        cells.iter().any(|h| h.label.as_deref() == Some("$19, Lowest")),
        "{cells:?}"
    );
    assert!(cells.iter().any(|h| h.label.as_deref() == Some("Yes")));
    assert!(cells.iter().any(|h| h.label.as_deref() == Some("No")));
    assert_eq!(with_role(&mut s, "ColumnHeader").len(), 2);
    assert_eq!(with_role(&mut s, "RowHeader").len(), 2);
}

#[test]
fn comparison_table_choosing_reports_once_then_reads_chosen_and_locks_the_others() {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let log = picks.clone();
    let keep = Rc::new(OnceCell::new());
    let mut s = mount_sized(800, 480, move || {
        let log = log.clone();
        once::component(move || {
            let chosen = *keep.get_or_init(|| gui::Signal::new(None::<String>));
            g::comparison_table(move || {
                let log = log.clone();
                hosts().selected_id(chosen.get()).on_select(move |id| {
                    log.borrow_mut().push(id.clone());
                    chosen.set(Some(id));
                })
            })
        })
    });
    assert_eq!(count(&s, "comparison-table-choose"), 2);
    click(&mut s, "comparison-table-choose");
    assert_eq!(picks.borrow().as_slice(), ["neon".to_owned()]);
    assert!(shows(&s, "Chosen"));
    let buttons = with_role(&mut s, "Button");
    assert!(
        buttons
            .iter()
            .any(|b| b.label.as_deref() == Some("Choose RDS") && b.disabled),
        "{buttons:?}"
    );
    click(&mut s, "comparison-table-choose");
    assert_eq!(picks.borrow().len(), 1, "a choice is reported once");
}

#[test]
fn comparison_table_reserves_columns_while_options_stream() {
    let s = mount_sized(800, 480, || {
        g::comparison_table(hosts().expected_options(Some(4)).streaming(true))
    });
    assert_eq!(count(&s, "comparison-table-reserved"), 2);
}

// ---------------------------------------------------------------- form widget

type Sent = Rc<RefCell<Vec<g::FormValues>>>;

fn project_form(sent: Sent, answer: bool) -> g::FormWidgetProps {
    g::FormWidgetProps::new(vec![
        g::FormField::new("project", "Project name", g::FieldType::Text)
            .required(true)
            .pattern(Some("[a-z0-9-]{3,40}".to_owned()))
            .pattern_message(Some("Use 3 to 40 lowercase letters, digits or dashes.".to_owned())),
        g::FormField::new("owner", "Owner email", g::FieldType::Email).required(true),
        g::FormField::new("seats", "Seats", g::FieldType::Number),
    ])
    .title(Some("Staging".to_owned()))
    .on_submit(move |v, reply| {
        sent.borrow_mut().push(v);
        if answer {
            reply.done(None);
        } else {
            reply.failed("The project name is taken. Pick another.");
        }
    })
}

#[test]
fn form_widget_shows_errors_on_submit_not_while_typing_and_focuses_the_first_invalid_field() {
    let sent: Sent = Rc::default();
    let log = sent.clone();
    let mut s = mount(move || g::form_widget(project_form(log, true)));
    click(&mut s, "form-widget-input");
    type_text(&mut s, "Bad");
    assert!(!has(&s, "form-widget-field-error"), "no error while typing");
    click(&mut s, "form-widget-submit");
    assert!(sent.borrow().is_empty(), "invalid values are never sent");
    assert!(shows(&s, "Use 3 to 40 lowercase letters, digits or dashes."));
    assert!(shows(&s, "Enter owner email."));
    assert!(shows(&s, "Seats (optional)"), "optional fields say so");
    // Focus went to the first invalid field: typing lands there.
    press(&mut s, NamedKey::End);
    for _ in 0..3 {
        press(&mut s, NamedKey::Backspace);
    }
    type_text(&mut s, "checkout-staging");
    assert!(!shows(&s, "Use 3 to 40 lowercase letters, digits or dashes."));
}

#[test]
fn form_widget_sends_valid_values_once_with_numbers_as_numbers_then_shows_the_summary() {
    let sent: Sent = Rc::default();
    let log = sent.clone();
    let mut s = mount(move || g::form_widget(project_form(log, true)));
    click(&mut s, "form-widget-input");
    type_text(&mut s, "checkout-staging");
    press(&mut s, NamedKey::Tab);
    type_text(&mut s, "ada@example.com");
    press(&mut s, NamedKey::Tab);
    type_text(&mut s, "3");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().len(), 1);
    let v = sent.borrow().first().cloned().expect("sent");
    assert_eq!(v.get("seats"), Some(&serde_json::json!(3.0)));
    assert_eq!(v.get("owner"), Some(&serde_json::json!("ada@example.com")));
    assert!(has(&s, "form-widget-summary") && !has(&s, "form-widget-submit"));
    assert!(shows(&s, "checkout-staging"));
}

#[test]
fn form_widget_a_failed_submit_keeps_the_form_editable_with_the_message() {
    let sent: Sent = Rc::default();
    let log = sent.clone();
    let mut s = mount(move || g::form_widget(project_form(log, false)));
    click(&mut s, "form-widget-input");
    type_text(&mut s, "taken");
    press(&mut s, NamedKey::Tab);
    type_text(&mut s, "ada@example.com");
    click(&mut s, "form-widget-submit");
    assert_eq!(sent.borrow().len(), 1);
    assert!(shows(&s, "The project name is taken. Pick another."));
    assert!(has(&s, "form-widget-submit"), "still editable");
}

#[test]
fn form_widget_restored_from_history_is_a_summary_and_streaming_holds_submit() {
    let s = mount(|| {
        g::form_widget(
            g::FormWidgetProps::new(vec![g::FormField::new("a", "Name", g::FieldType::Text)])
                .status(Some(g::FormStatus::Submitted))
                .values(Some(g::FormValues::from([("a".to_owned(), serde_json::json!("Ada"))]))),
        )
    });
    assert!(has(&s, "form-widget-summary") && shows(&s, "Ada"));
    let mut s = mount(|| {
        g::form_widget(
            g::FormWidgetProps::new(vec![g::FormField::new("a", "Name", g::FieldType::Text).required(true)])
                .streaming(true)
                .expected_fields(Some(3)),
        )
    });
    assert_eq!(count(&s, "form-widget-reserved"), 2);
    let held = with_role(&mut s, "Button");
    assert!(
        held.iter()
            .any(|b| b.label.as_deref() == Some("Send to agent") && b.disabled),
        "{held:?}"
    );
}

// ---------------------------------------------------------------- calculator widget

fn doubler() -> g::CalculatorWidgetProps {
    g::CalculatorWidgetProps::new(
        vec![
            g::CalculatorInput::new("a", "Amount", 0.0, 100.0)
                .step(Some(5.0))
                .default_value(Some(10.0)),
        ],
        vec![g::CalculatorOutput::new("twice", "Twice", "a * 2").primary(true)],
    )
}

#[test]
fn calculator_widget_slider_keys_drive_the_result_and_the_headline_is_announced_after_adjusting_stops() {
    let mut s = mount(|| g::calculator_widget(doubler()));
    assert!(shows(&s, "20"));
    let thumb = with_role(&mut s, "Slider");
    assert_eq!(thumb.len(), 1);
    click(&mut s, "slider-thumb");
    press(&mut s, NamedKey::ArrowRight);
    assert!(shows(&s, "30"), "{:?}", texts(&s));
    press(&mut s, NamedKey::End);
    assert!(shows(&s, "200"));
    let status = |s: &mut gui::Scenario| {
        with_role(s, "Status")
            .into_iter()
            .find_map(|h| h.label)
            .unwrap_or_default()
    };
    assert_eq!(status(&mut s), "", "not announced on every step");
    step(&mut s, 700);
    assert_eq!(status(&mut s), "Twice 200");
}

#[test]
fn calculator_widget_exact_field_commits_snapped_on_enter_and_escape_discards() {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let log = changes.clone();
    let mut s = mount(move || {
        g::calculator_widget(doubler()).on_values_change(move |v: std::collections::BTreeMap<String, f64>| {
            log.borrow_mut().push(v.get("a").copied())
        })
    });
    click(&mut s, "calculator-widget-field");
    for _ in 0..4 {
        press(&mut s, NamedKey::Backspace);
    }
    type_text(&mut s, "43");
    assert!(shows(&s, "20"), "nothing changes until Enter");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        changes.borrow().last().copied().flatten(),
        Some(45.0),
        "snapped to the step"
    );
    assert!(shows(&s, "90"));
    for _ in 0..4 {
        press(&mut s, NamedKey::Backspace);
    }
    type_text(&mut s, "999");
    press(&mut s, NamedKey::Escape);
    assert!(shows(&s, "90"));
    assert_eq!(changes.borrow().len(), 1);
}

#[test]
fn calculator_widget_follows_a_controlled_value_and_sends_numbers_back() {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let log = sent.clone();
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount(move || {
        let log = log.clone();
        once::component(move || {
            let values =
                *keep.get_or_init(|| gui::Signal::new(std::collections::BTreeMap::from([("a".to_owned(), 30.0)])));
            g::calculator_widget(doubler().on_submit(move |_, r| log.borrow_mut().push(r.get("twice").copied())))
                .values(values)
        })
    });
    let values: gui::Signal<std::collections::BTreeMap<String, f64>> = *slot.get().expect("mounted");
    assert!(shows(&s, "60"));
    act(&mut s, || {
        values.set(std::collections::BTreeMap::from([("a".to_owned(), 7.0)]))
    });
    assert!(shows(&s, "10"), "a controlled value snaps too: 7 is 5, twice is 10");
    click(&mut s, "calculator-widget-submit");
    assert_eq!(sent.borrow().as_slice(), [Some(10.0)]);
}

// ---------------------------------------------------------------- gen-ui renderer

type Actions = Rc<RefCell<Vec<g::GenUiAction>>>;

fn render_spec(spec: &'static str, actions: Actions) -> gui::Scenario {
    mount_sized(720, 900, move || {
        let log = actions.clone();
        g::gen_ui(g::GenUiProps::new(spec)).on_action(move |a| log.borrow_mut().push(a))
    })
}

#[test]
fn gen_ui_draws_a_stack_of_widgets_and_notes_the_first_failing_path() {
    let spec = r##"{ "type": "stack", "children": [
        { "type": "text", "props": { "text": "Build times", "variant": "heading" } },
        { "type": "chart", "props": { "type": "bar", "unit": "s",
          "data": [{ "label": "#1", "value": 268 }, { "label": "#2", "value": "fast" }] } },
        { "type": "stat", "props": { "label": "p95", "value": 121, "unit": "ms" } }
    ] }"##;
    let s = render_spec(spec, Rc::default());
    assert!(shows(&s, "Build times") && shows(&s, "p95"));
    assert!(
        has(&s, "chart-error"),
        "an invalid chart keeps its frame and offers the table"
    );
    assert!(shows(&s, "props.data.1.value: Expected number"), "{:?}", texts(&s));
    assert_eq!(count(&s, "gen-ui-widget"), 3);
}

#[test]
fn gen_ui_names_an_unknown_type_and_lists_the_supported_ones() {
    let mut s = render_spec(r#"{ "type": "hologram", "props": {} }"#, Rc::default());
    assert!(shows(
        &s,
        &format!(
            "Unknown widget \u{201c}hologram\u{201d}. Supported: {}.",
            g::GEN_UI_TYPES.join(", ")
        )
    ));
    assert!(!with_role(&mut s, "Alert").is_empty());
    let s = render_spec(r#"{ "type": "chart", "props": { "data": [1, 2"#, Rc::default());
    assert!(has(&s, "gen-ui-invalid"), "complete input must parse");
}

#[test]
fn gen_ui_streams_finished_items_holds_the_one_being_written_and_notes_nothing_until_complete() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount_sized(720, 700, move || {
        once::component(move || {
            let text = *keep.get_or_init(|| gui::Signal::new(String::new()));
            g::gen_ui(move || g::GenUiProps::new(text.get()).streaming(true))
        })
    });
    let text: gui::Signal<String> = *slot.get().expect("mounted");
    let full = r##"{"type":"chart","props":{"type":"bar","title":"CI","unit":"s","data":[{"label":"#1","value":268},{"label":"#2","value":"x"},{"label":"#3","value":251}]}}"##;
    let mut table_rows = Vec::new();
    for end in (0..=full.len()).step_by(18).chain([full.len()]) {
        let part = full.get(..end).unwrap_or(full).to_owned();
        act(&mut s, || text.set(part));
        assert!(
            !has(&s, "gen-ui-note") && !has(&s, "gen-ui-invalid"),
            "no note while streaming at {end}"
        );
        table_rows.push(count(&s, "chart-table-row"));
    }
    assert!(
        table_rows.windows(2).all(|w| w[0] <= w[1]),
        "rows only arrive: {table_rows:?}"
    );
    let spec = g::resolve_gen_ui(
        &g::GenUiInput::from(r#"{"type":"chart","props":{"data":[{"value":268},{"value":26"#),
        true,
    );
    let g::GenUiNode::Widget { props, .. } = spec else {
        panic!("a widget")
    };
    assert_eq!(
        props["data"].as_array().map(Vec::len),
        Some(1),
        "the bar being written waits"
    );
}

#[test]
fn gen_ui_reads_a2ui_bindings_and_a_button_sends_its_action_and_context() {
    let actions: Actions = Rc::default();
    let mut s = render_spec(chatcn::gallery::generative_ui::gen_ui_renderer::A2UI, actions.clone());
    assert!(shows(&s, "Lisbon") && shows(&s, "21\u{b0}"), "{:?}", texts(&s));
    click(&mut s, "gen-ui-button");
    let got = actions.borrow();
    let [a] = got.as_slice() else {
        panic!("one action: {got:?}")
    };
    assert_eq!(a.name, "button");
    assert_eq!(
        a.payload,
        Some(serde_json::json!({ "action": "plan_day", "payload": { "city": "Lisbon" } }))
    );
}

#[test]
fn gen_ui_form_submit_goes_through_on_action_with_a_reply() {
    let actions: Actions = Rc::default();
    let spec = r#"{ "type": "form", "id": "signup", "props": { "fields": [
        { "name": "email", "label": "Email", "type": "email", "required": true, "defaultValue": "ada@example.com" } ] } }"#;
    let mut s = render_spec(spec, actions.clone());
    click(&mut s, "form-widget-submit");
    let a = actions.borrow().first().cloned().expect("submitted");
    assert_eq!(
        (a.name.as_str(), a.widget.as_str(), a.id.as_deref()),
        ("form.submit", "form", Some("signup"))
    );
    assert_eq!(a.values, Some(serde_json::json!({ "email": "ada@example.com" })));
    act(&mut s, || a.reply.expect("a reply").done(None));
    assert!(has(&s, "form-widget-summary"));
}

#[test]
fn gen_ui_renders_a_render_ui_tool_call_and_reads_its_streaming_input_text() {
    let call = chatcn::agents::ToolCallProps::new("render_ui", chatcn::contract::ToolDisplayState::InputStreaming)
        .input_text(Some(r#"{"type":"text","props":{"text":"Hel"#.to_owned()));
    let read = g::gen_ui_from_call(&call).expect("a spec");
    assert!(read.streaming);
    let s = mount(move || {
        let renderers = g::gen_ui_renderers(|_| {});
        chatcn::agents::render_tool_part(call, &renderers)
    });
    assert!(shows(&s, "Hel"));
    let part = chatcn::contract::ChatcnPart::Data {
        name: "genui".to_owned(),
        id: None,
        data: serde_json::json!({ "type": "text", "props": { "text": "Hi" } }),
    };
    assert_eq!(
        g::gen_ui_from_part(&part),
        Some(g::GenUiProps::new(
            serde_json::json!({ "type": "text", "props": { "text": "Hi" } })
        ))
    );
}

// ---------------------------------------------------------------- weather card

fn forecast(sky: g::WeatherCondition) -> g::WeatherCardProps {
    g::WeatherCardProps::new("Lisbon")
        .temp(Some(21.0))
        .high(Some(24.0))
        .low(Some(14.0))
        .condition(Some(sky))
        .hourly(vec![
            g::WeatherHour::new("Now", 21.0).precip(Some(10.0)),
            g::WeatherHour::new("18:00", 19.0)
                .condition(Some(g::WeatherCondition::Rain))
                .precip(Some(60.0)),
        ])
        .daily(vec![
            g::WeatherDay::new("Tue", 12.0, 19.0)
                .condition(Some(g::WeatherCondition::Rain))
                .precip(Some(80.0)),
            g::WeatherDay::new("Sat", 16.0, 28.0),
        ])
}

/// The bounds of every node named `name`, in tree order.
fn all_bounds(s: &gui::Scenario, name: &str) -> Vec<gui::Bounds> {
    s.last()
        .nodes
        .iter()
        .filter(|n| n.name == Some(name))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect()
}

#[test]
fn weather_card_reads_the_temperature_and_each_day_in_words_and_hides_the_range_bars() {
    let mut s = mount(|| g::weather_card(forecast(g::WeatherCondition::PartlyCloudy)));
    assert!(shows(&s, "21\u{b0}") && shows(&s, "Partly cloudy \u{b7} H 24\u{b0} L 14\u{b0}"));
    assert!(shows(&s, "60%") && !shows(&s, "10%"), "rain chance shows from 30%");
    let heard = heard(&mut s);
    let said = |w: &str| heard.iter().any(|h| h.label.as_deref() == Some(w));
    assert!(said("21 degrees Celsius"), "{heard:?}");
    assert!(
        said("Tue, rain, 80% chance of rain, low 12, high 19 degrees"),
        "{heard:?}"
    );
    assert!(said("Sat, low 16, high 28 degrees"), "{heard:?}");
    assert_eq!(count(&s, "weather-card-range"), 2);
}

#[test]
fn weather_card_ranges_share_one_scale_across_the_week() {
    let s = mount_sized(600, 700, || g::weather_card(forecast(g::WeatherCondition::Clear)));
    let fills = all_bounds(&s, "weather-card-range-fill");
    let track = bounds(&s, "weather-card-range").expect("a track");
    let [tue, sat] = fills.as_slice() else {
        panic!("two days: {fills:?}")
    };
    // Scale 12..28: Tue starts at the left edge, Sat ends at the right edge.
    assert!((tue.x - track.x).abs() < 0.5, "{tue:?} {track:?}");
    assert!(
        (sat.x + sat.width - (track.x + track.width)).abs() < 0.5,
        "{sat:?} {track:?}"
    );
    assert!(tue.width < sat.width);
}

#[test]
fn weather_card_loading_is_a_skeleton_and_an_error_offers_retry() {
    let s = mount(|| g::weather_card(g::WeatherCardProps::new("Lisbon").loading(true)));
    assert!(has(&s, "weather-card-loading") && !has(&s, "weather-card-temp"));
    let tries = Rc::new(RefCell::new(0));
    let log = tries.clone();
    let mut s = mount(move || {
        g::weather_card(
            g::WeatherCardProps::new("Atlantis")
                .error(Some("No forecast.".to_owned()))
                .on_retry(move || {
                    *log.borrow_mut() += 1;
                }),
        )
    });
    assert!(shows(&s, "No forecast.") && !with_role(&mut s, "Alert").is_empty());
    click(&mut s, "weather-card-retry");
    assert_eq!(*tries.borrow(), 1);
}

// ---------------------------------------------------------------- timeline widget

#[test]
fn timeline_widget_steps_read_their_status_and_the_current_one_is_marked() {
    let step = |id: &str, s: g::TimelineStatus| g::TimelineItem::new(id, format!("Do {id}")).status(Some(s));
    let mut s = mount(move || {
        g::timeline_widget(
            g::TimelineWidgetProps::new(vec![
                step("a", g::TimelineStatus::Done),
                step("b", g::TimelineStatus::Current),
                step("c", g::TimelineStatus::Skipped),
            ])
            .variant(g::TimelineVariant::Steps),
        )
    });
    let items = with_role(&mut s, "ListItem");
    let labels: Vec<_> = items.iter().filter_map(|h| h.label.clone()).collect();
    assert_eq!(
        labels,
        [
            "Step 1 of 3, done: Do a",
            "Step 2 of 3, current: Do b",
            "Step 3 of 3, skipped: Do c"
        ]
    );
    let tree = gui::access::tree(s.last(), None, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    let current: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.aria_current().is_some())
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect();
    assert_eq!(current, ["Step 2 of 3, current: Do b"]);
    assert_eq!(count(&s, "timeline-widget-rail"), 2, "no rail after the last entry");
}

#[test]
fn timeline_widget_groups_entries_under_headings_and_reserves_rows_while_streaming() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount(move || {
        once::component(move || {
            let n = *keep.get_or_init(|| gui::Signal::new(1_usize));
            g::timeline_widget(move || {
                let all = [("1", "Fri"), ("2", "Fri"), ("3", "Sat")];
                let items = all
                    .iter()
                    .take(n.get())
                    .map(|(id, d)| g::TimelineItem::new(*id, format!("Item {id}")).group(Some((*d).to_owned())))
                    .collect();
                g::TimelineWidgetProps::new(items)
                    .streaming(n.get() < 3)
                    .expected_count(Some(3))
            })
        })
    });
    let n: gui::Signal<usize> = *slot.get().expect("mounted");
    assert_eq!(count(&s, "timeline-widget-reserved"), 2);
    assert_eq!(count(&s, "timeline-widget-group"), 1);
    act(&mut s, || n.set(3));
    assert_eq!(count(&s, "timeline-widget-reserved"), 0);
    assert_eq!(count(&s, "timeline-widget-group"), 2);
    assert_eq!(count(&s, "timeline-widget-item"), 3);
    assert_eq!(with_role(&mut s, "Heading").len(), 2);
}

// ---------------------------------------------------------------- confirmation card

type Replies = Rc<RefCell<Vec<g::ActionReply>>>;

fn booking(log: Replies) -> g::ConfirmationCardProps {
    g::ConfirmationCardProps::new("Book this flight?")
        .details(vec![g::ConfirmationDetail::new("Flight", "UA 1532")])
        .line_items(vec![g::ConfirmationLine::new("Fare", 412.0)])
        .total(Some(455.81))
        .confirm_label("Book flight".to_owned())
        .on_confirm(move |r| log.borrow_mut().push(r))
}

fn confirm_disabled(s: &mut gui::Scenario) -> bool {
    with_role(s, "Button")
        .iter()
        .find(|b| b.label.as_deref() == Some("Book flight"))
        .expect("confirm")
        .disabled
}

#[test]
fn confirmation_card_arms_confirm_after_the_delay_and_shows_the_reference_once_done() {
    let replies: Replies = Rc::default();
    let log = replies.clone();
    let mut s = mount(move || g::confirmation_card(booking(log)));
    assert!(shows(&s, "$455.81") && shows(&s, "Needs your confirmation"));
    assert!(confirm_disabled(&mut s), "not armed yet");
    click(&mut s, "confirmation-card-confirm");
    assert!(replies.borrow().is_empty(), "a click before arming does nothing");
    step(&mut s, 600);
    assert!(!confirm_disabled(&mut s));
    click(&mut s, "confirmation-card-confirm");
    click(&mut s, "confirmation-card-confirm");
    assert_eq!(replies.borrow().len(), 1, "busy takes no second press");
    assert!(shows(&s, "Confirming"));
    let reply = replies.borrow()[0];
    act(&mut s, || reply.done(Some("PNR K7Q2ZD".to_owned())));
    assert!(shows(&s, "Confirmed \u{b7} PNR K7Q2ZD"));
    assert!(!has(&s, "confirmation-card-confirm"));
}

#[test]
fn confirmation_card_waits_while_streaming_and_a_failure_keeps_confirm_with_the_message() {
    let replies: Replies = Rc::default();
    let log = replies.clone();
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount(move || {
        let log = log.clone();
        once::component(move || {
            let streaming = *keep.get_or_init(|| gui::Signal::new(true));
            g::confirmation_card(move || booking(log.clone()).streaming(streaming.get()))
        })
    });
    let streaming: gui::Signal<bool> = *slot.get().expect("mounted");
    assert!(has(&s, "confirmation-card-reserved"));
    step(&mut s, 1000);
    assert!(confirm_disabled(&mut s), "no confirming rows nobody has seen");
    act(&mut s, || streaming.set(false));
    assert!(confirm_disabled(&mut s), "arms 600 ms after streaming ends");
    step(&mut s, 600);
    click(&mut s, "confirmation-card-confirm");
    let reply = replies.borrow()[0];
    act(&mut s, || reply.failed("The fare changed. Nothing was charged."));
    assert!(shows(&s, "The fare changed. Nothing was charged.") && !with_role(&mut s, "Alert").is_empty());
    assert!(
        confirm_disabled(&mut s),
        "re-arms after the delay, as when it first became available"
    );
    step(&mut s, 600);
    assert!(!confirm_disabled(&mut s), "the user may try again");
    act(&mut s, || reply.done(None));
    assert!(!shows(&s, "Confirmed"), "an answer to a finished attempt is dropped");
}

#[test]
fn confirmation_card_counts_down_a_held_price_then_asks_for_a_new_quote() {
    let mut s = mount(|| {
        let at = gui::clock::current_time() + std::time::Duration::from_secs(3);
        g::confirmation_card(booking(Rc::default()).expires_at(Some(at)))
    });
    assert!(shows(&s, "Held for 0:03"), "{:?}", texts(&s));
    step(&mut s, 1000);
    assert!(shows(&s, "Held for 0:02"));
    step(&mut s, 2000);
    assert!(shows(&s, "This price expired. Ask for a new quote."));
    assert!(!has(&s, "confirmation-card-confirm"));
}

#[test]
fn confirmation_card_cancel_reports_once_and_says_nothing_was_done() {
    let cancels = Rc::new(RefCell::new(0));
    let log = cancels.clone();
    let mut s = mount(move || g::confirmation_card(booking(Rc::default()).on_cancel(move || *log.borrow_mut() += 1)));
    click(&mut s, "confirmation-card-cancel");
    assert_eq!(*cancels.borrow(), 1);
    assert!(shows(&s, "Cancelled. Nothing was done.") && !has(&s, "confirmation-card-cancel"));
}

// ---------------------------------------------------------------- card carousel

fn cafes(n: usize) -> Vec<g::CarouselItem> {
    (0..n)
        .map(|i| {
            g::CarouselItem::new(format!("c{i}"), format!("Cafe {i}"))
                .subtitle(Some("Coffee bar".to_owned()))
                .rating(Some(4.6))
                .reviews(Some(2100))
                .meta(vec!["0.4 km".to_owned()])
        })
        .collect()
}

fn disabled_named(s: &mut gui::Scenario, label: &str) -> bool {
    with_role(s, "Button")
        .iter()
        .find(|b| b.label.as_deref() == Some(label))
        .expect("the button")
        .disabled
}

#[test]
fn card_carousel_names_each_slide_and_its_arrows_page_and_disable_at_either_end() {
    let mut s = mount(|| {
        g::card_carousel(
            g::CardCarouselProps::new(cafes(6))
                .title(Some("Places".to_owned()))
                .on_select(|_, _| {}),
        )
    });
    let heard = heard(&mut s);
    assert!(
        heard
            .iter()
            .any(|h| h.role == "Region" && h.label.as_deref() == Some("Places"))
    );
    assert!(
        heard.iter().any(|h| h.label.as_deref() == Some("2 of 6: Cafe 1")),
        "{heard:?}"
    );
    assert!(
        heard
            .iter()
            .any(|h| h.label.as_deref() == Some("Cafe 0, Coffee bar, rated 4.6 of 5, 2.1K reviews, 0.4 km"))
    );
    assert!(shows(&s, "(2.1K)"));
    assert!(disabled_named(&mut s, "Previous results"), "at the start");
    assert!(!disabled_named(&mut s, "Next results"));
    let x0 = bounds(&s, "card-carousel-slide").expect("a slide").x;
    click(&mut s, "card-carousel-next");
    let x1 = bounds(&s, "card-carousel-slide").expect("a slide").x;
    assert!(x1 < x0 - 200.0, "paged a view of cards: {x0} -> {x1}");
    assert!(!disabled_named(&mut s, "Previous results"));
    for _ in 0..4 {
        if !disabled_named(&mut s, "Next results") {
            click(&mut s, "card-carousel-next");
        }
    }
    assert!(disabled_named(&mut s, "Next results"), "at the end");
    click(&mut s, "card-carousel-previous");
    assert!(!disabled_named(&mut s, "Next results"));
}

#[test]
fn card_carousel_picks_by_click_and_enter_once_and_opens_links() {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let (p, o) = (picks.clone(), opened.clone());
    let mut s = mount(move || {
        let (p, o) = (p.clone(), o);
        let mut items = cafes(3);
        if let Some(last) = items.last_mut() {
            last.href = Some("https://example.com/cafe-2".to_owned());
        }
        g::card_carousel(
            g::CardCarouselProps::new(items)
                .on_select(move |it, i| p.borrow_mut().push((it.id, i)))
                .on_open_url(move |href| o.borrow_mut().push(href)),
        )
    });
    click(&mut s, "card-carousel-card");
    assert_eq!(*picks.borrow(), vec![("c0".to_owned(), 0)]);
    assert_eq!(with_role(&mut s, "Link").len(), 1, "a card with an href is a link");
    // The click left focus on the first card: Tab moves to the next one.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(picks.borrow().last(), Some(&("c1".to_owned(), 1)));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(*opened.borrow(), vec!["https://example.com/cafe-2".to_owned()]);
    assert_eq!(picks.borrow().len(), 2, "a link opens, it does not also select");
}

#[test]
fn card_carousel_reserves_cards_while_loading_and_streaming_and_says_when_empty() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount(move || {
        once::component(move || {
            let (n, streaming, loading) = *keep.get_or_init(|| {
                (
                    gui::Signal::new(0_usize),
                    gui::Signal::new(false),
                    gui::Signal::new(true),
                )
            });
            g::card_carousel(move || {
                g::CardCarouselProps::new(cafes(n.get()))
                    .expected_count(4)
                    .loading(loading.get())
                    .streaming(streaming.get())
                    .empty(Some("No cafes nearby.".to_owned()))
            })
        })
    });
    let (n, streaming, loading): (gui::Signal<usize>, gui::Signal<bool>, gui::Signal<bool>) =
        *slot.get().expect("mounted");
    assert_eq!(count(&s, "card-carousel-reserved"), 4);
    act(&mut s, || {
        loading.set(false);
        streaming.set(true);
        n.set(1);
    });
    assert_eq!(count(&s, "card-carousel-slide"), 1);
    assert_eq!(count(&s, "card-carousel-reserved"), 3, "the rest stays reserved");
    act(&mut s, || n.set(3));
    assert_eq!(count(&s, "card-carousel-reserved"), 1);
    act(&mut s, || {
        streaming.set(false);
        n.set(0);
    });
    assert!(shows(&s, "No cafes nearby.") && !has(&s, "card-carousel-rail"));
}

#[test]
fn gen_ui_draws_a_carousel_whose_pick_is_a_select_action_and_a_map() {
    let actions: Actions = Rc::default();
    let spec = r#"{ "type": "stack", "children": [
        { "type": "carousel", "id": "cafes", "props": { "title": "Cafes",
          "items": [{ "id": "sg", "title": "Sightglass", "rating": 4.6 }, { "id": "sf", "title": "Saint Frank" }] } },
        { "type": "map", "props": { "name": "Moscone Center West", "lat": 37.7842, "lng": -122.4016 } }
    ] }"#;
    let mut s = render_spec(spec, actions.clone());
    assert_eq!(count(&s, "card-carousel-slide"), 2);
    assert!(shows(&s, "37.7842\u{b0}N, 122.4016\u{b0}W"));
    click(&mut s, "card-carousel-card");
    let a = actions.borrow().first().cloned().expect("picked");
    assert_eq!((a.name.as_str(), a.widget.as_str()), ("select", "carousel"));
    assert_eq!(a.values, Some(serde_json::json!("sg")));
    assert!(!with_role(&mut s, "Image").is_empty());
}

// ---------------------------------------------------------------- map placeholder

#[test]
fn map_placeholder_frame_names_the_place_and_directions_open_osm_at_the_coordinates() {
    let opened = Rc::new(RefCell::new(Vec::new()));
    let o = opened.clone();
    let mut s = mount(move || {
        g::map_placeholder(
            g::MapPlaceholderProps::new("Moscone Center West")
                .address(Some("800 Howard St".to_owned()))
                .lat(Some(37.7842))
                .lng(Some(-122.4016))
                .meta(vec!["Conference venue".to_owned(), "12 min walk".to_owned()])
                .on_open_url(move |h| o.borrow_mut().push(h)),
        )
    });
    let images = with_role(&mut s, "Image");
    assert!(
        images
            .iter()
            .any(|h| h.label.as_deref() == Some("Map of Moscone Center West, 37.7842\u{b0}N, 122.4016\u{b0}W")),
        "{images:?}"
    );
    assert!(shows(&s, "Conference venue \u{b7} 12 min walk"));
    click(&mut s, "map-placeholder-directions");
    assert_eq!(opened.borrow().len(), 1);
    assert!(opened.borrow()[0].starts_with("https://www.openstreetmap.org/?mlat=37.78420&mlon=-122.40160"));
    click(&mut s, "map-placeholder-copy");
    assert!(shows(&s, "Copied"));
    step(&mut s, 2000);
    assert!(shows(&s, "Copy address"));
}

#[test]
fn map_placeholder_without_coordinates_has_no_directions_and_the_same_place_draws_the_same_pattern() {
    let a = g::MapPlaceholderProps::new("A").lat(Some(37.7842)).lng(Some(-122.4016));
    let b = g::MapPlaceholderProps::new("B").lat(Some(37.7842)).lng(Some(-122.4016));
    let elsewhere = g::MapPlaceholderProps::new("A").lat(Some(35.6655)).lng(Some(139.7707));
    assert_eq!(a.seed(), b.seed(), "the pattern follows the coordinates, not the name");
    assert_ne!(a.seed(), elsewhere.seed());
    let s = mount(|| {
        g::map_placeholder(g::MapPlaceholderProps::new("Valencia St").address(Some("Valencia St, SF".to_owned())))
    });
    assert!(!has(&s, "map-placeholder-directions") && has(&s, "map-placeholder-copy"));
    assert!(!has(&s, "map-placeholder-coords"));
    let loading = mount(|| g::map_placeholder(g::MapPlaceholderProps::new("x").loading(true)));
    assert!(has(&loading, "map-placeholder-loading"));
    let off = mount(|| {
        g::map_placeholder(
            g::MapPlaceholderProps::new("x")
                .lat(Some(1.0))
                .lng(Some(2.0))
                .directions(g::MapDirections::Off),
        )
    });
    assert!(!has(&off, "map-placeholder-directions"));
}

// ---------------------------------------------------------------- quick replies

type Answers = Rc<RefCell<Vec<g::QuickReplyAnswer>>>;

fn replies(log: Answers) -> g::QuickRepliesProps {
    g::QuickRepliesProps::new(
        "How should I handle the flaky test?",
        vec![
            g::QuickReplyOption::new("fix", "Find the root cause"),
            g::QuickReplyOption::new("retry", "Add a retry for now"),
            g::QuickReplyOption::new("skip", "Skip it").disabled(true),
        ],
    )
    .allow_other(true)
    .on_submit(move |a| log.borrow_mut().push(a))
}

#[test]
fn quick_replies_single_sends_on_the_first_pick_once_and_locks_to_the_answer() {
    let answers: Answers = Rc::default();
    let log = answers.clone();
    let mut s = mount(move || g::quick_replies(replies(log)));
    assert!(
        with_role(&mut s, "Toolbar")
            .iter()
            .any(|h| h.label.as_deref() == Some("How should I handle the flaky test?"))
    );
    click(&mut s, "quick-replies-option");
    assert_eq!(answers.borrow().len(), 1);
    assert_eq!(answers.borrow()[0].values, vec!["fix".to_owned()]);
    assert!(!has(&s, "quick-replies-option"), "locked");
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("How should I handle the flaky test?, answered: Find the root cause")),
    );
}

#[test]
fn quick_replies_arrows_rove_skipping_disabled_and_number_keys_pick_while_focus_is_inside() {
    let answers: Answers = Rc::default();
    let log = answers.clone();
    let mut s = mount(move || g::quick_replies(replies(log)));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::ArrowRight);
    // The disabled third option is skipped: Other has focus; Tab leaves the toolbar in one press.
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "quick-replies-other-field"), "Enter on Other opens its field");
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "quick-replies-other-field"));
    press(&mut s, NamedKey::Home);
    s.type_text("2");
    s.settle().expect("settled");
    assert_eq!(answers.borrow().len(), 1);
    assert_eq!(answers.borrow()[0].values, vec!["retry".to_owned()]);
}

#[test]
fn quick_replies_other_sends_typed_text_on_enter() {
    let answers: Answers = Rc::default();
    let log = answers.clone();
    let mut s = mount(move || g::quick_replies(replies(log)));
    click(&mut s, "quick-replies-other");
    type_text(&mut s, "Quarantine it");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        *answers.borrow(),
        vec![g::QuickReplyAnswer {
            values: Vec::new(),
            other: Some("Quarantine it".to_owned())
        }]
    );
}

#[test]
fn quick_replies_multi_toggles_within_max_and_send_takes_the_picks_once() {
    let answers: Answers = Rc::default();
    let log = answers.clone();
    let mut s = mount(move || {
        g::quick_replies(
            replies(log)
                .allow_other(false)
                .options(vec![
                    g::QuickReplyOption::new("a", "Frankfurt"),
                    g::QuickReplyOption::new("b", "Virginia"),
                    g::QuickReplyOption::new("c", "Singapore"),
                ])
                .mode(g::QuickRepliesMode::Multi)
                .max(Some(2)),
        )
    });
    assert!(shows(&s, "Pick up to 2"));
    assert!(disabled_named(&mut s, "Send"));
    // The click left focus on Frankfurt; the arrow moves inside the toolbar.
    click(&mut s, "quick-replies-option");
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::Space);
    let singapore = heard(&mut s)
        .into_iter()
        .find(|h| h.label.as_deref() == Some("Singapore"))
        .expect("an option");
    assert!(singapore.disabled, "past max it is aria-disabled");
    let mut cmd = gui::Modifiers::default();
    cmd.command = true;
    s.press(NamedKey::Enter, cmd);
    s.settle().expect("settled");
    s.press(NamedKey::Enter, cmd);
    s.settle().expect("settled");
    assert_eq!(answers.borrow().len(), 1, "sent once");
    assert_eq!(answers.borrow()[0].values, vec!["a".to_owned(), "b".to_owned()]);
}

#[test]
fn quick_replies_reserve_placeholders_while_loading_and_a_given_answer_locks() {
    let s = mount(|| {
        g::quick_replies(
            g::QuickRepliesProps::new("Q", Vec::new())
                .loading(true)
                .expected_count(4),
        )
    });
    assert_eq!(count(&s, "quick-replies-placeholder"), 4);
    let s = mount(|| {
        g::quick_replies(replies(Rc::default()).answer(Some(g::QuickReplyAnswer {
            values: vec!["fix".to_owned()],
            other: Some("and file a bug".to_owned()),
        })))
    });
    assert!(shows(&s, "Find the root cause") && shows(&s, "and file a bug"));
    assert_eq!(count(&s, "quick-replies-option"), 0);
}

// ---------------------------------------------------------------- ticker card

fn quote() -> g::TickerCardProps {
    g::TickerCardProps::new("FLDN", Some(189.84))
        .previous_close(Some(186.12))
        .series(vec![
            (
                "1D".to_owned(),
                vec![
                    g::TickerPoint::new("09:30", 186.5),
                    g::TickerPoint::new("12:00", 188.0),
                    g::TickerPoint::new("16:00", 189.84),
                ],
            ),
            (
                "5D".to_owned(),
                vec![g::TickerPoint::new("Mon", 180.0), g::TickerPoint::new("Fri", 189.84)],
            ),
        ])
}

#[test]
fn ticker_card_reads_the_change_in_words_and_the_chart_is_a_slider_scrubbed_by_keys() {
    let mut s = mount(|| g::ticker_card(quote()));
    assert!(shows(&s, "$189.84") && shows(&s, "+$3.72 (+2.00%)") && shows(&s, "Today"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("up $3.72, 2.00%"))
    );
    let slider = with_role(&mut s, "Slider");
    assert_eq!(slider.len(), 1);
    assert_eq!(
        slider[0].label.as_deref(),
        Some("Price chart, low $186.50, high $189.84")
    );
    // Tab reaches the chart first.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Home);
    assert_eq!(text_in(&s, "ticker-card-price").as_deref(), Some("$186.50"));
    assert!(shows(&s, "09:30") && shows(&s, "+$0.38 (+0.20%)"));
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(text_in(&s, "ticker-card-price").as_deref(), Some("$188.00"));
    press(&mut s, NamedKey::Escape);
    assert_eq!(text_in(&s, "ticker-card-price").as_deref(), Some("$189.84"));
}

#[test]
fn ticker_card_ranges_measure_from_the_first_point_and_a_range_without_data_says_so() {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let p = picked.clone();
    let mut s = mount(move || g::ticker_card(quote().on_range_change(move |r| p.borrow_mut().push(r))));
    let ranges = all_bounds(&s, "ticker-card-range");
    assert_eq!(ranges.len(), 4);
    let five = ranges[1];
    s.click(five.x + five.width / 2.0, five.y + five.height / 2.0);
    s.settle().expect("settled");
    assert_eq!(*picked.borrow(), vec!["5D".to_owned()]);
    assert!(shows(&s, "+$9.84 (+5.47%)") && shows(&s, "Past 5 days"));
    let month = all_bounds(&s, "ticker-card-range")[2];
    s.click(month.x + month.width / 2.0, month.y + month.height / 2.0);
    s.settle().expect("settled");
    assert!(shows(&s, "No price history for this range."));
}

#[test]
fn ticker_card_skeleton_without_a_price_stale_note_and_error() {
    let s = mount(|| g::ticker_card(g::TickerCardProps::new("FLDN", None)));
    assert!(has(&s, "ticker-card-loading"));
    let s = mount(|| g::ticker_card(quote().stale(Some("Delayed 15 min".to_owned()))));
    assert!(has(&s, "ticker-card-stale") && shows(&s, "Delayed 15 min"));
    let mut s =
        mount(|| g::ticker_card(g::TickerCardProps::new("FLDN", None).error(Some("Rate limit reached.".to_owned()))));
    assert!(!with_role(&mut s, "Alert").is_empty() && shows(&s, "Rate limit reached."));
}

// ---------------------------------------------------------------- contact card

fn amara() -> g::ContactCardProps {
    g::ContactCardProps::new("Amara Nwosu")
        .job_title(Some("Staff engineer".to_owned()))
        .company(Some("Fieldnote".to_owned()))
        .email(Some("amara@fieldnote.studio".to_owned()))
        .phone(Some("+234 803 555 0142".to_owned()))
        .time_zone(Some(chatcn::composer::ScheduleZone::fixed("Africa/Lagos", 60)))
}

#[test]
fn contact_card_local_time_ticks_on_the_minute_and_email_and_call_open_their_links() {
    let opened = Rc::new(RefCell::new(Vec::new()));
    let emails = Rc::new(RefCell::new(0));
    let (o, e) = (opened.clone(), emails.clone());
    let mut s = mount(move || {
        let (o, e) = (o.clone(), e);
        g::contact_card(
            amara()
                .on_open_url(move |u| o.borrow_mut().push(u))
                .on_email(move || *e.borrow_mut() += 1),
        )
    });
    // The scripted clock starts at 12:00:00 UTC: 13:00 in Lagos.
    assert_eq!(text_in(&s, "contact-card-local-time").as_deref(), Some("1:00 PM"));
    assert!(shows(&s, "local time \u{b7} 1 h ahead"), "{:?}", texts(&s));
    step(&mut s, 59_000);
    assert_eq!(text_in(&s, "contact-card-local-time").as_deref(), Some("1:00 PM"));
    step(&mut s, 1_000);
    assert_eq!(text_in(&s, "contact-card-local-time").as_deref(), Some("1:01 PM"));
    click(&mut s, "contact-card-email-button");
    click(&mut s, "contact-card-call");
    assert_eq!(*emails.borrow(), 1);
    assert_eq!(
        *opened.borrow(),
        vec![
            "mailto:amara@fieldnote.studio".to_owned(),
            "tel:+2348035550142".to_owned()
        ]
    );
    let groups = with_role(&mut s, "Group");
    assert!(groups.iter().any(|h| h.label.as_deref() == Some("Email")));
    assert!(groups.iter().any(|h| h.label.as_deref() == Some("Phone")));
    assert!(heard(&mut s).iter().any(|h| h.label.as_deref() == Some("Copy email")));
    click(&mut s, "contact-card-copy");
    assert!(shows(&s, "Copied"));
}

#[test]
fn contact_card_business_says_open_in_words_and_marks_today_in_its_hours() {
    let lisbon = chatcn::composer::ScheduleZone::eu("Europe/Lisbon", 0);
    let mut s = mount(move || {
        g::contact_card(
            g::ContactCardProps::new("Padaria Ribeiro")
                .kind(g::ContactKind::Business)
                .time_zone(Some(lisbon))
                // 2026-06-15 is a Monday; 12:00 UTC is 13:00 in Lisbon.
                .hours(vec![g::ContactHours::new(1, "07:00", "13:30")]),
        )
    });
    assert!(shows(&s, "Closes soon") && shows(&s, "\u{b7} until 13:30"));
    assert!(!has(&s, "contact-card-hours-table"));
    click(&mut s, "contact-card-hours-toggle");
    assert_eq!(count(&s, "contact-card-hours-day"), 7);
    step(&mut s, 31 * 60_000);
    assert!(
        shows(&s, "Closed") && shows(&s, "\u{b7} opens Mon 07:00"),
        "{:?}",
        texts(&s)
    );
}

#[test]
fn contact_card_states_follow_their_props_while_mounted() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let retries = Rc::new(RefCell::new(0));
    let r = retries.clone();
    let mut s = mount(move || {
        let r = r.clone();
        once::component(move || {
            let state = *keep.get_or_init(|| gui::Signal::new(0_u8));
            g::contact_card(move || {
                let r = r.clone();
                match state.get() {
                    0 => amara().loading(true),
                    1 => amara()
                        .error(Some("Sign in again.".to_owned()))
                        .on_retry(move || *r.borrow_mut() += 1),
                    2 => g::ContactCardProps::new("").empty(Some("Nobody called Joaquim.".to_owned())),
                    _ => amara().layout(g::ContactLayout::Compact),
                }
            })
        })
    });
    let state: gui::Signal<u8> = *slot.get().expect("mounted");
    assert!(has(&s, "contact-card-loading"));
    act(&mut s, || state.set(1));
    assert!(shows(&s, "Contact unavailable") && !with_role(&mut s, "Alert").is_empty());
    click(&mut s, "contact-card-retry");
    assert_eq!(*retries.borrow(), 1);
    act(&mut s, || state.set(2));
    assert!(shows(&s, "No contact found") && shows(&s, "Nobody called Joaquim."));
    act(&mut s, || state.set(3));
    assert!(has(&s, "contact-card-compact") && shows(&s, "Staff engineer \u{b7} Fieldnote \u{b7} 1:00 PM"));
}

// ---------------------------------------------------------------- event card

fn at(secs: u64) -> std::time::SystemTime {
    std::time::UNIX_EPOCH
        .checked_add(std::time::Duration::from_secs(secs))
        .expect("a time")
}

/// The checkout review on 2026-10-29, 14:00 to 14:45 UTC, seen from Lisbon with the organiser in New York.
fn review() -> g::EventCardProps {
    use chatcn::composer::ScheduleZone;
    g::EventCardProps::new("Checkout redesign review", at(1_793_282_400), at(1_793_285_100))
        .time_zone(Some(ScheduleZone::eu("Europe/Lisbon", 0)))
        .secondary_time_zone(Some(ScheduleZone::us("America/New_York", -300)))
        .secondary_time_zone_label(Some("New York".to_owned()))
        .video_url(Some("https://meet.google.com/kxp".to_owned()))
        .attendees(vec![
            g::EventAttendee::new("Maya Okafor")
                .status(Some(g::Rsvp::Accepted))
                .organizer(true),
            g::EventAttendee::new("Jonas Weber").status(Some(g::Rsvp::Accepted)),
            g::EventAttendee::new("Ines Duarte").status(Some(g::Rsvp::Tentative)),
            g::EventAttendee::new("Ravi Shah").status(Some(g::Rsvp::Declined)),
            g::EventAttendee::new("Lena Park"),
            g::EventAttendee::new("Tomas Silva").status(Some(g::Rsvp::Accepted)),
        ])
}

fn status_words(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "Status").into_iter().filter_map(|h| h.label).collect()
}

#[test]
fn event_card_reads_when_in_two_zones_and_a_failed_reply_rolls_back_with_what_to_do() {
    let log: Replies = Rc::default();
    let keep = log.clone();
    let mut s = mount(move || g::event_card(review().on_rsvp_change(move |_, reply| keep.borrow_mut().push(reply))));
    assert!(
        shows(&s, "Thu 29 Oct \u{b7} 14:00 to 14:45 (45 min) UTC"),
        "{:?}",
        texts(&s)
    );
    assert!(shows(&s, "10:00 to 10:45 in New York"));
    let groups = with_role(&mut s, "Group");
    assert!(groups.iter().any(|h| h.label.as_deref() == Some("Your reply")));
    ok(s.click_text("Accept"));
    s.settle().expect("settled");
    assert_eq!(log.borrow().len(), 1);
    let first = log.borrow()[0];
    act(&mut s, || first.done(None));
    assert!(status_words(&mut s).iter().any(|w| w == "Reply sent: Going"));
    ok(s.click_text("Maybe"));
    s.settle().expect("settled");
    assert_eq!(log.borrow().len(), 2);
    let second = log.borrow()[1];
    act(&mut s, || {
        second.failed("The calendar did not answer. Try again in a minute.")
    });
    assert!(shows(&s, "The calendar did not answer. Try again in a minute."));
    assert!(!with_role(&mut s, "Alert").is_empty());
    // Accept is back: pressing it again sends nothing; Decline still sends.
    ok(s.click_text("Accept"));
    s.settle().expect("settled");
    assert_eq!(log.borrow().len(), 2, "the reply rolled back to Accept");
    ok(s.click_text("Decline"));
    s.settle().expect("settled");
    assert_eq!(log.borrow().len(), 3);
}

#[test]
fn event_card_names_the_overlap_opens_its_guests_and_adds_to_a_calendar() {
    let added: Rc<RefCell<Vec<(g::CalendarProvider, String)>>> = Rc::default();
    let joined: Rc<RefCell<Vec<String>>> = Rc::default();
    let (a, j) = (added.clone(), joined.clone());
    let mut s = mount(move || {
        let (a, j) = (a.clone(), j);
        g::event_card(
            review()
                .conflicts(vec![
                    g::EventConflict::new("Design sync", Some("14:00 to 15:00".to_owned())),
                    g::EventConflict::new("1:1 with Maya", None),
                ])
                .on_add_to_calendar(move |p, what| a.borrow_mut().push((p, what)))
                .on_join(move |u| j.borrow_mut().push(u)),
        )
    });
    assert!(shows(&s, "Overlaps with Design sync (14:00 to 15:00) and 1 more"));
    assert!(shows(&s, "6 guests, 3 going"));
    assert!(shows(&s, "+2"), "four avatars, then a +N chip");
    assert!(!has(&s, "event-card-guest-list"));
    click(&mut s, "event-card-guests-toggle");
    assert_eq!(count(&s, "event-card-guest"), 6);
    assert!(shows(&s, "Maya Okafor (Organizer)") && shows(&s, "Awaiting reply"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "event-card-guest-list"), "Escape closes the list");
    click(&mut s, "event-card-join");
    assert_eq!(*joined.borrow(), vec!["https://meet.google.com/kxp".to_owned()]);
    click(&mut s, "event-card-calendar");
    step(&mut s, 300);
    assert_eq!(with_role(&mut s, "MenuItem").len(), 3);
    ok(s.click_text("Download .ics"));
    step(&mut s, 300);
    let added = added.borrow();
    let (provider, ics) = added.first().expect("added");
    assert_eq!(*provider, g::CalendarProvider::Ics);
    assert!(ics.starts_with("BEGIN:VCALENDAR\r\n") && ics.contains("DTSTART:20261029T140000Z"));
    assert!(ics.contains("SUMMARY:Checkout redesign review"));
}

#[test]
fn event_card_cancelled_hides_replies_and_its_states_follow_props() {
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let retries = Rc::new(RefCell::new(0));
    let r = retries.clone();
    let mut s = mount(move || {
        let r = r.clone();
        once::component(move || {
            let state = *keep.get_or_init(|| gui::Signal::new(0_u8));
            g::event_card(move || {
                let r = r.clone();
                match state.get() {
                    0 => review().status(g::EventStatus::Cancelled),
                    1 => review().loading(true),
                    2 => review()
                        .error(Some("Reconnect Google Calendar.".to_owned()))
                        .on_retry(move || *r.borrow_mut() += 1),
                    3 => g::EventCardProps::default().empty(Some("Nobody is free on Thursday.".to_owned())),
                    _ => review().layout(g::EventLayout::Compact).rsvp(Some(g::Rsvp::Accepted)),
                }
            })
        })
    });
    let state: gui::Signal<u8> = *slot.get().expect("mounted");
    assert!(shows(&s, "Cancelled"));
    assert!(!has(&s, "event-card-replies") && !has(&s, "event-card-join") && !has(&s, "event-card-calendar"));
    act(&mut s, || state.set(1));
    assert!(has(&s, "event-card-loading"));
    act(&mut s, || state.set(2));
    assert!(shows(&s, "Calendar unavailable") && !with_role(&mut s, "Alert").is_empty());
    click(&mut s, "event-card-retry");
    assert_eq!(*retries.borrow(), 1);
    act(&mut s, || state.set(3));
    assert!(shows(&s, "No slot found") && shows(&s, "Nobody is free on Thursday."));
    act(&mut s, || state.set(4));
    assert!(has(&s, "event-card-compact") && shows(&s, "Going"));
    assert!(has(&s, "event-card-join"));
}

// ---------------------------------------------------------------- product card

type Carts = Rc<RefCell<Vec<(g::ProductSelection, g::ActionReply)>>>;

fn shoe(log: Carts) -> g::ProductCardProps {
    g::ProductCardProps::new("Harlow brogue", 140.0)
        .sale_price(Some(112.0))
        .rating(Some(4.6))
        .review_count(Some(2140))
        .variants(vec![
            g::ProductVariant::new("Color", vec![g::ProductOption::new("moss", "Moss")]),
            g::ProductVariant::new(
                "Size",
                vec![
                    g::ProductOption::new("40", "EU 40").available(false),
                    g::ProductOption::new("41", "EU 41"),
                    g::ProductOption::new("42", "EU 42"),
                ],
            ),
        ])
        .on_add_to_cart(move |sel, reply| log.borrow_mut().push((sel, reply)))
}

fn button_named(s: &mut gui::Scenario, label: &str) -> Option<Heard> {
    with_role(s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some(label))
}

#[test]
fn product_card_reads_prices_and_rating_in_words_and_names_the_missing_choice() {
    let log: Carts = Rc::default();
    let keep = log.clone();
    let mut s = mount(move || g::product_card(shoe(keep)));
    let heard = heard(&mut s);
    assert!(
        heard
            .iter()
            .any(|h| h.label.as_deref() == Some("Sale price $112.00, Regular price $140.00"))
    );
    assert!(
        heard
            .iter()
            .any(|h| h.label.as_deref() == Some("Rated 4.6 of 5, 2,140 reviews"))
    );
    assert!(shows(&s, "20% off"));
    let groups: Vec<_> = with_role(&mut s, "RadioGroup")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(groups, ["Color", "Size"]);
    let sold = with_role(&mut s, "RadioButton")
        .into_iter()
        .find(|h| h.label.as_deref() == Some("EU 40, sold out"))
        .expect("the sold out size");
    assert!(sold.disabled);
    // Moss is the only colour, so it is chosen; the size is not.
    let add = button_named(&mut s, "Select size").expect("the button names the missing group");
    assert!(add.disabled);
    click(&mut s, "product-card-add");
    assert!(log.borrow().is_empty());
}

#[test]
fn product_card_arrows_choose_a_size_then_add_to_cart_shows_progress_and_a_failure_says_what_to_do() {
    let log: Carts = Rc::default();
    let keep = log.clone();
    // Tall enough for the whole card: Add to cart sits below 480 px.
    let mut s = mount_sized(640, 900, move || g::product_card(shoe(keep)));
    ok(s.click_text("EU 41"));
    s.settle().expect("settled");
    press(&mut s, NamedKey::ArrowRight);
    assert!(button_named(&mut s, "Add to cart").is_some_and(|b| !b.disabled));
    click(&mut s, "product-card-add");
    assert_eq!(log.borrow().len(), 1);
    let (sel, reply) = log.borrow()[0].clone();
    assert_eq!(sel.get("Size").map(String::as_str), Some("42"), "the arrow chose EU 42");
    assert_eq!(sel.get("Color").map(String::as_str), Some("moss"));
    assert!(shows(&s, "Adding"));
    click(&mut s, "product-card-add");
    assert_eq!(log.borrow().len(), 1, "no second add while adding");
    act(&mut s, || reply.failed("The cart is full. Remove an item first."));
    assert!(shows(&s, "The cart is full. Remove an item first."));
    assert!(shows(&s, "Add to cart"));
    click(&mut s, "product-card-add");
    let again = log.borrow()[1].1;
    act(&mut s, || again.done(None));
    assert!(shows(&s, "Added to cart"));
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Added to cart"))
    );
}

#[test]
fn product_card_compare_toggles_and_states_follow_props() {
    let compared = Rc::new(RefCell::new(Vec::new()));
    let slot = Rc::new(OnceCell::new());
    let (keep, c) = (slot.clone(), compared.clone());
    let mut s = mount(move || {
        let c = c.clone();
        once::component(move || {
            let state = *keep.get_or_init(|| gui::Signal::new(0_u8));
            g::product_card(move || {
                let c = c.clone();
                let base = g::ProductCardProps::new("Daypack 22 L", 165.0)
                    .currency("EUR".to_owned())
                    .comparable(true)
                    .on_compared_change(move |on| c.borrow_mut().push(on));
                match state.get() {
                    0 => base,
                    1 => base.loading(true),
                    2 => base.error(Some("The store did not answer.".to_owned())),
                    3 => g::ProductCardProps::default().empty(Some("Nothing under 80.".to_owned())),
                    4 => base.stock(Some(g::ProductStock::OutOfStock)),
                    _ => base.layout(g::ProductLayout::List),
                }
            })
        })
    });
    let state: gui::Signal<u8> = *slot.get().expect("mounted");
    assert!(shows(&s, "\u{20ac}165.00"));
    click(&mut s, "product-card-compare-box");
    assert_eq!(*compared.borrow(), vec![true]);
    act(&mut s, || state.set(1));
    assert!(has(&s, "product-card-loading"));
    act(&mut s, || state.set(2));
    assert!(shows(&s, "Store unavailable") && !with_role(&mut s, "Alert").is_empty());
    act(&mut s, || state.set(3));
    assert!(shows(&s, "No match") && shows(&s, "Nothing under 80."));
    act(&mut s, || state.set(4));
    assert!(button_named(&mut s, "Out of stock").is_some_and(|b| b.disabled));
    act(&mut s, || state.set(5));
    assert!(has(&s, "product-card-row"));
}

// ---------------------------------------------------------------- flight card

fn trip() -> g::FlightCardProps {
    let at = |code: &str, time: &str, city: &str| g::FlightPlace::new(code, time).city(Some(city.to_owned()));
    g::FlightCardProps::new(
        vec![
            g::FlightLeg::new(
                "TAP",
                at("LIS", "07:15", "Lisbon"),
                at("SFO", "14:40", "San Francisco"),
                1045,
            )
            .stops(vec![g::FlightStop::new("EWR", 105).city(Some("Newark".to_owned()))])
            .segments(vec![
                g::FlightSegment::new(
                    "TP 201",
                    at("LIS", "07:15", "Lisbon"),
                    at("EWR", "10:05", "Newark"),
                    470,
                ),
                g::FlightSegment::new("UA 1532", at("EWR", "11:50", "Newark"), at("SFO", "14:40", "SF"), 410),
            ]),
            g::FlightLeg::new(
                "TAP",
                at("SFO", "21:30", "San Francisco"),
                at("LIS", "20:05", "Lisbon").day_offset(1),
                755,
            )
            .stops(vec![g::FlightStop::new("EWR", 50).city(Some("Newark".to_owned()))]),
        ],
        1184.0,
    )
    .currency("EUR".to_owned())
    .baggage(Some(g::FlightBaggage {
        carry_on: 1,
        checked: 1,
    }))
    .seats_left(Some(4))
}

#[test]
fn flight_card_reads_each_leg_as_a_sentence_and_flags_a_short_connection() {
    let mut s = mount(|| g::flight_card(trip()));
    let legs: Vec<_> = with_role(&mut s, "Group").into_iter().filter_map(|h| h.label).collect();
    assert_eq!(legs.len(), 2, "{legs:?}");
    assert!(legs[1].contains("arrives Lisbon LIS 20:05 next day") && legs[1].ends_with("short connection"));
    assert!(shows(&s, "17 h 25 min") && shows(&s, "+1"));
    assert_eq!(count(&s, "flight-card-stops"), 2);
    assert!(shows(&s, "\u{20ac}1,184") && shows(&s, "1 checked bag") && shows(&s, "\u{b7} 4 seats left at this price"));
    let toggle = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Details"))
        .expect("Details");
    assert_eq!(toggle.expanded, Some(false));
    click(&mut s, "flight-card-details-toggle");
    assert_eq!(count(&s, "flight-card-detail"), 3, "two flights and the layover");
    assert!(shows(&s, "Layover in Newark (EWR) \u{b7} 1 h 45 min"));
}

#[test]
fn flight_card_select_is_a_toggle_and_states_follow_props() {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let slot = Rc::new(OnceCell::new());
    let (keep, p) = (slot.clone(), picks.clone());
    let mut s = mount(move || {
        let p = p.clone();
        once::component(move || {
            let state = *keep.get_or_init(|| gui::Signal::new(0_u8));
            g::flight_card(move || {
                let p = p.clone();
                let base = trip().on_select(move |on| p.borrow_mut().push(on));
                match state.get() {
                    0 => base,
                    1 => base.loading(true),
                    2 => base.error(Some("The fare expired.".to_owned())),
                    3 => g::FlightCardProps::default().empty(Some("No flights on Dec 24.".to_owned())),
                    _ => base.layout(g::FlightLayout::Compact),
                }
            })
        })
    });
    let state: gui::Signal<u8> = *slot.get().expect("mounted");
    click(&mut s, "flight-card-select");
    assert!(shows(&s, "Selected"));
    click(&mut s, "flight-card-select");
    assert!(shows(&s, "Select flights"));
    assert_eq!(*picks.borrow(), vec![true, false]);
    act(&mut s, || state.set(1));
    assert!(has(&s, "flight-card-loading"));
    act(&mut s, || state.set(2));
    assert!(shows(&s, "Fare unavailable") && !with_role(&mut s, "Alert").is_empty());
    act(&mut s, || state.set(3));
    assert!(shows(&s, "No flights") && shows(&s, "No flights on Dec 24."));
    act(&mut s, || state.set(4));
    assert!(has(&s, "flight-card-compact") && shows(&s, "21:30 \u{2013} 20:05 +1"));
}

// ---------------------------------------------------------------- order summary

fn cart(log: Replies) -> g::OrderSummaryProps {
    g::OrderSummaryProps::new(vec![
        g::OrderItem::new("brogue", "Harlow brogue", 1, 112.0).detail(Some("EU 42".to_owned())),
        g::OrderItem::new("socks", "Merino socks", 2, 24.0),
    ])
    .currency("EUR".to_owned())
    .shipping(Some(0.0))
    .tax(Some(36.8))
    .on_confirm(move |reply| log.borrow_mut().push(reply))
}

fn press_at(s: &mut gui::Scenario, name: &str) -> (f32, f32) {
    let b = bounds(s, name).expect("a node of that name");
    let (x, y) = (b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.send(gui::window::Input::PointerMoved { x, y });
    s.send(gui::window::Input::MouseDown { x, y });
    s.settle().expect("settled");
    (x, y)
}

#[test]
fn order_summary_works_out_the_total_and_pays_only_when_held_to_the_end() {
    let log: Replies = Rc::default();
    let keep = log.clone();
    let mut s = mount(move || g::order_summary(cart(keep)));
    assert!(shows(&s, "3 items") && shows(&s, "Free") && shows(&s, "\u{20ac}196.80"));
    let groups: Vec<_> = with_role(&mut s, "Group").into_iter().filter_map(|h| h.label).collect();
    assert!(groups.iter().any(|g| g == "Total: \u{20ac}196.80"), "{groups:?}");
    // Let go early: nothing is paid.
    let (x, y) = press_at(&mut s, "order-summary-pay");
    step(&mut s, 600);
    s.send(gui::window::Input::MouseUp { x, y });
    s.settle().expect("settled");
    step(&mut s, 1000);
    assert!(log.borrow().is_empty(), "released early");
    // Held to the end: one payment.
    let (x, y) = press_at(&mut s, "order-summary-pay");
    step(&mut s, 1200);
    s.send(gui::window::Input::MouseUp { x, y });
    s.settle().expect("settled");
    assert_eq!(log.borrow().len(), 1);
    assert!(shows(&s, "Placing your order\u{2026}"));
    let reply = log.borrow()[0];
    act(&mut s, || reply.done(Some("FR-20931".to_owned())));
    assert!(shows(&s, "Order placed \u{b7} Order FR-20931"));
    assert!(!has(&s, "order-summary-pay"));
}

#[test]
fn order_summary_step_arms_then_confirms_disarms_after_eight_seconds_and_a_decline_is_an_alert() {
    let log: Replies = Rc::default();
    let keep = log.clone();
    let mut s = mount(move || g::order_summary(cart(keep).confirm_mode(g::ConfirmMode::Step)));
    click(&mut s, "order-summary-place");
    assert!(shows(&s, "Confirm and pay \u{20ac}196.80"));
    assert!(log.borrow().is_empty(), "arming pays nothing");
    step(&mut s, 8000);
    assert!(has(&s, "order-summary-place"), "disarmed after 8 s");
    click(&mut s, "order-summary-place");
    click(&mut s, "order-summary-confirm");
    assert_eq!(log.borrow().len(), 1);
    let reply = log.borrow()[0];
    act(&mut s, || reply.failed("Your bank declined the payment."));
    assert!(shows(&s, "Payment failed") && shows(&s, "Your bank declined the payment."));
    assert!(!with_role(&mut s, "Alert").is_empty());
    assert!(has(&s, "order-summary-place"), "a failure can be tried again");
}

#[test]
fn order_summary_keyboard_arms_then_pays_and_streaming_or_empty_cannot_pay() {
    let log: Replies = Rc::default();
    let slot = Rc::new(OnceCell::new());
    let (keep, l) = (slot.clone(), log.clone());
    let mut s = mount(move || {
        let l = l.clone();
        once::component(move || {
            let state = *keep.get_or_init(|| gui::Signal::new(0_u8));
            g::order_summary(move || match state.get() {
                0 => cart(l.clone()),
                1 => cart(l.clone()).streaming(true),
                2 => g::OrderSummaryProps::default(),
                _ => cart(l.clone()).loading(true),
            })
        })
    });
    let state: gui::Signal<u8> = *slot.get().expect("mounted");
    let (x, y) = press_at(&mut s, "order-summary-pay");
    s.send(gui::window::Input::MouseUp { x, y });
    s.settle().expect("settled");
    press(&mut s, NamedKey::Enter);
    assert!(log.borrow().is_empty(), "the first key arms");
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Press Confirm and pay to place the order."))
    );
    press(&mut s, NamedKey::Enter);
    assert_eq!(log.borrow().len(), 1, "the second pays");
    act(&mut s, || state.set(1));
    assert!(has(&s, "order-summary-assembling"));
    let pay = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref().is_some_and(|l| l.starts_with("Hold to pay")));
    assert!(pay.is_none_or(|b| b.disabled), "nothing can be paid while assembling");
    act(&mut s, || state.set(2));
    assert!(shows(&s, "Your cart is empty"));
    act(&mut s, || state.set(3));
    assert!(has(&s, "order-summary-loading"));
}

// ---------------------------------------------------------------- MCP app frame

fn seat_app() -> g::McpAppFrameProps {
    g::McpAppFrameProps::new("United")
        .tool_name(Some("choose_seat".to_owned()))
        .view_with(|| {
            gui::div()
                .named("seat-view")
                .child(gui::text("Pick a seat"))
                .into_element()
        })
}

#[test]
fn mcp_app_frame_says_starting_after_300_ms_and_a_view_that_never_comes_offers_reload() {
    let reloads = Rc::new(RefCell::new(0));
    let r = reloads.clone();
    let mut s = mount(move || {
        g::mcp_app_frame(
            g::McpAppFrameProps::new("United")
                .timeout_ms(5000)
                .on_retry(move || *r.borrow_mut() += 1),
        )
    });
    assert!(has(&s, "mcp-app-frame-loading") && !has(&s, "mcp-app-frame-starting"));
    step(&mut s, 300);
    assert!(has(&s, "mcp-app-frame-starting"));
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Starting"))
    );
    step(&mut s, 4700);
    assert!(shows(&s, "The app didn't start") && !with_role(&mut s, "Alert").is_empty());
    click(&mut s, "mcp-app-frame-reload");
    assert_eq!(*reloads.borrow(), 1);
}

#[test]
fn mcp_app_frame_moves_the_view_full_screen_and_back_on_escape_without_rebuilding_it() {
    let builds = Rc::new(RefCell::new(0));
    let b = builds.clone();
    let modes = Rc::new(RefCell::new(Vec::new()));
    let m = modes.clone();
    let mut s = mount(move || {
        let (b, m) = (b.clone(), m);
        g::mcp_app_frame(
            g::McpAppFrameProps::new("United")
                .view_with(move || {
                    *b.borrow_mut() += 1;
                    gui::div()
                        .named("seat-view")
                        .child(gui::text("Pick a seat"))
                        .into_element()
                })
                .on_display_mode_change(move |mode| m.borrow_mut().push(mode)),
        )
    });
    let regions: Vec<_> = with_role(&mut s, "Region")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(regions.iter().any(|r| r == "United app"), "{regions:?}");
    assert!(shows(&s, "Pick a seat"));
    click(&mut s, "mcp-app-frame-fullscreen");
    assert!(shows(&s, "Showing in full screen"));
    assert!(
        with_role(&mut s, "Dialog")
            .iter()
            .any(|h| h.label.as_deref() == Some("United app"))
    );
    click(&mut s, "seat-view");
    press(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Showing in full screen"));
    click(&mut s, "mcp-app-frame-pip");
    assert!(shows(&s, "Showing in picture in picture"));
    click(&mut s, "mcp-app-frame-show-here");
    assert_eq!(
        *modes.borrow(),
        vec![
            g::McpAppDisplayMode::Fullscreen,
            g::McpAppDisplayMode::Inline,
            g::McpAppDisplayMode::Pip,
            g::McpAppDisplayMode::Inline
        ]
    );
    assert_eq!(*builds.borrow(), 1, "the view moved, it was not rebuilt");
}

#[test]
fn mcp_app_frame_names_its_app_and_tool_and_a_failed_read_says_what_happened() {
    let s = mount(|| g::mcp_app_frame(seat_app().view(None).error(Some("The server returned 404.".to_owned()))));
    assert!(shows(&s, "United") && shows(&s, "choose_seat"));
    assert!(shows(&s, "Couldn't load the app") && shows(&s, "The server returned 404."));
    assert!(!has(&s, "mcp-app-frame-fullscreen"), "no modes without a view");
}

// ---------------------------------------------------------------- round 2: one request per pending answer

#[test]
fn order_summary_controlled_review_pays_once_while_the_payment_is_pending() {
    let log: Replies = Rc::default();
    let keep = log.clone();
    let slot = Rc::new(OnceCell::new());
    let cell = slot.clone();
    let mut s = mount(move || {
        let keep = keep.clone();
        once::component(move || {
            let status = *cell.get_or_init(|| gui::Signal::new(g::OrderStatus::Review));
            g::order_summary(move || cart(keep.clone()).status(Some(status.get())))
        })
    });
    let status: gui::Signal<g::OrderStatus> = *slot.get().expect("mounted");
    let pay = |s: &mut gui::Scenario| {
        let (x, y) = press_at(s, "order-summary-pay");
        s.send(gui::window::Input::MouseUp { x, y });
        s.settle().expect("settled");
        press(s, NamedKey::Enter);
        press(s, NamedKey::Enter);
    };
    pay(&mut s);
    assert_eq!(log.borrow().len(), 1);
    // The app keeps saying Review while the payment is out: the card still takes no second one.
    pay(&mut s);
    assert_eq!(log.borrow().len(), 1, "one payment per pending request");
    // The app moves on (Failed, then Review again): the card is free to pay again.
    act(&mut s, || status.set(g::OrderStatus::Failed));
    act(&mut s, || status.set(g::OrderStatus::Review));
    pay(&mut s);
    assert_eq!(log.borrow().len(), 2, "a changed status lets the pending payment go");
}

#[test]
fn form_widget_controlled_editing_submits_once_before_any_reply() {
    let sent: Rc<RefCell<Vec<g::ActionReply>>> = Rc::default();
    let log = sent.clone();
    let mut s = mount(move || {
        g::form_widget(
            g::FormWidgetProps::new(vec![
                g::FormField::new("a", "Name", g::FieldType::Text).default_value(Some("Ada".to_owned())),
            ])
            .status(Some(g::FormStatus::Editing))
            .on_submit(move |_, reply| log.borrow_mut().push(reply)),
        )
    });
    click(&mut s, "form-widget-submit");
    click(&mut s, "form-widget-submit");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().len(), 1, "one submit per pending reply");
}

#[test]
fn event_card_controlled_reply_sends_once_while_one_is_pending() {
    let log: Replies = Rc::default();
    let keep = log.clone();
    let mut s = mount(move || {
        g::event_card(
            review()
                .rsvp(Some(g::Rsvp::Tentative))
                .on_rsvp_change(move |_, reply| keep.borrow_mut().push(reply)),
        )
    });
    ok(s.click_text("Accept"));
    s.settle().expect("settled");
    ok(s.click_text("Decline"));
    s.settle().expect("settled");
    assert_eq!(log.borrow().len(), 1, "no second reply while the first is out");
}

#[test]
fn product_card_controlled_idle_adds_once_while_the_add_is_pending() {
    let log: Carts = Rc::default();
    let keep = log.clone();
    let mut s = mount_sized(640, 900, move || {
        g::product_card(shoe(keep).cart_state(Some(g::CartState::Idle)))
    });
    ok(s.click_text("EU 41"));
    s.settle().expect("settled");
    click(&mut s, "product-card-add");
    click(&mut s, "product-card-add");
    assert_eq!(log.borrow().len(), 1, "no second add while the first is out");
}

// ---------------------------------------------------------------- round 2: a deadline is judged by the clock

#[test]
fn confirmation_card_a_failure_after_the_deadline_is_expired_without_retry() {
    let replies: Replies = Rc::default();
    let log = replies.clone();
    let mut s = mount(move || {
        let at = gui::clock::current_time() + std::time::Duration::from_secs(3);
        g::confirmation_card(booking(log).expires_at(Some(at)))
    });
    step(&mut s, 600);
    click(&mut s, "confirmation-card-confirm");
    assert_eq!(replies.borrow().len(), 1);
    step(&mut s, 4000);
    let reply = replies.borrow()[0];
    act(&mut s, || reply.failed("The fare changed."));
    step(&mut s, 1000);
    assert!(shows(&s, "This price expired. Ask for a new quote."), "{:?}", texts(&s));
    assert!(!has(&s, "confirmation-card-confirm"), "no retry past the deadline");
}

// ---------------------------------------------------------------- round 2: identity in the renderer

#[test]
fn gen_ui_a_sibling_inserted_before_a_form_with_an_id_keeps_its_pending_reply() {
    let actions: Actions = Rc::default();
    let log = actions.clone();
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let form = r#"{ "type": "form", "id": "signup", "props": { "fields": [
        { "name": "email", "label": "Email", "type": "email", "defaultValue": "ada@example.com" } ] } }"#;
    let before = format!(r#"{{ "type": "stack", "children": [ {form} ] }}"#);
    let after = format!(
        r#"{{ "type": "stack", "children": [ {{ "type": "text", "props": {{ "text": "Almost there" }} }}, {form} ] }}"#
    );
    let first = before;
    let mut s = mount_sized(720, 900, move || {
        let log = log.clone();
        let first = first.clone();
        once::component(move || {
            let spec = *keep.get_or_init(|| gui::Signal::new(first.clone()));
            g::gen_ui(move || g::GenUiProps::new(spec.get())).on_action(move |a| log.borrow_mut().push(a))
        })
    });
    let spec: gui::Signal<String> = *slot.get().expect("mounted");
    click(&mut s, "form-widget-submit");
    let reply = actions.borrow().first().and_then(|a| a.reply).expect("a pending reply");
    act(&mut s, || spec.set(after));
    assert!(shows(&s, "Almost there"));
    act(&mut s, || reply.done(None));
    assert!(
        has(&s, "form-widget-summary"),
        "the form kept its pending attempt: {:?}",
        texts(&s)
    );
}

// ---------------------------------------------------------------- round 2: what is sent is what is shown

#[test]
fn quick_replies_a_pick_disabled_through_props_is_not_sent() {
    let answers: Answers = Rc::default();
    let log = answers.clone();
    let slot = Rc::new(OnceCell::new());
    let keep = slot.clone();
    let mut s = mount(move || {
        let log = log.clone();
        once::component(move || {
            let off = *keep.get_or_init(|| gui::Signal::new(false));
            g::quick_replies(move || {
                replies(log.clone())
                    .allow_other(false)
                    .options(vec![
                        g::QuickReplyOption::new("a", "Frankfurt"),
                        g::QuickReplyOption::new("b", "Virginia").disabled(off.get()),
                    ])
                    .mode(g::QuickRepliesMode::Multi)
            })
        })
    });
    let off: gui::Signal<bool> = *slot.get().expect("mounted");
    click(&mut s, "quick-replies-option");
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::Space);
    act(&mut s, || off.set(true));
    click(&mut s, "quick-replies-send");
    assert_eq!(answers.borrow().len(), 1);
    assert_eq!(
        answers.borrow()[0].values,
        vec!["a".to_owned()],
        "Virginia was disabled"
    );
}

#[test]
fn gen_ui_form_maps_every_validation_key_of_the_spec() {
    let actions: Actions = Rc::default();
    let spec = r#"{ "type": "form", "id": "f", "props": { "fields": [
        { "name": "code", "label": "Code", "type": "text", "minLength": 5, "maxLength": 8, "defaultValue": "abc" } ] } }"#;
    let mut s = render_spec(spec, actions.clone());
    click(&mut s, "form-widget-submit");
    assert!(actions.borrow().is_empty(), "too short is not sent");
    assert!(shows(&s, "Use at least 5 characters."), "{:?}", texts(&s));
    let bad = r#"{ "type": "form", "props": { "fields": [ { "name": "a", "label": "A", "minLength": "five" } ] } }"#;
    let s = render_spec(bad, Rc::default());
    assert!(
        shows(&s, "props.fields.0.minLength: Expected a whole number from 0"),
        "{:?}",
        texts(&s)
    );
}

// ---------------------------------------------------------------- round 2: the spec reader

#[test]
fn gen_ui_a2ui_the_latest_surface_update_for_an_id_wins() {
    let v = serde_json::json!([
        { "surfaceUpdate": { "components": [
            { "id": "t", "component": { "Text": { "text": { "literalString": "Old" } } } } ] } },
        { "surfaceUpdate": { "components": [
            { "id": "t", "component": { "Text": { "text": { "literalString": "New" } } } } ] } },
        { "beginRendering": { "root": "t" } }
    ]);
    let g::GenUiNode::Widget { props, .. } = g::resolve_gen_ui(&g::GenUiInput::Json(v), false) else {
        panic!("a widget")
    };
    assert_eq!(props["text"], serde_json::json!("New"));
}

#[test]
fn gen_ui_json_escapes_join_surrogate_pairs_and_a_lone_half_is_a_replacement() {
    let text = |t: &str, streaming: bool| match g::resolve_gen_ui(&g::GenUiInput::from(t), streaming) {
        g::GenUiNode::Widget { props, .. } => props["text"].as_str().unwrap_or_default().to_owned(),
        other => panic!("a widget: {other:?}"),
    };
    assert_eq!(text(r#"{"type":"text","props":{"text":"😀!"}}"#, false), "\u{1f600}!");
    assert_eq!(
        text(r#"{"type":"text","props":{"text":"\ud83d x"}}"#, false),
        "\u{fffd} x"
    );
    assert_eq!(text(r#"{"type":"text","props":{"text":"\ude00"}}"#, false), "\u{fffd}");
    assert_eq!(
        text(r#"{"type":"text","props":{"text":"\ud83dA"}}"#, false),
        "\u{fffd}A"
    );
    // Streaming, cut between the halves: the pair waits for its second half rather than turning into U+FFFD.
    assert_eq!(text(r#"{"type":"text","props":{"text":"a\ud83d"#, true), "a");
    assert_eq!(text(r#"{"type":"text","props":{"text":"a\ud83d\ud"#, true), "a");
    assert_eq!(text(r#"{"type":"text","props":{"text":"a😀"#, true), "a\u{1f600}");
}

#[test]
fn gen_ui_a_wrong_shape_is_a_visible_error_not_an_empty_stack() {
    for spec in [
        r#"{ "type": "stack", "children": { "type": "text", "props": { "text": "x" } } }"#,
        r#"{ "type": "stack", "children": "x" }"#,
        r#"{ "type": "chart", "props": 5 }"#,
    ] {
        assert!(
            matches!(
                g::resolve_gen_ui(&g::GenUiInput::from(spec), false),
                g::GenUiNode::Invalid(_)
            ),
            "{spec}"
        );
    }
    let s = render_spec(
        r#"{ "type": "stack", "children": { "type": "text", "props": { "text": "x" } } }"#,
        Rc::default(),
    );
    assert!(has(&s, "gen-ui-invalid"), "{:?}", texts(&s));
    assert!(shows(&s, "stack: children: Expected an array"), "{:?}", texts(&s));
}

#[test]
fn gen_ui_a_parsed_value_meets_the_same_limits_as_text() {
    let big = serde_json::json!({ "type": "text", "props": { "text": "x".repeat(g::MAX_LEN) } });
    assert!(matches!(
        g::resolve_gen_ui(&g::GenUiInput::Json(big), false),
        g::GenUiNode::Invalid(e) if e.contains("larger than")
    ));
    let mut deep = serde_json::json!({ "type": "text", "props": { "text": "x" } });
    for _ in 0..=g::MAX_DEPTH {
        deep = serde_json::json!({ "type": "stack", "children": [deep] });
    }
    assert!(matches!(
        g::resolve_gen_ui(&g::GenUiInput::Json(deep), false),
        g::GenUiNode::Invalid(e) if e.contains("deeper")
    ));
    let small = serde_json::json!({ "type": "text", "props": { "text": "x" } });
    assert!(matches!(
        g::resolve_gen_ui(&g::GenUiInput::Json(small), false),
        g::GenUiNode::Widget { .. }
    ));
}

// ---------------------------------------------------------------- round 2: formats

#[test]
fn event_card_ics_writes_a_url_as_a_uri_not_text_and_still_folds_it() {
    let url = format!("https://example.com/join?a=1,2;b=3&pad={}", "x".repeat(80));
    let ics = g::build_ics(&g::CalendarEvent {
        title: "Review".to_owned(),
        start: at(1_793_282_400),
        end: at(1_793_285_100),
        all_day: false,
        location: None,
        description: None,
        url: Some(format!("{url}\r\nX-EVIL:1")),
    });
    assert!(
        ics.lines().all(|l| l.trim_end_matches('\r').len() <= 75),
        "folded at 75 octets"
    );
    let unfolded = ics.replace("\r\n ", "");
    assert!(
        unfolded.contains(&format!("URL:{url}X-EVIL:1\r\n")),
        "no TEXT escaping, no line break: {unfolded}"
    );
    assert!(!unfolded.contains("\r\nX-EVIL"), "a line break cannot start a property");
}

#[test]
fn money_uses_the_currency_minor_unit_for_display() {
    assert_eq!(g::format_money_exact(1.234, "KWD"), "1.234\u{a0}KWD");
    assert_eq!(g::format_money(1.234, "BHD"), "1.234\u{a0}BHD");
    assert_eq!(g::format_money_exact(1200.0, "JPY"), "\u{a5}1,200");
    assert_eq!(g::format_money_exact(1200.4, "KRW"), "1,200\u{a0}KRW");
    assert_eq!(g::format_money_exact(12.5, "EUR"), "\u{20ac}12.50");
    let s = mount(|| {
        g::order_summary(
            g::OrderSummaryProps::new(vec![g::OrderItem::new("tea", "Tea", 1, 1.234)]).currency("KWD".to_owned()),
        )
    });
    assert!(shows(&s, "1.234\u{a0}KWD"), "{:?}", texts(&s));
    let t = g::TickerCardProps::default().currency("KWD".to_owned());
    assert_eq!(t.money(12.3456), "12.346\u{a0}KWD");
}
