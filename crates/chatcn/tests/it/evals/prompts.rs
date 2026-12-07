//! Evals prompts and schemas: prompt playground, prompt variables, prompt versions, prompt diff, model compare,
//! tool schema builder, schema builder, tokenizer view, logprob view.

#![expect(
    clippy::disallowed_types,
    reason = "a `RefCell` records what a change handler heard; only these tests touch it"
)]

use super::support::*;

use chatcn::evals::*;

/// Every (name, value) set a handler was told, in order.
type ToldPairs = std::rc::Rc<std::cell::RefCell<Vec<Vec<(String, String)>>>>;

// ---- Tool schema builder ----

fn flight_tool() -> ToolDefinition {
    ToolDefinition::new("search_flights", "Find flights").params(vec![
        ToolParam::new("o", "origin", ToolParamType::String)
            .required(true)
            .description("IATA code".into()),
    ])
}

fn lines(s: &gui::Scenario) -> Vec<String> {
    texts(s)
        .into_iter()
        .filter(|t| t.starts_with(' ') || t.starts_with('{') || t.starts_with('}') || t.ends_with('(') || t == ")")
        .collect()
}

#[test]
fn tool_schema_builder_writes_the_schema_live_and_names_every_field() {
    let mut s = mount_sized(1100, 900, || {
        tool_schema_builder(ToolSchemaBuilderProps::new(flight_tool()))
    });
    let out = lines(&s);
    assert!(out.contains(&"    \"origin\": {".to_owned()), "{out:?}");
    assert!(out.contains(&"  \"additionalProperties\": false".to_owned()), "{out:?}");
    let named: Vec<String> = heard(&mut s).into_iter().filter_map(|h| h.label).collect();
    for want in [
        "Name of origin",
        "Type of origin",
        "Required, origin",
        "Description of origin",
        "Remove origin",
    ] {
        assert!(named.iter().any(|n| n == want), "{want}: {named:?}");
    }
    assert_eq!(text_in(&s, "tool-schema-builder-count").as_deref(), Some("No problems"));
    click(&mut s, "tool-schema-builder-view-signature");
    assert!(texts(&s).iter().any(|t| t == "  origin: string,"), "{:?}", texts(&s));
}

#[test]
fn tool_schema_builder_adds_a_row_focuses_its_name_and_flags_problems_on_it() {
    let told: std::rc::Rc<std::cell::RefCell<Vec<ToolDefinition>>> = std::rc::Rc::default();
    let t = told.clone();
    let mut s = mount_sized(1100, 900, move || {
        tool_schema_builder(ToolSchemaBuilderProps::new(flight_tool()).on_value_change(move |v| t.borrow_mut().push(v)))
    });
    click(&mut s, "tool-schema-builder-add");
    step(&mut s, 0);
    type_text(&mut s, "returnDate");
    let last = told.borrow().last().cloned().unwrap_or_default();
    assert_eq!(last.params.last().map(|p| p.name.as_str()), Some("returnDate"));
    assert!(
        texts(&s).iter().any(|t| t == "Warning: Use snake_case: return_date."),
        "{:?}",
        texts(&s)
    );
    assert_eq!(
        text_in(&s, "tool-schema-builder-count").as_deref(),
        Some("0 errors, 2 warnings")
    );
}

#[test]
fn tool_schema_builder_errors_on_duplicates_and_empty_enums_and_removes_rows() {
    let mut tool = flight_tool();
    tool.params
        .push(ToolParam::new("d", "origin", ToolParamType::Enum).description("Again".into()));
    let mut s = mount_sized(1100, 900, move || {
        tool_schema_builder(ToolSchemaBuilderProps::new(tool))
    });
    assert_eq!(
        text_in(&s, "tool-schema-builder-count").as_deref(),
        Some("3 errors, 0 warnings")
    );
    assert!(has(&s, "tool-schema-builder-param-options"));
    click(&mut s, "tool-schema-builder-param-remove");
    assert_eq!(count(&s, "tool-schema-builder-param"), 1);
    assert_eq!(
        text_in(&s, "tool-schema-builder-count").as_deref(),
        Some("1 error, 0 warnings")
    );
}

// ---- Prompt playground ----

fn setup() -> PlaygroundValue {
    PlaygroundValue::new("m", "You help {{shop}} within {{days}} days.")
        .messages(vec![PlaygroundMessage::new(PlaygroundRole::User, "Return it?")])
        .variables(vec![("shop".into(), "Northwind".into())])
}

fn models_list() -> Vec<PlaygroundModel> {
    vec![
        PlaygroundModel::new("m", "Model M")
            .input_price(Some(1.0))
            .output_price(Some(2.0)),
    ]
}

