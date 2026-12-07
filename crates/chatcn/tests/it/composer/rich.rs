//! Composer rich text and menus: rich prompt input, mention menu, slash menu, inline chip, prompt autocomplete,
//! template composer, prompt enhancer, inline edit box.

use super::*;

use chatcn::composer::{InlineChipKind, InlineChipProps, inline_chip};

#[test]
fn inline_chip_reads_as_its_kind_and_name_and_sits_in_a_twenty_px_box() {
    let mut s = mount(|| {
        gui::text("Ask ")
            .line_height(gui::LineHeight::Px(24.0))
            .child(inline_chip(InlineChipProps::new(InlineChipKind::File, "runs.ts")))
            .child(inline_chip(InlineChipProps::new(InlineChipKind::Command, "review")))
    });
    let names: Vec<Option<String>> = heard(&mut s).into_iter().map(|h| h.label).collect();
    assert!(names.contains(&Some("File: runs.ts".to_owned())), "{names:?}");
    assert!(names.contains(&Some("Command: /review".to_owned())), "{names:?}");
    let b = bounds(&s, "inline-chip").expect("a chip");
    assert!((b.height - 20.0).abs() < 0.5, "20 px tall: {b:?}");
    assert!(
        with_role(&mut s, "Button").is_empty(),
        "without on_remove a chip is not a control"
    );
}

#[test]
fn inline_chip_with_on_remove_is_a_button_reached_by_tab_and_removed_once_by_backspace_or_delete() {
    let removed = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&removed);
    let mut s = mount(move || {
        let r2 = Rc::clone(&r);
        gui::div()
            .child(inline_chip(
                InlineChipProps::new(InlineChipKind::Agent, "Reviewer")
                    .on_remove(move || r.set(r.get().saturating_add(1))),
            ))
            .child(inline_chip(
                InlineChipProps::new(InlineChipKind::Person, "Ana").on_remove(move || r2.set(r2.get() + 10)),
            ))
    });
    let buttons = with_role(&mut s, "Button");
    assert_eq!(
        buttons.first().and_then(|b| b.label.clone()).as_deref(),
        Some("Agent: Reviewer")
    );
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Backspace);
    assert_eq!(removed.get(), 1, "Backspace removes the focused chip once");
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Delete);
    assert_eq!(removed.get(), 11, "Delete removes the next one");
}

#[test]
fn inline_chip_follows_its_selected_and_label_values_while_mounted() {
    let state: Rc<OnceCell<(Signal<bool>, Signal<String>)>> = Rc::default();
    let st = Rc::clone(&state);
    let mut s = mount(move || {
        let sel = Signal::new(false);
        let label = Signal::new("symptom".to_owned());
        let (sel, label) = *st.get_or_init(|| (sel, label));
        inline_chip(
            InlineChipProps::new(InlineChipKind::Variable, "")
                .label(move || label.get())
                .selected(move || sel.get()),
        )
    });
    let (sel, label) = *state.get().expect("mounted");
    let before = bounds(&s, "inline-chip").expect("chip");
    act(&mut s, || sel.set(true));
    assert_eq!(bounds(&s, "inline-chip"), Some(before), "selecting keeps the footprint");
    act(&mut s, || label.set("area".to_owned()));
    assert!(shows(&s, "area"));
    let names: Vec<Option<String>> = heard(&mut s).into_iter().map(|h| h.label).collect();
    assert!(names.contains(&Some("Variable: area".to_owned())), "{names:?}");
}

/// A text area with the mention menu wired as the docs show: the trigger at the caret, keys forwarded, the active
/// row named through `active_descendant`. Records picks and closes.
#[derive(Clone, Default)]
struct Mentions {
    picked: Rc<RefCell<Vec<String>>>,
    closes: Rc<Cell<u32>>,
    loading: Rc<OnceCell<Signal<bool>>>,
    field: Rc<OnceCell<gui::TextField>>,
}

impl Mentions {
    fn mount(&self) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let loading = Signal::new(false);
            let loading = *rig.loading.get_or_init(|| loading);
            let field = gui::TextField::new("");
            rig.field.get_or_init(|| field);
            let handle = cmp::MentionMenuHandle::new();
            let dismissed = Signal::new(None::<usize>);
            let trigger = move || field.edit.with(|e| cmp::trigger_at(e.text(), e.caret, '@'));
            let (picked, closes) = (rig.picked, rig.closes);
            let menu = cmp::mention_menu(
                cmp::MentionMenuProps::default()
                    .items(chatcn::gallery::composer::mention_menu::items())
                    .recent(vec!["runs".to_owned(), "reviewer".to_owned()])
                    .query(move || trigger().map(|t| t.query).unwrap_or_default())
                    .open(move || trigger().is_some_and(|t| dismissed.get() != Some(t.start)))
                    .loading(move || loading.get())
                    .anchored(true)
                    .handle(Some(handle))
                    .on_open_change(move |o| {
                        if !o {
                            closes.set(closes.get().saturating_add(1));
                            dismissed.set(gui::untrack(trigger).map(|t| t.start));
                        }
                    })
                    .on_select(move |item| {
                        picked.borrow_mut().push(item.inserted().to_owned());
                        let Some(t) = gui::untrack(trigger) else { return };
                        field.edit.update(|e| {
                            e.place(t.start, false);
                            e.place(t.start.saturating_add(1).saturating_add(t.query.len()), true);
                            e.insert(&format!("@{} ", item.inserted()));
                        });
                    }),
            );
            gui::div()
                .padding_top(300.0)
                .padding_x(20.0)
                .position(gui::Position::Relative)
                .child(
                    gui::div()
                        .position(gui::Position::Relative)
                        .child(
                            gui::text_input(&field)
                                .named("area")
                                .aria_label("Message".to_owned())
                                .active_descendant(move || handle.active_node())
                                .controls(handle.list_node())
                                .width(400.0)
                                .height(40.0)
                                .on_key_down(move |ev| handle.key(ev)),
                        )
                        .child(menu),
                )
        })
    }
}

