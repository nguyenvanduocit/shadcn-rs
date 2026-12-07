//! Playground elements, as a user meets them: eval results, retrieved chunks, generation stats, response compare,
//! the API key field, model parameters, the system prompt editor and prompt templates.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use chatcn::playground::*;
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
            gui::div().width(pct(100.0)).height(pct(100.0)).child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// What a callback heard, shared with the test.
type Log<T> = Rc<RefCell<Vec<T>>>;

fn key(s: &mut gui::Scenario, key: NamedKey, m: Modifiers) {
    s.press(key, m);
    s.settle().expect("settled");
}

fn x_of(s: &gui::Scenario, name: &str) -> f32 {
    bounds(s, name).map_or(f32::NAN, |b| b.x)
}

// --- generation stats ---

fn stats() -> GenerationStatsProps {
    GenerationStatsProps::default()
        .model(Some("claude-sonnet-5-5".to_owned()))
        .ttft_ms(Some(412.0))
        .tokens_per_second(Some(86.4))
        .input_tokens(Some(4_812))
        .output_tokens(Some(182))
        .cost(Some(0.0172))
        .finish_reason(Some(FinishReason::Stop))
}

#[test]
fn generation_stats_line_leaves_out_what_was_not_reported() {
    let (mut s, p) = rig(640, 200, stats(), |p| generation_stats(move || p.get()));
    assert_eq!(count(&s, "generation-stats-item"), 6);
    assert!(shows(&s, "TTFT") && shows(&s, "tok/s") && shows(&s, "$0.017") && shows(&s, "Complete"));
    act(&mut s, || p.update(|p| p.cost = None));
    assert_eq!(count(&s, "generation-stats-item"), 5);
    assert!(!shows(&s, "$0.017"));
    // The reader hears the full term, never the short one.
    let terms: Vec<_> = with_role(&mut s, "Term").into_iter().filter_map(|h| h.label).collect();
    assert!(terms.contains(&"Time to first token".to_owned()), "{terms:?}");
}

#[test]
fn generation_stats_live_line_never_shifts_as_figures_arrive() {
    let live = GenerationStatsProps::default()
        .model(Some("claude-haiku-5-5".to_owned()))
        .input_tokens(Some(1_184))
        .live(true);
    let (mut s, p) = rig(640, 200, live, |p| generation_stats(move || p.get()));
    assert!(shows(&s, "Streaming"));
    assert!(shows(&s, "Waiting"));
    let before = x_of(&s, "generation-stats-finish");
    act(&mut s, || {
        p.update(|p| {
            p.ttft_ms = Some(412.0);
            p.tokens_per_second = Some(86.0);
            p.output_tokens = Some(18);
        });
    });
    act(&mut s, || p.update(|p| p.output_tokens = Some(182)));
    assert!(
        (x_of(&s, "generation-stats-finish") - before).abs() < 0.5,
        "the status kept its place"
    );
}

#[test]
fn generation_stats_warns_on_limits_with_a_glyph_word_and_hint() {
    let (mut s, p) = rig(
        640,
        400,
        stats()
            .finish_reason(Some(FinishReason::Length))
            .variant(GenerationStatsVariant::Panel),
        |p| generation_stats(move || p.get()),
    );
    assert!(shows(&s, "Max tokens") && shows(&s, "length"));
    assert!(has(&s, "generation-stats-hint"));
    assert!(shows(&s, "Not reported"), "total time was not reported");
    act(&mut s, || p.update(|p| p.finish_reason = Some(FinishReason::Stop)));
    assert!(!has(&s, "generation-stats-hint"));
    act(&mut s, || {
        p.set(GenerationStatsProps::default().variant(GenerationStatsVariant::Panel))
    });
    assert!(shows(&s, "No stats reported"));
}

#[test]
fn generation_stats_follows_a_variant_its_props_closure_changes_while_mounted() {
    let (mut s, p) = rig(640, 400, stats(), |p| generation_stats(move || p.get()));
    assert!(has(&s, "generation-stats") && !has(&s, "generation-stats-trigger"));
    act(&mut s, || p.update(|p| p.variant = GenerationStatsVariant::Popover));
    assert!(has(&s, "generation-stats-trigger") && !has(&s, "generation-stats"));
    act(&mut s, || p.update(|p| p.variant = GenerationStatsVariant::Panel));
    assert!(has(&s, "generation-stats-breakdown"));
}

#[test]
fn generation_stats_popover_opens_on_press_and_escape_closes_it() {
    let (mut s, _p) = rig(640, 500, stats().variant(GenerationStatsVariant::Popover), |p| {
        generation_stats(move || p.get())
    });
    assert!(!has(&s, "generation-stats-breakdown"));
    click(&mut s, "generation-stats-trigger");
    assert!(has(&s, "generation-stats-breakdown"));
    assert!(shows(&s, "Input tokens"));
    key(&mut s, NamedKey::Escape, Modifiers::default());
    assert!(!has(&s, "generation-stats-breakdown"));
    let b = with_role(&mut s, "Button");
    assert!(b.iter().any(|h| h.label.as_deref() == Some("Generation stats")));
}

#[test]
fn generation_stats_popover_opens_after_300ms_of_hover_and_a_press_pins_it() {
    let (mut s, _p) = rig(640, 500, stats().variant(GenerationStatsVariant::Popover), |p| {
        generation_stats(move || p.get())
    });
    let b = bounds(&s, "generation-stats-trigger").expect("trigger");
    s.hover(b.x + b.width / 2.0, b.y + b.height / 2.0);
    step(&mut s, 250);
    assert!(!has(&s, "generation-stats-breakdown"), "not before 300 ms");
    step(&mut s, 100);
    assert!(has(&s, "generation-stats-breakdown"));
    // Pressed while hover-opened: pinned, so leaving keeps it.
    click(&mut s, "generation-stats-trigger");
    assert!(has(&s, "generation-stats-breakdown"));
    s.hover(1.0, 1.0);
    step(&mut s, 50);
    assert!(has(&s, "generation-stats-breakdown"));
}

// --- response compare ---

fn answers() -> Vec<CompareResponse> {
    vec![
        CompareResponse::new("a", "claude-sonnet-5-5", "First answer.").output_tokens(Some(214)),
        CompareResponse::new("b", "gpt-6.1-sol", "Second answer.").output_tokens(Some(236)),
    ]
}

#[test]
fn response_compare_blind_hides_names_until_the_first_vote() {
    let votes: Log<ResponseCompareVote> = Rc::default();
    let heard = votes.clone();
    let (mut s, _r) = rig(900, 800, answers(), move |r| {
        let heard = heard.clone();
        response_compare(move || r.get())
            .blind(true)
            .on_vote(move |v| heard.borrow_mut().push(v))
    });
    assert!(shows(&s, "Model A") && shows(&s, "Model B"));
    assert!(!shows(&s, "claude-sonnet-5-5"));
    assert!(shows(&s, "Names are revealed after you vote"));
    click(&mut s, "response-compare-vote");
    assert_eq!(votes.borrow().as_slice(), [ResponseCompareVote::Winner("a".to_owned())]);
    assert!(shows(&s, "claude-sonnet-5-5") && shows(&s, "gpt-6.1-sol"));
    assert!(has(&s, "response-compare-preferred"));
    assert!(shows(&s, "You preferred claude-sonnet-5-5"));
    let pressed: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter(|h| h.label.as_deref() == Some("A is better"))
        .collect();
    assert_eq!(pressed.len(), 1);
}