#[test]
fn prompt_playground_names_missing_variables_and_runs_with_them_filled() {
    let sent: std::rc::Rc<std::cell::RefCell<Vec<PlaygroundRequest>>> = std::rc::Rc::default();
    let t = sent.clone();
    let run = gui::Signal::new(PlaygroundRun::default());
    let mut s = mount_sized(1200, 1100, move || {
        prompt_playground(move || {
            let t = t.clone();
            PromptPlaygroundProps::new(setup(), models_list())
                .run(run.get())
                .on_run(move |r| t.borrow_mut().push(r))
        })
    });
    assert_eq!(
        text_in(&s, "prompt-playground-missing").as_deref(),
        Some("Missing: days")
    );
    let named: Vec<String> = heard(&mut s).into_iter().filter_map(|h| h.label).collect();
    assert!(named.iter().any(|n| n == "User, switch role of message 1"), "{named:?}");
    assert!(named.iter().any(|n| n == "Test value for days"), "{named:?}");
    click(&mut s, "prompt-playground-run");
    assert_eq!(
        sent.borrow().last().map(|r| r.system.clone()).as_deref(),
        Some("You help Northwind within {{days}} days.")
    );
    // The app answers the run; Ctrl+Enter from the system prompt runs again.
    act(&mut s, || run.set(PlaygroundRun::new(RunStatus::Done, "Thirty days.")));
    click(&mut s, "prompt-playground-system");
    s.press(gui::NamedKey::Enter, gui::Modifiers::default().control(true));
    ok(s.settle());
    assert_eq!(sent.borrow().len(), 2);
}

#[test]
fn prompt_playground_shows_thinking_only_after_300_ms_then_streams_and_stops() {
    let run = gui::Signal::new(PlaygroundRun::new(RunStatus::Waiting, ""));
    let stops: std::rc::Rc<std::cell::Cell<u32>> = std::rc::Rc::default();
    let k = stops.clone();
    let mut s = mount_sized(1200, 1100, move || {
        let k = k.clone();
        prompt_playground(move || {
            let k = k.clone();
            PromptPlaygroundProps::new(setup(), models_list())
                .run(run.get())
                .on_stop(move |()| k.set(k.get() + 1))
        })
    });
    step(&mut s, 100);
    assert!(!has(&s, "prompt-playground-thinking"));
    step(&mut s, 300);
    assert!(has(&s, "prompt-playground-thinking"));
    act(&mut s, || {
        run.set(PlaygroundRun::new(RunStatus::Streaming, "Thanks for"))
    });
    assert!(!has(&s, "prompt-playground-thinking"));
    assert!(has(&s, "prompt-playground-stop"));
    click(&mut s, "prompt-playground-stop");
    assert_eq!(stops.get(), 1);
    act(&mut s, || {
        run.set(PlaygroundRun::new(RunStatus::Done, "Thanks for asking.").usage(Some((100, 50))))
    });
    assert_eq!(
        text_in(&s, "prompt-playground-cost").as_deref(),
        Some("100 in · 50 out tokens · $0.0002")
    );
}

#[test]
fn prompt_playground_saves_a_version_by_enter_and_shows_a_failed_run() {
    let mut s = mount_sized(1200, 1100, || {
        prompt_playground(
            PromptPlaygroundProps::new(setup(), models_list())
                .run(PlaygroundRun::new(RunStatus::Error, "").error(Some("Pick another model.".into())))
                .on_save_version(|_, note| {
                    if note.is_empty() {
                        Err("Add a note.".into())
                    } else {
                        Ok("v7".into())
                    }
                }),
        )
    });
    assert_eq!(
        text_in(&s, "prompt-playground-error").as_deref(),
        Some("Pick another model.")
    );
    click(&mut s, "prompt-playground-save");
    assert_eq!(
        text_in(&s, "prompt-playground-saved").as_deref(),
        Some("Not saved. Add a note.")
    );
    click(&mut s, "prompt-playground-note");
    type_text(&mut s, "Window");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(text_in(&s, "prompt-playground-saved").as_deref(), Some("Saved as v7."));
}

// ---- Schema builder ----

fn triage() -> Vec<SchemaField> {
    vec![
        SchemaField::new("a", "decision", SchemaFieldType::Enum).options(vec!["refund".into(), "exchange".into()]),
        SchemaField::new("b", "items", SchemaFieldType::Array)
            .items(SchemaFieldType::Object)
            .fields(vec![SchemaField::new("c", "qty", SchemaFieldType::Integer)]),
    ]
}