/// The names of the options the reader hears, in order.
fn options(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "ListBoxOption")
        .into_iter()
        .filter_map(|h| h.label)
        .collect()
}

/// The option the focused input names as its active descendant.
fn active_option(s: &mut gui::Scenario) -> Option<String> {
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
    let active = tree.nodes.iter().find_map(|(_, n)| n.active_descendant())?;
    tree.nodes
        .iter()
        .find(|(id, _)| *id == active)
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

#[test]
fn mention_menu_opens_on_at_with_recent_first_in_a_labelled_listbox_and_names_the_active_option() {
    let rig = Mentions::default();
    let mut s = rig.mount();
    click(&mut s, "area");
    assert!(!has(&s, "mention-menu"), "closed before the @");
    type_text(&mut s, "Compare @");
    assert!(has(&s, "mention-menu"));
    let lists = with_role(&mut s, "ListBox");
    assert_eq!(lists.first().and_then(|l| l.label.clone()).as_deref(), Some("Mentions"));
    let opts = options(&mut s);
    assert_eq!(
        opts.first().map(String::as_str),
        Some("runs.ts, src/server"),
        "recent first: {opts:?}"
    );
    assert_eq!(
        opts.get(1).map(String::as_str),
        Some("Reviewer, Reads diffs for regressions")
    );
    assert_eq!(active_option(&mut s).as_deref(), Some("runs.ts, src/server"));
    assert!(shows(&s, "Recent") && shows(&s, "Files") && shows(&s, "Connectors"));
}

#[test]
fn mention_menu_arrows_and_ctrl_n_p_move_looping_and_skip_locked_rows() {
    let rig = Mentions::default();
    let mut s = rig.mount();
    click(&mut s, "area");
    type_text(&mut s, "@noti");
    assert_eq!(
        options(&mut s),
        ["Notion, Connect Notion to mention pages"],
        "fuzzy: only Notion"
    );
    let locked = with_role(&mut s, "ListBoxOption");
    assert!(
        locked.first().is_some_and(|o| o.disabled),
        "a locked row is aria-disabled"
    );
    assert_eq!(active_option(&mut s), None, "a locked row is never active");
    press(&mut s, gui::NamedKey::Enter);
    assert!(rig.picked.borrow().is_empty(), "nothing to pick");
    for _ in 0..5 {
        press(&mut s, gui::NamedKey::Backspace);
    }
    type_text(&mut s, "@");
    let n = options(&mut s).len() - 1; // Notion is locked.
    for _ in 0..n {
        press(&mut s, gui::NamedKey::ArrowDown);
    }
    assert_eq!(
        active_option(&mut s).as_deref(),
        Some("runs.ts, src/server"),
        "looped past the locked row"
    );
    press(&mut s, gui::NamedKey::ArrowUp);
    assert_eq!(
        active_option(&mut s).as_deref(),
        Some("server, src"),
        "up loops to the last pickable row"
    );
    key(&mut s, gui::NamedKey::ArrowDown, gui::Modifiers::default());
    s.shortcut('p', gui::Modifiers::default().control(true));
    s.settle().expect("settled");
    assert_eq!(active_option(&mut s).as_deref(), Some("server, src"), "Ctrl+P moves up");
    s.shortcut('n', gui::Modifiers::default().control(true));
    s.settle().expect("settled");
    assert_eq!(
        active_option(&mut s).as_deref(),
        Some("runs.ts, src/server"),
        "Ctrl+N moves down"
    );
}

#[test]
fn mention_menu_enter_and_tab_pick_once_and_insert_the_path() {
    let rig = Mentions::default();
    let mut s = rig.mount();
    click(&mut s, "area");
    type_text(&mut s, "Compare @rnts");
    assert_eq!(options(&mut s).len(), 3, "runs.ts, runs.test.ts, run-table.tsx");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(*rig.picked.borrow(), ["src/server/runs.ts"]);
    assert!(!has(&s, "mention-menu"), "the pick ends the trigger");
    type_text(&mut s, "with @pag");
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(
        *rig.picked.borrow(),
        ["src/server/runs.ts", "src/lib/pagination.ts"],
        "Tab picks too, once"
    );
    let field = *rig.field.get().expect("mounted");
    let text = s.read(move || field.text());
    assert!(
        text.contains("Compare @src/server/runs.ts with @src/lib/pagination.ts "),
        "{text}"
    );
}

#[test]
fn mention_menu_escape_closes_and_stays_closed_for_that_trigger() {
    let rig = Mentions::default();
    let mut s = rig.mount();
    click(&mut s, "area");
    type_text(&mut s, "@ru");
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.closes.get(), 1);
    assert!(!has(&s, "mention-menu"));
    type_text(&mut s, "n");
    assert!(!has(&s, "mention-menu"), "still closed for this @");
    type_text(&mut s, " @");
    assert!(has(&s, "mention-menu"), "a new @ opens it again");
}

