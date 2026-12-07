//! Composer pickers and meters: model picker, reasoning effort, mode switcher, persona picker, schedule send,
//! dictation button, character counter, token estimate, context chips.

use super::*;

/// Labels of the nodes of `role`.
fn labels(s: &mut gui::Scenario, role: &str) -> Vec<String> {
    with_role(s, role).into_iter().filter_map(|h| h.label).collect()
}

// ---- model picker ----

/// A model picker's driven state: its model (controlled when asked), loading, and the picks it heard.
#[derive(Clone, Default)]
struct Picker {
    state: Rc<OnceCell<(Signal<String>, Signal<bool>)>>,
    picks: Rc<RefCell<Vec<String>>>,
}

impl Picker {
    fn mount(&self, controlled: bool) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(640, 600, move || {
            let model = Signal::new("claude-sonnet-5-5".to_owned());
            let loading = Signal::new(false);
            let (model, loading) = *rig.state.get_or_init(|| (model, loading));
            let picks = rig.picks;
            let p = cmp::model_picker(chatcn::gallery::composer::model_picker::models().loading(move || loading.get()))
                .on_change(move |id: String| picks.borrow_mut().push(id));
            let p = if controlled {
                p.model(model)
            } else {
                p.default_value("claude-sonnet-5-5")
            };
            gui::div().padding(20.0).child(p)
        })
    }
    fn model(&self) -> Signal<String> {
        self.state.get().expect("mounted").0
    }
    fn loading(&self) -> Signal<bool> {
        self.state.get().expect("mounted").1
    }
    fn picks(&self) -> Vec<String> {
        self.picks.borrow().clone()
    }
}

fn trigger_label(s: &mut gui::Scenario) -> Option<String> {
    with_role(s, "Button")
        .into_iter()
        .find_map(|b| b.label.filter(|l| l.starts_with("Model") || l.starts_with("Loading")))
}

#[test]
fn model_picker_names_the_model_and_opens_a_search_over_models_grouped_by_provider() {
    let rig = Picker::default();
    let mut s = rig.mount(false);
    assert_eq!(trigger_label(&mut s).as_deref(), Some("Model: Claude Sonnet 5.5"));
    assert!(!has(&s, "model-picker-search"));
    click(&mut s, "model-picker-trigger");
    assert!(has(&s, "model-picker-search"));
    assert_eq!(labels(&mut s, "ComboBox"), ["Search models"]);
    assert_eq!(labels(&mut s, "Group"), ["Anthropic", "OpenAI", "Google"]);
    let options = labels(&mut s, "ListBoxOption");
    assert_eq!(options.len(), 6);
    assert!(
        options
            .iter()
            .any(|o| o == "Claude Opus 5.5, New, Deepest reasoning, Vision, Tool use, Reasoning"),
        "capabilities are read as words: {options:?}"
    );
    assert!(
        options
            .iter()
            .any(|o| o == "GPT-6.1 Pro, Vision, Tool use, Reasoning, Unavailable: Needs the Team plan"),
        "a locked model says why: {options:?}"
    );
    assert!(has(&s, "model-picker-lock"));
    assert!(has(&s, "model-picker-legend"), "the legend shows by default");
}

#[test]
fn model_picker_arrows_loop_skip_locked_models_and_enter_picks_once_and_closes() {
    let rig = Picker::default();
    let mut s = rig.mount(false);
    click(&mut s, "model-picker-trigger");
    // From Sonnet (chosen): Opus, Haiku, Sol, then Gemini (GPT-6.1 Pro is locked and skipped).
    for _ in 0..4 {
        press(&mut s, gui::NamedKey::ArrowDown);
    }
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.picks(), ["gemini-3-8-flash"], "the locked model is skipped");
    assert!(!has(&s, "model-picker-search"), "a pick closes the panel");
    assert_eq!(trigger_label(&mut s).as_deref(), Some("Model: Gemini 3.8 Flash"));
    click(&mut s, "model-picker-trigger");
    // From Gemini, Down loops to the first model.
    press(&mut s, gui::NamedKey::ArrowDown);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.picks(), ["gemini-3-8-flash", "claude-sonnet-5-5"], "Down loops");
    click(&mut s, "model-picker-trigger");
    // From Sonnet, Up loops to the last.
    press(&mut s, gui::NamedKey::ArrowUp);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(
        rig.picks().last().map(String::as_str),
        Some("gemini-3-8-flash"),
        "Up loops"
    );
}

#[test]
fn model_picker_filters_by_provider_and_capability_and_says_when_nothing_matches() {
    let rig = Picker::default();
    let mut s = rig.mount(false);
    click(&mut s, "model-picker-trigger");
    type_text(&mut s, "google");
    assert_eq!(labels(&mut s, "Group"), ["Google"], "by provider");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.picks(), ["gemini-3-8-flash"], "the first match is highlighted");
    click(&mut s, "model-picker-trigger");
    type_text(&mut s, "vision");
    assert_eq!(labels(&mut s, "ListBoxOption").len(), 5, "by capability");
    type_text(&mut s, "zz");
    assert!(labels(&mut s, "ListBoxOption").is_empty());
    assert!(shows(&s, "No models found"));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.picks().len(), 1, "nothing to pick");
}

#[test]
fn model_picker_escape_closes_and_focus_goes_back_to_the_trigger() {
    let rig = Picker::default();
    let mut s = rig.mount(false);
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert!(has(&s, "model-picker-search"), "reached by Tab, opened by Enter");
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "model-picker-search"));
    assert!(rig.picks().is_empty());
    press(&mut s, gui::NamedKey::Enter);
    assert!(has(&s, "model-picker-search"), "focus is back on the trigger");
}

#[test]
fn model_picker_follows_a_controlled_model_and_says_when_it_loads() {
    let rig = Picker::default();
    let mut s = rig.mount(true);
    act(&mut s, || rig.model().set("gpt-6-1-sol".to_owned()));
    assert_eq!(trigger_label(&mut s).as_deref(), Some("Model: GPT-6.1 Sol"));
    click(&mut s, "model-picker-trigger");
    press(&mut s, gui::NamedKey::ArrowDown);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.picks(), ["gemini-3-8-flash"]);
    let model = rig.model();
    assert_eq!(s.read(move || model.get()), "gemini-3-8-flash", "the model is written");
    act(&mut s, || rig.loading().set(true));
    assert_eq!(trigger_label(&mut s).as_deref(), Some("Loading models"));
    assert!(shows(&s, "Loading models"));
}