#[test]
fn response_compare_voting_opens_once_every_response_finishes() {
    let mut first = answers();
    if let Some(r) = first.get_mut(1) {
        r.status = CompareStatus::Streaming;
    }
    let votes: Log<ResponseCompareVote> = Rc::default();
    let heard = votes.clone();
    let (mut s, r) = rig(900, 800, first, move |r| {
        let heard = heard.clone();
        response_compare(move || r.get()).on_vote(move |v| heard.borrow_mut().push(v))
    });
    assert!(shows(&s, "Voting opens when every response finishes"));
    click(&mut s, "response-compare-tie");
    assert!(votes.borrow().is_empty(), "no vote while one still streams");
    act(&mut s, || {
        r.update(|v| v.iter_mut().for_each(|r| r.status = CompareStatus::Done))
    });
    click(&mut s, "response-compare-tie");
    assert_eq!(votes.borrow().as_slice(), [ResponseCompareVote::Tie]);
}

#[test]
fn response_compare_pending_column_says_thinking_only_after_300ms() {
    let pending = vec![
        CompareResponse::new("a", "m1", "").status(CompareStatus::Pending),
        CompareResponse::new("b", "m2", "Done."),
    ];
    let (mut s, _r) = rig(900, 800, pending, |r| response_compare(move || r.get()));
    assert!(!has(&s, "response-compare-thinking"));
    step(&mut s, 320);
    assert!(has(&s, "response-compare-thinking"));
}

#[test]
fn response_compare_failed_column_retries_with_its_id() {
    let failed = vec![
        CompareResponse::new("a", "m1", "")
            .status(CompareStatus::Error)
            .error_text(Some("504 Gateway Timeout".to_owned())),
        CompareResponse::new("b", "m2", "Done."),
    ];
    let asked: Log<String> = Rc::default();
    let heard = asked.clone();
    let (mut s, _r) = rig(900, 800, failed, move |r| {
        let heard = heard.clone();
        response_compare(move || r.get()).on_retry(move |id| heard.borrow_mut().push(id))
    });
    assert!(shows(&s, "504 Gateway Timeout"));
    click(&mut s, "response-compare-retry");
    assert_eq!(asked.borrow().as_slice(), ["a".to_owned()]);
}

#[test]
fn response_compare_stacks_into_tabs_below_its_width_and_arrows_switch() {
    let (mut s, _r) = rig(500, 900, answers(), |r| response_compare(move || r.get()));
    assert_eq!(count(&s, "response-compare-tab"), 2);
    assert!(bounds(&s, "response-compare-tabs").is_some_and(|b| b.height > 0.0));
    assert!(shows(&s, "First answer.") && !shows(&s, "Second answer."));
    click(&mut s, "response-compare-tab");
    key(&mut s, NamedKey::ArrowRight, Modifiers::default());
    assert!(shows(&s, "Second answer.") && !shows(&s, "First answer."));
}

#[test]
fn response_compare_follows_a_fourth_response_its_props_closure_adds() {
    let (mut s, r) = rig(1_000, 800, answers(), |r| {
        response_compare(move || r.get()).body_height(120.0)
    });
    assert_eq!(count(&s, "response-compare-column"), 2);
    act(&mut s, || {
        r.update(|v| {
            v.push(CompareResponse::new("c", "m3", "Third."));
            v.push(CompareResponse::new("d", "m4", "Fourth."));
        });
    });
    assert_eq!(count(&s, "response-compare-column"), 4);
    assert!(shows(&s, "D is better"));
}

// --- api key input ---

const KEY: &str = "sk-ant-api03-chatcnDemoKeyNotReal_7hQ2vX9pL4mR8tK1wZa9F2";

/// Everything the reader can hear: names, values and descriptions of every node.
fn spoken(s: &mut gui::Scenario) -> Vec<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .flat_map(|(_, n)| {
            [
                n.label().map(str::to_owned),
                n.value().map(str::to_owned),
                n.description().map(str::to_owned),
            ]
        })
        .flatten()
        .collect()
}

/// Whether the key shows anywhere: drawn text or the accessibility tree.
fn key_leaks(s: &mut gui::Scenario) -> bool {
    texts(s).iter().any(|t| t.contains("NotReal")) || spoken(s).iter().any(|t| t.contains("NotReal"))
}

fn anthropic() -> KeyFormat {
    api_key_formats().into_iter().next().expect("formats")
}

#[test]
fn api_key_input_masks_the_key_on_every_path_out() {
    let mut s = mount_sized(640, 400, || {
        api_key_input("Anthropic API key")
            .format(Some(anthropic()))
            .default_value(KEY)
            .on_save(|_, _| {})
    });
    assert!(shows(&s, "sk-ant-••••••••a9F2"));
    assert!(!key_leaks(&mut s), "the key is neither drawn nor heard");
    assert_eq!(with_role(&mut s, "PasswordInput").len(), 1);
    assert!(spoken(&mut s).iter().any(|t| t == "Key ending in a9F2"));
    click(&mut s, "api-key-input-reveal");
    assert!(!has(&s, "api-key-input-masked") || bounds(&s, "api-key-input-masked").is_some_and(|b| b.height == 0.0));
    click(&mut s, "api-key-input-reveal");
    assert!(!key_leaks(&mut s), "masked again");
}

/// A key field whose checks the test answers: the checks it was handed and the saves.
#[derive(Clone, Default)]
struct KeyRig {
    checks: Log<(String, ApiKeyCheck)>,
    saves: Log<(String, ApiKeySave)>,
    removed: Rc<std::cell::Cell<u32>>,
}

fn key_rig(saved: Option<ApiKeySaved>) -> (gui::Scenario, KeyRig) {
    let rig = KeyRig::default();
    let r = rig.clone();
    let s = mount_sized(640, 400, move || {
        let (c, sv, rm) = (r.checks.clone(), r.saves.clone(), r.removed.clone());
        api_key_input("Anthropic API key")
            .format(Some(anthropic()))
            .default_saved(saved)
            .on_validate(move |k, check| c.borrow_mut().push((k, check)))
            .on_save(move |k, save| sv.borrow_mut().push((k, save)))
            .on_remove(move || rm.set(rm.get().saturating_add(1)))
    });
    (s, rig)
}

#[test]
fn api_key_input_checks_the_format_before_the_network() {
    let (mut s, rig) = key_rig(None);
    click(&mut s, "api-key-input-field");
    type_text(&mut s, "sk-proj-abcdefghijklmnopqry0Ue");
    press(&mut s, NamedKey::Enter);
    assert!(
        rig.checks.borrow().is_empty(),
        "a key with a typo never reaches the network"
    );
    assert!(shows(
        &s,
        "This doesn't look like an Anthropic key. Anthropic keys start with sk-ant-."
    ));
}

#[test]
fn api_key_input_drops_a_late_answer_for_a_key_that_changed() {
    let (mut s, rig) = key_rig(None);
    click(&mut s, "api-key-input-field");
    type_text(&mut s, KEY);
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Checking with Anthropic"));
    let (_, old) = rig.checks.borrow().first().cloned().expect("a check");
    type_text(&mut s, "X");
    assert!(!old.is_current());
    act(&mut s, || old.answer(ApiKeyValidation::valid(None)));
    step(&mut s, 500);
    assert!(!shows(&s, "Key works."), "an answer for another key is dropped");
    assert!(rig.saves.borrow().is_empty());
}