#[test]
fn mention_menu_says_no_matches_and_searching_in_a_polite_status() {
    let rig = Mentions::default();
    let mut s = rig.mount();
    click(&mut s, "area");
    type_text(&mut s, "@billing");
    assert!(shows(&s, "No matches for \u{201c}billing\u{201d}"));
    assert!(with_role(&mut s, "Status").iter().any(|h| !h.hidden));
    act(&mut s, || rig.loading.get().expect("mounted").set(true));
    assert!(shows(&s, "Searching\u{2026}"));
    assert!(bounds(&s, "menu-searching").is_some_and(|b| b.height > 0.0));
    let empty = bounds(&s, "menu-empty");
    assert!(
        empty.is_none_or(|b| b.height == 0.0),
        "no 'no matches' while it searches"
    );
}

#[test]
fn mention_menu_ranks_fuzzy_matches_and_emphasizes_matched_characters() {
    assert_eq!(cmp::fuzzy("runs.ts", "rnts").map(|(_, h)| h), Some(vec![0, 2, 5, 6]));
    assert!(cmp::fuzzy("pagination.ts", "rnts").is_none());
    let prefix = cmp::fuzzy("review", "re").map(|(s, _)| s);
    let inner = cmp::fuzzy("prefer", "re").map(|(s, _)| s);
    assert!(prefix > inner, "a prefix ranks first");
    assert_eq!(
        cmp::trigger_at("ask @ru", 7, '@').map(|t| (t.start, t.query)),
        Some((4, "ru".to_owned()))
    );
    assert!(
        cmp::trigger_at("mail@x", 6, '@').is_none(),
        "an @ inside a word is no trigger"
    );
    assert!(
        cmp::trigger_at("@a b", 4, '@').is_none(),
        "white space ends the trigger"
    );
}

/// A filter input forwarding its keys to a slash menu; records picks and closes.
fn slash_rig(picked: Rc<RefCell<Vec<String>>>, closes: Rc<Cell<u32>>) -> gui::Scenario {
    mount(move || {
        let field = gui::TextField::new("");
        let handle = cmp::MentionMenuHandle::new();
        gui::div()
            .child(
                gui::text_input(&field)
                    .named("filter")
                    .aria_label("Filter".to_owned())
                    .active_descendant(move || handle.active_node())
                    .width(300.0)
                    .height(32.0)
                    .on_key_down(move |ev| handle.key(ev)),
            )
            .child(cmp::slash_menu(
                cmp::SlashMenuProps::default()
                    .commands(chatcn::gallery::composer::slash_menu::commands())
                    .recent(vec!["review".to_owned()])
                    .query(move || field.text())
                    .handle(Some(handle))
                    .on_select(move |c| picked.borrow_mut().push(c.name))
                    .on_open_change(move |_| closes.set(closes.get().saturating_add(1))),
            ))
    })
}

#[test]
fn slash_menu_groups_commands_by_category_and_skills_under_skills_with_recent_first() {
    let mut s = slash_rig(Rc::default(), Rc::default());
    let lists = with_role(&mut s, "ListBox");
    assert_eq!(lists.first().and_then(|l| l.label.clone()).as_deref(), Some("Commands"));
    let opts = options(&mut s);
    assert_eq!(
        opts.first().map(String::as_str),
        Some("/review, Review the current diff or a pull request"),
        "the option's text is the name and description: {opts:?}"
    );
    for heading in ["Recent", "Code", "Prompts", "Session", "Skills"] {
        assert!(shows(&s, heading), "{heading}");
    }
    assert_eq!(
        text_in(&s, "slash-menu-usage").as_deref(),
        Some("/review <pr-number> [--strict]")
    );
    let hidden: Vec<Heard> = heard(&mut s)
        .into_iter()
        .filter(|h| h.label.as_deref() == Some("K"))
        .collect();
    assert!(hidden.iter().all(|h| h.hidden), "shortcuts are decorative");
}

#[test]
fn slash_menu_keys_move_pick_once_and_close_and_the_footer_follows_the_active_command() {
    let picked: Rc<RefCell<Vec<String>>> = Rc::default();
    let closes = Rc::new(Cell::new(0));
    let mut s = slash_rig(Rc::clone(&picked), Rc::clone(&closes));
    click(&mut s, "filter");
    type_text(&mut s, "b");
    assert_eq!(active_option(&mut s).as_deref(), Some("/bug, Investigate a regression"));
    assert_eq!(
        text_in(&s, "slash-menu-usage").as_deref(),
        Some("Expands to: Investigate {{symptom}} in {{area}}.")
    );
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(*picked.borrow(), ["bug"]);
    for _ in 0..1 {
        press(&mut s, gui::NamedKey::Backspace);
    }
    type_text(&mut s, "dep");
    let locked = with_role(&mut s, "ListBoxOption");
    assert!(
        locked
            .first()
            .is_some_and(|o| o.disabled && o.label.as_deref().is_some_and(|l| l.starts_with("/deploy"))),
        "deploy ranks first and is locked: {locked:?}"
    );
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(*picked.borrow(), ["bug"], "a locked command is not picked");
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(closes.get(), 1, "Escape asks to close once");
}

/// A rich composer with the gallery's mentions and commands; records sends, stops and command runs.
#[derive(Clone, Default)]
struct Rich {
    sent: Rc<RefCell<Vec<cmp::RichPromptValue>>>,
    runs: Rc<RefCell<Vec<String>>>,
    stops: Rc<Cell<u32>>,
    status: Rc<OnceCell<Signal<SendStatus>>>,
    handle: Rc<OnceCell<cmp::RichPromptInputHandle>>,
}