#[test]
fn schema_builder_names_every_control_for_its_field_and_nests_lists_of_objects() {
    let mut s = mount_sized(1100, 900, || schema_builder(SchemaBuilderProps::new(triage())));
    assert_eq!(count(&s, "schema-builder-field"), 3);
    let named: Vec<String> = heard(&mut s).into_iter().filter_map(|h| h.label).collect();
    for want in [
        "Name of decision",
        "Type of decision",
        "Allowed values of decision",
        "Items of items",
        "Add a field inside items",
        "Delete qty",
    ] {
        assert!(named.iter().any(|n| n == want), "{want}: {named:?}");
    }
    assert!(
        text_in(&s, "schema-builder-json").is_some_and(|t| t.contains("\"qty\": 2")),
        "{:?}",
        text_in(&s, "schema-builder-json")
    );
    click(&mut s, "schema-builder-tab-schema");
    assert!(text_in(&s, "schema-builder-json").is_some_and(|t| t.contains("\"additionalProperties\": false")));
}

#[test]
fn schema_builder_checks_a_pasted_response_by_path() {
    let mut s = mount_sized(1100, 900, || {
        schema_builder(
            SchemaBuilderProps::new(triage())
                .default_tab(SchemaTab::Check)
                .default_output(r#"{"decision":"keep","items":[],"x":1}"#.into()),
        )
    });
    assert_eq!(
        text_in(&s, "schema-builder-check").as_deref(),
        Some("2 problems: $.decision “keep” is not allowed. Use one of: refund, exchange. $.x Not in the schema.")
    );
    let statuses: Vec<gui::Bounds> = bounds(&s, "schema-builder-check").into_iter().collect();
    assert_eq!(statuses.len(), 1);
    click(&mut s, "schema-builder-tab-example");
    assert!(!has(&s, "schema-builder-check"));
}

#[test]
fn schema_builder_adds_moves_and_flags_fields_that_need_fixing() {
    let told: std::rc::Rc<std::cell::RefCell<Vec<Vec<SchemaField>>>> = std::rc::Rc::default();
    let t = told.clone();
    let mut s = mount_sized(1100, 900, move || {
        schema_builder(SchemaBuilderProps::new(triage()).on_value_change(move |v| t.borrow_mut().push(v)))
    });
    assert!(text_in(&s, "schema-builder-problems").unwrap_or_default().is_empty());
    click(&mut s, "schema-builder-add");
    assert_eq!(
        text_in(&s, "schema-builder-problems").as_deref(),
        Some("1 field needs fixing")
    );
    assert!(shows(&s, "Name this field."));
    click(&mut s, "schema-builder-field-down");
    let order: Vec<String> = told
        .borrow()
        .last()
        .map(|v| v.iter().map(|f| f.name.clone()).collect())
        .unwrap_or_default();
    assert_eq!(order, vec!["items", "decision", ""]);
}

// ---- Prompt versions ----

const NOW: i64 = 1_781_524_800_000;

fn versions() -> Vec<PromptVersionEntry> {
    vec![
        PromptVersionEntry::new(
            "v3",
            "v3",
            "Mai",
            NOW - 7_200_000,
            "Greet {{customer}}. Refunds take ten days.",
        ),
        PromptVersionEntry::new(
            "v2",
            "v2",
            "Ana",
            NOW - 90_000_000,
            "Greet {{name}}. Refunds take five days.",
        ),
        PromptVersionEntry::new("v1", "v1", "Ana", NOW - 200_000_000, "Greet {{name}}."),
    ]
}

fn deployed() -> Vec<(String, String)> {
    vec![("production".into(), "v1".into()), ("staging".into(), "v2".into())]
}

#[test]
fn prompt_versions_lists_each_version_with_its_labels_in_words() {
    let mut s = mount_sized(1000, 900, || {
        prompt_versions(
            PromptVersionsProps::new(versions())
                .default_deployments(deployed())
                .now(Some(NOW)),
        )
    });
    let options: Vec<String> = with_role(&mut s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        options,
        vec![
            "v3, by Mai, 2 hours ago",
            "v2, staging, by Ana, yesterday",
            "v1, production, by Ana, 2 days ago"
        ]
    );
    // The newest is selected and compared with the one before: the variable change is listed.
    assert_eq!(
        text_in(&s, "prompt-diff-variable-added").as_deref(),
        Some("Added {{customer}}")
    );
    assert!(
        !has(&s, "prompt-versions-promote"),
        "read only without a promote function"
    );
}

#[test]
fn prompt_versions_moves_by_arrows_and_the_first_has_nothing_to_compare() {
    let mut s = mount_sized(1000, 900, || {
        prompt_versions(PromptVersionsProps::new(versions()).now(Some(NOW)))
    });
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowDown);
    assert!(text_in(&s, "prompt-versions-title").is_some_and(|t| t == "v2"));
    press(&mut s, gui::NamedKey::End);
    assert!(has(&s, "prompt-versions-first"));
    press(&mut s, gui::NamedKey::Home);
    assert!(text_in(&s, "prompt-versions-title").is_some_and(|t| t == "v3"));
}