#[test]
fn api_key_input_shows_a_check_for_400ms_then_saves_and_describes_the_key() {
    let (mut s, rig) = key_rig(None);
    click(&mut s, "api-key-input-field");
    type_text(&mut s, KEY);
    press(&mut s, NamedKey::Enter);
    let (k, check) = rig.checks.borrow().first().cloned().expect("a check");
    assert_eq!(k, KEY);
    act(&mut s, || check.answer(ApiKeyValidation::valid(None)));
    assert!(shows(&s, "Checking with Anthropic"), "a fast answer waits out 400 ms");
    step(&mut s, 420);
    assert_eq!(rig.saves.borrow().len(), 1, "valid, so it saves once");
    let (_, save) = rig.saves.borrow().first().cloned().expect("a save");
    act(&mut s, || {
        save.saved(ApiKeySaved::of(KEY).added_at(Some("just now".to_owned())))
    });
    step(&mut s, 16);
    assert!(has(&s, "api-key-input-saved"));
    assert!(shows(&s, "sk-ant-••••••••a9F2"));
    assert!(!key_leaks(&mut s));
    // Focus moved to Replace: Enter there opens an empty field.
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "api-key-input-field"));
}

#[test]
fn api_key_input_remove_asks_first_and_escape_cancels() {
    let (mut s, rig) = key_rig(Some(ApiKeySaved::of(KEY)));
    click(&mut s, "api-key-input-remove");
    assert!(has(&s, "api-key-input-confirm"));
    step(&mut s, 16);
    let dialog: Vec<Option<String>> = with_role(&mut s, "AlertDialog").into_iter().map(|h| h.label).collect();
    assert_eq!(dialog, [Some("Remove this key?".to_owned())]);
    assert!(shows(&s, "Cancel"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "api-key-input-confirm") && has(&s, "api-key-input-saved"));
    assert_eq!(rig.removed.get(), 0);
    click(&mut s, "api-key-input-remove");
    click(&mut s, "api-key-input-confirm-remove");
    assert_eq!(rig.removed.get(), 1);
    assert!(has(&s, "api-key-input-field"));
}

// --- model parameters ---

#[test]
fn model_parameters_preset_sets_only_what_it_names_and_reads_pressed() {
    let heard: Log<ModelParametersValue> = Rc::default();
    let h = heard.clone();
    let (mut s, v) = rig(480, 900, ModelParametersValue::default().max_tokens(8_192), move |v| {
        let h = h.clone();
        model_parameters()
            .value(v)
            .on_value_change(move |x| h.borrow_mut().push(x))
    });
    // Precise is the first preset.
    click(&mut s, "model-parameters-preset");
    let now = v.get_untracked();
    assert!((now.temperature - 0.2).abs() < 1e-9);
    assert_eq!(now.max_tokens, 8_192, "a preset leaves what it does not name");
    assert_eq!(heard.borrow().len(), 1, "the whole value, once");
    assert!(has(&s, "model-parameters-modified"));
    click(&mut s, "model-parameters-reset");
    assert_eq!(v.get_untracked(), ModelParametersValue::default());
    assert!(!has(&s, "model-parameters-modified"));
}

#[test]
fn model_parameters_typed_value_clamps_on_enter_and_escape_reverts() {
    let (mut s, v) = rig(480, 900, ModelParametersValue::default(), |v| {
        model_parameters()
            .value(v)
            .parameters(vec![ModelParameterField::Temperature])
    });
    click(&mut s, "model-parameters-value");
    for _ in 0..4 {
        key(&mut s, NamedKey::Backspace, Modifiers::default());
    }
    type_text(&mut s, "9");
    press(&mut s, NamedKey::Enter);
    assert!(
        (v.get_untracked().temperature - 2.0).abs() < 1e-9,
        "clamped to the top of the range"
    );
    type_text(&mut s, "5");
    press(&mut s, NamedKey::Escape);
    assert!((v.get_untracked().temperature - 2.0).abs() < 1e-9);
    key(&mut s, NamedKey::ArrowDown, Modifiers::default().shift(true));
    assert!((v.get_untracked().temperature - 1.9).abs() < 1e-6, "Shift steps by ten");
}

#[test]
fn model_parameters_disabled_control_says_why_and_ignores_input() {
    let (mut s, v) = rig(480, 900, ModelParametersValue::default(), |v| {
        model_parameters().value(v).config(vec![(
            ModelParameterField::Temperature,
            ModelParameterConfig::default()
                .disabled(true)
                .disabled_reason(Some("Fixed at 1 for reasoning models.".to_owned())),
        )])
    });
    assert!(shows(&s, "Fixed at 1 for reasoning models."));
    click(&mut s, "model-parameters-preset");
    assert!(
        (v.get_untracked().temperature - 1.0).abs() < 1e-9,
        "a disabled control is not set by a preset"
    );
}

#[test]
fn model_parameters_stop_sequences_add_remove_and_cap() {
    let (mut s, v) = rig(480, 900, ModelParametersValue::default(), |v| {
        model_parameters()
            .value(v)
            .parameters(vec![ModelParameterField::Stop])
            .max_stop_sequences(2)
    });
    click(&mut s, "model-parameters-stop-input");
    type_text(&mut s, "\\n\\nHuman:");
    press(&mut s, NamedKey::Enter);
    assert_eq!(v.get_untracked().stop, ["\n\nHuman:".to_owned()]);
    assert!(shows(&s, "\\n\\nHuman:") && shows(&s, "1/2"));
    type_text(&mut s, "###");
    press(&mut s, NamedKey::Enter);
    type_text(&mut s, "more");
    press(&mut s, NamedKey::Enter);
    assert_eq!(v.get_untracked().stop.len(), 2, "capped");
    for _ in 0..4 {
        key(&mut s, NamedKey::Backspace, Modifiers::default());
    }
    press(&mut s, NamedKey::Backspace);
    assert_eq!(
        v.get_untracked().stop,
        ["\n\nHuman:".to_owned()],
        "Backspace on empty removes the last"
    );
    let names: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(names.iter().any(|n| n == "Remove \\n\\nHuman:"), "{names:?}");
}

#[test]
fn model_parameters_follow_a_density_change_while_mounted() {
    let (mut s, d) = rig(480, 900, ModelParametersDensity::Comfortable, |d| {
        model_parameters()
            .density(move || d.get())
            .parameters(vec![ModelParameterField::Temperature])
    });
    let comfortable = bounds(&s, "model-parameters-row").expect("row").height;
    act(&mut s, || d.set(ModelParametersDensity::Compact));
    let compact = bounds(&s, "model-parameters-row").expect("row").height;
    assert!(compact < comfortable, "{compact} < {comfortable}");
}

// --- eval results ---

fn eval_cases() -> Vec<EvalCase> {
    vec![
        EvalCase::new("a", "First question")
            .status(EvalStatus::Passed)
            .score(Some(0.94))
            .latency_ms(Some(1_840.0))
            .output(Some("Right answer".to_owned())),
        EvalCase::new("b", "Second question")
            .status(EvalStatus::Failed)
            .score(Some(0.12))
            .latency_ms(Some(1_320.0))
            .grader(Some("llm-judge/correctness".to_owned()))
            .reasoning(Some("Wrong window.".to_owned())),
        EvalCase::new("c", "Third question")
            .status(EvalStatus::Errored)
            .error_text(Some("429".to_owned())),
    ]
}