// ---- reasoning effort ----

/// An effort group's model (controlled when asked) and the choices it heard.
#[derive(Clone, Default)]
struct Effort {
    model: Rc<OnceCell<Signal<String>>>,
    heard: Rc<RefCell<Vec<String>>>,
}

impl Effort {
    fn mount(&self, controlled: bool) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let model = *rig.model.get_or_init(|| Signal::new("medium".to_owned()));
            let heard = rig.heard;
            let e = cmp::reasoning_effort(cmp::ReasoningEffortProps::default())
                .on_change(move |v: String| heard.borrow_mut().push(v));
            let e = if controlled { e.model(model) } else { e };
            gui::div()
                .padding(40.0)
                .child(e)
                .child(gui::div().named("after").focusable().size(10.0))
        })
    }
    fn heard(&self) -> Vec<String> {
        self.heard.borrow().clone()
    }
}

fn checked(s: &mut gui::Scenario) -> Vec<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .filter(|(_, n)| format!("{:?}", n.role()) == "RadioButton" && n.toggled() == Some(gui::Toggled::True))
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect()
}

#[test]
fn reasoning_effort_is_a_named_radio_group_with_medium_chosen_and_descriptions() {
    let rig = Effort::default();
    let mut s = rig.mount(false);
    assert_eq!(labels(&mut s, "RadioGroup"), ["Reasoning effort"]);
    assert_eq!(labels(&mut s, "RadioButton"), ["Low", "Medium", "High"]);
    assert_eq!(checked(&mut s), ["Medium"]);
    click(&mut s, "reasoning-effort-option");
    assert_eq!(checked(&mut s), ["Low"]);
    assert_eq!(rig.heard(), ["low"], "a press calls back once");
}

#[test]
fn reasoning_effort_is_one_tab_stop_and_arrows_home_end_choose() {
    let rig = Effort::default();
    let mut s = rig.mount(false);
    press(&mut s, gui::NamedKey::Tab);
    assert!(s.read(gui::focus::focused).is_some(), "reached by Tab");
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(checked(&mut s), ["High"]);
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(checked(&mut s), ["Low"], "arrows loop");
    press(&mut s, gui::NamedKey::End);
    assert_eq!(checked(&mut s), ["High"]);
    press(&mut s, gui::NamedKey::Home);
    assert_eq!(checked(&mut s), ["Low"]);
    press(&mut s, gui::NamedKey::ArrowLeft);
    assert_eq!(checked(&mut s), ["High"]);
    assert_eq!(rig.heard(), ["high", "low", "high", "low", "high"]);
    // One stop: Tab leaves the group.
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowLeft);
    assert_eq!(checked(&mut s), ["High"], "focus left the group after one Tab");
}

#[test]
fn reasoning_effort_indicator_snaps_on_keys_and_follows_the_pointer() {
    let rig = Effort::default();
    let mut s = rig.mount(false);
    let x0 = bounds(&s, "reasoning-effort-indicator").expect("indicator").x;
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowRight);
    let x1 = bounds(&s, "reasoning-effort-indicator").expect("indicator").x;
    assert!(x1 > x0 + 10.0, "a key snaps at once: {x0} -> {x1}");
    let low = bounds(&s, "reasoning-effort-option").expect("Low");
    s.click(low.x + low.width / 2.0, low.y + low.height / 2.0);
    s.settle().expect("settled");
    step(&mut s, 100);
    step(&mut s, 400);
    let end = bounds(&s, "reasoning-effort-indicator").expect("indicator").x;
    assert!(end < x0, "settles under Low: {end}");
}

#[test]
fn reasoning_effort_follows_a_controlled_model() {
    let rig = Effort::default();
    let mut s = rig.mount(true);
    let model = *rig.model.get().expect("mounted");
    act(&mut s, || model.set("high".to_owned()));
    assert_eq!(checked(&mut s), ["High"]);
    click(&mut s, "reasoning-effort-option");
    assert_eq!(s.read(move || model.get()), "low");
}

#[test]
fn think_toggle_is_a_pressed_button_that_toggles_once_per_press() {
    let heard: Rc<RefCell<Vec<bool>>> = Rc::default();
    let h = heard.clone();
    let mut s = mount(move || {
        cmp::think_toggle(cmp::ThinkToggleProps::default()).on_change(move |v: bool| h.borrow_mut().push(v))
    });
    let b = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Think"));
    assert!(b.is_some());
    click(&mut s, "think-toggle");
    click(&mut s, "think-toggle");
    assert_eq!(heard.borrow().clone(), [true, false]);
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(heard.borrow().clone(), [true, false, true], "by key too");
}

// ---- mode switcher ----

/// A composer with the tools menu and chips on one model of active modes.
#[derive(Clone, Default)]
struct Modes {
    model: Rc<OnceCell<Signal<Vec<String>>>>,
    handle: Rc<OnceCell<cmp::PromptInputHandle>>,
    heard: Rc<RefCell<Vec<Vec<String>>>>,
}

impl Modes {
    fn mount(&self, exclusive: bool, start: &[&str]) -> gui::Scenario {
        let rig = self.clone();
        let start: Vec<String> = start.iter().map(|s| (*s).to_owned()).collect();
        mount(move || {
            let modes = *rig.model.get_or_init(|| Signal::new(start));
            let (handle, heard) = (rig.handle, rig.heard);
            gui::div().padding(20.0).child(
                cmp::prompt_input(
                    cmp::PromptInputProps::default().placeholder(move || {
                        cmp::mode_placeholder(&cmp::composer_modes(), &modes.get(), "Ask anything")
                    }),
                )
                .tools(move || {
                    if let Some(h) = cmp::use_prompt_input() {
                        handle.get_or_init(|| h);
                    }
                    let heard = heard.clone();
                    gui::div()
                        .display(gui::Display::Flex)
                        .child(
                            cmp::mode_switcher(cmp::ModeSwitcherProps::default().exclusive(exclusive))
                                .model(modes)
                                .on_change(move |v: Vec<String>| heard.borrow_mut().push(v)),
                        )
                        .child(cmp::mode_chips(cmp::ModeChipsProps::default()).model(modes))
                }),
            )
        })
    }
    fn active(&self, s: &mut gui::Scenario) -> Vec<String> {
        let m = *self.model.get().expect("mounted");
        s.read(move || m.get())
    }
}