#[test]
fn prompt_versions_promotes_with_undo_and_shows_a_failure_with_its_fix() {
    let told: ToldPairs = std::rc::Rc::default();
    let t = told.clone();
    let mut s = mount_sized(1000, 900, move || {
        prompt_versions(
            PromptVersionsProps::new(versions())
                .default_deployments(deployed())
                .now(Some(NOW))
                .on_deployments_change(move |d| t.borrow_mut().push(d))
                .on_promote(|_, env| {
                    if env == "staging" {
                        Err("Staging is frozen. Ask a release owner.".into())
                    } else {
                        Ok(())
                    }
                }),
        )
    });
    click(&mut s, "prompt-versions-promote");
    assert_eq!(
        text_in(&s, "prompt-versions-notice").as_deref(),
        Some("Production now serves v3, replacing v1.")
    );
    assert!(
        told.borrow()
            .last()
            .is_some_and(|d| d.contains(&("production".to_owned(), "v3".to_owned())))
    );
    click(&mut s, "prompt-versions-undo");
    assert_eq!(
        text_in(&s, "prompt-versions-notice").as_deref(),
        Some("Undone: Production is back as it was.")
    );
    assert!(
        told.borrow()
            .last()
            .is_some_and(|d| d.contains(&("production".to_owned(), "v1".to_owned())))
    );
    let bounds_all: Vec<gui::Bounds> = {
        let first = bounds(&s, "prompt-versions-promote");
        first.into_iter().collect()
    };
    // Staging is the second promote button, right of the first.
    if let Some(b) = bounds_all.first() {
        s.click(b.x + b.width + 40.0, b.y + b.height / 2.0);
        ok(s.settle());
    }
    assert_eq!(
        text_in(&s, "prompt-versions-notice").as_deref(),
        Some("Could not promote v3 to staging. Staging is frozen. Ask a release owner.")
    );
    assert!(has(&s, "prompt-versions-retry"));
}

// ---- Model compare ----

fn runs() -> Vec<CompareColumn> {
    vec![
        CompareColumn::new("a", "Model A")
            .text("Long answer.".into())
            .duration_ms(Some(1000.0))
            .output_tokens(Some(200))
            .cost_usd(Some(0.01)),
        CompareColumn::new("b", "Model B")
            .text("Short.".into())
            .duration_ms(Some(1340.0))
            .output_tokens(Some(420))
            .cost_usd(Some(0.0075)),
    ]
}

fn metric_labels(s: &mut gui::Scenario) -> Vec<String> {
    heard(s)
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("Latency") || l.starts_with("Output") || l.starts_with("Cost"))
        .collect()
}

#[test]
fn model_compare_measures_against_the_baseline_in_neutral_words_and_marks_the_best() {
    let mut s = mount_sized(900, 900, || model_compare(ModelCompareProps::new(runs())));
    let labels = metric_labels(&mut s);
    assert!(labels.contains(&"Latency: 1.0 s, Fastest".to_owned()), "{labels:?}");
    assert!(labels.contains(&"Latency: 1.3 s, +340 ms".to_owned()), "{labels:?}");
    assert!(labels.contains(&"Output: 420 tokens, 2.1×".to_owned()), "{labels:?}");
    assert!(
        labels.contains(&"Cost: $0.0075, 25% less, Cheapest".to_owned()),
        "{labels:?}"
    );
    assert_eq!(
        text_in(&s, "model-compare-summary").as_deref(),
        Some("Fastest: Model A. Shortest: Model A. Cheapest: Model B.")
    );
    let articles: Vec<String> = with_role(&mut s, "Article")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(articles, vec!["Model A", "Model B"]);
    let regions: Vec<String> = with_role(&mut s, "Region")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(regions.contains(&"Answer from Model B".to_owned()), "{regions:?}");
}

#[test]
fn model_compare_picks_a_baseline_and_tells_the_app() {
    let told: std::rc::Rc<std::cell::Cell<u32>> = std::rc::Rc::default();
    let t = told.clone();
    let mut s = mount_sized(900, 900, move || {
        model_compare(ModelCompareProps::new(runs()).on_baseline_change(move |_| t.set(t.get() + 1)))
    });
    click(&mut s, "model-compare-baseline");
    assert_eq!(told.get(), 1);
    let labels = metric_labels(&mut s);
    assert!(
        labels.contains(&"Latency: 1.0 s, −340 ms, Fastest".to_owned()),
        "{labels:?}"
    );
    assert!(labels.contains(&"Cost: $0.010, 33% more".to_owned()), "{labels:?}");
}