#[test]
fn eval_results_shows_figures_and_deltas_against_the_baseline() {
    let mut s = mount_sized(900, 900, || {
        eval_results(eval_cases())
            .title("docs-qa")
            .baseline(Some(EvalBaseline::new(
                "main",
                EvalMetrics::default().pass_rate(Some(0.6)).avg_score(Some(0.5)),
            )))
    });
    assert!(
        shows(&s, "33.3%"),
        "1 of 3 finished cases passed; an errored case is not a pass"
    );
    assert!(shows(&s, "0.53"), "the average is over the scored cases");
    let t = texts(&s);
    assert!(
        t.iter().any(|x| x.contains("-26.7\u{a0}pts")) && t.iter().any(|x| x.contains("+0.03")),
        "{t:?}"
    );
    assert_eq!(count(&s, "eval-results-case"), 3);
    let _ = with_role(&mut s, "Table");
}

#[test]
fn eval_results_filter_failed_includes_errored_and_sort_puts_worst_first() {
    let (mut s, _c) = rig(900, 900, eval_cases(), |c| eval_results(move || c.get()));
    let filters: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l == "All" || l == "Passed" || l == "Failed")
        .collect();
    assert_eq!(filters, ["All", "Passed", "Failed"]);
    // All, Passed, Failed: the third.
    let b = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("eval-results-filter"))
        .nth(2)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("failed filter");
    s.click(b.x + 4.0, b.y + 4.0);
    s.settle().expect("settled");
    assert_eq!(count(&s, "eval-results-case"), 2);
    let scores = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("eval-results-sort"))
        .nth(1)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("score header");
    s.click(scores.x + 4.0, scores.y + 4.0);
    s.settle().expect("settled");
    let order = texts(&s);
    let b_at = order.iter().position(|t| t == "Second question");
    let c_at = order.iter().position(|t| t == "Third question");
    assert!(b_at < c_at, "scored first, the case without a score last");
    let sorted: Vec<_> = with_role(&mut s, "ColumnHeader")
        .into_iter()
        .filter_map(|h| h.sort)
        .collect();
    assert_eq!(
        sorted,
        ["Ascending"],
        "the score header says it sorts lowest first, by aria-sort"
    );
}

#[test]
fn eval_results_opens_a_case_by_key_and_moves_with_arrows() {
    let (mut s, _c) = rig(900, 900, eval_cases(), |c| {
        eval_results(move || c.get()).threshold(Some(0.7))
    });
    click(&mut s, "eval-results-row");
    assert!(has(&s, "eval-results-details"), "a click anywhere on the row opens it");
    click(&mut s, "eval-results-row");
    assert!(!has(&s, "eval-results-details"));
    key(&mut s, NamedKey::ArrowDown, Modifiers::default());
    key(&mut s, NamedKey::Enter, Modifiers::default());
    assert!(has(&s, "eval-results-reasoning"));
    assert!(shows(&s, "Scored 0.12, below the 0.70 pass mark"));
    key(&mut s, NamedKey::End, Modifiers::default());
    key(&mut s, NamedKey::Enter, Modifiers::default());
    assert_eq!(count(&s, "eval-results-details"), 2);
}

#[test]
fn eval_results_running_rows_keep_their_place_and_announce_once_done() {
    let queued: Vec<EvalCase> = eval_cases()
        .into_iter()
        .map(|c| c.status(EvalStatus::Queued).score(None))
        .collect();
    let (mut s, c) = rig(900, 900, (queued, true), |c| {
        eval_results(move || c.get().0)
            .running(move || c.get().1)
            .total(Some(3))
    });
    assert!(shows(&s, "0 of 3"));
    assert_eq!(with_role(&mut s, "ProgressIndicator").len(), 1);
    let first = bounds(&s, "eval-results-row").expect("row").y;
    act(&mut s, || c.update(|(v, _)| v.clear()));
    act(&mut s, || c.set((eval_cases(), true)));
    assert!(shows(&s, "3 of 3"));
    assert!((bounds(&s, "eval-results-row").expect("row").y - first).abs() < 0.5);
    act(&mut s, || c.update(|(_, r)| *r = false));
    assert!(spoken(&mut s).iter().any(|t| t == "3 cases: 1 passed, 2 failed"));
}

#[test]
fn eval_results_forgets_an_open_case_that_left_the_data() {
    let (mut s, c) = rig(900, 900, eval_cases(), |c| eval_results(move || c.get()));
    click(&mut s, "eval-results-row");
    assert!(has(&s, "eval-results-details"));
    act(&mut s, || c.update(|v| v.retain(|x| x.id != "a")));
    act(&mut s, || c.set(eval_cases()));
    assert!(
        !has(&s, "eval-results-details"),
        "a returning id does not come back opened"
    );
}

// --- retrieved chunks ---

fn passages() -> Vec<RetrievedChunk> {
    vec![
        RetrievedChunk::new("p1", "docs/plans/scale.md", "Scale keeps 14 days of history.", 0.74)
            .tokens(Some(72))
            .used(Some(false)),
        RetrievedChunk::new(
            "p2",
            "docs/branching/restore.md",
            "Restore rewinds a branch inside the window.",
            0.89,
        )
        .tokens(Some(214))
        .used(Some(true)),
        RetrievedChunk::new("p3", "docs/connect/pooling.md", "Pooled endpoints use PgBouncer.", 0.55)
            .tokens(Some(40))
            .used(Some(false)),
    ]
}

fn item_labels(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "ListItem").into_iter().filter_map(|h| h.label).collect()
}

#[test]
fn retrieved_chunks_list_by_score_and_speak_rank_similarity_and_use() {
    let (mut s, c) = rig(640, 900, passages(), |c| {
        retrieved_chunks(move || c.get()).query("restore a branch")
    });
    assert_eq!(
        item_labels(&mut s),
        [
            "Rank 2, similarity 0.89, used",
            "Rank 1, similarity 0.74, not used",
            "Rank 3, similarity 0.55, not used"
        ]
    );
    assert_eq!(
        text_in(&s, "retrieved-chunks-counts").as_deref(),
        Some("3 chunks, 326 tokens, 1 used")
    );
    assert!(shows(&s, "\u{201c}restore a branch\u{201d}"));
    assert!(spoken(&mut s).iter().any(|t| t == "Query: restore a branch"));
    assert_eq!(with_role(&mut s, "List").len(), 1);
    // A new chunk from the caller takes its place by score.
    act(&mut s, || {
        c.update(|v| v.push(RetrievedChunk::new("p4", "a.md", "Branch restore.", 0.95)))
    });
    assert_eq!(
        item_labels(&mut s).first().map(String::as_str),
        Some("Rank 4, similarity 0.95")
    );
}

#[test]
fn retrieved_chunks_cutoff_marks_weak_chunks_in_either_order() {
    let (mut s, _) = rig(640, 900, passages(), |c| {
        retrieved_chunks(move || c.get()).threshold(Some(0.72))
    });
    assert_eq!(count(&s, "retrieved-chunks-cutoff"), 1);
    assert!(shows(&s, "1 below"));
    assert!(shows(&s, "Cutoff 0.72"));
    let cut = bounds(&s, "retrieved-chunks-cutoff").expect("cut").y;
    let items: Vec<f32> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("retrieved-chunks-item"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE).y)
        .collect();
    assert!(
        items.get(1).is_some_and(|y| *y < cut),
        "the cut follows the chunks above the cutoff"
    );
    // Rank order scatters weak chunks, so each says so instead.
    click(&mut s, "retrieved-chunks-order");
    assert_eq!(
        item_labels(&mut s).first().map(String::as_str),
        Some("Rank 1, similarity 0.74, not used")
    );
    assert_eq!(count(&s, "retrieved-chunks-cutoff"), 0);
    assert!(shows(&s, "Below cutoff"));
    let pressed: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(pressed.contains(&"Rank".to_owned()));
}