impl Rich {
    fn mount(&self, value: &'static str) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(640, 600, move || {
            let status = Signal::new(SendStatus::Idle);
            let status = *rig.status.get_or_init(|| status);
            let (sent, runs, stops, handle) = (rig.sent, rig.runs, rig.stops, rig.handle);
            let p = cmp::rich_prompt_input(
                cmp::RichPromptInputProps::default()
                    .prompt(
                        cmp::PromptInputProps::default()
                            .status(move || status.get())
                            .on_stop(move || stops.set(stops.get().saturating_add(1))),
                    )
                    .mentions(chatcn::gallery::composer::mention_menu::items())
                    .commands(chatcn::gallery::composer::slash_menu::commands())
                    .on_submit(move |v| sent.borrow_mut().push(v))
                    .on_command_run(move |c| runs.borrow_mut().push(c.name)),
            )
            .default_value(value)
            .tools(move || {
                if let Some(h) = cmp::use_rich_prompt_input() {
                    handle.get_or_init(|| h);
                }
                cmp::rich_prompt_input_menu_button('@')
            });
            gui::div().padding_top(360.0).padding_x(20.0).child(p)
        })
    }

    fn value(&self, s: &mut gui::Scenario) -> cmp::RichPromptValue {
        let h = *self.handle.get().expect("mounted");
        s.read(move || h.value())
    }
}

fn the_area(s: &mut gui::Scenario) -> Heard {
    with_role(s, "MultilineTextInput")
        .into_iter()
        .next()
        .expect("the editor")
}

#[test]
fn rich_prompt_input_a_mention_picked_from_at_becomes_a_chip_sent_as_its_path() {
    let rig = Rich::default();
    let mut s = rig.mount("");
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Compare @pagin");
    assert!(has(&s, "mention-menu"));
    assert_eq!(
        the_area(&mut s).expanded,
        Some(true),
        "the editor says its menu is open"
    );
    assert_eq!(active_option(&mut s).as_deref(), Some("pagination.ts, src/lib"));
    press(&mut s, gui::NamedKey::Enter);
    assert!(!has(&s, "mention-menu"));
    type_text(&mut s, "now");
    let v = rig.value(&mut s);
    assert_eq!(v.text, "Compare @src/lib/pagination.ts now");
    assert_eq!(
        v.mentions.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["pagination"]
    );
    assert!(
        the_area(&mut s).label.is_some_and(|l| l == "Message"),
        "the editor keeps its name"
    );
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent.borrow().len(), 1, "sent once");
    assert_eq!(
        rig.sent.borrow().first().map(|v| v.text.clone()).as_deref(),
        Some("Compare @src/lib/pagination.ts now")
    );
    assert_eq!(rig.value(&mut s).text, "", "cleared after sending");
}

#[test]
fn rich_prompt_input_a_command_becomes_a_chip_a_template_selects_its_first_variable_and_an_immediate_one_runs() {
    let rig = Rich::default();
    let mut s = rig.mount("");
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "/rev");
    press(&mut s, gui::NamedKey::Tab);
    assert!(has(&s, "slash-argument-hint"), "the argument hint follows the command");
    type_text(&mut s, "412");
    assert!(
        !has(&s, "slash-argument-hint"),
        "typing the arguments replaces the hint"
    );
    let v = rig.value(&mut s);
    assert_eq!(
        v.commands.first().map(|c| (c.name.as_str(), c.args.as_str())),
        Some(("review", "412"))
    );
    assert_eq!(v.text, "/review 412");
    act(&mut s, || rig.handle.get().expect("mounted").clear());
    type_text(&mut s, "/bug");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.value(&mut s).variables, ["symptom", "area"]);
    type_text(&mut s, "timeouts");
    let v = rig.value(&mut s);
    assert_eq!(
        v.text, "Investigate timeouts in {{area}}.",
        "typing replaced the selected variable"
    );
    act(&mut s, || rig.handle.get().expect("mounted").clear());
    type_text(&mut s, "/clear");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.value(&mut s).text, "", "an immediate command inserts nothing");
    assert_eq!(*rig.runs.borrow(), ["review", "bug", "clear"], "each run told once");
}

#[test]
fn rich_prompt_input_tab_moves_between_variables_and_enter_selects_the_first_unfilled_instead_of_sending() {
    let rig = Rich::default();
    let mut s = rig.mount("Investigate {{symptom}} in {{area}}.");
    click(&mut s, "prompt-input-textarea");
    press(&mut s, gui::NamedKey::Enter);
    assert!(rig.sent.borrow().is_empty(), "unfilled variables block the send");
    assert!(text_in(&s, "rich-prompt-input-said").is_some_and(|t| t.starts_with("Fill symptom")));
    type_text(&mut s, "timeouts");
    press(&mut s, gui::NamedKey::Tab);
    type_text(&mut s, "runs.ts");
    key(&mut s, gui::NamedKey::Tab, gui::Modifiers::default().shift(true));
    assert_eq!(
        rig.value(&mut s).text,
        "Investigate timeouts in runs.ts.",
        "no variable is left to select"
    );
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.sent.borrow().len(), 1);
    assert!(rig.sent.borrow().first().is_some_and(|v| v.variables.is_empty()));
}

#[test]
fn rich_prompt_input_backspace_removes_a_chip_as_one_unit_and_undo_brings_it_back() {
    let rig = Rich::default();
    let mut s = rig.mount("");
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "@runs");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(rig.value(&mut s).text, "@src/server/runs.ts ");
    press(&mut s, gui::NamedKey::Backspace); // the space
    press(&mut s, gui::NamedKey::Backspace); // the chip, whole
    assert_eq!(rig.value(&mut s).text, "");
    s.shortcut('z', primary());
    s.settle().expect("settled");
    let v = rig.value(&mut s);
    assert_eq!(v.mentions.len(), 1, "undo brings the chip back: {v:?}");
    s.shortcut('z', primary().shift(true));
    s.settle().expect("settled");
    assert!(rig.value(&mut s).mentions.is_empty(), "redo removes it again");
}