#[test]
fn mode_switcher_menu_has_checkbox_modes_that_turn_into_named_chips() {
    let rig = Modes::default();
    let mut s = rig.mount(false, &[]);
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Tools"));
    click(&mut s, "mode-switcher-trigger");
    assert_eq!(with_role(&mut s, "MenuItemCheckBox").len(), 4, "checkbox items");
    assert!(shows(&s, "Deep research"));
    press(&mut s, gui::NamedKey::ArrowDown);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.active(&mut s), ["search"]);
    assert_eq!(rig.heard.borrow().len(), 1, "one change per pick");
    press(&mut s, gui::NamedKey::Escape);
    step(&mut s, 300);
    assert_eq!(
        labels(&mut s, "Group").iter().filter(|l| *l == "Active tools").count(),
        1
    );
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Turn off web search"));
    let placeholder = with_role(&mut s, "MultilineTextInput");
    assert!(!placeholder.is_empty());
}

#[test]
fn mode_chip_turns_its_mode_off_and_gives_focus_back_to_the_text() {
    let rig = Modes::default();
    let mut s = rig.mount(false, &["research", "image"]);
    assert_eq!(count(&s, "mode-chip"), 2);
    click(&mut s, "mode-chip");
    step(&mut s, 300);
    assert_eq!(rig.active(&mut s), ["image"]);
    assert_eq!(count(&s, "mode-chip"), 1, "the chip has left once its exit played");
    type_text(&mut s, "a cat");
    let h = rig.handle.get().expect("mounted").clone();
    assert_eq!(s.read(move || h.text()), "a cat", "focus went back to the text");
}

#[test]
fn mode_switcher_exclusive_keeps_one_mode_and_placeholder_follows_the_latest() {
    let rig = Modes::default();
    let mut s = rig.mount(true, &["research"]);
    assert_eq!(
        cmp::mode_placeholder(&cmp::composer_modes(), &rig.active(&mut s), "x"),
        "What should I research?"
    );
    click(&mut s, "mode-switcher-trigger");
    press(&mut s, gui::NamedKey::ArrowDown);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.active(&mut s), ["search"], "exclusive: the other turns off");
    assert_eq!(
        cmp::mode_placeholder(&cmp::composer_modes(), &[], "Ask anything"),
        "Ask anything"
    );
    assert_eq!(
        cmp::mode_placeholder(&cmp::composer_modes(), &["image".to_owned(), "search".to_owned()], "x"),
        "Search the web\u{2026}"
    );
}

// ---- context chips ----

/// Chips over the gallery's six items in a composer's header, and the removals heard.
#[derive(Clone, Default)]
struct Chips {
    items: Rc<OnceCell<Signal<Vec<cmp::ContextItem>>>>,
    removed: Rc<RefCell<Vec<String>>>,
}

impl Chips {
    fn mount(&self) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let items = *rig
                .items
                .get_or_init(|| Signal::new(chatcn::gallery::composer::context_chips::items()));
            let removed = rig.removed;
            gui::div()
                .padding(20.0)
                .child(
                    cmp::prompt_input(cmp::PromptInputProps::default()).header(true, move || {
                        let removed = removed.clone();
                        cmp::context_chips(cmp::ContextChipsProps::default().items(move || items.get()).on_remove(
                            move |id| {
                                removed.borrow_mut().push(id.clone());
                                items.update(|v| v.retain(|i| i.id != id));
                            },
                        ))
                    }),
                )
        })
    }
}

#[test]
fn context_chips_are_a_labelled_list_reading_the_kind_first_with_the_rest_folded() {
    let rig = Chips::default();
    let mut s = rig.mount();
    assert_eq!(labels(&mut s, "List"), ["Attached context"]);
    let chips = labels(&mut s, "ListItem");
    assert!(
        chips.contains(&"Selection: billing.ts L118-164".to_owned()),
        "{chips:?}"
    );
    assert!(chips.contains(&"Page: Pricing plans".to_owned()), "{chips:?}");
    assert_eq!(count(&s, "context-chip"), 3, "max 3 shown");
    let buttons = labels(&mut s, "Button");
    assert!(
        buttons.contains(&"Remove billing.ts from context".to_owned()),
        "{buttons:?}"
    );
    assert!(buttons.contains(&"Show 3 more".to_owned()), "{buttons:?}");
    let header = bounds(&s, "prompt-input-header").expect("header");
    let chip = bounds(&s, "context-chip").expect("chip");
    assert!(
        chip.y >= header.y && chip.y + chip.height <= header.y + header.height + 0.5,
        "fits the header slot"
    );
    click(&mut s, "context-chips-more");
    step(&mut s, 250);
    assert_eq!(count(&s, "context-chip"), 6, "the popover shows the rest");
    assert!(shows(&s, "checkout.png"));
}

#[test]
fn context_chip_remove_calls_back_once_and_focus_moves_to_the_next_chip() {
    let rig = Chips::default();
    let mut s = rig.mount();
    let first = bounds(&s, "context-chip-remove").expect("remove");
    assert!(first.width <= 20.5, "the button keeps its 20 px box");
    click(&mut s, "context-chip-remove");
    step(&mut s, 300);
    assert_eq!(rig.removed.borrow().clone(), ["1"]);
    assert!(labels(&mut s, "Button").contains(&"Show 2 more".to_owned()));
    // Focus is on the next chip's remove button: Enter removes billing.ts.
    press(&mut s, gui::NamedKey::Enter);
    step(&mut s, 300);
    assert_eq!(rig.removed.borrow().clone(), ["1", "2"]);
}