#[test]
fn retrieved_chunks_show_more_only_for_a_clamped_passage() {
    let long =
        "Point in time restore rewinds a branch to any moment inside the history window of your plan. ".repeat(8);
    let (mut s, c) = rig(640, 900, passages(), |c| retrieved_chunks(move || c.get()));
    let visible = |s: &gui::Scenario| {
        s.last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("retrieved-chunks-more") && n.bounds(gui::inspect::OUTSIDE).width > 0.0)
            .count()
    };
    assert_eq!(visible(&s), 0, "short passages have no Show more");
    act(&mut s, || {
        c.update(|v| v.push(RetrievedChunk::new("long", "a.md", long.clone(), 0.99)))
    });
    assert_eq!(visible(&s), 1);
    let clamped = bounds(&s, "retrieved-chunks-text").expect("text").height;
    click(&mut s, "retrieved-chunks-more");
    assert!(shows(&s, "Show less"));
    assert!(
        bounds(&s, "retrieved-chunks-text").expect("text").height > clamped + 10.0,
        "the passage opened"
    );
    assert!(with_role(&mut s, "Button").iter().any(|h| h.expanded == Some(true)));
}

#[test]
fn retrieved_chunks_states_say_what_happened_and_retry() {
    let tries: Log<()> = Rc::default();
    let t = tries.clone();
    let (mut s, st) = rig(640, 600, (true, None::<String>), move |st| {
        let t = t.clone();
        retrieved_chunks(Vec::new())
            .loading(move || st.get().0)
            .error(move || st.get().1)
            .on_retry(move || t.borrow_mut().push(()))
    });
    assert!(has(&s, "retrieved-chunks-skeleton") && shows(&s, "Retrieving"));
    act(&mut s, || st.set((false, Some("The index timed out.".to_owned()))));
    assert!(shows(&s, "The index timed out."));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "retrieved-chunks-retry");
    assert_eq!(tries.borrow().len(), 1);
    act(&mut s, || st.set((false, None)));
    assert!(shows(&s, "No passages matched"));
}

#[test]
fn retrieved_chunks_source_opens_its_chunk() {
    let heard: Log<String> = Rc::default();
    let h = heard.clone();
    let (mut s, _) = rig(640, 900, passages(), move |c| {
        let h = h.clone();
        retrieved_chunks(move || c.get()).on_chunk_select(move |ch| h.borrow_mut().push(ch.id))
    });
    click(&mut s, "retrieved-chunks-source");
    assert_eq!(*heard.borrow(), ["p2"]);
}

// --- system prompt editor ---

fn primary() -> Modifiers {
    Modifiers::default()
        .command(cfg!(target_os = "macos"))
        .control(!cfg!(target_os = "macos"))
}

/// A system prompt editor whose saves the test answers.
struct PromptRig {
    saves: Log<(String, PromptSave)>,
    restored: Log<String>,
}

fn prompt_rig(
    initial: &str,
    make: impl Fn(SystemPromptEditor) -> SystemPromptEditor + Clone + 'static,
) -> (gui::Scenario, Signal<String>, PromptRig) {
    let saves: Log<(String, PromptSave)> = Rc::default();
    let restored: Log<String> = Rc::default();
    let (sv, rs) = (saves.clone(), restored.clone());
    let (s, v) = rig(640, 600, initial.to_owned(), move |v| {
        let (sv, rs) = (sv.clone(), rs.clone());
        make(
            system_prompt_editor()
                .value(move || v.get())
                .on_save(move |t, h| sv.borrow_mut().push((t, h)))
                .on_restore(move |p| rs.borrow_mut().push(p.id)),
        )
    });
    (s, v, PromptRig { saves, restored })
}

fn edit_prompt(s: &mut gui::Scenario, text: &str) {
    click(s, "system-prompt-editor-textarea");
    press(s, NamedKey::End);
    type_text(s, text);
}

#[test]
fn system_prompt_editor_counts_variables_and_flags_unknown_ones() {
    let (mut s, v, _) = prompt_rig("Hi {{customer_name}} on {{plan}}, see <rules>.", |e| {
        e.variables(Some(vec!["plan".to_owned()]))
    });
    assert!(shows(&s, "2 variables"));
    assert!(shows(&s, ", 1 unknown"), "the header says how many names are unknown");
    act(&mut s, || v.set("Hi {{plan}}.".to_owned()));
    assert!(shows(&s, "1 variable") && !has(&s, "system-prompt-editor-unknown"));
    // The marks are hidden from readers, who hear the prompt once, in the text area.
    let hidden = heard(&mut s)
        .into_iter()
        .filter(|h| h.label.as_deref() == Some("Hi {{plan}}."))
        .count();
    assert_eq!(hidden, 0, "no layer of marks is heard as text");
}

#[test]
fn system_prompt_editor_saves_with_the_shortcut_but_not_while_composing() {
    let (mut s, _, rig) = prompt_rig("You are terse.", |e| e);
    assert!(!shows(&s, "Unsaved changes"));
    edit_prompt(&mut s, " Be kind.");
    assert!(shows(&s, "Unsaved changes"));
    let _ = s.compose("\u{304b}");
    s.shortcut('s', primary());
    s.settle().expect("settled");
    assert!(
        rig.saves.borrow().is_empty(),
        "a composing input method keeps Cmd/Ctrl+S"
    );
    let _ = s.commit("");
    s.shortcut('s', primary());
    s.settle().expect("settled");
    assert_eq!(rig.saves.borrow().len(), 1);
    let (text, save) = rig.saves.borrow().first().cloned().expect("a save");
    assert_eq!(text, "You are terse. Be kind.");
    assert!(shows(&s, "Saving"));
    act(&mut s, || save.saved());
    assert!(shows(&s, "Saved") && !shows(&s, "Unsaved changes"));
    assert!(spoken(&mut s).iter().any(|t| t == "Saved"));
    step(&mut s, 2_100);
    assert!(!shows(&s, "Saved"), "the check fades after 2 s");
}

#[test]
fn system_prompt_editor_failed_save_keeps_the_draft_and_says_why() {
    let (mut s, _, rig) = prompt_rig("Draft.", |e| e);
    edit_prompt(&mut s, " More.");
    click(&mut s, "system-prompt-editor-save");
    let (_, save) = rig.saves.borrow().first().cloned().expect("a save");
    act(&mut s, || save.fail("The prompt store is read only."));
    assert!(shows(&s, "The prompt store is read only."));
    assert!(
        spoken(&mut s)
            .iter()
            .any(|t| t == "Not saved: The prompt store is read only.")
    );
    // A late second answer to the same save changes nothing.
    act(&mut s, || save.saved());
    assert!(shows(&s, "The prompt store is read only."));
    edit_prompt(&mut s, "!");
    assert!(
        shows(&s, "Unsaved changes"),
        "an edit clears the error and the draft is still unsaved"
    );
}

#[test]
fn system_prompt_editor_clean_draft_follows_the_value_and_a_dirty_one_is_kept() {
    let (mut s, v, _) = prompt_rig("First.", |e| e);
    act(&mut s, || v.set("Second.".to_owned()));
    assert!(shows(&s, "Second."), "a clean draft follows");
    edit_prompt(&mut s, " Mine.");
    act(&mut s, || v.set("Third.".to_owned()));
    assert!(shows(&s, "Second. Mine."), "a dirty draft is kept");
    click(&mut s, "system-prompt-editor-discard");
    assert!(
        shows(&s, "Third.") && !shows(&s, "Unsaved changes"),
        "Discard goes back to the saved prompt"
    );
}

