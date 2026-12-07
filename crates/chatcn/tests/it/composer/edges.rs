//! Edges the first review found, each with the rest of its class: an edit applied where its words no longer are,
//! a chip moved by a guess from text, a send while an input method composes, a modified Enter taken by a menu, a
//! dismissal keyed by a byte offset, and an explicit file rule cut short.

use super::*;

use chatcn::composer::{
    ComposerFile, DefaultEdit, FileRules, InlineChipKind, InlineEditBoxProps, MentionItem, PromptInputHandle,
    PromptInputProps, RichPromptInputProps, inline_edit_box, prompt_input, rich_prompt_input, use_prompt_input,
    use_rich_prompt_input,
};

// ---- inline edit box: the session's range follows its words ----

/// An inline edit box over a model the test holds, opened in review on `start..end` with `green`.
fn reviewing(doc: &'static str, start: usize, end: usize) -> (gui::Scenario, Signal<String>) {
    let held: Rc<OnceCell<Signal<String>>> = Rc::default();
    let slot = held.clone();
    let s = mount(move || {
        let model = *slot.get_or_init(|| Signal::new(doc.to_owned()));
        inline_edit_box(
            InlineEditBoxProps::default().default_edit(Some(DefaultEdit::new(start, end).result(Some("green".into())))),
        )
        .model(model)
    });
    let model = *held.get().expect("mounted");
    (s, model)
}

#[test]
fn inline_edit_accept_lands_on_its_words_after_a_controlled_change_before_them() {
    let (mut s, model) = reviewing("red blue", 0, 3);
    act(&mut s, move || model.set("new red blue".to_owned()));
    let page = text_in(&s, "inline-edit-box-marked").unwrap_or_default();
    assert!(
        page.starts_with("new red"),
        "the session page shows the change: {page:?}"
    );
    click(&mut s, "inline-edit-box-accept");
    assert_eq!(s.read(move || model.get()), "new green blue");
}

#[test]
fn inline_edit_accept_keeps_a_controlled_change_after_its_words() {
    let (mut s, model) = reviewing("red blue", 0, 3);
    act(&mut s, move || model.set("red blue sky".to_owned()));
    click(&mut s, "inline-edit-box-accept");
    assert_eq!(s.read(move || model.get()), "green blue sky");
}

#[test]
fn inline_edit_session_ends_when_a_controlled_change_touches_its_words() {
    let (mut s, model) = reviewing("red blue", 0, 3);
    act(&mut s, move || model.set("rad blue".to_owned()));
    assert!(
        !has(&s, "inline-edit-box-accept"),
        "the edit no longer has its words: the session closes"
    );
    assert_eq!(s.read(move || model.get()), "rad blue", "and writes nothing");
}

// ---- rich prompt input: a known range moves the chips by position ----

/// A rich prompt input and its handle.
fn rich_with_handle() -> (gui::Scenario, cmp::RichPromptInputHandle) {
    let handle = Rc::new(OnceCell::new());
    let slot = handle.clone();
    let s = mount(move || {
        rich_prompt_input(RichPromptInputProps::default()).tools(move || {
            slot.get_or_init(|| use_rich_prompt_input().expect("rich handle"));
            gui::div()
        })
    });
    let h = *handle.get().expect("mounted");
    (s, h)
}

fn file(id: &str, path: &str) -> MentionItem {
    MentionItem::new(id, InlineChipKind::File, "file").value(Some(path.to_owned()))
}

#[test]
fn rich_a_mention_inserted_before_an_equal_chip_keeps_both_in_order() {
    let (mut s, h) = rich_with_handle();
    click(&mut s, "prompt-input-textarea");
    act(&mut s, move || h.insert_mention(file("old", "old/file")));
    assert_eq!(s.read(move || h.value().text), "@old/file ");
    for _ in 0..6 {
        press(&mut s, gui::NamedKey::ArrowLeft);
    }
    act(&mut s, move || h.insert_mention(file("new", "new/file")));
    assert_eq!(s.read(move || h.value().text), "@new/file @old/file ");
}

#[test]
fn rich_typing_before_a_chip_whose_text_it_repeats_keeps_the_chip() {
    let (mut s, h) = rich_with_handle();
    click(&mut s, "prompt-input-textarea");
    act(&mut s, move || h.insert_mention(file("old", "old/file")));
    for _ in 0..6 {
        press(&mut s, gui::NamedKey::ArrowLeft);
    }
    // `@file ` typed before the chip `@file `: the text alone cannot tell where it went; the caret can.
    type_text(&mut s, "@file ");
    let v = s.read(move || h.value());
    assert_eq!(v.text, "@file @old/file ");
    assert_eq!(v.mentions.len(), 1, "the chip is still a chip");
}

// ---- prompt input: no send while an input method composes, by any path ----