// ---- character counter ----

fn counter(tune: fn(cmp::CharacterCounterProps) -> cmp::CharacterCounterProps) -> (gui::Scenario, Signal<String>) {
    let text: Rc<OnceCell<Signal<String>>> = Rc::default();
    let t = text.clone();
    let s = mount(move || {
        let text = *t.get_or_init(|| Signal::new(String::new()));
        gui::div().padding(20.0).child(cmp::character_counter(tune(
            cmp::CharacterCounterProps::default().value(move || text.get()),
        )))
    });
    let text = *text.get().expect("mounted");
    (s, text)
}

fn said(s: &mut gui::Scenario) -> Vec<String> {
    labels(s, "Status")
}

#[test]
fn character_counter_counts_graphemes_and_states_follow_the_limits() {
    assert_eq!(cmp::grapheme_count("café 👍🏽"), 6, "an accent and an emoji count once");
    assert_eq!(cmp::counter_state(89, 100, None), cmp::CounterState::Ok);
    assert_eq!(
        cmp::counter_state(90, 100, None),
        cmp::CounterState::Near,
        "90% by default"
    );
    assert_eq!(cmp::counter_state(101, 100, None), cmp::CounterState::Over);
    assert_eq!(cmp::counter_state(50, 100, Some(50)), cmp::CounterState::Near);
    let (mut s, text) = counter(|p| p.limit(100));
    act(&mut s, || text.set("👍🏽".repeat(10)));
    assert_eq!(text_in(&s, "character-counter-text").as_deref(), Some("10 / 100"));
    act(&mut s, || text.set("x".repeat(117)));
    assert_eq!(text_in(&s, "character-counter-text").as_deref(), Some("17 over"));
}

#[test]
fn character_counter_announces_only_when_it_crosses_a_threshold() {
    let (mut s, text) = counter(|p| p.limit(100));
    act(&mut s, || text.set("x".repeat(50)));
    assert!(said(&mut s).is_empty(), "quiet while under the soft limit");
    act(&mut s, || text.set("x".repeat(92)));
    assert_eq!(said(&mut s), ["8 characters left"]);
    act(&mut s, || text.set("x".repeat(95)));
    assert_eq!(said(&mut s), ["8 characters left"], "not per keystroke");
    act(&mut s, || text.set("x".repeat(117)));
    assert_eq!(
        said(&mut s),
        ["17 characters over the limit, shorten the message to send it"]
    );
    act(&mut s, || text.set("x".repeat(10)));
    assert!(said(&mut s).is_empty());
}

#[test]
fn character_counter_ring_shows_its_number_only_near_the_limit_and_hides_below() {
    let (mut s, text) = counter(|p| p.limit(100).variant(cmp::CounterVariant::Ring).hide_below(5));
    assert!(!has(&s, "character-counter-ring"), "hidden for short messages");
    act(&mut s, || text.set("x".repeat(20)));
    assert!(has(&s, "character-counter-ring"));
    assert!(!has(&s, "character-counter-text"), "no number far from the limit");
    act(&mut s, || text.set("x".repeat(95)));
    assert_eq!(text_in(&s, "character-counter-text").as_deref(), Some("5"));
    let (mut s, text) = counter(|p| {
        p.limit(10)
            .mode(cmp::CounterMode::Tokens)
            .estimate(|t| t.split_whitespace().count())
    });
    act(&mut s, || text.set("one two three".to_owned()));
    assert_eq!(
        text_in(&s, "character-counter-text").as_deref(),
        Some("3 / 10"),
        "the caller's tokenizer"
    );
}

// ---- token estimate ----

/// A token estimate over a draft and attached tokens the test drives, and the statuses it heard.
#[derive(Clone, Default)]
struct Tokens {
    state: Rc<OnceCell<(Signal<String>, Signal<u64>)>>,
    heard: Rc<RefCell<Vec<cmp::TokenStatus>>>,
}

impl Tokens {
    fn mount(&self) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let draft = Signal::new(String::new());
            let attached = Signal::new(0_u64);
            let (draft, attached) = *rig.state.get_or_init(|| (draft, attached));
            let heard = rig.heard;
            gui::div().padding(20.0).width(600.0).child(cmp::token_estimate(
                cmp::TokenEstimateProps::default()
                    .text(move || draft.get())
                    .attached(move || attached.get())
                    .model(chatcn::gallery::composer::token_estimate::opus())
                    .context(vec![chatcn::planning::ContextSegment::new("Conversation", 101_000)])
                    .reserve(8_000)
                    .on_status_change(move |st| heard.borrow_mut().push(st)),
            ))
        })
    }
    fn draft(&self) -> Signal<String> {
        self.state.get().expect("mounted").0
    }
    fn attached(&self) -> Signal<u64> {
        self.state.get().expect("mounted").1
    }
}

#[test]
fn token_estimate_counts_and_glides_in_place_without_moving_the_row() {
    let rig = Tokens::default();
    let mut s = rig.mount();
    assert_eq!(text_in(&s, "token-estimate-count-value").as_deref(), Some("0"));
    assert!(shows(&s, "Claude Opus 5.5"));
    let cost = bounds(&s, "token-estimate-cost").expect("cost");
    act(&mut s, || rig.draft().set("x".repeat(4000)));
    step(&mut s, 60);
    let mid = text_in(&s, "token-estimate-count-value").unwrap_or_default();
    assert!(mid != "0" && mid != "1 000", "it glides: {mid}");
    step(&mut s, 200);
    assert_eq!(
        text_in(&s, "token-estimate-count-value")
            .map(|t| t.replace('\u{2009}', " "))
            .as_deref(),
        Some("1 000")
    );
    assert_eq!(
        bounds(&s, "token-estimate-cost").map(|b| b.x),
        Some(cost.x),
        "the cost never moves"
    );
    assert_eq!(
        text_in(&s, "token-estimate-cost").as_deref(),
        Some("$0.5100"),
        "(101 000 + 1 000) at $5 per million"
    );
}