#[test]
fn system_prompt_editor_budget_turns_amber_then_red_with_the_overage() {
    let (mut s, b) = rig(640, 600, Some(100_usize), |b| {
        system_prompt_editor()
            .default_value("x".repeat(20))
            .token_budget(move || b.get())
    });
    assert!(shows(&s, "\u{2248}5 / 100 tokens"));
    act(&mut s, || b.set(Some(6)));
    assert!(shows(&s, "\u{2248}5 / 6 tokens"));
    act(&mut s, || b.set(Some(4)));
    assert!(shows(&s, "\u{2248}5 / 4 tokens, 1 over"));
    assert_eq!(with_role(&mut s, "Meter").len(), 1);
    assert!(
        spoken(&mut s).iter().any(|t| t == "\u{2248}5 / 4 tokens, 1 over"),
        "the meter's text is the count"
    );
    act(&mut s, || b.set(None));
    assert!(shows(&s, "\u{2248}5 tokens"));
}

#[test]
fn system_prompt_editor_restores_a_version_as_an_unsaved_draft() {
    let (mut s, _, rig) = prompt_rig("Now.", |e| {
        e.versions(vec![
            PromptVersion::new("v2", "Now.", "today").label(Some("v2".to_owned())),
            PromptVersion::new("v1", "Before.", "last week").label(Some("v1".to_owned())),
        ])
    });
    click(&mut s, "system-prompt-editor-history");
    ok(s.click_text("v1"));
    s.settle().expect("settled");
    assert_eq!(*rig.restored.borrow(), ["v1"]);
    assert!(shows(&s, "Before.") && shows(&s, "Unsaved changes"));
    assert!(rig.saves.borrow().is_empty(), "restoring never saves");
}

#[test]
fn system_prompt_editor_numbers_written_lines_not_wrapped_ones() {
    let long = "word ".repeat(60);
    let (s, _) = rig(360, 600, format!("one\n{long}\nthree"), |v| {
        system_prompt_editor()
            .value(move || v.get())
            .line_numbers(true)
            .max_height(600.0)
    });
    let ys: Vec<f32> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("system-prompt-editor-line-number"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE).y)
        .collect();
    let &[a, b, c] = ys.as_slice() else {
        panic!("three numbers: {ys:?}");
    };
    assert!((b - a - 20.0).abs() < 0.5, "one line apart: {ys:?}");
    assert!(
        c - b > 40.0,
        "the wrapped line keeps one number and the gutter grows with it: {ys:?}"
    );
}

// --- prompt template ---

const REPLY: &str = "Reply to {{customer_name}} in {{tone:a friendly}} tone. {{note}}";

fn reply_variables() -> Vec<(String, PromptVariable)> {
    vec![("note".to_owned(), PromptVariable::default().required(Some(false)))]
}

fn preview_text(s: &gui::Scenario) -> String {
    text_in(s, "prompt-template-preview-text").unwrap_or_default()
}

#[test]
fn prompt_template_fields_come_from_the_template_with_labels_and_defaults() {
    let mut s = mount_sized(900, 700, || prompt_template(REPLY).variables(reply_variables()));
    assert_eq!(count(&s, "prompt-template-field"), 3);
    assert!(shows(&s, "Customer name") && shows(&s, "Has default") && shows(&s, "Optional"));
    assert_eq!(
        preview_text(&s),
        "Reply to {{customer_name}} in a friendly tone. {{note}}"
    );
    assert!(shows(&s, "0 of 3 filled"));
    click(&mut s, "prompt-template-input");
    type_text(&mut s, "Ana");
    assert_eq!(
        preview_text(&s),
        "Reply to Ana in a friendly tone. {{note}}",
        "the preview follows typing"
    );
    assert!(shows(&s, "1 of 3 filled"));
    assert!(
        spoken(&mut s).iter().any(|t| t == "1 of 3 filled"),
        "the status is a live region"
    );
}

#[test]
fn prompt_template_run_checks_required_variables_first_and_focuses_the_first() {
    let runs: Log<(String, Vec<(String, String)>)> = Rc::default();
    let r = runs.clone();
    let mut s = mount_sized(900, 700, move || {
        prompt_template(REPLY)
            .variables(reply_variables())
            .on_run(move |p, v| r.borrow_mut().push((p, v)))
    });
    assert!(!has(&s, "prompt-template-error"), "no marks before Run");
    click(&mut s, "prompt-template-run");
    assert!(runs.borrow().is_empty(), "Run waits for the required variables");
    assert!(shows(&s, "Fill in customer_name to run."));
    assert_eq!(count(&s, "prompt-template-error"), 1, "only the required one is marked");
    // The first empty field took focus: typing fills it.
    type_text(&mut s, "Ana");
    assert!(!has(&s, "prompt-template-error"));
    key(&mut s, NamedKey::Enter, primary());
    let got = runs.borrow().clone();
    assert_eq!(got.len(), 1);
    assert_eq!(
        got.first().map(|r| r.0.as_str()),
        Some("Reply to Ana in a friendly tone. {{note}}")
    );
}

#[test]
fn prompt_template_enter_in_a_single_line_field_runs_but_not_while_composing() {
    let runs: Log<String> = Rc::default();
    let r = runs.clone();
    let mut s = mount_sized(900, 700, move || {
        prompt_template("Hi {{name}}").on_run(move |p, _| r.borrow_mut().push(p))
    });
    click(&mut s, "prompt-template-input");
    let _ = s.compose("\u{304b}");
    key(&mut s, NamedKey::Enter, primary());
    assert!(runs.borrow().is_empty(), "a composing input method keeps the shortcut");
    let _ = s.commit("Bo");
    s.settle().expect("settled");
    press(&mut s, NamedKey::Enter);
    assert_eq!(*runs.borrow(), ["Hi Bo"]);
}

#[test]
fn prompt_template_values_are_the_callers_both_ways() {
    let (mut s, v) = rig(900, 700, vec![("name".to_owned(), "Ana".to_owned())], |v| {
        prompt_template("Hi {{name}}").values(v)
    });
    assert_eq!(preview_text(&s), "Hi Ana");
    act(&mut s, || v.set(vec![("name".to_owned(), "Bo".to_owned())]));
    assert_eq!(preview_text(&s), "Hi Bo");
    click(&mut s, "prompt-template-input");
    press(&mut s, NamedKey::End);
    type_text(&mut s, "b");
    assert_eq!(v.get_untracked(), [("name".to_owned(), "Bob".to_owned())]);
}

#[test]
fn prompt_template_puts_the_preview_beside_the_form_only_when_wide_and_split() {
    let place = |s: &gui::Scenario| {
        let f = bounds(s, "prompt-template-form").expect("form");
        let p = bounds(s, "prompt-template-preview").expect("preview");
        (p.x > f.x + 10.0, p.y > f.y + 10.0)
    };
    let s = mount_sized(900, 700, || prompt_template(REPLY));
    assert_eq!(place(&s), (true, false), "beside past 672 px");
    let s = mount_sized(600, 900, || prompt_template(REPLY));
    assert_eq!(place(&s), (false, true), "under below 672 px");
    let s = mount_sized(900, 900, || {
        prompt_template(REPLY).layout(PromptTemplateLayout::Stacked)
    });
    assert_eq!(place(&s), (false, true), "stacked is always under");
}