#[test]
fn rich_prompt_input_escape_closes_the_menu_first_then_stops_a_reply() {
    let rig = Rich::default();
    let mut s = rig.mount("");
    act(&mut s, || rig.status.get().expect("mounted").set(SendStatus::Streaming));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "@");
    assert!(has(&s, "mention-menu"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "mention-menu"));
    assert_eq!(rig.stops.get(), 0, "the first Escape closes the menu");
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.stops.get(), 1, "the second stops the reply");
}

#[test]
fn rich_prompt_input_never_sends_or_opens_a_menu_while_an_input_method_composes() {
    let rig = Rich::default();
    let mut s = rig.mount("");
    click(&mut s, "prompt-input-textarea");
    let _ = s.compose("にほん");
    s.settle().expect("settled");
    press(&mut s, gui::NamedKey::Enter);
    assert!(rig.sent.borrow().is_empty());
    let _ = s.commit("日本 @");
    s.settle().expect("settled");
    assert!(has(&s, "mention-menu"), "a committed @ opens the menu");
}

#[test]
fn rich_prompt_input_the_mention_button_opens_the_menu_at_the_caret() {
    let rig = Rich::default();
    let mut s = rig.mount("Ask");
    click(&mut s, "rich-prompt-input-mention");
    assert!(has(&s, "mention-menu"));
    assert_eq!(rig.value(&mut s).text, "Ask @");
}

/// An autocomplete composer answering at once from the gallery's table; records asks, takes and sends.
#[derive(Clone, Default)]
struct Complete {
    asks: Rc<RefCell<Vec<String>>>,
    taken: Rc<RefCell<Vec<(String, cmp::AcceptHow)>>>,
    sent: Rc<RefCell<Vec<String>>>,
    stops: Rc<Cell<u32>>,
    status: Rc<OnceCell<Signal<SendStatus>>>,
}

impl Complete {
    fn mount(&self) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let status = Signal::new(SendStatus::Idle);
            let status = *rig.status.get_or_init(|| status);
            let (asks, taken, sent, stops) = (rig.asks, rig.taken, rig.sent, rig.stops);
            gui::div().padding(20.0).child(cmp::prompt_autocomplete(
                cmp::PromptAutocompleteProps::default()
                    .prompt(
                        cmp::PromptInputProps::default()
                            .status(move || status.get())
                            .on_submit(move |p| sent.borrow_mut().push(p.text))
                            .on_stop(move || stops.set(stops.get().saturating_add(1))),
                    )
                    .on_complete(move |r| {
                        asks.borrow_mut().push(r.text().to_owned());
                        r.answer(chatcn::gallery::composer::prompt_autocomplete::suggest(r.text()));
                    })
                    .on_accept(move |t, h| taken.borrow_mut().push((t, h))),
            ))
        })
    }
}

fn ghost(s: &gui::Scenario) -> String {
    text_in(s, "prompt-autocomplete-ghost").unwrap_or_default()
}

#[test]
fn prompt_autocomplete_asks_after_a_160_ms_pause_and_shows_the_ghost_after_the_caret() {
    let rig = Complete::default();
    let mut s = rig.mount();
    typed(&mut s, "Co");
    step(&mut s, 400);
    assert!(rig.asks.borrow().is_empty(), "under three characters it never asks");
    type_text(&mut s, "mpare weekly");
    step(&mut s, 150);
    assert!(rig.asks.borrow().is_empty(), "not before the pause");
    step(&mut s, 20);
    assert_eq!(*rig.asks.borrow(), ["Compare weekly"], "asked once, after 160 ms");
    assert!(ghost(&s).contains("sales of the Lisbon and Porto shops since March"));
    let said = text_in(&s, "prompt-autocomplete-said").unwrap_or_default();
    assert!(
        said.starts_with("Suggestion: sales of the Lisbon") && said.ends_with("Press Tab to accept."),
        "the live region reads it once: {said}"
    );
    assert!(!with_role(&mut s, "Status").is_empty());
    type_text(&mut s, " sa");
    step(&mut s, 400);
    assert_eq!(
        rig.asks.borrow().len(),
        1,
        "typing into the suggestion keeps it without asking"
    );
    assert!(ghost(&s).contains("les of the Lisbon"));
}

#[test]
fn prompt_autocomplete_takes_a_word_then_the_rest_and_enter_never_sends_the_ghost() {
    let rig = Complete::default();
    let mut s = rig.mount();
    typed(&mut s, "Compare weekly");
    step(&mut s, 200);
    key(&mut s, gui::NamedKey::ArrowRight, primary());
    assert_eq!(
        rig.taken.borrow().first().cloned(),
        Some((" sales".to_owned(), cmp::AcceptHow::Word))
    );
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(
        *rig.sent.borrow(),
        ["Compare weekly sales"],
        "what was typed or taken, not the ghost"
    );
    typed(&mut s, "Which titles");
    step(&mut s, 200);
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(rig.taken.borrow().len(), 2);
    assert!(ghost(&s).trim().is_empty(), "nothing left to show");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(
        rig.sent.borrow().last().map(String::as_str),
        Some("Which titles sold out in the Porto shop last weekend")
    );
}