#[test]
fn token_estimate_warns_near_and_over_once_and_reports_each_status() {
    let rig = Tokens::default();
    let mut s = rig.mount();
    assert_eq!(rig.heard.borrow().clone(), [cmp::TokenStatus::Empty]);
    act(&mut s, || rig.draft().set("hello".to_owned()));
    // 101 000 + 8 000 reserve + 2 = 109 002 of 128 000: past 85%.
    assert_eq!(rig.heard.borrow().last(), Some(&cmp::TokenStatus::Near));
    let said = labels(&mut s, "Status");
    assert_eq!(said.len(), 1);
    assert!(
        said.iter()
            .all(|w| w.ends_with("k left before older turns are summarized")),
        "{said:?}"
    );
    act(&mut s, || rig.draft().set("hello there".to_owned()));
    assert_eq!(rig.heard.borrow().len(), 2, "not per keystroke");
    act(&mut s, || rig.attached().set(30_000));
    assert_eq!(rig.heard.borrow().last(), Some(&cmp::TokenStatus::Over));
    let warn = text_in(&s, "token-estimate-warning")
        .unwrap_or_default()
        .replace('\u{2009}', " ");
    assert!(
        warn.contains("over the 128k limit. Shorten the message or start a new chat."),
        "{warn}"
    );
    act(&mut s, || {
        rig.attached().set(0);
        rig.draft().set(String::new());
    });
    assert_eq!(rig.heard.borrow().last(), Some(&cmp::TokenStatus::Empty));
    assert!(labels(&mut s, "Status").is_empty());
}

// ---- dictation button ----

/// The state, level and error a dictation test drives.
type DictationSignals = (
    Signal<cmp::DictationState>,
    Signal<f32>,
    Signal<Option<cmp::DictationError>>,
);

/// A dictation button over a state, level and error the test drives, and the starts and stops it asked for.
#[derive(Clone, Default)]
struct Dictation {
    state: Rc<OnceCell<DictationSignals>>,
    starts: Rc<Cell<u32>>,
    stops: Rc<Cell<u32>>,
}

impl Dictation {
    fn mount(&self) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let st = Signal::new(cmp::DictationState::Idle);
            let level = Signal::new(0.0_f32);
            let err = Signal::new(None);
            let (st, level, err) = *rig.state.get_or_init(|| (st, level, err));
            let (starts, stops) = (rig.starts, rig.stops);
            gui::div().padding(160.0).child(cmp::dictation_button(
                cmp::DictationButtonProps::default()
                    .status(move || st.get())
                    .level(move || level.get())
                    .error(move || err.get())
                    .on_start(move || starts.set(starts.get().saturating_add(1)))
                    .on_stop(move || stops.set(stops.get().saturating_add(1))),
            ))
        })
    }
    fn set(&self, s: &mut gui::Scenario, st: cmp::DictationState) {
        let sig = self.state.get().expect("mounted").0;
        act(s, || sig.set(st));
        step(s, 200);
    }
}

fn mic(s: &mut gui::Scenario) -> Option<String> {
    with_role(s, "Button")
        .into_iter()
        .find_map(|b| b.label.filter(|l| l.contains("ictat") || l == "Transcribing"))
}

#[test]
fn dictation_button_names_and_live_region_follow_the_state_in_one_footprint() {
    let rig = Dictation::default();
    let mut s = rig.mount();
    let first = bounds(&s, "dictation-button").expect("button");
    let cases = [
        (cmp::DictationState::Idle, "Dictate", ""),
        (
            cmp::DictationState::Requesting,
            "Cancel dictation",
            "Waiting for microphone permission",
        ),
        (cmp::DictationState::Listening, "Stop dictation", "Listening"),
        (cmp::DictationState::Transcribing, "Transcribing", "Transcribing"),
    ];
    for (st, name, said) in cases {
        rig.set(&mut s, st);
        assert_eq!(mic(&mut s).as_deref(), Some(name), "{st:?}");
        let heard: Vec<String> = labels(&mut s, "Status");
        assert_eq!(heard.first().map(String::as_str).unwrap_or(""), said, "{st:?}");
        assert_eq!(
            bounds(&s, "dictation-button"),
            Some(first),
            "{st:?} keeps the footprint"
        );
    }
    rig.set(&mut s, cmp::DictationState::Listening);
    assert_eq!(count(&s, "dictation-bar"), 4, "level bars while listening");
}

#[test]
fn dictation_button_starts_and_stops_once_per_press_and_waits_while_transcribing() {
    let rig = Dictation::default();
    let mut s = rig.mount();
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.starts.get(), 1, "reached by Tab, started by Enter");
    rig.set(&mut s, cmp::DictationState::Requesting);
    click(&mut s, "dictation-button");
    assert_eq!(rig.stops.get(), 1, "stop cancels the permission prompt");
    rig.set(&mut s, cmp::DictationState::Listening);
    click(&mut s, "dictation-button");
    assert_eq!(rig.stops.get(), 2);
    rig.set(&mut s, cmp::DictationState::Transcribing);
    click(&mut s, "dictation-button");
    assert_eq!(
        (rig.starts.get(), rig.stops.get()),
        (1, 2),
        "nothing while transcribing"
    );
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Transcribing") && b.disabled)
    );
}

#[test]
fn dictation_button_error_opens_a_hint_with_the_fix_dismiss_and_try_again() {
    let rig = Dictation::default();
    let mut s = rig.mount();
    let err = rig.state.get().expect("mounted").2;
    act(&mut s, || err.set(Some(cmp::DictationError::NotAllowed)));
    rig.set(&mut s, cmp::DictationState::Error);
    assert_eq!(mic(&mut s).as_deref(), Some("Dictate again"));
    assert!(shows(&s, "Microphone blocked"));
    assert!(s.read(gui::focus::focused).is_none(), "the hint takes no focus");
    click(&mut s, "dictation-retry");
    assert_eq!(rig.starts.get(), 1, "Try again starts");
    click(&mut s, "dictation-dismiss");
    step(&mut s, 300);
    assert!(!has(&s, "dictation-hint"), "dismissed");
    act(&mut s, || err.set(Some(cmp::DictationError::Unsupported)));
    rig.set(&mut s, cmp::DictationState::Idle);
    rig.set(&mut s, cmp::DictationState::Error);
    assert!(shows(&s, "Dictation unavailable"));
    assert!(!has(&s, "dictation-retry"), "no Try again where it cannot work");
}