#[test]
fn prompt_template_running_locks_the_form() {
    let mut s = mount_sized(900, 700, || prompt_template("Hi {{name}}").running(true));
    let fields: Vec<bool> = heard(&mut s)
        .into_iter()
        .filter(|h| h.label.as_deref() == Some("Name"))
        .map(|h| h.disabled)
        .collect();
    assert!(!fields.is_empty() && fields.iter().all(|d| *d), "{fields:?}");
}

// --- round 2: each review finding with the rest of its class ---

/// Whether `needle` is heard as a node's value anywhere in the accessibility tree.
fn heard_as_value(s: &mut gui::Scenario, needle: &str) -> Vec<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .filter_map(|(_, n)| n.value())
        .filter(|v| v.contains(needle))
        .map(str::to_owned)
        .collect()
}

#[test]
fn api_key_input_reveal_resets_on_any_change_of_the_key() {
    // A whole replacement typed while focused.
    let mut s = mount(|| api_key_input("API key").default_value("sk-old-example"));
    click(&mut s, "api-key-input-reveal");
    click(&mut s, "api-key-input-field");
    s.shortcut('a', primary());
    type_text(&mut s, "sk-new-example");
    let exposed = heard_as_value(&mut s, "sk-new-example");
    assert!(exposed.is_empty(), "a typed replacement is not revealed: {exposed:?}");
    // One more character typed into a revealed key is a change of the key too.
    let mut s = mount(|| api_key_input("API key").default_value("sk-old-example"));
    click(&mut s, "api-key-input-reveal");
    click(&mut s, "api-key-input-field");
    press(&mut s, NamedKey::End);
    type_text(&mut s, "9");
    let exposed = heard_as_value(&mut s, "sk-old-example9");
    assert!(exposed.is_empty(), "an edited key is not revealed: {exposed:?}");
}

#[test]
fn system_prompt_editor_save_answer_after_unmount_is_ignored() {
    let slot: Rc<OnceCell<Signal<bool>>> = Rc::default();
    let keep = slot.clone();
    let saved: Log<PromptSave> = Rc::default();
    let log = saved.clone();
    let mut s = mount(move || {
        let open = *keep.get_or_init(|| Signal::new(true));
        gui::component::show(
            move || open.get(),
            move || {
                let log = log.clone();
                system_prompt_editor().on_save(move |_, handle| log.borrow_mut().push(handle))
            },
        )
    });
    click(&mut s, "system-prompt-editor-textarea");
    type_text(&mut s, "draft");
    s.shortcut('s', primary());
    s.settle().expect("settled");
    let handle = *saved.borrow().first().expect("a save");
    act(&mut s, || slot.get().expect("open").set(false));
    assert!(!has(&s, "system-prompt-editor"));
    assert!(!handle.is_current(), "a handle of a gone editor is not current");
    act(&mut s, || handle.saved());
    act(&mut s, || handle.fail("late"));
}

#[test]
fn system_prompt_editor_late_save_answer_keeps_a_newer_baseline() {
    let slot: Rc<OnceCell<Signal<String>>> = Rc::default();
    let keep = slot.clone();
    let saved: Log<PromptSave> = Rc::default();
    let answer = saved.clone();
    let draft: Log<String> = Rc::default();
    let log = draft.clone();
    let mut s = mount(move || {
        let value = *keep.get_or_init(|| Signal::new("A".to_owned()));
        let answer = answer.clone();
        system_prompt_editor()
            .value(move || value.get())
            .on_draft_change(move |d| log.borrow_mut().push(d))
            .on_save(move |_, h| answer.borrow_mut().push(h))
    });
    let value = *slot.get().expect("mounted");
    let last = |d: &Log<String>| d.borrow().last().cloned().unwrap_or_default();
    click(&mut s, "system-prompt-editor-textarea");
    press(&mut s, NamedKey::End);
    type_text(&mut s, "B");
    s.shortcut('s', primary());
    s.settle().expect("settled");
    let handle = *saved.borrow().first().expect("a save");
    act(&mut s, || value.set("AB".into()));
    act(&mut s, || value.set("AC".into()));
    assert_eq!(last(&draft), "AC", "a clean draft follows the caller");
    // The answer for "AB" arrives after the caller moved the baseline on to "AC": it must not move it back.
    act(&mut s, || handle.saved());
    act(&mut s, || value.set("AD".into()));
    assert_eq!(last(&draft), "AD", "the draft is still clean, so it follows the caller");
}

/// An editor at `Alpha.` whose draft `Alpha. Beta.` is being saved while the caller's value goes through `via` and
/// back to `Alpha.`; then `answer` completes the old save.
fn save_outrun_by_the_caller(via: &str, answer: impl FnOnce(&PromptSave)) -> (gui::Scenario, Signal<String>) {
    let (mut s, v, rig) = prompt_rig("Alpha.", |e| e);
    edit_prompt(&mut s, " Beta.");
    s.shortcut('s', primary());
    s.settle().expect("settled");
    let (_, save) = rig.saves.borrow().first().cloned().expect("a save");
    act(&mut s, || v.set(via.to_owned()));
    act(&mut s, || v.set("Alpha.".to_owned()));
    act(&mut s, || answer(&save));
    (s, v)
}

#[test]
fn system_prompt_editor_save_completed_after_the_caller_went_to_the_draft_and_back_is_ignored() {
    // A → B → A, with B the draft being saved: the baseline is A again, by text equal to the one the save began on.
    let (mut s, v) = save_outrun_by_the_caller("Alpha. Beta.", PromptSave::saved);
    assert!(!shows(&s, "Saved"), "an outrun save does not say Saved");
    assert!(!shows(&s, "Saving"), "and the editor is not left saving");
    act(&mut s, || v.set("Gamma.".to_owned()));
    assert!(shows(&s, "Gamma."), "the draft is clean, so it follows the caller");
}

#[test]
fn system_prompt_editor_save_completed_after_the_caller_went_elsewhere_and_back_is_ignored() {
    let (mut s, v) = save_outrun_by_the_caller("Other.", PromptSave::saved);
    assert!(!shows(&s, "Saved") && !shows(&s, "Saving"));
    // The draft was kept (dirty against "Other."), so the caller's next value does not replace it.
    assert!(shows(&s, "Alpha. Beta."), "the user's draft is kept");
    assert!(shows(&s, "Unsaved changes"));
    act(&mut s, || v.set("Gamma.".to_owned()));
    assert!(shows(&s, "Alpha. Beta."));
}

#[test]
fn system_prompt_editor_caller_adopting_the_draft_then_confirming_shows_saved() {
    // The controlled pattern: the save callback sets the value to the draft, then confirms.
    let slot: Rc<OnceCell<Signal<String>>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount(move || {
        let value = *keep.get_or_init(|| Signal::new("Alpha.".to_owned()));
        system_prompt_editor()
            .value(move || value.get())
            .on_save(move |draft, h| {
                value.set(draft);
                h.saved();
            })
    });
    edit_prompt(&mut s, " Beta.");
    s.shortcut('s', primary());
    s.settle().expect("settled");
    assert!(shows(&s, "Saved"), "the adopted draft is saved");
    assert!(!shows(&s, "Unsaved changes"));
    act(&mut s, || slot.get().expect("mounted").set("Gamma.".to_owned()));
    assert!(shows(&s, "Gamma."), "clean, so it follows the caller");
}