#[test]
fn model_compare_waits_for_every_run_and_offers_retry_on_a_failure() {
    let retried: std::rc::Rc<std::cell::Cell<u32>> = std::rc::Rc::default();
    let r = retried.clone();
    let mut cols = runs();
    cols.push(
        CompareColumn::new("c", "Model C")
            .status(CompareStatus::Streaming)
            .text("Thanks".into()),
    );
    cols.push(
        CompareColumn::new("d", "Model D")
            .status(CompareStatus::Error)
            .error(Some("Timed out.".into())),
    );
    let mut s = mount_sized(1200, 900, move || {
        let r = r.clone();
        model_compare(ModelCompareProps::new(cols).on_retry(move |_| r.set(r.get() + 1)))
    });
    assert!(text_in(&s, "model-compare-summary").unwrap_or_default().is_empty());
    assert!(shows(&s, "Timed out."));
    click(&mut s, "model-compare-retry");
    assert_eq!(retried.get(), 1);
    let e = mount(|| model_compare(ModelCompareProps::new(Vec::new())));
    assert!(has(&e, "model-compare-empty"));
}

// ---- Prompt variables ----

const RETURNS: &str = "Order {{order_id}} from {{shop}}, tone {{tone:calm}}.";

#[test]
fn prompt_variables_names_the_missing_values_and_a_default_never_counts() {
    let told: ToldPairs = std::rc::Rc::default();
    let t = told.clone();
    let mut s = mount_sized(760, 900, move || {
        prompt_variables(
            PromptVariablesProps::new(RETURNS)
                .default_values(vec![("shop".into(), "Northwind".into())])
                .on_values_change(move |v| t.borrow_mut().push(v)),
        )
    });
    assert_eq!(
        text_in(&s, "prompt-variables-missing").as_deref(),
        Some("1 value missing: order_id")
    );
    let chips: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("{{"))
        .collect();
    assert_eq!(
        chips,
        vec![
            "{{order_id}}, missing, select in template",
            "{{shop}}, select in template",
            "{{tone}}, select in template"
        ]
    );
    click(&mut s, "prompt-variables-value");
    type_text(&mut s, "48213");
    assert_eq!(
        text_in(&s, "prompt-variables-missing").as_deref(),
        Some("Every variable has a value.")
    );
    assert!(
        told.borrow()
            .last()
            .is_some_and(|v| v.contains(&("order_id".to_owned(), "48213".to_owned()))),
        "{:?}",
        told.borrow()
    );
}

#[test]
fn prompt_variables_preview_fills_the_prompt_and_keeps_missing_ones_visible() {
    let mut s = mount_sized(760, 900, || {
        prompt_variables(PromptVariablesProps::new(RETURNS).default_values(vec![("shop".into(), "Northwind".into())]))
    });
    click(&mut s, "prompt-variables-preview");
    let runs: Vec<String> = texts(&s);
    let joined: String = {
        let start = runs.iter().position(|t| t == "Order ");
        start
            .map(|i| runs.iter().skip(i).take(7).cloned().collect())
            .unwrap_or_default()
    };
    assert_eq!(joined, "Order {{order_id}} from Northwind, tone calm.");
    assert!(!has(&s, "prompt-variables-template"));
}

#[test]
fn prompt_variables_sets_aside_values_the_template_no_longer_uses() {
    let template = gui::Signal::new(RETURNS.to_owned());
    let mut s = mount_sized(760, 900, move || {
        prompt_variables(move || {
            PromptVariablesProps::new("")
                .value(Some(template.get()))
                .default_values(vec![
                    ("shop".into(), "Northwind".into()),
                    ("order_id".into(), "7".into()),
                ])
        })
    });
    assert!(!has(&s, "prompt-variables-stray"));
    act(&mut s, || template.set("Order {{order_id}}.".to_owned()));
    assert_eq!(count(&s, "prompt-variables-value"), 1);
    assert!(shows(&s, "shop: Northwind"), "{:?}", texts(&s));
    click(&mut s, "prompt-variables-remove");
    assert!(!has(&s, "prompt-variables-stray"));
}

// ---- Tokenizer view ----

fn tokenizers() -> Vec<Tokenizer> {
    vec![
        fixture_tokenizer("big", "Big", FixtureRules::new(12, 6, false, 200_000)),
        fixture_tokenizer("small", "Small", FixtureRules::new(5, 3, true, 32_000)),
    ]
}