#[test]
fn dictation_button_hint_follows_an_error_that_changes_while_it_shows() {
    let rig = Dictation::default();
    let mut s = rig.mount();
    let err = rig.state.get().expect("mounted").2;
    act(&mut s, || err.set(Some(cmp::DictationError::NoSpeech)));
    rig.set(&mut s, cmp::DictationState::Error);
    assert!(shows(&s, "Didn\u{2019}t catch that"));
    act(&mut s, || err.set(Some(cmp::DictationError::Network)));
    step(&mut s, 200);
    assert!(
        shows(&s, "Connection lost"),
        "the hint says the error the caller gives now"
    );
    assert!(!shows(&s, "Didn\u{2019}t catch that"));
}

// ---- persona picker ----

/// A persona picker over the gallery's agents (controlled when asked), and what it sent and switched to.
#[derive(Clone, Default)]
struct Personas {
    model: Rc<OnceCell<Signal<String>>>,
    sent: Rc<RefCell<Vec<(String, String)>>>,
    changes: Rc<RefCell<Vec<String>>>,
}

impl Personas {
    fn mount(&self, controlled: bool) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 640, move || {
            let model = *rig.model.get_or_init(|| Signal::new("general".to_owned()));
            let (sent, changes) = (rig.sent, rig.changes);
            let p = cmp::persona_picker(
                cmp::PersonaPickerProps::new(chatcn::gallery::composer::persona_picker::personas())
                    .on_submit(move |s| sent.borrow_mut().push((s.persona, s.text))),
            )
            .on_change(move |id: String| changes.borrow_mut().push(id));
            let p = if controlled { p.model(model) } else { p };
            gui::div().padding_top(300.0).padding_x(20.0).child(p)
        })
    }
    fn sent(&self) -> Vec<(String, String)> {
        self.sent.borrow().clone()
    }
}

#[test]
fn persona_picker_to_line_names_the_agent_and_model_in_words() {
    let rig = Personas::default();
    let mut s = rig.mount(false);
    assert_eq!(
        text_in(&s, "persona-to-agent").as_deref(),
        Some("A Assistant \u{b7} claude-sonnet-5-5")
    );
    assert!(!has(&s, "persona-back"), "no way back while the default answers");
    assert!(labels(&mut s, "Button").contains(&"Choose agent".to_owned()));
}

#[test]
fn persona_picker_at_mention_filters_picks_with_enter_and_leaves_the_text() {
    let rig = Personas::default();
    let mut s = rig.mount(false);
    typed(&mut s, "Hi @led");
    assert!(
        with_role(&mut s, "ComboBox").iter().any(|h| h.expanded == Some(true)),
        "the field is an expanded combobox while the list is open"
    );
    assert!(shows(&s, "Finance analyst"), "filtered to Ledger");
    press(&mut s, gui::NamedKey::Enter);
    assert!(rig.sent().is_empty(), "Enter picks, it does not send");
    assert_eq!(rig.changes.borrow().clone(), ["ledger"], "one change");
    assert!(text_in(&s, "persona-to-agent").unwrap_or_default().contains("Ledger"));
    type_text(&mut s, "refunds?");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(
        rig.sent(),
        [("ledger".to_owned(), "Hi refunds?".to_owned())],
        "the mention left the text"
    );
}

#[test]
fn persona_picker_tab_picks_and_escape_closes_keeping_the_text() {
    let rig = Personas::default();
    let mut s = rig.mount(false);
    typed(&mut s, "@fin");
    press(&mut s, gui::NamedKey::Escape);
    assert!(rig.changes.borrow().is_empty());
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(
        rig.sent(),
        [("general".to_owned(), "@fin".to_owned())],
        "Escape closed and kept the text"
    );
    typed(&mut s, "@sto");
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(rig.changes.borrow().clone(), ["stock"], "Tab picks");
}

#[test]
fn persona_picker_toolbar_picker_shows_detail_and_back_to_default_returns() {
    let rig = Personas::default();
    let mut s = rig.mount(true);
    click(&mut s, "persona-picker-trigger");
    step(&mut s, 250);
    assert!(has(&s, "persona-picker-search"));
    type_text(&mut s, "ledger");
    assert_eq!(
        text_in(&s, "persona-detail-name").as_deref(),
        Some("Ledger"),
        "the highlighted agent's detail"
    );
    assert!(shows(&s, "Asks first"), "a tool that waits is marked in words");
    press(&mut s, gui::NamedKey::Enter);
    step(&mut s, 250);
    assert!(!has(&s, "persona-picker-search"), "a pick closes the picker");
    let model = *rig.model.get().expect("mounted");
    assert_eq!(s.read(move || model.get()), "ledger");
    click(&mut s, "persona-back");
    assert_eq!(s.read(move || model.get()), "general");
    act(&mut s, || model.set("care".to_owned()));
    assert!(
        text_in(&s, "persona-to-agent").unwrap_or_default().contains("Care"),
        "follows the caller"
    );
}

// ---- schedule send ----

/// Wed 4 Nov 2026, 14:05 in Lisbon (UTC+0 in November).
const WED_1405: u64 = 1_793_801_100;
/// The same day at 17:20: too late for This evening.
const WED_1720: u64 = 1_793_812_800;

fn at(secs: u64) -> std::time::SystemTime {
    std::time::UNIX_EPOCH
        .checked_add(std::time::Duration::from_secs(secs))
        .unwrap_or(std::time::UNIX_EPOCH)
}

/// A schedule-send composer at a fixed clock: what it sent, undid and changed; its schedule when controlled.
#[derive(Clone, Default)]
struct Sched {
    schedule: Rc<OnceCell<Signal<Option<cmp::Schedule>>>>,
    sent: Rc<RefCell<Vec<cmp::ScheduleSubmit>>>,
    undone: Rc<RefCell<Vec<String>>>,
    changes: Rc<Cell<usize>>,
}