#[test]
fn system_prompt_editor_caller_adopting_the_draft_then_moving_on_drops_the_answer() {
    let (mut s, v, rig) = prompt_rig("Alpha.", |e| e);
    edit_prompt(&mut s, " Beta.");
    s.shortcut('s', primary());
    s.settle().expect("settled");
    let (_, save) = rig.saves.borrow().first().cloned().expect("a save");
    act(&mut s, || v.set("Alpha. Beta.".to_owned()));
    act(&mut s, || v.set("Delta.".to_owned()));
    act(&mut s, || save.saved());
    assert!(
        !shows(&s, "Saved") && !shows(&s, "Saving"),
        "two changes since the save: dropped"
    );
    assert!(shows(&s, "Delta."), "the clean draft followed the caller");
}

#[test]
fn system_prompt_editor_save_failed_after_the_caller_moved_is_ignored() {
    let (s, _) = save_outrun_by_the_caller("Alpha. Beta.", |save| save.fail("The store is down."));
    assert!(!shows(&s, "The store is down."), "an outrun failure says nothing");
    assert!(!shows(&s, "Saving"));
}

/// Model parameters over a value the test holds.
fn parameters(
    fields: Vec<ModelParameterField>,
    make: impl Fn(ModelParameters) -> ModelParameters + Clone + 'static,
) -> (gui::Scenario, Signal<ModelParametersValue>) {
    rig(640, 600, ModelParametersValue::default(), move |v| {
        make(model_parameters().value(v).parameters(fields.clone()))
    })
}

#[test]
fn model_parameters_untouched_field_takes_a_caller_update_and_commits_nothing() {
    let (mut s, value) = parameters(vec![ModelParameterField::Temperature], |m| m);
    click(&mut s, "model-parameters-value");
    act(&mut s, || value.update(|v| v.temperature = 1.5));
    press(&mut s, NamedKey::Tab);
    assert_eq!(
        value.get_untracked().temperature.to_bits(),
        1.5_f64.to_bits(),
        "leaving reverted nothing"
    );
    // A field the user typed in still commits on leaving.
    click(&mut s, "model-parameters-value");
    s.shortcut('a', primary());
    type_text(&mut s, "0.4");
    press(&mut s, NamedKey::Tab);
    assert_eq!(value.get_untracked().temperature.to_bits(), 0.4_f64.to_bits());
}

#[test]
fn model_parameters_every_write_keeps_the_configured_range() {
    let temp = |max: f64| {
        vec![(
            ModelParameterField::Temperature,
            ModelParameterConfig::default().max(Some(max)),
        )]
    };
    let creative = || {
        Some(vec![ModelParametersPreset::new(
            "creative",
            "Creative",
            ModelParametersPartial::default().temperature(Some(1.2)),
        )])
    };
    let (mut s, value) = parameters(vec![ModelParameterField::Temperature], move |m| {
        m.config(temp(1.0)).presets(creative())
    });
    click(&mut s, "model-parameters-preset");
    assert_eq!(
        value.get_untracked().temperature.to_bits(),
        1.0_f64.to_bits(),
        "a preset is clamped"
    );
    click(&mut s, "model-parameters-value");
    s.shortcut('a', primary());
    type_text(&mut s, "1.8");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        value.get_untracked().temperature.to_bits(),
        1.0_f64.to_bits(),
        "a typed value is clamped"
    );
}

#[test]
fn model_parameters_max_tokens_keys_step_by_64_or_256_in_value_space() {
    let (mut s, value) = parameters(vec![ModelParameterField::MaxTokens], |m| m.presets(None));
    let tokens = || value.get_untracked().max_tokens;
    click(&mut s, "model-parameters-value");
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::End);
    assert_eq!(tokens(), 128_000, "End reaches the maximum");
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(tokens(), 127_744, "one arrow is 256 above 4096");
    press(&mut s, NamedKey::PageDown);
    assert_eq!(tokens(), 125_184, "a page is ten steps");
    press(&mut s, NamedKey::Home);
    assert_eq!(tokens(), 1, "Home reaches the minimum");
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(tokens(), 64, "one arrow is 64 below 4096");
    act(&mut s, || value.update(|v| v.max_tokens = 4_096));
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(tokens(), 4_032);
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(tokens(), 4_352);
    // The number field's arrows take the same steps.
    act(&mut s, || value.update(|v| v.max_tokens = 128_000));
    click(&mut s, "model-parameters-value");
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(tokens(), 127_744);
}

#[test]
fn response_compare_thinking_waits_300ms_each_time_a_column_turns_pending() {
    let (mut s, status) = rig(900, 700, CompareStatus::Error, |status: Signal<CompareStatus>| {
        response_compare(move || {
            vec![
                CompareResponse::new("a", "one", "").status(status.get()),
                CompareResponse::new("b", "two", "Done"),
            ]
        })
    });
    step(&mut s, 500);
    act(&mut s, || status.set(CompareStatus::Pending));
    assert!(!has(&s, "response-compare-thinking"), "not at once on a retry");
    step(&mut s, 320);
    assert!(has(&s, "response-compare-thinking"), "after 300 ms");
    act(&mut s, || status.set(CompareStatus::Streaming));
    act(&mut s, || status.set(CompareStatus::Pending));
    assert!(!has(&s, "response-compare-thinking"), "the delay starts again");
}

#[test]
fn prompt_template_an_unmatched_opener_stays_text_and_never_eats_a_slot() {
    let values = [("name".to_owned(), "Ada".to_owned())];
    assert_eq!(
        fill_template("literal {{ then {{name}}", &values),
        "literal {{ then Ada"
    );
    assert_eq!(fill_template("{{name}} and }} and {{", &values), "Ada and }} and {{");
    assert_eq!(fill_template("{{{name}}}", &values), "{Ada}");
    assert_eq!(
        fill_template("{{}} {{ }}", &values),
        "{{}} {{ }}",
        "a slot needs a name"
    );
    let names: Vec<String> = template_variables("literal {{ then {{name}}")
        .into_iter()
        .map(|v| v.name)
        .collect();
    assert_eq!(names, ["name"]);
}

#[test]
fn prompt_template_filling_nothing_gives_the_template_back() {
    // Every template up to five pieces long: braces single and double, names and other text, no defaults (a
    // default fills) and no spaces inside a slot (a filled-in missing slot is written `{{name}}`).
    const PIECES: [&str; 8] = ["{{", "}}", "{", "}", "a", "b_c", "é.", "\n"];
    let mut stack: Vec<(String, usize)> = vec![(String::new(), 0)];
    let mut seen = 0_usize;
    while let Some((t, depth)) = stack.pop() {
        assert_eq!(fill_template(&t, &[]), t, "{t:?}");
        // Both parsers of a template find the same variables.
        let slots: Vec<String> = template_variables(&t).into_iter().map(|v| v.name).collect();
        assert_eq!(slots, prompt_variables(&t), "{t:?}");
        seen += 1;
        if depth < 5 {
            stack.extend(PIECES.iter().map(|p| (format!("{t}{p}"), depth + 1)));
        }
    }
    assert_eq!(seen, 37_449, "every template of up to five pieces");
}

// --- the gallery ---

#[test]
fn playground_gallery_pages_play_their_scripts() {
    let pages: Vec<_> = chatcn::gallery::pages().filter(|(c, _)| *c == "Playground").collect();
    assert_eq!(pages.len(), 8, "every Playground element has a page");
    for (_, page) in pages {
        let mut s = mount_sized(960, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("{}: {e}", page.name));
    }
}