#[test]
fn prompt_autocomplete_alt_brackets_cycle_and_escape_hides_then_stops() {
    let rig = Complete::default();
    let mut s = rig.mount();
    typed(&mut s, "Compare weekly");
    step(&mut s, 200);
    s.shortcut(']', gui::Modifiers::default().alt(true));
    s.settle().expect("settled");
    assert!(ghost(&s).contains("returns across all shops"), "{}", ghost(&s));
    assert!(text_in(&s, "prompt-autocomplete-hints").is_some_and(|t| t.contains("2 of 3")));
    s.shortcut('[', gui::Modifiers::default().alt(true));
    s.settle().expect("settled");
    assert!(ghost(&s).contains("sales of the Lisbon"));
    act(&mut s, || rig.status.get().expect("mounted").set(SendStatus::Streaming));
    assert!(ghost(&s).trim().is_empty(), "no ghost while a reply streams");
    act(&mut s, || rig.status.get().expect("mounted").set(SendStatus::Idle));
    press(&mut s, gui::NamedKey::Escape);
    assert!(ghost(&s).trim().is_empty(), "Escape hides it for this text");
    assert_eq!(rig.stops.get(), 0);
    act(&mut s, || rig.status.get().expect("mounted").set(SendStatus::Streaming));
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(rig.stops.get(), 1, "a second Escape stops the reply");
}

#[test]
fn prompt_autocomplete_shows_no_ghost_while_an_input_method_composes() {
    let rig = Complete::default();
    let mut s = rig.mount();
    typed(&mut s, "Compare weekly");
    step(&mut s, 200);
    assert!(!ghost(&s).trim().is_empty());
    let _ = s.compose("s");
    s.settle().expect("settled");
    assert!(ghost(&s).trim().is_empty());
    press(&mut s, gui::NamedKey::Tab);
    assert!(rig.taken.borrow().is_empty(), "Tab takes nothing while composing");
}

/// A template composer over the gallery's templates; records sends and the template changes.
#[derive(Clone, Default)]
struct Templates {
    sent: Rc<RefCell<Vec<cmp::TemplateSubmit>>>,
    changes: Rc<RefCell<Vec<Option<String>>>>,
}

impl Templates {
    fn mount(&self, template: Option<&'static str>) -> gui::Scenario {
        let rig = self.clone();
        mount_sized(720, 600, move || {
            let (sent, changes) = (rig.sent, rig.changes);
            gui::div()
                .padding_top(320.0)
                .padding_x(20.0)
                .child(cmp::template_composer(
                    cmp::TemplateComposerProps::default()
                        .templates(chatcn::gallery::composer::template_composer::templates())
                        .default_template(template.map(str::to_owned))
                        .default_values(vec![("customer".to_owned(), "Ines Barreto".to_owned())])
                        .on_submit(move |s| sent.borrow_mut().push(s))
                        .on_template_change(move |t| changes.borrow_mut().push(t)),
                ))
        })
    }
}

fn slots(s: &mut gui::Scenario) -> Vec<Heard> {
    heard(s).into_iter().filter(|h| h.role == "TextInput").collect()
}

#[test]
fn template_composer_lays_out_slots_named_by_label_in_a_group_named_by_the_template() {
    let rig = Templates::default();
    let mut s = rig.mount(Some("refund"));
    assert!(
        with_role(&mut s, "Group")
            .iter()
            .any(|g| g.label.as_deref() == Some("Double charge reply"))
    );
    let names: Vec<Option<String>> = slots(&mut s).into_iter().map(|h| h.label).collect();
    assert_eq!(
        names,
        [
            Some("Tone"),
            Some("Customer"),
            Some("Order number"),
            Some("Product"),
            Some("Days"),
            Some("Something back")
        ]
        .map(|n| n.map(str::to_owned)),
        "each slot once, in the sentence's order"
    );
    assert_eq!(
        text_in(&s, "template-composer-count").as_deref(),
        Some("3 of 6 filled"),
        "defaults are in"
    );
}

#[test]
fn template_composer_send_with_blanks_moves_to_the_first_and_names_the_rest_then_sends_once_filled() {
    let rig = Templates::default();
    let mut s = rig.mount(Some("refund"));
    click(&mut s, "send-button");
    assert!(rig.sent.borrow().is_empty(), "half a prompt is never sent");
    assert_eq!(
        text_in(&s, "template-composer-missing").as_deref(),
        Some("Fill in order number, product and something back to send")
    );
    type_text(&mut s, "HC-20817");
    press(&mut s, gui::NamedKey::Tab);
    type_text(&mut s, "the Guji");
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    type_text(&mut s, "free shipping");
    press(&mut s, gui::NamedKey::Enter);
    let sent = rig.sent.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent.first().map(|x| x.text.as_str()),
        Some(
            "Write a warm reply to Ines Barreto about order HC-20817. They were charged twice for the Guji. Confirm \
             the second charge is refunded within 3 to 5 business days and offer free shipping."
        )
    );
    assert_eq!(sent.first().and_then(|x| x.template.clone()).as_deref(), Some("refund"));
}

#[test]
fn template_composer_arrows_cross_slot_edges_and_backspace_in_an_empty_slot_goes_back() {
    let rig = Templates::default();
    let mut s = rig.mount(Some("bug"));
    click(&mut s, "send-button");
    // The only blank, Since, has focus; Backspace in it goes back to the slot before.
    type_text(&mut s, "x");
    press(&mut s, gui::NamedKey::Backspace);
    press(&mut s, gui::NamedKey::Backspace);
    type_text(&mut s, "!");
    press(&mut s, gui::NamedKey::ArrowRight);
    type_text(&mut s, "Tuesday");
    press(&mut s, gui::NamedKey::Enter);
    let sent = rig.sent.borrow();
    let text = sent.first().map(|x| x.text.clone()).unwrap_or_default();
    assert!(
        text.contains("for #support-eng!:") && text.contains("since Tuesday,"),
        "{text}"
    );
}