impl Sched {
    fn mount(&self, now: u64, controlled: bool) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 640, move || {
            let schedule = *rig.schedule.get_or_init(|| Signal::new(None));
            let (sent, undone, changes) = (rig.sent, rig.undone, rig.changes);
            let p = cmp::schedule_send(
                cmp::ScheduleSendProps::default()
                    .zone(cmp::ScheduleZone::eu("Europe/Lisbon", 0))
                    .now(Some(at(now)))
                    .on_submit(move |s| sent.borrow_mut().push(s))
                    .on_undo(move |s| undone.borrow_mut().push(s.text)),
            )
            .on_change(move |_: Option<cmp::Schedule>| changes.set(changes.get().saturating_add(1)));
            let p = if controlled { p.model(schedule) } else { p };
            gui::div().padding_top(380.0).padding_x(20.0).child(p)
        })
    }
    fn open(s: &mut gui::Scenario) {
        click(s, "schedule-send-later");
        step(s, 250);
    }
}

#[test]
fn schedule_send_presets_show_the_time_they_mean_and_hide_what_makes_no_sense() {
    let rig = Sched::default();
    let mut s = rig.mount(WED_1405, false);
    let later: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(later.iter().any(|l| l == "Send later"), "the clock is named: {later:?}");
    Sched::open(&mut s);
    let presets: Vec<_> = labels(&mut s, "Button")
        .into_iter()
        .filter(|l| l.contains(", "))
        .collect();
    assert_eq!(
        presets,
        [
            "In 1 hour, 15:05",
            "This evening, 18:00",
            "Tomorrow morning, Thu 09:00",
            "Monday morning, Mon 09:00"
        ]
    );
    assert_eq!(
        text_in(&s, "schedule-zone").as_deref(),
        Some("Times in Europe/Lisbon"),
        "the zone is written out"
    );
    assert_eq!(labels(&mut s, "RadioGroup"), ["Repeat"]);
    assert_eq!(labels(&mut s, "RadioButton"), ["Once", "Daily", "Weekdays", "Weekly"]);
    let mut late = Sched::default().mount(WED_1720, false);
    Sched::open(&mut late);
    assert_eq!(count(&late, "schedule-preset"), 3, "no This evening at 17:20");
    assert!(!shows(&late, "This evening"));
}

/// Saturday 24 October 2026, 14:05 summer time in Lisbon (13:05 UTC); the clocks go back on Sunday at 02:00.
const SAT_BEFORE_THE_CHANGE: u64 = 1_792_847_100;

#[test]
fn schedule_send_reads_times_under_the_offset_in_force_across_a_daylight_saving_change() {
    let lisbon = cmp::ScheduleZone::eu("Europe/Lisbon", 0);
    let now = at(SAT_BEFORE_THE_CHANGE);
    assert_eq!(
        cmp::when_text(now, now, &lisbon),
        "14:05",
        "summer time: an hour ahead of UTC"
    );
    // Sunday 09:00 and Monday 09:00 are winter time: 09:00 UTC.
    assert_eq!(cmp::when_text(at(1_792_918_800), now, &lisbon), "Sun 09:00");
    assert_eq!(cmp::when_text(at(1_793_005_200), now, &lisbon), "Mon 09:00");
    let mut s = Sched::default().mount(SAT_BEFORE_THE_CHANGE, false);
    Sched::open(&mut s);
    let presets: Vec<_> = labels(&mut s, "Button")
        .into_iter()
        .filter(|l| l.contains(", "))
        .collect();
    assert_eq!(
        presets,
        [
            "In 1 hour, 15:05",
            "This evening, 18:00",
            "Tomorrow morning, Sun 09:00",
            "Monday morning, Mon 09:00"
        ],
        "local times on each side of the change"
    );
}

#[test]
fn schedule_send_a_preset_sets_the_time_line_and_send_becomes_schedule() {
    let rig = Sched::default();
    let mut s = rig.mount(WED_1405, false);
    Sched::open(&mut s);
    press(&mut s, gui::NamedKey::ArrowRight);
    click(&mut s, "schedule-preset");
    step(&mut s, 250);
    assert!(!has(&s, "schedule-panel"), "a pick closes the panel");
    assert_eq!(text_in(&s, "schedule-line-time").as_deref(), Some("15:05"));
    let buttons = labels(&mut s, "Button");
    assert!(
        buttons.iter().any(|l| l == "Change the time, 15:05"),
        "the line names what it opens: {buttons:?}"
    );
    assert!(
        buttons.iter().any(|l| l == "Schedule message"),
        "Send becomes Schedule: {buttons:?}"
    );
    assert_eq!(rig.changes.get(), 1, "one change per pick");
    click(&mut s, "schedule-line-clear");
    assert!(!has(&s, "schedule-line"));
    assert!(
        labels(&mut s, "Button").iter().any(|l| l == "Send message"),
        "back to Send"
    );
    assert_eq!(rig.changes.get(), 2);
}

/// Replace the text of the field named `name`.
fn retype(s: &mut gui::Scenario, name: &str, text: &str) {
    click(s, name);
    key(s, gui::NamedKey::End, gui::Modifiers::default());
    for _ in 0..12 {
        press(s, gui::NamedKey::Backspace);
    }
    type_text(s, text);
}

#[test]
fn schedule_send_repeat_takes_arrows_and_a_custom_time_in_the_past_is_refused() {
    let rig = Sched::default();
    let mut s = rig.mount(WED_1405, false);
    Sched::open(&mut s);
    click(&mut s, "reasoning-effort-option");
    press(&mut s, gui::NamedKey::ArrowRight);
    press(&mut s, gui::NamedKey::ArrowRight);
    press(&mut s, gui::NamedKey::ArrowRight);
    retype(&mut s, "schedule-time", "09:00");
    assert!(has(&s, "schedule-past"), "09:00 today has passed");
    assert_eq!(
        text_in(&s, "schedule-past").as_deref(),
        Some("That time has passed. Pick one after 14:05.")
    );
    click(&mut s, "schedule-set");
    assert!(has(&s, "schedule-panel"), "Set time refuses the past");
    assert_eq!(rig.changes.get(), 0);
    retype(&mut s, "schedule-time", "16:30");
    assert!(!has(&s, "schedule-past"));
    click(&mut s, "schedule-set");
    step(&mut s, 250);
    assert_eq!(
        text_in(&s, "schedule-line-time").as_deref(),
        Some("16:30, weekly"),
        "the repeat the arrows chose"
    );
}