/// A prompt input holding `draft`, its handle and what it sent.
fn composing() -> (gui::Scenario, PromptInputHandle, Rc<RefCell<Vec<String>>>) {
    let sent: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = sent.clone();
    let handle = Rc::new(OnceCell::new());
    let slot = handle.clone();
    let mut s = mount(move || {
        prompt_input(PromptInputProps::default().on_submit(move |v| log.borrow_mut().push(v.text)))
            .default_value("draft")
            .tools(move || {
                slot.get_or_init(|| use_prompt_input().expect("prompt handle"));
                gui::div()
            })
    });
    click(&mut s, "prompt-input-textarea");
    let _ = s.compose("にほん");
    s.settle().expect("preedit");
    let h = handle.get().expect("mounted").clone();
    (s, h, sent)
}

#[test]
fn prompt_input_handle_does_not_send_during_preedit() {
    let (mut s, h, sent) = composing();
    act(&mut s, move || {
        assert!(h.field().edit.with_untracked(|e| e.preedit().is_some()));
        assert!(!h.submit(), "not sendable");
    });
    assert!(sent.borrow().is_empty());
}

#[test]
fn prompt_input_send_button_does_not_send_during_preedit() {
    let (mut s, h, sent) = composing();
    assert!(!s.read(move || h.can_submit()), "the button reads the same rule");
    click(&mut s, "send-button");
    assert!(sent.borrow().is_empty());
}

// ---- menus: only a plain Enter or Tab picks ----

fn rich_menu(changed: Rc<RefCell<String>>) -> gui::Scenario {
    mount(move || {
        gui::div().padding_top(300.0).child(rich_prompt_input(
            RichPromptInputProps::default()
                .mentions(vec![MentionItem::new("a", InlineChipKind::File, "file")])
                .on_value_change(move |v| *changed.borrow_mut() = v.text),
        ))
    })
}

#[test]
fn mention_menu_alt_enter_is_a_new_line_not_a_pick() {
    let changed: Rc<RefCell<String>> = Rc::default();
    let mut s = rich_menu(changed.clone());
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "@");
    assert!(has(&s, "mention-menu"));
    s.press(gui::NamedKey::Enter, gui::Modifiers::default().alt(true));
    s.settle().expect("settled");
    assert_eq!(*changed.borrow(), "@\n");
}

#[test]
fn mention_menu_control_tab_does_not_pick() {
    let changed: Rc<RefCell<String>> = Rc::default();
    let mut s = rich_menu(changed.clone());
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "@");
    s.press(gui::NamedKey::Tab, gui::Modifiers::default().control(true).alt(true));
    s.settle().expect("settled");
    assert_eq!(*changed.borrow(), "@", "a modified Tab is not a pick");
}

// ---- menus: a dismissal belongs to one trigger ----

#[test]
fn mention_menu_escape_does_not_close_the_next_trigger_at_the_same_byte() {
    let mut s = rich_menu(Rc::default());
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "@");
    assert!(has(&s, "mention-menu"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "mention-menu"));
    type_text(&mut s, "fi");
    assert!(!has(&s, "mention-menu"), "closed while that trigger lasts");
    for _ in 0..3 {
        press(&mut s, gui::NamedKey::Backspace);
    }
    type_text(&mut s, "@");
    assert!(has(&s, "mention-menu"), "a fresh @ after deleting the old one");
}

#[test]
fn gallery_mention_page_escape_does_not_close_the_next_trigger() {
    let page = chatcn::gallery::page("mention-menu").expect("the page");
    let mut s = mount_sized(960, 1_200, page.render);
    click(&mut s, "mention-menu-textarea");
    press(&mut s, gui::NamedKey::End);
    type_text(&mut s, "@");
    assert!(has(&s, "mention-menu"));
    press(&mut s, gui::NamedKey::Escape);
    press(&mut s, gui::NamedKey::Backspace);
    type_text(&mut s, "@");
    assert!(has(&s, "mention-menu"));
}

// ---- files: an explicit suffix is compared whole ----

#[test]
fn file_rules_compare_an_explicit_suffix_whole_and_without_case() {
    let (ok, refused) = FileRules::accept(".markdown,.tar.gz").sort(vec![
        ComposerFile::new("README.markdown", "text/markdown", 9),
        ComposerFile::new("NOTES.MARKDOWN", "text/markdown", 9),
        ComposerFile::new("site.tar.gz", "application/gzip", 9),
        ComposerFile::new("site.gz", "application/gzip", 9),
        ComposerFile::new(".markdown", "text/markdown", 9),
    ]);
    let names: Vec<&str> = ok.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["README.markdown", "NOTES.MARKDOWN", "site.tar.gz"]);
    assert_eq!(refused.len(), 2, "a bare suffix has no name, `.gz` is not `.tar.gz`");
}