#[test]
fn template_composer_slash_in_the_empty_composer_opens_the_templates_and_edit_as_text_keeps_blanks() {
    let rig = Templates::default();
    let mut s = rig.mount(None);
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "/rel");
    assert!(has(&s, "slash-menu"));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(*rig.changes.borrow(), [Some("release".to_owned())]);
    assert!(has(&s, "template-composer-sentence"));
    click(&mut s, "template-composer-edit");
    assert!(!has(&s, "template-composer-sentence"));
    let area = with_role(&mut s, "MultilineTextInput");
    assert!(!area.is_empty(), "back to free text");
    press(&mut s, gui::NamedKey::Enter);
    let sent = rig.sent.borrow();
    assert_eq!(
        sent.first().map(|x| x.text.as_str()),
        Some(
            "Write a release note about [Feature] for [Audience]. Lead with what changes for them, then one sentence \
             on why we built it. Mention [Feature] by name only once."
        ),
        "the draft keeps blanks as [Label]"
    );
}

/// A prompt enhancer whose asks the test answers; records asks, reviews and sends.
#[derive(Clone, Default)]
struct Enhance {
    asks: Rc<RefCell<Vec<cmp::EnhanceRequest>>>,
    reviewed: Rc<RefCell<Vec<cmp::Reviewed>>>,
    sent: Rc<RefCell<Vec<String>>>,
}

impl Enhance {
    fn mount(&self, draft: &'static str) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let (asks, reviewed, sent) = (rig.asks, rig.reviewed, rig.sent);
            gui::div().padding(20.0).child(
                cmp::prompt_enhancer(
                    cmp::PromptEnhancerProps::default()
                        .prompt(cmp::PromptInputProps::default().on_submit(move |p| sent.borrow_mut().push(p.text)))
                        .on_enhance(move |r| asks.borrow_mut().push(r))
                        .on_reviewed(move |r| reviewed.borrow_mut().push(r)),
                )
                .default_value(draft),
            )
        })
    }

    fn answer(&self, s: &mut gui::Scenario, draft: &str) {
        let out = chatcn::gallery::composer::prompt_enhancer::rewrite(draft);
        let r = self.asks.borrow().last().cloned().expect("asked");
        act(s, move || r.answer(out.clone()));
    }
}

const BOARD: &str = "summarize the board deck and list risks";

/// Each change by name, and whether it is kept.
fn changes(s: &mut gui::Scenario) -> Vec<(String, bool)> {
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
    tree.nodes
        .iter()
        .filter(|(_, n)| n.role() == gui::Role::CheckBox)
        .map(|(_, n)| {
            (
                n.label().unwrap_or_default().to_owned(),
                n.toggled() == Some(gui::Toggled::True),
            )
        })
        .collect()
}

#[test]
fn prompt_enhancer_says_improving_after_300_ms_and_escape_cancels_the_ask() {
    let rig = Enhance::default();
    let mut s = rig.mount(BOARD);
    click(&mut s, "prompt-input-textarea");
    s.shortcut('i', primary());
    s.settle().expect("settled");
    assert_eq!(rig.asks.borrow().len(), 1, "Cmd/Ctrl+I asks once");
    assert_eq!(
        rig.asks.borrow().first().map(|r| r.text().to_owned()).as_deref(),
        Some(BOARD)
    );
    step(&mut s, 250);
    assert!(
        !text_in(&s, "prompt-enhancer-improve")
            .unwrap_or_default()
            .contains("Improving"),
        "quiet at first"
    );
    step(&mut s, 100);
    assert!(
        text_in(&s, "prompt-enhancer-improve")
            .unwrap_or_default()
            .contains("Improving")
    );
    assert!(
        text_in(&s, "prompt-enhancer-hints")
            .unwrap_or_default()
            .contains("Cancel")
    );
    press(&mut s, gui::NamedKey::Escape);
    assert!(
        rig.asks.borrow().first().is_some_and(|r| !r.is_current()),
        "Escape is the abort signal"
    );
    rig.answer(&mut s, BOARD);
    assert!(!has(&s, "prompt-enhancer-review"), "a late answer is dropped");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(*rig.sent.borrow(), [BOARD], "the draft stays as typed");
}

#[test]
fn prompt_enhancer_a_send_while_improving_drops_the_rewrite() {
    let rig = Enhance::default();
    let mut s = rig.mount(BOARD);
    click(&mut s, "prompt-input-textarea");
    s.shortcut('i', primary());
    s.settle().expect("settled");
    s.press(gui::NamedKey::Enter, primary());
    s.settle().expect("settled");
    assert_eq!(*rig.sent.borrow(), [BOARD], "the draft as it stands is sent");
    assert!(
        rig.asks.borrow().first().is_some_and(|r| !r.is_current()),
        "the send is the abort signal"
    );
    rig.answer(&mut s, BOARD);
    assert!(!has(&s, "prompt-enhancer-review"), "no review of a draft already sent");
}

#[test]
fn prompt_enhancer_a_short_draft_cannot_be_improved() {
    let rig = Enhance::default();
    let mut s = rig.mount("board deck");
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Improve prompt") && h.disabled)
    );
    click(&mut s, "prompt-input-textarea");
    s.shortcut('i', primary());
    s.settle().expect("settled");
    assert!(rig.asks.borrow().is_empty());
}