#[test]
fn schedule_send_escape_closes_the_panel_and_focus_goes_back_to_the_text() {
    let rig = Sched::default();
    let mut s = rig.mount(WED_1405, false);
    Sched::open(&mut s);
    press(&mut s, gui::NamedKey::Escape);
    step(&mut s, 250);
    assert!(!has(&s, "schedule-panel"));
    type_text(&mut s, "hi");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent.borrow().len(), 1, "the keys went to the text");
    assert_eq!(rig.sent.borrow()[0].text, "hi");
    assert_eq!(rig.sent.borrow()[0].schedule, None, "nothing set: sent right away");
}

#[test]
fn schedule_send_schedules_once_announces_and_undo_brings_the_message_back() {
    let rig = Sched::default();
    let mut s = rig.mount(WED_1405, false);
    typed(&mut s, "Weekly digest");
    Sched::open(&mut s);
    let tomorrow = bounds(&s, "schedule-presets").expect("presets");
    s.click(tomorrow.x + 40.0, tomorrow.y + tomorrow.height * 5.0 / 8.0);
    s.settle().expect("settled");
    step(&mut s, 250);
    assert_eq!(text_in(&s, "schedule-line-time").as_deref(), Some("Thu 09:00"));
    click(&mut s, "prompt-input-textarea");
    press(&mut s, gui::NamedKey::Enter);
    let sent = rig.sent.borrow().clone();
    assert_eq!(sent.len(), 1, "one submit");
    assert_eq!(sent[0].text, "Weekly digest");
    assert_eq!(sent[0].schedule.map(|s| s.at), Some(at(WED_1405 + 68_100)), "Thu 09:00");
    assert_eq!(
        text_in(&s, "schedule-notice-text").as_deref(),
        Some("Scheduled for Thu 09:00")
    );
    assert!(
        labels(&mut s, "Status").iter().any(|l| l == "Scheduled for Thu 09:00"),
        "said politely"
    );
    assert!(!has(&s, "schedule-line"), "the time is used up");
    click(&mut s, "schedule-undo");
    assert_eq!(rig.undone.borrow().clone(), ["Weekly digest"], "Undo calls back once");
    assert!(!has(&s, "schedule-notice"));
    assert_eq!(
        text_in(&s, "schedule-line-time").as_deref(),
        Some("Thu 09:00"),
        "the time comes back"
    );
    press(&mut s, gui::NamedKey::Enter);
    let again = rig.sent.borrow().last().cloned().expect("sent again");
    assert_eq!(
        again.text, "Weekly digest",
        "the message came back and focus is in the text"
    );
    assert_eq!(again.schedule.map(|s| s.at), Some(at(WED_1405 + 68_100)));
}

#[test]
fn schedule_send_notice_runs_out_after_the_window_but_holds_while_hovered() {
    let rig = Sched::default();
    let mut s = rig.mount(WED_1405, true);
    let schedule = *rig.schedule.get().expect("mounted");
    act(&mut s, || {
        schedule.set(Some(cmp::Schedule::new(at(WED_1405 + 3600), cmp::Repeat::Daily)))
    });
    assert_eq!(
        text_in(&s, "schedule-line-time").as_deref(),
        Some("15:05, daily"),
        "follows the caller"
    );
    typed(&mut s, "Standup notes");
    press(&mut s, gui::NamedKey::Enter);
    assert!(has(&s, "schedule-notice"));
    assert_eq!(
        s.read(move || schedule.get()),
        None,
        "the caller's schedule is cleared after sending"
    );
    step(&mut s, 3000);
    assert!(has(&s, "schedule-notice"), "still inside the window");
    let b = bounds(&s, "schedule-notice").expect("notice");
    s.hover(b.x + 20.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
    step(&mut s, 8000);
    assert!(has(&s, "schedule-notice"), "held while the pointer is over it");
    s.hover(1.0, 1.0);
    s.settle().expect("settled");
    step(&mut s, 6100);
    assert!(!has(&s, "schedule-notice"), "the window ran out");
    assert!(rig.undone.borrow().is_empty());
}

/// Whether a text field of the last frame holds exactly `text`.
fn field_holds(s: &gui::Scenario, text: &str) -> bool {
    s.last().nodes.iter().any(|n| match &n.content {
        gui::layout::Content::Input { edit, .. } => edit.text.as_ref() == text,
        _ => false,
    })
}

#[test]
fn schedule_send_starts_with_its_draft_without_writing_during_the_build() {
    // A draft given at mount reaches the field in the first frame, and the composer's build writes nothing it did
    // not make (a debug build faults "a render wrote live state" otherwise).
    let s = mount_sized(720, 480, || {
        cmp::schedule_send(cmp::ScheduleSendProps::default().now(Some(at(WED_1405)))).default_draft("Standup notes")
    });
    assert!(field_holds(&s, "Standup notes"));
    let given = Rc::new(OnceCell::new());
    let s = mount_sized(720, 480, move || {
        let m = *given.get_or_init(|| Signal::new("Board recap".to_owned()));
        cmp::schedule_send(cmp::ScheduleSendProps::default().now(Some(at(WED_1405)))).draft(m)
    });
    assert!(field_holds(&s, "Board recap"), "a controlled draft too");
}

#[test]
fn persona_picker_starts_with_a_controlled_draft_without_writing_during_the_build() {
    let given = Rc::new(OnceCell::new());
    let s = mount_sized(720, 640, move || {
        let m = *given.get_or_init(|| Signal::new("Summarise the quarter".to_owned()));
        cmp::persona_picker(cmp::PersonaPickerProps::new(
            chatcn::gallery::composer::persona_picker::personas(),
        ))
        .default_draft("ignored")
        .draft(m)
    });
    assert!(field_holds(&s, "Summarise the quarter"));
}