#[test]
fn tokenizer_view_counts_every_tokenizer_and_picks_one_to_draw() {
    let told: std::rc::Rc<std::cell::Cell<u32>> = std::rc::Rc::default();
    let t = told.clone();
    let mut s = mount_sized(760, 720, move || {
        tokenizer_view(
            TokenizerViewProps::new(tokenizers())
                .default_value("Refund extraordinary 名".into())
                .on_tokenizer_change(move |_| t.set(t.get() + 1)),
        )
    });
    let radios: Vec<String> = with_role(&mut s, "RadioButton")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    // Big: "Refund", " extraordinary"(14 > 12: 6+6+2), " ", "名" = 6; Small: "Refund"(6 > 5: 3+3), 14/3 → 5, " ", 3 bytes = 11.
    assert_eq!(radios, vec!["Big, 6 tokens", "Small, 11 tokens"]);
    assert_eq!(count(&s, "tokenizer-view-token"), 6);
    let last_big: Vec<String> = with_role(&mut s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        last_big.last().is_some_and(|l| l.starts_with("名, id ")),
        "{last_big:?}"
    );
    let b = bounds(&s, "tokenizer-view-tokenizer").map(|b| b.y + b.height * 1.5);
    let x = bounds(&s, "tokenizer-view-tokenizer").map(|b| b.x + 20.0);
    if let (Some(x), Some(y)) = (x, b) {
        s.click(x, y + 4.0);
        ok(s.settle());
    }
    assert_eq!(told.get(), 1);
    assert_eq!(count(&s, "tokenizer-view-token"), 11);
    let bytes: Vec<String> = with_role(&mut s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(bytes.iter().any(|l| l.starts_with("<0xE5>, id ")), "{bytes:?}");
}

#[test]
fn tokenizer_view_walks_tokens_by_arrow_and_names_the_active_one() {
    let mut s = mount_sized(760, 720, || {
        tokenizer_view(
            TokenizerViewProps::new(tokenizers())
                .default_value("a b c".into())
                .editable(false),
        )
    });
    // Tab stops: the picked tokenizer, Show ids, then the token panel.
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::End);
    assert!(
        text_in(&s, "tokenizer-view-active").is_some_and(|t| t.starts_with("Token 3 of 3: “·c”")),
        "{:?}",
        text_in(&s, "tokenizer-view-active")
    );
    press(&mut s, gui::NamedKey::ArrowLeft);
    assert!(text_in(&s, "tokenizer-view-active").is_some_and(|t| t.starts_with("Token 2 of 3")));
    click(&mut s, "tokenizer-view-ids");
    let first = with_role(&mut s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .next();
    assert!(first.is_some_and(|l| l.starts_with("a, id ")));
    assert!(
        !texts(&s).iter().any(|t| t == "·b"),
        "ids replace text: {:?}",
        texts(&s)
    );
}

#[test]
fn tokenizer_view_says_when_empty_and_caps_the_drawn_tokens() {
    let e = mount(|| tokenizer_view(TokenizerViewProps::new(tokenizers())));
    assert!(has(&e, "tokenizer-view-empty"));
    let s = mount_sized(760, 720, || {
        tokenizer_view(
            TokenizerViewProps::new(tokenizers())
                .default_value("a b c d e".into())
                .max_tokens(3),
        )
    });
    assert_eq!(count(&s, "tokenizer-view-token"), 3);
    assert_eq!(
        text_in(&s, "tokenizer-view-active").as_deref(),
        Some("Showing 3 of 5 tokens.")
    );
}

// ---- Logprob view ----

fn lp(token: &str, p: f64, top: &[(&str, f64)]) -> LogprobToken {
    LogprobToken::new(token, p.ln()).top(top.iter().map(|(k, q)| ((*k).to_owned(), q.ln())).collect())
}

fn refund() -> Vec<LogprobToken> {
    vec![
        lp("Arrives", 0.95, &[]),
        lp(" by", 0.9, &[]),
        lp(" 14", 0.38, &[(" 15", 0.31), (" 12", 0.12)]),
        lp("th", 0.96, &[]),
    ]
}

#[test]
fn logprob_view_names_each_token_with_its_chance_and_sums_up() {
    let mut s = mount_sized(760, 640, || logprob_view(LogprobViewProps::new(refund())));
    let names: Vec<String> = with_role(&mut s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(names, vec!["Arrives, 95%", "by, 90%", "14, 38%", "th, 96%"]);
    assert_eq!(
        text_in(&s, "logprob-view-summary").as_deref(),
        Some("Mean 80% · Perplexity 1.34 · 1 of 4 under 50%")
    );
    assert!(!has(&s, "logprob-view-card"));
}

#[test]
fn logprob_view_moves_by_arrows_announces_alternatives_and_escape_closes() {
    let mut s = mount_sized(760, 640, || logprob_view(LogprobViewProps::new(refund())));
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::End);
    press(&mut s, gui::NamedKey::ArrowLeft);
    assert_eq!(
        text_in(&s, "logprob-view-announce").as_deref(),
        Some("14, 38%. Alternatives: 15 31%, 12 12%.")
    );
    assert_eq!(count(&s, "logprob-view-alternative"), 2);
    assert_eq!(text_in(&s, "logprob-view-card-chance").as_deref(), Some("38%"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "logprob-view-card"));
}

#[test]
fn logprob_view_streams_with_a_caret_and_holds_the_summary_until_done() {
    let status = gui::Signal::new(LogprobStatus::Streaming);
    let mut s = mount_sized(760, 640, move || {
        logprob_view(move || LogprobViewProps::new(refund()).status(status.get()))
    });
    assert!(has(&s, "logprob-view-caret"));
    assert_eq!(
        text_in(&s, "logprob-view-summary").as_deref(),
        Some("Averages wait for the end of the reply.")
    );
    act(&mut s, || status.set(LogprobStatus::Done));
    assert!(!has(&s, "logprob-view-caret"));
    assert!(text_in(&s, "logprob-view-summary").is_some_and(|t| t.starts_with("Mean 80%")));
    let w = mount(|| logprob_view(LogprobViewProps::new(Vec::new()).status(LogprobStatus::Streaming)));
    assert_eq!(
        text_in(&w, "logprob-view-empty").as_deref(),
        Some("Waiting for tokens…")
    );
    let n = mount(|| logprob_view(LogprobViewProps::new(Vec::new())));
    assert_eq!(
        text_in(&n, "logprob-view-empty").as_deref(),
        Some("No log probabilities.")
    );
}

// ---- Prompt diff ----

const V13: &str = "You are a support agent for {{shop}}.\nRefunds take five days to clear. Greet {{name}} warmly.";
const V14: &str = "You are a support agent for {{shop}}.\nRefunds take up to ten days. Greet {{customer}} warmly.";

#[test]
fn prompt_diff_lists_variables_and_says_added_and_removed() {
    let s = mount_sized(760, 640, || {
        prompt_diff(
            PromptDiffProps::new(V13, V14)
                .before_label("v13".into())
                .after_label("v14".into()),
        )
    });
    assert_eq!(text_in(&s, "prompt-diff-labels").as_deref(), Some("v13 → v14"));
    assert_eq!(
        text_in(&s, "prompt-diff-variable-added").as_deref(),
        Some("Added {{customer}}")
    );
    assert_eq!(
        text_in(&s, "prompt-diff-variable-removed").as_deref(),
        Some("Removed {{name}}")
    );
    let all = texts(&s);
    assert!(
        all.iter().any(|t| t == "Added: ") && all.iter().any(|t| t == "Removed: "),
        "{all:?}"
    );
    assert!(
        all.iter().any(|t| t.starts_with("{{customer}}")),
        "variable kept whole: {all:?}"
    );
}

#[test]
fn prompt_diff_split_shows_each_side_and_ignore_spacing_finds_no_change() {
    let mut s = mount_sized(900, 640, || prompt_diff(PromptDiffProps::new(V13, V14)));
    assert!(has(&s, "prompt-diff-text"));
    assert!(has(&s, "prompt-diff-split") && has(&s, "prompt-diff-whitespace"));
    click(&mut s, "prompt-diff-split");
    assert!(has(&s, "prompt-diff-before") && has(&s, "prompt-diff-after"));
    assert!(!has(&s, "prompt-diff-text"));
    let mut w = mount_sized(760, 640, || prompt_diff(PromptDiffProps::new("one two", "one\n\ntwo")));
    assert!(!has(&w, "prompt-diff-unchanged"));
    click(&mut w, "prompt-diff-whitespace");
    assert_eq!(
        text_in(&w, "prompt-diff-unchanged").as_deref(),
        Some("Only spacing changed.")
    );
    let e = mount(|| prompt_diff(PromptDiffProps::new("", "")));
    assert!(has(&e, "prompt-diff-empty"));
}

#[test]
fn prompt_diff_folds_long_unchanged_text_into_a_button_that_unfolds() {
    let long: String = (0..60).map(|i| format!("word{i} ")).collect();
    let before = format!("{long}end one.");
    let after = format!("{long}end two.");
    let mut s = mount_sized(760, 900, move || {
        prompt_diff(PromptDiffProps::new(before.clone(), after))
    });
    assert_eq!(text_in(&s, "prompt-diff-fold").as_deref(), Some("… 45 unchanged words"));
    assert!(!shows(&s, "word30 "));
    click(&mut s, "prompt-diff-fold");
    assert!(!has(&s, "prompt-diff-fold"));
    assert!(shows(&s, "word30 "), "{:?}", texts(&s));
}

// ---- r2 regressions ----

#[test]
fn prompt_diff_finds_one_edit_in_a_2000_word_prompt() {
    let words = |edit: &str| -> String {
        (0..2_000)
            .map(|i| if i == 1_000 { edit.to_owned() } else { format!("w{i}") })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (before, after) = (words("old"), words("new"));
    let d = diff_prompts(&before, &after, false);
    let changed: Vec<(DiffKind, &str)> = d
        .iter()
        .filter(|p| p.kind != DiffKind::Same)
        .map(|p| (p.kind, p.text.as_str()))
        .collect();
    assert_eq!(changed, vec![(DiffKind::Removed, "old"), (DiffKind::Added, "new")]);
    let s = diff_stats(&before, &after, &d);
    assert_eq!((s.added, s.removed), (1, 1));
    // Two unrelated long prompts still diff, by line, and say so.
    let lines = |tag: &str| -> String { (0..900).map(|i| format!("{tag}{i} a b c\n")).collect() };
    let (x, y) = (lines("p"), lines("q"));
    let s = mount_sized(760, 900, move || prompt_diff(PromptDiffProps::new(x.clone(), y)));
    assert!(
        text_in(&s, "prompt-diff-coarse").is_some_and(|t| t.contains("line by line")),
        "{:?}",
        texts(&s)
    );
}

#[test]
fn logprob_view_leaves_a_token_without_a_logprob_out_of_both_figures() {
    let tokens = vec![lp("Yes", 0.5, &[]), LogprobToken::new(" maybe", f64::NEG_INFINITY)];
    let mut s = mount_sized(760, 640, move || logprob_view(LogprobViewProps::new(tokens)));
    assert_eq!(
        text_in(&s, "logprob-view-summary").as_deref(),
        Some("Mean 50% · Perplexity 2.00 · 0 of 1 under 50% · 1 token without a logprob")
    );
    let names: Vec<String> = with_role(&mut s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(names, vec!["Yes, 50%", "maybe, no logprob"]);
}

#[test]
fn prompt_versions_offers_no_undo_for_a_first_promotion() {
    let mut s = mount_sized(1000, 900, || {
        prompt_versions(
            PromptVersionsProps::new(versions())
                .now(Some(NOW))
                .on_promote(|_, _| Ok(())),
        )
    });
    click(&mut s, "prompt-versions-promote");
    assert!(
        text_in(&s, "prompt-versions-notice").is_some_and(|t| t.contains("now serves v3")),
        "{:?}",
        texts(&s)
    );
    assert!(!has(&s, "prompt-versions-undo"));
}

#[test]
fn prompt_playground_takes_no_run_while_one_waits_and_stays_live_after_the_same_error() {
    let run = gui::Signal::new(PlaygroundRun::default());
    let sent: std::rc::Rc<std::cell::Cell<u32>> = std::rc::Rc::default();
    let k = sent.clone();
    let mut s = mount_sized(1200, 1100, move || {
        prompt_playground(move || {
            let k = k.clone();
            PromptPlaygroundProps::new(setup(), models_list())
                .run(run.get())
                .on_run(move |_| {
                    k.set(k.get().saturating_add(1));
                    run.set(PlaygroundRun::new(RunStatus::Waiting, ""));
                })
        })
    });
    click(&mut s, "prompt-playground-run");
    assert_eq!(sent.get(), 1);
    assert!(!has(&s, "prompt-playground-run"), "a run waiting offers no second Run");
    act(&mut s, || run.set(PlaygroundRun::new(RunStatus::Done, "Thirty days.")));
    click(&mut s, "prompt-playground-run");
    assert_eq!(sent.get(), 2);

    // An app that answers every run with the same error (the key is still missing) hears every press.
    let run = gui::Signal::new(PlaygroundRun::default());
    let sent: std::rc::Rc<std::cell::Cell<u32>> = std::rc::Rc::default();
    let k = sent.clone();
    let mut s = mount_sized(1200, 1100, move || {
        prompt_playground(move || {
            let k = k.clone();
            PromptPlaygroundProps::new(setup(), models_list())
                .run(run.get())
                .on_run(move |_| {
                    k.set(k.get().saturating_add(1));
                    run.set(PlaygroundRun::new(RunStatus::Error, "Add an API key."));
                })
        })
    });
    for n in 1..=3_u32 {
        click(&mut s, "prompt-playground-run");
        assert_eq!(sent.get(), n, "Run stays live after the same error");
    }
}