#[test]
fn prompt_enhancer_review_is_one_tab_stop_arrows_move_space_drops_and_enter_uses_once() {
    let rig = Enhance::default();
    let mut s = rig.mount(BOARD);
    click(&mut s, "prompt-enhancer-improve");
    rig.answer(&mut s, BOARD);
    assert!(has(&s, "prompt-enhancer-review"));
    let all = changes(&mut s);
    assert!(all.len() >= 3 && all.iter().all(|(_, kept)| *kept), "{all:?}");
    assert_eq!(all.first().map(|c| c.0.as_str()), Some("Change summarize to Summarize"));
    assert_eq!(
        active_option(&mut s).as_deref(),
        Some("Change summarize to Summarize"),
        "the review has focus"
    );
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(active_option(&mut s).as_deref(), all.get(1).map(|c| c.0.as_str()));
    press(&mut s, gui::NamedKey::Space);
    let now = changes(&mut s);
    assert_eq!(
        now.iter().filter(|c| c.1).count(),
        all.len() - 1,
        "Space drops the focused change"
    );
    assert!(!now.get(1).is_some_and(|c| c.1));
    assert_eq!(
        text_in(&s, "prompt-enhancer-kept"),
        Some(format!("{} of {} changes", all.len() - 1, all.len()))
    );
    let on_changes = s.read(gui::focus::focused);
    press(&mut s, gui::NamedKey::Tab);
    assert_ne!(
        s.read(gui::focus::focused),
        on_changes,
        "the changes are one stop: Tab leaves them"
    );
    key(&mut s, gui::NamedKey::Tab, gui::Modifiers::default().shift(true));
    assert_eq!(s.read(gui::focus::focused), on_changes, "and Shift+Tab comes back");
    press(&mut s, gui::NamedKey::Enter);
    let reviewed = rig.reviewed.borrow().clone();
    assert_eq!(reviewed.len(), 1, "used once");
    let used = reviewed.first().map(|r| r.text.clone()).unwrap_or_default();
    assert!(
        used.starts_with("Summarize the board deck"),
        "the dropped change keeps the draft's words: {used}"
    );
    assert!(used.ends_with("comes from."));
    assert!(!has(&s, "prompt-enhancer-review"));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(*rig.sent.borrow(), [used], "the draft has the result and focus");
}

#[test]
fn prompt_enhancer_escape_keeps_mine_and_undo_stands_for_six_seconds() {
    let rig = Enhance::default();
    let mut s = rig.mount(BOARD);
    click(&mut s, "prompt-enhancer-improve");
    rig.answer(&mut s, BOARD);
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "prompt-enhancer-review"));
    assert!(rig.reviewed.borrow().is_empty(), "Keep mine is not a use");
    click(&mut s, "prompt-enhancer-improve");
    assert_eq!(rig.asks.borrow().len(), 2);
    rig.answer(&mut s, BOARD);
    assert!(
        has(&s, "prompt-enhancer-review"),
        "a second ask after Keep mine reviews again"
    );
    click(&mut s, "prompt-enhancer-use");
    assert_eq!(rig.reviewed.borrow().len(), 1);
    assert!(has(&s, "prompt-enhancer-undo"));
    step(&mut s, 5_900);
    click(&mut s, "prompt-enhancer-undo");
    assert!(!has(&s, "prompt-enhancer-undo"));
    click(&mut s, "prompt-input-textarea");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(*rig.sent.borrow(), [BOARD], "Undo brings the draft back");
    type_text(&mut s, BOARD);
    click(&mut s, "prompt-enhancer-improve");
    rig.answer(&mut s, BOARD);
    click(&mut s, "prompt-enhancer-use");
    step(&mut s, 6_100);
    assert!(!has(&s, "prompt-enhancer-undo"), "Undo goes after six seconds");
}

#[test]
fn prompt_enhancer_a_failure_is_an_alert_with_try_again_and_no_changes_says_so() {
    let rig = Enhance::default();
    let mut s = rig.mount(BOARD);
    click(&mut s, "prompt-enhancer-improve");
    let r = rig.asks.borrow().last().cloned().expect("asked");
    act(&mut s, move || r.fail(""));
    assert!(with_role(&mut s, "Alert").iter().any(|_| true));
    assert!(
        text_in(&s, "prompt-enhancer-error")
            .unwrap_or_default()
            .contains("Check your connection")
    );
    click(&mut s, "prompt-enhancer-retry");
    assert_eq!(rig.asks.borrow().len(), 2, "Try again asks again");
    step(&mut s, 350);
    assert!(
        text_in(&s, "prompt-enhancer-improve")
            .unwrap_or_default()
            .contains("Improving"),
        "the wait outlives the alert that asked"
    );
    let r = rig.asks.borrow().last().cloned().expect("asked");
    act(&mut s, move || r.answer(BOARD));
    assert!(!has(&s, "prompt-enhancer-error"));
    assert!(!has(&s, "prompt-enhancer-review"));
    assert!(text_in(&s, "prompt-enhancer-notice").is_some_and(|t| t.contains("nothing to change")));
}

#[test]
fn prompt_enhancer_diff_groups_a_reworded_phrase_into_one_change_and_composes_kept_changes() {
    let d = cmp::diff_prompt("list risks today", "list the three biggest risks today");
    assert_eq!(d.changes.len(), 1, "{d:?}");
    assert_eq!(cmp::compose_prompt(&d, &[true]), "list the three biggest risks today");
    assert_eq!(cmp::compose_prompt(&d, &[false]), "list risks today");
    let d = cmp::diff_prompt("say sorry and tell them", "apologize and tell them");
    assert_eq!(
        d.changes.first().map(cmp::PromptChange::said).as_deref(),
        Some("Change say sorry to apologize")
    );
}
