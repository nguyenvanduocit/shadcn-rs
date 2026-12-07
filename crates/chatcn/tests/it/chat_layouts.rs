//! Chat layouts, as a user meets them: each layout mounted over a host, driven by pointer and keys, with its chat
//! (messages, status, error) changed while it is mounted.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use chatcn::chat_layouts::*;
use chatcn::{ChatcnMessage, ChatcnPart, Role, StreamStatus};
use gui::component::once;
use gui::prelude::*;
use gui::{Modifiers, NamedKey, Signal};
use support::*;

/// What a callback heard, shared with the test.
type Log<T> = Rc<RefCell<Vec<T>>>;

/// The chat a rig drives: messages, status and error the test writes while mounted.
#[derive(Clone, Copy)]
struct Chat {
    messages: Signal<Vec<ChatcnMessage>>,
    status: Signal<StreamStatus>,
    error: Signal<Option<String>>,
}

impl Chat {
    fn new() -> Self {
        Self {
            messages: Signal::new(Vec::new()),
            status: Signal::new(StreamStatus::Ready),
            error: Signal::new(None),
        }
    }
}

/// `make(chat)` mounted in a `width`×`height` window; the chat is the first instance's (a cold rebuild runs the
/// closure again).
fn rig<E: IntoElement>(width: u32, height: u32, make: impl Fn(Chat) -> E + Clone + 'static) -> (gui::Scenario, Chat) {
    let slot: Rc<OnceCell<Chat>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(width, height, move || {
        once::component(move || {
            let chat = Chat::new();
            let chat = *slot.get_or_init(|| chat);
            gui::div()
                .position(Position::Relative)
                .width(pct(100.0))
                .height(pct(100.0))
                .child(make(chat))
        })
    });
    let chat = *keep.get().expect("mounted");
    (s, chat)
}

fn user(id: &str, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, Role::User).part(ChatcnPart::text(text))
}

fn reply(id: &str, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, Role::Assistant).part(ChatcnPart::text(text))
}

fn key(s: &mut gui::Scenario, key: NamedKey, m: Modifiers) {
    s.press(key, m);
    s.settle().expect("settled");
}

fn centre(s: &gui::Scenario, name: &str) -> (f32, f32) {
    let b = bounds(s, name).unwrap_or_else(|| panic_name(name));
    (b.x + b.width / 2.0, b.y + b.height / 2.0)
}

#[expect(clippy::panic, reason = "a missing node fails the test")]
fn panic_name(name: &str) -> gui::Bounds {
    panic!("a node named {name}")
}

// --- mini chat ---

fn mini(chat: Chat, sent: &Log<String>, corners: &Log<MiniChatCorner>) -> MiniChat {
    let (sent, corners) = (sent.clone(), corners.clone());
    mini_chat()
        .title("Harbourline assistant")
        .placement(LayoutPlacement::Contained)
        .messages(move || chat.messages.get())
        .status(move || chat.status.get())
        .error(move || chat.error.get())
        .on_send(move |t| sent.borrow_mut().push(t))
        .on_corner_change(move |c| corners.borrow_mut().push(c))
        .on_retry(|| {})
}

#[test]
fn mini_chat_pill_line_says_answering_then_the_answers_last_line() {
    let asked = vec![user("u", "When?")];
    assert_eq!(pill_line(&asked, true), None);
    let answered = vec![user("u", "When?"), reply("a", "First line.\nSecond line.\n")];
    assert_eq!(pill_line(&answered, false).as_deref(), Some("Second line."));
    assert_eq!(pill_line(&[], false).as_deref(), Some(""));
}

#[test]
fn mini_chat_sends_the_draft_on_enter() {
    let sent = Log::default();
    let s2 = sent.clone();
    let (mut s, _) = rig(900, 600, move |chat| mini(chat, &s2, &Log::default()));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "When does it clear?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().as_slice(), ["When does it clear?".to_owned()]);
}

#[test]
fn mini_chat_escape_shrinks_to_the_pill_and_enter_opens_with_focus_in_the_input() {
    let sent = Log::default();
    let s2 = sent.clone();
    let (mut s, chat) = rig(900, 600, move |chat| mini(chat, &s2, &Log::default()));
    click(&mut s, "prompt-input-textarea");
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "mini-chat"), "the window shrank");
    assert!(has(&s, "mini-chat-pill"));
    // The pill has focus: Enter on it opens the window, and focus is back in the input.
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "mini-chat"));
    type_text(&mut s, "Hi");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().as_slice(), ["Hi".to_owned()]);
    let pill = with_role(&mut s, "Button");
    assert!(
        pill.iter()
            .all(|b| b.label.as_deref() != Some("Open Harbourline assistant"))
    );
    let _ = chat;
}

#[test]
fn mini_chat_pill_follows_the_answer_as_it_arrives() {
    let (mut s, chat) = rig(900, 600, move |chat| {
        mini(chat, &Log::default(), &Log::default()).default_collapsed(true)
    });
    act(&mut s, || {
        chat.messages.set(vec![user("u", "When?")]);
        chat.status.set(StreamStatus::Submitted);
    });
    assert_eq!(text_in(&s, "mini-chat-pill-text").as_deref(), Some("Answering"));
    act(&mut s, || {
        chat.messages.set(vec![
            user("u", "When?"),
            reply("a", "Tomorrow.\nOn Saturday in Gdansk."),
        ]);
        chat.status.set(StreamStatus::Streaming);
    });
    assert_eq!(
        text_in(&s, "mini-chat-pill-text").as_deref(),
        Some("On Saturday in Gdansk.")
    );
    let names: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|b| b.label)
        .collect();
    assert!(names.iter().any(|n| n == "Open Harbourline assistant"), "{names:?}");
}

#[test]
fn mini_chat_arrow_keys_on_the_bar_move_it_between_corners() {
    let corners = Log::default();
    let c2 = corners.clone();
    let (mut s, _) = rig(900, 600, move |chat| mini(chat, &Log::default(), &c2));
    let before = bounds(&s, "mini-chat-frame").expect("the window");
    assert!(before.x > 400.0 && before.y > 100.0, "bottom end: {before:?}");
    click(&mut s, "mini-chat-bar");
    key(&mut s, NamedKey::ArrowUp, Modifiers::default());
    step(&mut s, 400);
    let up = bounds(&s, "mini-chat-frame").expect("the window");
    assert!(up.y < before.y, "moved up: {up:?}");
    key(&mut s, NamedKey::ArrowLeft, Modifiers::default());
    step(&mut s, 400);
    let left = bounds(&s, "mini-chat-frame").expect("the window");
    assert!(left.x < 100.0, "moved to the start: {left:?}");
    // A key toward a side it is already on does nothing.
    key(&mut s, NamedKey::ArrowLeft, Modifiers::default());
    assert_eq!(
        corners.borrow().as_slice(),
        [MiniChatCorner::TopEnd, MiniChatCorner::TopStart]
    );
}

#[test]
fn mini_chat_dropped_after_a_drag_lands_in_the_nearest_corner() {
    let corners = Log::default();
    let c2 = corners.clone();
    let (mut s, _) = rig(900, 600, move |chat| mini(chat, &Log::default(), &c2));
    let from = centre(&s, "mini-chat-bar");
    s.drag(from, (from.0 - 500.0, from.1 - 300.0));
    s.settle().expect("settled");
    step(&mut s, 400);
    assert_eq!(corners.borrow().as_slice(), [MiniChatCorner::TopStart]);
    let b = bounds(&s, "mini-chat-frame").expect("the window");
    assert!(b.x < 100.0 && b.y < 100.0, "{b:?}");
}

#[test]
fn mini_chat_keeps_its_composer_inside_a_small_host() {
    let (s, _) = rig(280, 310, |_| mini_chat().placement(LayoutPlacement::Contained));
    let input = bounds(&s, "prompt-input-textarea").expect("composer");
    assert!(input.x >= 0.0 && input.y >= 0.0, "{input:?}");
    assert!(
        input.x + input.width <= 280.0 && input.y + input.height <= 310.0,
        "{input:?}"
    );
}

#[test]
fn mini_chat_fixed_uses_the_viewport_inside_a_small_parent() {
    let view = |placement| {
        gui::div().child(
            gui::div()
                .position(Position::Relative)
                .width(280.0)
                .height(310.0)
                .child(mini_chat().placement(placement)),
        )
    };
    let fixed = mount_sized(900, 600, move || view(LayoutPlacement::Fixed));
    let contained = mount_sized(900, 600, move || view(LayoutPlacement::Contained));
    let viewport = bounds(&fixed, "mini-chat-frame").expect("fixed frame");
    let parent = bounds(&contained, "mini-chat-frame").expect("contained frame");
    assert!(
        viewport.x > 500.0 && parent.x + parent.width <= 280.0,
        "{viewport:?} {parent:?}"
    );
}

fn branches() -> Vec<BranchNode> {
    vec![
        BranchNode::new("question", Role::User, "Where should the cache live?"),
        BranchNode::new("answer", Role::Assistant, "Use a small shared cache.").parent("question"),
        BranchNode::new("follow-up", Role::User, "How is an entry invalidated?").parent("answer"),
        BranchNode::new("old", Role::Assistant, "Expire entries after one hour.").parent("follow-up"),
        BranchNode::new("new", Role::Assistant, "Version the key when the schema changes.").parent("follow-up"),
    ]
}

#[test]
fn tree_chat_opens_newest_descendant_and_switches_versions() {
    let (mut s, _) = rig(900, 550, |_| {
        tree_chat().nodes(branches()).default_value(Some("answer".into()))
    });
    assert!(shows(&s, "Version the key when the schema changes."));
    assert!(!shows(&s, "Expire entries after one hour."));
    click(&mut s, "tree-chat-previous");
    assert!(shows(&s, "Expire entries after one hour."));
    assert!(!shows(&s, "Version the key when the schema changes."));
}

fn branch_bounds(s: &gui::Scenario, name: &str, index: usize) -> gui::Bounds {
    s.last()
        .nodes
        .iter()
        .filter(|node| node.name == Some(name))
        .nth(index)
        .expect("branch node")
        .bounds(gui::inspect::OUTSIDE)
}

#[test]
fn tree_chat_map_arrows_preview_and_activate_a_sibling() {
    let (mut s, _) = rig(900, 550, |_| tree_chat().nodes(branches()).composer(false));
    let b = branch_bounds(&s, "tree-chat-node", 4);
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
    press(&mut s, NamedKey::ArrowLeft);
    assert!(has(&s, "tree-chat-preview"));
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Expire entries after one hour."));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "tree-chat-preview"));
    assert!(!has(&s, "prompt-input-textarea"));
}

#[test]
fn tree_chat_branch_button_submits_the_explicit_target() {
    let log = Log::default();
    let received = log.clone();
    let (mut s, _) = rig(900, 650, move |_| {
        let received = received.clone();
        tree_chat()
            .nodes(branches())
            .on_send(move |send| received.borrow_mut().push(send))
    });
    click(&mut s, "tree-chat-branch");
    type_text(&mut s, "What can we measure?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        log.borrow().as_slice(),
        [BranchSend {
            text: "What can we measure?".into(),
            parent_id: Some("answer".into())
        }]
    );
}

#[test]
fn canvas_chat_failed_answer_retries_at_the_questions_parent() {
    let log = Log::default();
    let received = log.clone();
    let (mut s, _) = rig(900, 550, move |_| {
        let received = received.clone();
        let mut nodes = branches();
        if let Some(node) = nodes.last_mut() {
            node.status = BranchStatus::Failed;
            node.error = Some("The request expired.".into());
        }
        canvas_chat()
            .nodes(nodes)
            .on_send(move |send| received.borrow_mut().push(send))
    });
    assert!(text_in(&s, "canvas-chat-branch-target").is_some_and(|text| text.starts_with("Another take on")));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Can we try that again?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        log.borrow().as_slice(),
        [BranchSend {
            text: "Can we try that again?".into(),
            parent_id: Some("answer".into())
        }]
    );
}

#[test]
fn canvas_chat_reports_drag_and_nudge_in_canvas_coordinates() {
    let log = Log::default();
    let received = log.clone();
    let (mut s, _) = rig(900, 520, move |_| {
        let received = received.clone();
        canvas_chat()
            .nodes(branches())
            .on_node_move(move |id, point| received.borrow_mut().push((id, point)))
    });
    click(&mut s, "canvas-chat-node");
    key(&mut s, NamedKey::ArrowRight, Modifiers::default().shift(true));
    let from = centre(&s, "canvas-chat-node");
    s.drag(from, (from.0 + 40.0, from.1 + 26.0));
    s.settle().expect("settled");
    let log = log.borrow();
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(
        log.first().map(|(id, point)| (id.as_str(), point.x)),
        Some(("question", -136.0))
    );
    assert!(
        log.last()
            .is_some_and(|(id, point)| id == "question" && point.x > -160.0 && point.y > 0.0)
    );
}

#[test]
fn canvas_chat_fit_exposes_both_branches_and_hides_the_minimap_when_narrow() {
    let (mut s, _) = rig(500, 520, |_| canvas_chat().nodes(branches()).composer(false));
    assert!(!has(&s, "canvas-chat-minimap"));
    let initial = branch_bounds(&s, "canvas-chat-node", 3).width;
    click(&mut s, "canvas-chat-fit");
    step(&mut s, 140);
    let mid = branch_bounds(&s, "canvas-chat-node", 3).width;
    step(&mut s, 160);
    let first = branch_bounds(&s, "canvas-chat-node", 3);
    let second = branch_bounds(&s, "canvas-chat-node", 4);
    assert!(
        first.width < mid && mid < initial,
        "{} < {mid} < {initial}",
        first.width
    );
    assert!(
        first.x >= 0.0 && second.x > first.x && second.x + second.width <= 500.0,
        "{first:?} {second:?}"
    );
    assert!(!has(&s, "prompt-input-textarea"));
}

#[test]
fn canvas_chat_animates_an_arriving_branch_from_its_parent() {
    let saved = Rc::new(OnceCell::new());
    let slot = saved.clone();
    let (mut s, _) = rig(900, 550, move |_| {
        let mut parent = BranchNode::new("parent", Role::Assistant, "Use a cache.");
        parent.y = Some(30.0);
        let nodes = Signal::new(vec![parent]);
        let nodes = *slot.get_or_init(|| nodes);
        canvas_chat().composer(false).nodes(move || nodes.get())
    });
    let nodes = *saved.get().expect("nodes");
    let parent = branch_bounds(&s, "canvas-chat-node", 0).y;
    act(&mut s, || {
        let mut child = BranchNode::new("child", Role::User, "Which cache?").parent("parent");
        child.y = Some(200.0);
        nodes.update(|nodes| nodes.push(child));
    });
    let start = branch_bounds(&s, "canvas-chat-node", 1).y;
    step(&mut s, 120);
    let middle = branch_bounds(&s, "canvas-chat-node", 1).y;
    step(&mut s, 180);
    let end = branch_bounds(&s, "canvas-chat-node", 1).y;
    assert!((start - parent).abs() < 1.0, "{start} vs {parent}");
    assert!(start < middle && middle < end, "{start} < {middle} < {end}");
    assert!((end - parent - 170.0).abs() < 1.0, "{end} vs {parent}");
}

#[test]
fn mini_chat_a_failed_answer_offers_try_again_while_mounted() {
    let retried = Rc::new(std::cell::Cell::new(0));
    let r2 = retried.clone();
    let (mut s, chat) = rig(900, 600, move |chat| {
        let r2 = r2.clone();
        mini_chat()
            .placement(LayoutPlacement::Contained)
            .messages(move || chat.messages.get())
            .status(move || chat.status.get())
            .error(move || chat.error.get())
            .on_retry(move || r2.set(r2.get() + 1))
    });
    assert!(!has(&s, "mini-chat-error"));
    act(&mut s, || {
        chat.messages.set(vec![user("u", "When?")]);
        chat.status.set(StreamStatus::Error);
        chat.error.set(Some("Could not reach the shipment service.".to_owned()));
    });
    assert!(shows(&s, "Could not reach the shipment service."));
    click(&mut s, "mini-chat-retry");
    assert_eq!(retried.get(), 1);
    act(&mut s, || chat.status.set(StreamStatus::Ready));
    assert!(!has(&s, "mini-chat-error"));
}

// --- launcher widget ---

fn launcher(chat: Chat, sent: &Log<String>) -> LauncherWidget {
    let sent = sent.clone();
    launcher_widget()
        .title("Saltmarsh")
        .placement(LayoutPlacement::Contained)
        .suggestions(vec!["Which plan includes payroll?".to_owned()])
        .messages(move || chat.messages.get())
        .status(move || chat.status.get())
        .error(move || chat.error.get())
        .on_send(move |t| sent.borrow_mut().push(t))
}

#[test]
fn launcher_widget_names_its_launcher_with_the_unread_count_in_words() {
    let l = LauncherWidgetLabels::default();
    assert_eq!(launcher_label(&l, false, 0), "Open chat");
    assert_eq!(launcher_label(&l, false, 1), "Open chat, 1 unread reply");
    assert_eq!(launcher_label(&l, false, 3), "Open chat, 3 unread replies");
    assert_eq!(launcher_label(&l, true, 3), "Close chat");
}

#[test]
fn launcher_widget_opens_with_focus_in_the_input_and_escape_returns_to_the_launcher() {
    let sent = Log::default();
    let s2 = sent.clone();
    let (mut s, _) = rig(900, 600, move |chat| launcher(chat, &s2).unread(2));
    assert!(
        !has(&s, "launcher-widget-panel"),
        "closed, the panel is not there to land in"
    );
    assert!(has(&s, "launcher-widget-unread"));
    let expanded: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter(|b| b.label.as_deref() == Some("Open chat, 2 unread replies"))
        .collect();
    assert_eq!(expanded.len(), 1);
    assert_eq!(expanded.first().and_then(|b| b.expanded), Some(false));
    click(&mut s, "launcher-widget-launcher");
    assert!(has(&s, "launcher-widget-panel"));
    type_text(&mut s, "Do you invoice in GBP?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().as_slice(), ["Do you invoice in GBP?".to_owned()]);
    press(&mut s, NamedKey::Escape);
    step(&mut s, 400);
    assert!(!has(&s, "launcher-widget-panel"));
    // Focus is back on the launcher: Enter opens the panel again.
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "launcher-widget-panel"));
}

#[test]
fn launcher_widget_a_starter_sends_once_until_the_status_moves() {
    let sent = Log::default();
    let s2 = sent.clone();
    let (mut s, chat) = rig(900, 600, move |chat| launcher(chat, &s2).default_open(true));
    click(&mut s, "suggestion");
    click(&mut s, "suggestion");
    assert_eq!(
        sent.borrow().len(),
        1,
        "a second press before the status moves is not a second send"
    );
    act(&mut s, || {
        chat.messages.set(vec![user("u", "Which plan includes payroll?")]);
        chat.status.set(StreamStatus::Submitted);
    });
    act(&mut s, || {
        chat.messages.set(Vec::new());
        chat.status.set(StreamStatus::Ready);
    });
    click(&mut s, "suggestion");
    assert_eq!(sent.borrow().len(), 2);
}

#[test]
fn launcher_widget_greeting_dismissed_stays_away_until_a_new_greeting() {
    let dismissed = Rc::new(std::cell::Cell::new(0));
    let d2 = dismissed.clone();
    let slot: Rc<OnceCell<Signal<Option<String>>>> = Rc::default();
    let keep = slot.clone();
    let (mut s, _) = rig(900, 600, move |chat| {
        let g = *slot.get_or_init(|| Signal::new(Some("Choosing a plan?".to_owned())));
        let d2 = d2.clone();
        launcher(chat, &Log::default())
            .greeting(move || g.get())
            .on_greeting_dismiss(move || d2.set(d2.get() + 1))
    });
    let greeting = *keep.get().expect("mounted");
    assert!(shows(&s, "Choosing a plan?"));
    click(&mut s, "launcher-widget-dismiss");
    assert_eq!(dismissed.get(), 1);
    assert!(!has(&s, "launcher-widget-greeting"));
    act(&mut s, || {
        greeting.set(Some("Payroll is in Studio and Team.".to_owned()))
    });
    assert!(has(&s, "launcher-widget-greeting"));
}

#[test]
fn launcher_widget_opens_as_a_full_sheet_on_a_narrow_host() {
    let (mut s, _) = rig(400, 600, move |chat| launcher(chat, &Log::default()).default_open(true));
    step(&mut s, 400);
    let panel = bounds(&s, "launcher-widget-panel").expect("the panel");
    assert!(panel.width >= 399.0 && panel.height >= 599.0, "{panel:?}");
}

// --- ask popover ---

fn asking(asked: &Log<(String, String)>) -> (gui::Scenario, gui::TextField, Chat) {
    let slot: Rc<OnceCell<(gui::TextField, Chat)>> = Rc::default();
    let keep = slot.clone();
    let asked = asked.clone();
    let s = mount_sized(800, 600, move || {
        once::component(move || {
            let (field, chat) =
                *slot.get_or_init(|| (gui::TextField::new("Receipts are kept for seven years."), Chat::new()));
            ask_popover(
                gui::text_input(&field)
                    .multiline()
                    .read_only(true)
                    .named("ap-text")
                    .width(400.0),
            )
            .target(field)
            .messages(move || chat.messages.get())
            .status(move || chat.status.get())
            .on_ask(move |q, quote| asked.borrow_mut().push((q, quote)))
            .on_promote(|_| {})
        })
    });
    let (field, chat) = *keep.get().expect("mounted");
    (s, field, chat)
}

fn select_chars(s: &mut gui::Scenario, name: &str, chars: usize) {
    click(s, name);
    press(s, NamedKey::Home);
    let shift = Modifiers::default().shift(true);
    for _ in 0..chars {
        s.press(NamedKey::ArrowRight, shift);
    }
    s.settle().expect("settled");
}

#[test]
fn ask_popover_offers_ask_for_a_selection_of_min_length_and_asks_with_the_quote() {
    let asked = Log::default();
    let (mut s, _, _) = asking(&asked);
    select_chars(&mut s, "ap-text", 2);
    assert!(!has(&s, "ask-popover-ask"), "two characters are too short");
    select_chars(&mut s, "ap-text", 8);
    assert!(has(&s, "ask-popover-ask"));
    // Tab moves from the text to Ask.
    key(&mut s, NamedKey::Tab, Modifiers::default());
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "ask-popover"));
    assert_eq!(text_in(&s, "ask-popover-quote").as_deref(), Some("Receipts"));
    let dialogs: Vec<_> = with_role(&mut s, "Dialog")
        .into_iter()
        .filter_map(|d| d.label)
        .collect();
    assert_eq!(dialogs, ["Receipts".to_owned()]);
    type_text(&mut s, "How long exactly?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        asked.borrow().as_slice(),
        [("How long exactly?".to_owned(), "Receipts".to_owned())]
    );
}

#[test]
fn ask_popover_promotes_after_an_answer_and_escape_closes_it() {
    let asked = Log::default();
    let (mut s, _, chat) = asking(&asked);
    select_chars(&mut s, "ap-text", 8);
    click(&mut s, "ask-popover-ask");
    assert!(!has(&s, "ask-popover-promote"), "nothing to promote before an answer");
    act(&mut s, || {
        chat.messages
            .set(vec![user("u", "How long?"), reply("a", "Seven years.")]);
        chat.status.set(StreamStatus::Streaming);
    });
    // A click outside never cuts off an answer still arriving.
    s.click(700.0, 560.0);
    s.settle().expect("settled");
    assert!(has(&s, "ask-popover"));
    act(&mut s, || chat.status.set(StreamStatus::Ready));
    assert!(has(&s, "ask-popover-promote"));
    click(&mut s, "prompt-input-textarea");
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "ask-popover"));
}

// --- focus chat ---

fn focus(chat: Chat, quiet: &Log<bool>) -> FocusChat {
    let quiet = quiet.clone();
    focus_chat()
        .header(|| gui::div().named("fc-header").height(30.0).child("Draft"))
        .sidebar(|| gui::div().named("fc-sidebar").width(120.0).child("Chats"))
        .messages(move || chat.messages.get())
        .status(move || chat.status.get())
        .on_quiet_change(move |q| quiet.borrow_mut().push(q))
}

fn opacity_of(s: &gui::Scenario, name: &str) -> f32 {
    s.last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .map_or(f32::NAN, |n| n.look.opacity)
}

#[test]
fn focus_chat_goes_quiet_a_moment_after_typing_and_escape_brings_the_chrome_back() {
    let quiet = Log::default();
    let q2 = quiet.clone();
    let (mut s, chat) = rig(900, 600, move |chat| focus(chat, &q2));
    act(&mut s, || {
        chat.messages
            .set(vec![user("u1", "First"), reply("a1", "One"), user("u2", "Second")])
    });
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Draft");
    step(&mut s, 300);
    assert!(quiet.borrow().is_empty(), "not yet: a moment after typing");
    step(&mut s, 600);
    assert_eq!(quiet.borrow().as_slice(), [true]);
    step(&mut s, 600);
    assert!(opacity_of(&s, "focus-chat-header") < 0.01);
    let hidden: Vec<_> = heard(&mut s)
        .into_iter()
        .filter(|h| h.label.as_deref() == Some("Draft"))
        .collect();
    assert!(hidden.iter().all(|h| h.hidden), "faded chrome is hidden from readers");
    press(&mut s, NamedKey::Escape);
    step(&mut s, 300);
    assert_eq!(quiet.borrow().as_slice(), [true, false]);
    assert!(opacity_of(&s, "focus-chat-header") > 0.99);
}

#[test]
fn focus_chat_steps_back_only_the_turns_before_the_latest_question() {
    let msgs = [
        user("u1", "First"),
        reply("a1", "One"),
        user("u2", "Second"),
        reply("a2", "Two"),
    ];
    assert_eq!(turns_before_latest_question(&msgs), ["u1".to_owned(), "a1".to_owned()]);
    assert!(turns_before_latest_question(&[]).is_empty());
}

#[test]
fn focus_chat_a_real_pointer_movement_ends_quiet_but_jitter_does_not() {
    let quiet = Log::default();
    let q2 = quiet.clone();
    let (mut s, _) = rig(900, 600, move |chat| focus(chat, &q2).default_quiet(true));
    s.hover(400.0, 300.0);
    s.hover(404.0, 302.0);
    s.settle().expect("settled");
    assert!(quiet.borrow().is_empty(), "a resting hand's jitter");
    s.hover(440.0, 330.0);
    s.settle().expect("settled");
    assert_eq!(quiet.borrow().as_slice(), [false]);
}

// --- threaded chat ---

fn threaded(
    open: &Log<Option<String>>,
    replies: &Log<(String, String)>,
) -> impl Fn(Chat) -> ThreadedChat + Clone + use<> {
    let (open, replies) = (open.clone(), replies.clone());
    move |chat: Chat| {
        let (open, replies) = (open.clone(), replies.clone());
        let mut t = Threads::new();
        t.insert(
            "a1".to_owned(),
            vec![user("t1", "By train?"), reply("t2", "Yes, 40 minutes.")],
        );
        threaded_chat()
            .messages(vec![
                user("u1", "Plan the offsite."),
                reply("a1", "Three days in Alfama."),
                reply("a2", "Or Porto."),
            ])
            .threads(t)
            .thread_status(move || chat.status.get())
            .on_open_thread_change(move |o| open.borrow_mut().push(o))
            .on_reply(move |id, t| replies.borrow_mut().push((id, t)))
    }
}

#[test]
fn threaded_chat_shows_the_reply_count_in_words_and_the_last_reply() {
    let (open, replies) = (Log::default(), Log::default());
    let (mut s, _) = rig(1000, 600, threaded(&open, &replies));
    assert_eq!(text_in(&s, "threaded-chat-link-count").as_deref(), Some("2 replies"));
    assert_eq!(
        text_in(&s, "threaded-chat-link-last").as_deref(),
        Some("Yes, 40 minutes.")
    );
    let buttons: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|b| b.label)
        .collect();
    assert!(buttons.iter().any(|b| b == "Reply in thread"), "{buttons:?}");
}

#[test]
fn threaded_chat_opens_a_thread_replies_in_it_and_escape_returns_to_its_button() {
    let (open, replies) = (Log::default(), Log::default());
    let (mut s, _) = rig(1000, 600, threaded(&open, &replies));
    click(&mut s, "threaded-chat-link");
    assert_eq!(open.borrow().as_slice(), [Some("a1".to_owned())]);
    assert!(has(&s, "threaded-chat-panel"));
    assert_eq!(
        text_in(&s, "threaded-chat-parent").as_deref(),
        Some("Three days in Alfama.")
    );
    type_text(&mut s, "And back?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(replies.borrow().as_slice(), [("a1".to_owned(), "And back?".to_owned())]);
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "threaded-chat-panel"));
    // Focus is back on the button that opened it.
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "threaded-chat-panel"));
}

#[test]
fn threaded_chat_takes_the_whole_view_on_a_narrow_host_and_the_conversation_is_inert() {
    let (open, replies) = (Log::default(), Log::default());
    let make = threaded(&open, &replies);
    let (mut s, _) = rig(600, 600, move |chat| {
        make(chat).default_open_thread(Some("a1".to_owned()))
    });
    step(&mut s, 300);
    let panel = bounds(&s, "threaded-chat-panel").expect("the thread");
    assert!(panel.width >= 599.0, "{panel:?}");
    assert!(has(&s, "threaded-chat-back"));
    click(&mut s, "threaded-chat-back");
    assert!(!has(&s, "threaded-chat-panel"));
}

// --- split threads ---

fn split_rig(sent: &Log<(Vec<String>, String)>) -> (gui::Scenario, Signal<Vec<SplitPane>>, Log<String>) {
    let slot: Rc<OnceCell<Signal<Vec<SplitPane>>>> = Rc::default();
    let keep = slot.clone();
    let sent = sent.clone();
    let drafts: Log<String> = Log::default();
    let d2 = drafts.clone();
    let s = mount_sized(1000, 600, move || {
        once::component(move || {
            let panes = *slot.get_or_init(|| {
                Signal::new(vec![
                    SplitPane::new("a", "Prompt A").messages(vec![user("a-u", "Q"), reply("a-a", "Short.")]),
                    SplitPane::new("b", "Prompt B").messages(vec![user("b-u", "Q"), reply("b-a", "Long.")]),
                ])
            });
            let sent = sent.clone();
            split_threads(move || panes.get())
                .on_send(move |ids, t| sent.borrow_mut().push((ids, t)))
                .on_value_change(move |t| d2.borrow_mut().push(t))
                .on_reorder(move |order| panes.update(|p| p.sort_by_key(|x| order.iter().position(|o| *o == x.id))))
        })
    });
    let panes = *keep.get().expect("mounted");
    (s, panes, drafts)
}

#[test]
fn split_threads_sends_to_both_or_to_the_side_chosen_by_arrow_keys() {
    let sent = Log::default();
    let (mut s, panes, drafts) = split_rig(&sent);
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Again");
    press(&mut s, NamedKey::Enter);
    type_text(&mut s, "Twice");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().len(), 1, "nothing more is sent until a side moves");
    assert_eq!(
        drafts.borrow().last().map(String::as_str),
        Some("Twice"),
        "a refused send keeps the draft"
    );
    act(&mut s, || {
        panes.update(|p| {
            p.iter_mut()
                .for_each(|x| x.messages.push(user(&format!("{}-2", x.id), "Again")))
        })
    });
    press(&mut s, NamedKey::Backspace);
    for _ in 0..4 {
        press(&mut s, NamedKey::Backspace);
    }
    click(&mut s, "split-threads-to-both");
    key(&mut s, NamedKey::ArrowRight, Modifiers::default());
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Only A");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        sent.borrow().as_slice(),
        [
            (vec!["a".to_owned(), "b".to_owned()], "Again".to_owned()),
            (vec!["a".to_owned()], "Only A".to_owned()),
        ]
    );
}

#[test]
fn split_threads_swap_keeps_each_side_by_id() {
    let sent = Log::default();
    let (mut s, _, _) = split_rig(&sent);
    let before = bounds(&s, "split-threads-title").expect("a title");
    let first = text_in(&s, "split-threads-title");
    click(&mut s, "split-threads-swap");
    step(&mut s, 300);
    assert_ne!(text_in(&s, "split-threads-title"), first, "the sides swapped");
    assert!(bounds(&s, "split-threads-title").is_some_and(|b| (b.x - before.x).abs() < 1.0));
}

#[test]
fn split_threads_a_chosen_side_that_leaves_falls_back_to_both() {
    let sent = Log::default();
    let (mut s, panes, _) = split_rig(&sent);
    click(&mut s, "split-threads-to-both");
    key(&mut s, NamedKey::ArrowLeft, Modifiers::default());
    act(&mut s, || panes.update(|p| p.retain(|x| x.id != "b")));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Hi");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().as_slice(), [(vec!["a".to_owned()], "Hi".to_owned())]);
}

#[test]
fn split_threads_targets_only_shown_sides() {
    let panes = [SplitPane::new("a", "A"), SplitPane::new("b", "B")];
    assert_eq!(send_targets(&panes, &SendTo::Both), ["a".to_owned(), "b".to_owned()]);
    assert_eq!(send_targets(&panes, &SendTo::One("b".to_owned())), ["b".to_owned()]);
    assert!(send_targets(&panes, &SendTo::One("c".to_owned())).is_empty());
}

// --- agent timeline layout ---

fn tl_at(minutes: u64) -> std::time::SystemTime {
    // 3 Nov 2026 21:00 UTC.
    std::time::SystemTime::UNIX_EPOCH
        .checked_add(std::time::Duration::from_secs(
            1_793_739_600_u64.saturating_add(minutes.saturating_mul(60)),
        ))
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
}

#[test]
fn agent_timeline_marks_long_gaps_and_new_days_in_its_zone() {
    let utc = chatcn::composer::ScheduleZone::fixed("UTC", 0);
    let events = vec![
        TimelineEvent::new("a", tl_at(0), TimelineKind::Milestone, "Start"),
        TimelineEvent::new("b", tl_at(10), TimelineKind::Tool, "Export"),
        TimelineEvent::new("c", tl_at(10 + 9 * 60), TimelineKind::Wait, "Approve?"),
    ];
    let rows = timeline_rows(&events, std::time::Duration::from_secs(20 * 60), &utc, true);
    let gaps: Vec<_> = rows.iter().map(|r| r.gap.map(format_gap)).collect();
    assert_eq!(gaps, [None, None, Some("9 h".to_owned())]);
    let days: Vec<_> = rows.iter().map(|r| r.day.clone()).collect();
    assert_eq!(days, [Some("Tue 3 Nov".to_owned()), None, Some("Wed 4 Nov".to_owned())]);
    assert_eq!(rows.iter().map(|r| r.live).collect::<Vec<_>>(), [false, false, true]);
    // In Berlin the run starts on the 3rd at 22:00 and the wait lands on the 4th at 07:10.
    let berlin = chatcn::composer::ScheduleZone::eu("Europe/Berlin", 60);
    assert_eq!(time_label(&berlin, tl_at(0)), "22:00");
    assert_eq!(format_gap(std::time::Duration::from_secs(200 * 60)), "3 h 20 min");
}

#[test]
fn agent_timeline_uses_the_locale_with_its_configured_zone() {
    let (s, _) = rig(800, 600, |_| {
        agent_timeline_layout(vec![TimelineEvent::new(
            "a",
            tl_at(0),
            TimelineKind::Milestone,
            "Start",
        )])
        .time_zone(chatcn::composer::ScheduleZone::fixed("UTC+01", 60))
        .locale(|zone, at| {
            let time = time_label(zone, at);
            TimelineTimestamp {
                day: "3 novembre".into(),
                accessible: format!("3 novembre 2026 à {time}"),
                time,
            }
        })
    });
    assert!(shows(&s, "3 novembre"));
    assert!(shows(&s, "22:00"));
}

#[test]
fn agent_timeline_reports_an_inline_action_once_and_steers_while_running() {
    let acts: Log<(String, String)> = Log::default();
    let steers: Log<String> = Log::default();
    let (a2, s2) = (acts.clone(), steers.clone());
    let (mut s, chat) = rig(800, 600, move |chat| {
        let (a2, s2) = (a2.clone(), s2.clone());
        agent_timeline_layout(vec![
            TimelineEvent::new("e1", tl_at(0), TimelineKind::Tool, "Exported"),
            TimelineEvent::new("e2", tl_at(5), TimelineKind::Wait, "Approve deleting?")
                .actions(vec![TimelineAction::new("approve", "Approve").primary(true)]),
        ])
        .title("Migration")
        .status(move || chat.status.get())
        .started_at(Some(tl_at(0)))
        .now(tl_at(65))
        .on_stop(|| {})
        .on_action(move |e, a| a2.borrow_mut().push((e, a)))
        .on_send(move |t| s2.borrow_mut().push(t))
    });
    let list: Vec<_> = with_role(&mut s, "List").into_iter().filter_map(|l| l.label).collect();
    assert_eq!(list, ["Run timeline".to_owned()]);
    click(&mut s, "agent-timeline-action");
    click(&mut s, "agent-timeline-action");
    assert_eq!(acts.borrow().as_slice(), [("e2".to_owned(), "approve".to_owned())]);
    act(&mut s, || chat.status.set(StreamStatus::Streaming));
    assert!(has(&s, "agent-timeline-stop"));
    assert!(has(&s, "agent-timeline-live"));
    assert_eq!(
        text_in(&s, "agent-timeline-elapsed").as_deref(),
        Some("Running for 1 h 5 min")
    );
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Skip attachments over 20 MB");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        steers.borrow().as_slice(),
        ["Skip attachments over 20 MB".to_owned()],
        "a steer sends while running"
    );
}

// --- copilot drawer ---

fn primary() -> Modifiers {
    Modifiers::default()
        .command(cfg!(target_os = "macos"))
        .control(!cfg!(target_os = "macos"))
}

fn parts() -> Vec<CopilotContextItem> {
    vec![
        CopilotContextItem::new("summary", "RTM-4471")
            .kind("page")
            .target("summary"),
        CopilotContextItem::new("charges", "Charges").target("charges"),
    ]
}

fn copilot_page() -> gui::Div {
    gui::div()
        .padding(16.0)
        .child(copilot_drawer_trigger())
        .child(copilot_target(
            "summary",
            gui::div().height(60.0).child(gui::text("Held at customs")),
        ))
        .child(copilot_target(
            "charges",
            gui::div().height(90.0).child(gui::text("Ocean freight")),
        ))
}

type Sent = Log<(String, Vec<String>)>;

fn copilot(chat: Chat, sent: &Sent) -> CopilotDrawer {
    let sent = sent.clone();
    copilot_drawer(copilot_page)
        .context(parts())
        .storage_key(None)
        .messages(move || chat.messages.get())
        .status(move || chat.status.get())
        .on_send(move |t, ctx| sent.borrow_mut().push((t, ctx.into_iter().map(|c| c.id).collect())))
}

fn labels_of(s: &mut gui::Scenario, starts: &str) -> Vec<String> {
    with_role(s, "Button")
        .into_iter()
        .filter_map(|b| b.label)
        .filter(|l| l.starts_with(starts))
        .collect()
}

#[test]
fn copilot_drawer_says_what_it_reads_and_resizes_by_keys() {
    let l = CopilotDrawerLabels::default();
    assert_eq!(reads_label(&l, 0, 2), "Reads nothing on this page");
    assert_eq!(reads_label(&l, 2, 2), "Reads 2 parts of this page");
    assert_eq!(reads_label(&l, 1, 2), "Reads 1 of 2 parts of this page");
    let r = |k, shift, w| resized(k, shift, w, 320.0, 640.0, 384.0);
    assert_eq!(r(NamedKey::ArrowLeft, false, 384.0), Some(400.0));
    assert_eq!(r(NamedKey::ArrowLeft, true, 384.0), Some(448.0));
    assert_eq!(r(NamedKey::ArrowRight, false, 330.0), Some(320.0));
    assert_eq!(r(NamedKey::Home, false, 500.0), Some(320.0));
    assert_eq!(r(NamedKey::End, false, 500.0), Some(640.0));
    assert_eq!(r(NamedKey::Enter, false, 500.0), Some(384.0));
    assert_eq!(r(NamedKey::Tab, false, 500.0), None);
}

#[test]
fn copilot_drawer_leaves_a_part_out_and_sends_only_what_is_left_in() {
    let sent = Sent::default();
    let s2 = sent.clone();
    let (mut s, _) = rig(1000, 600, move |chat| copilot(chat, &s2).default_open(true));
    assert_eq!(
        text_in(&s, "copilot-drawer-reads").as_deref(),
        Some("Reads 2 parts of this page")
    );
    assert_eq!(labels_of(&mut s, "Leave out").len(), 2);
    click(&mut s, "copilot-drawer-chip");
    assert_eq!(labels_of(&mut s, "Include"), ["Include RTM-4471".to_owned()]);
    assert_eq!(
        text_in(&s, "copilot-drawer-reads").as_deref(),
        Some("Reads 1 of 2 parts of this page")
    );
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Which charges can be disputed?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        sent.borrow().as_slice(),
        [("Which charges can be disputed?".to_owned(), vec!["charges".to_owned()])]
    );
}

#[test]
fn copilot_drawer_pointing_at_a_chip_rings_its_part_of_the_page() {
    let (mut s, _) = rig(1000, 600, move |chat| {
        copilot(chat, &Sent::default()).default_open(true)
    });
    assert!(!has(&s, "copilot-drawer-ring"));
    let (x, y) = centre(&s, "copilot-drawer-chip");
    s.hover(x, y);
    step(&mut s, 400);
    let ring = bounds(&s, "copilot-drawer-ring").expect("a ring while a chip is pointed at");
    let part = bounds(&s, "copilot-target").expect("the first part");
    assert!(
        ring.x <= part.x && ring.y <= part.y && ring.x + ring.width >= part.x + part.width,
        "the ring surrounds the part: {ring:?} {part:?}"
    );
    s.hover(5.0, 590.0);
    step(&mut s, 100);
    assert!(!has(&s, "copilot-drawer-ring"));
}

#[test]
fn copilot_drawer_a_part_that_joins_flashes_its_ring_once() {
    let slot: Rc<OnceCell<Signal<Vec<CopilotContextItem>>>> = Rc::default();
    let keep = slot.clone();
    let (mut s, _) = rig(1000, 600, move |chat| {
        let items = *slot.get_or_init(|| Signal::new(vec![parts().remove(0)]));
        copilot(chat, &Sent::default())
            .context(move || items.get())
            .default_open(true)
    });
    let items = *keep.get().expect("mounted");
    assert!(!has(&s, "copilot-drawer-ring"));
    act(&mut s, || items.set(parts()));
    step(&mut s, 100);
    assert!(has(&s, "copilot-drawer-ring"), "a part that joins flashes");
    step(&mut s, 1200);
    assert!(!has(&s, "copilot-drawer-ring"), "once");
}

#[test]
fn copilot_drawer_mod_i_toggles_it_and_escape_returns_focus() {
    let sent = Sent::default();
    let s2 = sent.clone();
    let (mut s, _) = rig(1000, 600, move |chat| copilot(chat, &s2));
    assert!(!has(&s, "copilot-drawer"));
    s.shortcut('i', primary());
    s.settle().expect("settled");
    assert!(has(&s, "copilot-drawer"));
    type_text(&mut s, "Why is it held?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().len(), 1, "focus moved to the input on open");
    press(&mut s, NamedKey::Escape);
    step(&mut s, 400);
    assert!(!has(&s, "copilot-drawer"));
    s.shortcut('i', primary());
    s.settle().expect("settled");
    assert!(has(&s, "copilot-drawer"));
    s.shortcut('i', primary());
    s.settle().expect("settled");
    step(&mut s, 400);
    assert!(!has(&s, "copilot-drawer"));
    // The trigger opened from the page reports its state.
    let trigger: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter(|b| b.label.as_deref() == Some("Open copilot"))
        .collect();
    assert_eq!(trigger.first().and_then(|b| b.expanded), Some(false));
}

#[test]
fn copilot_drawer_docked_pushes_the_page_and_floating_does_not() {
    let (mut s, _) = rig(1000, 600, move |chat| {
        copilot(chat, &Sent::default()).default_open(true)
    });
    step(&mut s, 400);
    let page = bounds(&s, "copilot-drawer-page").expect("the page");
    assert!((page.width - (1000.0 - COPILOT_WIDTH)).abs() < 1.5, "{page:?}");
    click(&mut s, "copilot-drawer-mode");
    step(&mut s, 400);
    let page = bounds(&s, "copilot-drawer-page").expect("the page");
    assert!(page.width > 999.0, "floating, the page keeps its width: {page:?}");
    let drawer = bounds(&s, "copilot-drawer").expect("the drawer");
    assert!((drawer.x + drawer.width - 1000.0).abs() < 1.5, "{drawer:?}");
}

#[test]
fn copilot_drawer_edge_resizes_by_keys_and_the_memory_keeps_it_across_mounts() {
    let widths = Log::default();
    let w2 = widths.clone();
    let slot: Rc<OnceCell<Signal<bool>>> = Rc::default();
    let keep = slot.clone();
    let (mut s, _) = rig(1000, 600, move |chat| {
        let on = *slot.get_or_init(|| Signal::new(true));
        let _memory = CopilotMemory::provide();
        let w2 = w2.clone();
        gui::component::show(
            move || on.get(),
            move || {
                let w2 = w2.clone();
                copilot(chat, &Sent::default())
                    .storage_key(Some("ops".to_owned()))
                    .default_open(true)
                    .on_width_change(move |w| w2.borrow_mut().push(w))
            },
        )
    });
    let on = *keep.get().expect("mounted");
    click(&mut s, "copilot-drawer-edge");
    key(&mut s, NamedKey::ArrowLeft, Modifiers::default());
    key(&mut s, NamedKey::ArrowLeft, Modifiers::default().shift(true));
    assert_eq!(widths.borrow().as_slice(), [400.0, 464.0]);
    step(&mut s, 400);
    let drawer = bounds(&s, "copilot-drawer").expect("the drawer");
    assert!((drawer.width - 464.0).abs() < 1.5, "{drawer:?}");
    let edge: Vec<_> = with_role(&mut s, "Splitter")
        .into_iter()
        .filter_map(|e| e.label)
        .collect();
    assert_eq!(edge, ["Resize copilot".to_owned()]);
    act(&mut s, || on.set(false));
    act(&mut s, || on.set(true));
    step(&mut s, 400);
    let drawer = bounds(&s, "copilot-drawer").expect("the drawer");
    assert!((drawer.width - 464.0).abs() < 1.5, "remembered: {drawer:?}");
}

#[test]
fn copilot_drawer_floats_as_a_full_sheet_on_a_narrow_host() {
    let (mut s, _) = rig(500, 600, move |chat| copilot(chat, &Sent::default()).default_open(true));
    step(&mut s, 400);
    let drawer = bounds(&s, "copilot-drawer").expect("the drawer");
    assert!(drawer.width >= 499.0 && drawer.x <= 0.5, "{drawer:?}");
    assert!(!has(&s, "copilot-drawer-edge"));
}

// --- docs ask ---

type Asked = Log<(String, DocsScope, Option<String>)>;

fn docs(chat: Chat, asked: &Asked) -> DocsAsk {
    let asked = asked.clone();
    docs_ask()
        .page("Webhooks")
        .messages(move || chat.messages.get())
        .status(move || chat.status.get())
        .on_send(move |t, w| asked.borrow_mut().push((t, w.scope, w.quote.map(|q| q.text))))
}

fn cited_answer() -> Vec<ChatcnMessage> {
    vec![
        user("u1", "How do I verify a signature?"),
        ChatcnMessage::new("a1", Role::Assistant)
            .part(ChatcnPart::text("Compare an HMAC of the raw body [1]."))
            .part(ChatcnPart::SourceUrl {
                source_id: "s1".to_owned(),
                url: "#verifying".to_owned(),
                title: Some("Verifying signatures".to_owned()),
            }),
    ]
}

#[test]
fn docs_ask_splits_an_answer_into_words_and_citations() {
    use Cited::{Source, Text};
    assert_eq!(
        cited_runs("Sign it [1] and check [2]."),
        [
            Text("Sign it ".to_owned()),
            Source(1),
            Text(" and check ".to_owned()),
            Source(2),
            Text(".".to_owned())
        ]
    );
    assert_eq!(cited_runs("[0] [x] [12"), [Text("[0] [x] [12".to_owned())]);
    assert_eq!(cited_runs("[3]"), [Source(3)]);
}

#[test]
fn docs_ask_sends_with_the_scope_and_the_quote_and_arrows_switch_scope() {
    let asked = Asked::default();
    let a2 = asked.clone();
    let (mut s, chat) = rig(700, 600, move |chat| {
        docs(chat, &a2).default_quote(Some(DocsQuote::new("Retries back off.").section("retries", "Retries")))
    });
    let radios: Vec<_> = with_role(&mut s, "RadioButton")
        .into_iter()
        .filter_map(|r| r.label)
        .collect();
    assert_eq!(radios, ["This page".to_owned(), "All docs".to_owned()]);
    assert!(has(&s, "docs-ask-quote"));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "How long?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        asked.borrow().as_slice(),
        [(
            "How long?".to_owned(),
            DocsScope::Page,
            Some("Retries back off.".to_owned())
        )]
    );
    assert!(!has(&s, "docs-ask-quote"), "a sent quote leaves the composer");
    act(&mut s, || chat.status.set(StreamStatus::Submitted));
    act(&mut s, || chat.status.set(StreamStatus::Ready));
    click(&mut s, "docs-ask-page");
    press(&mut s, NamedKey::ArrowRight);
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "And elsewhere?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        asked.borrow().last().cloned(),
        Some(("And elsewhere?".to_owned(), DocsScope::All, None))
    );
}

#[test]
fn docs_ask_a_citation_leads_to_its_heading_and_marks_it_for_a_moment() {
    let slot: Rc<OnceCell<DocsHeadings>> = Rc::default();
    let keep = slot.clone();
    let (mut s, chat) = rig(900, 600, move |chat| {
        let h = *slot.get_or_init(DocsHeadings::new);
        gui::div()
            .display(Display::Flex)
            .height(pct(100.0))
            .child(docs_heading(h, "verifying", gui::text("Verifying signatures")).into_element())
            .child(
                gui::div()
                    .width(500.0)
                    .height(pct(100.0))
                    .child(docs(chat, &Asked::default()).headings(h)),
            )
    });
    let h = *keep.get().expect("mounted");
    act(&mut s, || chat.messages.set(cited_answer()));
    assert!(has(&s, "citation"), "[1] is a citation chip");
    assert!(!shows(&s, "[1]"));
    click(&mut s, "citation");
    assert_eq!(h.marked().as_deref(), Some("verifying"));
    step(&mut s, 1700);
    assert_eq!(h.marked(), None, "the mark fades after a moment");
}

#[test]
fn docs_ask_not_covered_says_so_and_offers_to_search_all_docs() {
    let asked = Asked::default();
    let a2 = asked.clone();
    let (mut s, chat) = rig(700, 600, move |chat| docs(chat, &a2));
    act(&mut s, || {
        chat.messages.set(vec![
            user("u1", "Can I send webhooks over SMS?"),
            ChatcnMessage::new("a1", Role::Assistant).part(ChatcnPart::Data {
                name: "docs-not-found".to_owned(),
                id: None,
                data: chatcn::Json::Null,
            }),
        ]);
    });
    assert!(shows(&s, "This page does not cover that."));
    click(&mut s, "docs-ask-search-all");
    assert_eq!(
        asked.borrow().as_slice(),
        [("Can I send webhooks over SMS?".to_owned(), DocsScope::All, None)]
    );
    assert!(shows(&s, "The docs do not cover that."));
    assert!(!has(&s, "docs-ask-search-all"));
}

// --- terminal chat ---

fn grep_tool(lines: usize) -> ChatcnPart {
    let mut t = chatcn::contract::ToolPart::new("t1", "grep");
    t.state = chatcn::ToolState::OutputAvailable;
    t.input = Some(serde_json::json!({ "pattern": "timeout", "path": "/var/log" }));
    t.output = Some(chatcn::Json::String(
        (1..=lines).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"),
    ));
    ChatcnPart::Tool(Box::new(t))
}

struct Term {
    sent: Log<String>,
    stops: Rc<std::cell::Cell<usize>>,
    clears: Rc<std::cell::Cell<usize>>,
}

fn term(chat: Chat, t: &Term) -> TerminalChat {
    let (sent, stops, clears) = (t.sent.clone(), t.stops.clone(), t.clears.clone());
    terminal_chat()
        .messages(move || chat.messages.get())
        .status(move || chat.status.get())
        .history(vec!["earlier line".to_owned()])
        .commands(vec![
            TerminalCommand::new("whoami", "Who it runs as").run(|_| Some("ops-bot".to_owned())),
        ])
        .on_stop(move || stops.set(stops.get().saturating_add(1)))
        .on_clear(move || clears.set(clears.get().saturating_add(1)))
        .on_send(move |x| sent.borrow_mut().push(x))
}

fn term_rig() -> (gui::Scenario, Chat, Rc<Term>) {
    let t = Rc::new(Term {
        sent: Log::default(),
        stops: Rc::default(),
        clears: Rc::default(),
    });
    let t2 = t.clone();
    let (s, chat) = rig(800, 600, move |chat| term(chat, &t2));
    (s, chat, t)
}

#[test]
fn terminal_chat_folds_ansi_colours_and_reads_tool_calls() {
    assert_eq!(
        ansi_runs("ok \u{1b}[32mpass\u{1b}[0m \u{1b}[1;31mFAIL\u{1b}[0m\u{1b}[2K."),
        [
            ("ok ".to_owned(), Tone::Plain),
            ("pass".to_owned(), Tone::Accent),
            (" ".to_owned(), Tone::Plain),
            ("FAIL".to_owned(), Tone::Emphasis),
            (".".to_owned(), Tone::Plain),
        ]
    );
    assert_eq!(ansi_runs("ok \u{1b}[32"), [("ok [32".to_owned(), Tone::Plain)]);
    assert_eq!(
        ansi_runs("\u{1b}[31\u{1b}[32mpass"),
        [("[31".to_owned(), Tone::Plain), ("pass".to_owned(), Tone::Accent)]
    );
    let ChatcnPart::Tool(t) = grep_tool(2) else {
        let _ = panic_name("a tool part");
        return;
    };
    assert_eq!(telling_arg(&t).as_deref(), Some("/var/log"));
    assert_eq!(output_text(&t).as_deref(), Some("line 1\nline 2"));
}

#[test]
fn terminal_chat_runs_local_commands_and_sends_the_rest() {
    let (mut s, _, t) = term_rig();
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "/help");
    press(&mut s, NamedKey::Enter);
    let help = text_in(&s, "terminal-chat-printed").unwrap_or_default();
    assert!(help.contains("/clear") && help.contains("/whoami"), "{help}");
    type_text(&mut s, "/whoami");
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "ops-bot"));
    type_text(&mut s, "why did the export fail?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(t.sent.borrow().as_slice(), ["why did the export fail?".to_owned()]);
}

#[test]
fn terminal_chat_can_focus_its_editor_on_mount() {
    let sent = Log::default();
    let received = sent.clone();
    let (mut s, _) = rig(760, 440, move |_| {
        let received = received.clone();
        terminal_chat()
            .auto_focus(true)
            .on_send(move |line| received.borrow_mut().push(line))
    });
    type_text(&mut s, "show the latest run");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().as_slice(), ["show the latest run"]);
}

#[test]
fn terminal_chat_up_walks_history_and_ctrl_keys_stop_clear_and_wipe() {
    let (mut s, chat, t) = term_rig();
    click(&mut s, "prompt-input-textarea");
    press(&mut s, NamedKey::ArrowUp);
    press(&mut s, NamedKey::Enter);
    assert_eq!(t.sent.borrow().as_slice(), ["earlier line".to_owned()]);
    act(&mut s, || {
        chat.messages.set(vec![user("u1", "earlier line")]);
        chat.status.set(StreamStatus::Streaming);
    });
    let ctrl = Modifiers::default().control(true);
    s.shortcut('c', ctrl);
    s.settle().expect("settled");
    assert_eq!(t.stops.get(), 1, "Ctrl C stops the answer");
    act(&mut s, || chat.status.set(StreamStatus::Ready));
    type_text(&mut s, "/whoami");
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "terminal-chat-printed"));
    s.shortcut('l', ctrl);
    s.settle().expect("settled");
    assert_eq!(t.clears.get(), 1);
    assert!(!has(&s, "terminal-chat-printed"), "Ctrl L clears the screen");
    type_text(&mut s, "half a line");
    s.shortcut('c', ctrl);
    s.settle().expect("settled");
    assert_eq!(t.stops.get(), 1, "nothing to stop");
    press(&mut s, NamedKey::Enter);
    assert_eq!(t.sent.borrow().len(), 1, "Ctrl C with nothing to stop clears the line");
}

#[test]
fn terminal_chat_folds_long_tool_output() {
    let (mut s, chat, _) = term_rig();
    act(&mut s, || {
        chat.messages.set(vec![
            user("u1", "grep it"),
            ChatcnMessage::new("a1", Role::Assistant).part(grep_tool(12)),
        ]);
    });
    assert_eq!(text_in(&s, "terminal-chat-tool-name").as_deref(), Some("grep /var/log"));
    assert_eq!(text_in(&s, "terminal-chat-tool-state").as_deref(), Some("done"));
    assert_eq!(text_in(&s, "terminal-chat-fold").as_deref(), Some("4 more lines"));
    assert!(
        !text_in(&s, "terminal-chat-output")
            .unwrap_or_default()
            .contains("line 12")
    );
    click(&mut s, "terminal-chat-fold");
    assert!(
        text_in(&s, "terminal-chat-output")
            .unwrap_or_default()
            .contains("line 12")
    );
    assert_eq!(text_in(&s, "terminal-chat-fold").as_deref(), Some("Fold"));
}

// --- notch chat ---

fn notch(chat: Chat, phases: &Log<NotchPhase>, stops: &Rc<std::cell::Cell<usize>>) -> NotchChat {
    let (phases, stops) = (phases.clone(), stops.clone());
    notch_chat()
        .messages(move || chat.messages.get())
        .status(move || chat.status.get())
        .on_stop(move || stops.set(stops.get().saturating_add(1)))
        .on_phase_change(move |p| phases.borrow_mut().push(p))
        .on_send(|_| {})
}

#[test]
fn notch_chat_picks_its_phase_and_summarises_the_first_sentence() {
    use NotchPhase::*;
    assert_eq!(notch_phase(true, StreamStatus::Error, true, true), Open);
    assert_eq!(notch_phase(false, StreamStatus::Error, true, false), Error);
    assert_eq!(notch_phase(false, StreamStatus::Submitted, true, false), Listening);
    assert_eq!(notch_phase(false, StreamStatus::Submitted, false, true), Thinking);
    assert_eq!(notch_phase(false, StreamStatus::Streaming, false, true), Working);
    assert_eq!(notch_phase(false, StreamStatus::Ready, false, true), Finished);
    assert_eq!(notch_phase(false, StreamStatus::Ready, false, false), Idle);
    assert_eq!(first_sentence("Moved it to 9:30. Dana is free."), "Moved it to 9:30.");
    assert_eq!(first_sentence("v2.1 shipped\nmore"), "v2.1 shipped");
    let long = "word ".repeat(40);
    let cut = first_sentence(&long);
    assert!(cut.ends_with('\u{2026}') && cut.chars().count() <= 90, "{cut}");
    assert_ne!(notch_shape(Idle), notch_shape(Open));
}

#[test]
fn notch_chat_opens_as_an_answer_streams_then_holds_and_shrinks_to_the_summary() {
    let phases = Log::default();
    let p2 = phases.clone();
    let (mut s, chat) = rig(900, 600, move |chat| notch(chat, &p2, &Rc::default()));
    assert!(has(&s, "notch-chat-idle"));
    act(&mut s, || {
        chat.messages.set(vec![user("u1", "Move my 3 pm to tomorrow.")]);
        chat.status.set(StreamStatus::Submitted);
    });
    assert!(has(&s, "notch-chat-thinking"));
    act(&mut s, || chat.status.set(StreamStatus::Streaming));
    assert!(has(&s, "notch-chat-open"), "an answer starting opens the island");
    act(&mut s, || {
        chat.messages
            .update(|m| m.push(reply("a1", "Moved it to 9:30. Dana is free then.")));
        chat.status.set(StreamStatus::Ready);
    });
    step(&mut s, 2000);
    assert!(has(&s, "notch-chat-open"), "it holds open a moment");
    step(&mut s, 800);
    assert!(has(&s, "notch-chat-summary"));
    assert!(shows(&s, "Moved it to 9:30."));
    step(&mut s, 8200);
    assert!(has(&s, "notch-chat-idle"), "the summary pill goes after a while");
    assert_eq!(
        phases.borrow().as_slice(),
        [
            NotchPhase::Thinking,
            NotchPhase::Open,
            NotchPhase::Finished,
            NotchPhase::Idle
        ]
    );
}

#[test]
fn notch_chat_pointing_at_it_keeps_it_open_and_escape_stops_then_collapses() {
    let stops: Rc<std::cell::Cell<usize>> = Rc::default();
    let s2 = stops.clone();
    let (mut s, chat) = rig(900, 600, move |chat| notch(chat, &Log::default(), &s2));
    s.shortcut('j', primary());
    s.settle().expect("settled");
    assert!(has(&s, "notch-chat-open"), "Mod J opens it");
    act(&mut s, || chat.status.set(StreamStatus::Streaming));
    click(&mut s, "prompt-input-textarea");
    press(&mut s, NamedKey::Escape);
    assert_eq!(stops.get(), 1, "Escape stops the answer first");
    assert!(has(&s, "notch-chat-open"));
    act(&mut s, || {
        chat.messages.set(vec![user("u1", "Hi"), reply("a1", "Hello there.")]);
        chat.status.set(StreamStatus::Ready);
    });
    let (x, y) = centre(&s, "notch-chat");
    s.hover(x, y);
    step(&mut s, 5000);
    assert!(has(&s, "notch-chat-open"), "pointing at it keeps it open");
    s.hover(5.0, 590.0);
    step(&mut s, 2600);
    assert!(has(&s, "notch-chat-summary"));
    s.shortcut('j', primary());
    s.settle().expect("settled");
    assert!(has(&s, "notch-chat-open"));
    press(&mut s, NamedKey::Escape);
    step(&mut s, 400);
    assert!(!has(&s, "notch-chat-open"), "Escape with nothing to stop collapses it");
}

// --- spotlight chat ---

fn spotlight(chat: Chat, sent: &Log<String>, ran: &Rc<std::cell::Cell<usize>>) -> SpotlightChat {
    let (sent, ran) = (sent.clone(), ran.clone());
    spotlight_chat()
        .messages(move || chat.messages.get())
        .status(move || chat.status.get())
        .on_stop(|| {})
        .actions(vec![
            SpotlightAction::new("brief", "Summarize this week's feedback"),
            SpotlightAction::new("late", "Which invoices are overdue?").keywords(vec!["billing".to_owned()]),
            SpotlightAction::new("theme", "Switch to dark mode")
                .on_select(move || ran.set(ran.get().saturating_add(1))),
        ])
        .on_send(move |t| sent.borrow_mut().push(t))
}

fn option_labels(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "ListBoxOption")
        .into_iter()
        .filter_map(|o| o.label)
        .collect()
}

#[test]
fn spotlight_chat_matches_actions_and_names_the_next_escape() {
    let a = SpotlightAction::new("late", "Which invoices are overdue?").keywords(vec!["billing".to_owned()]);
    assert!(a.matches("INVOICES over"));
    assert!(a.matches("billing"));
    assert!(!a.matches("payroll"));
    assert_eq!(escape_step(true, true, true), EscapeStep::Stop);
    assert_eq!(escape_step(false, true, true), EscapeStep::Collapse);
    assert_eq!(escape_step(false, false, true), EscapeStep::Clear);
    assert_eq!(escape_step(false, false, false), EscapeStep::Close);
}

#[test]
fn spotlight_chat_hotkey_only_runs_inside_its_target() {
    let (mut s, _) = rig(900, 550, |_| {
        let target = gui::Interaction::new();
        gui::div()
            .child(
                gui::div()
                    .named("shortcut-outside")
                    .focusable()
                    .height(32.0)
                    .child("Outside"),
            )
            .child(
                gui::div()
                    .named("shortcut-target")
                    .interaction(target)
                    .focusable()
                    .height(32.0)
                    .child("Target"),
            )
            .child(spotlight_chat().hotkey_target(target))
    });
    click(&mut s, "shortcut-outside");
    s.shortcut('k', primary());
    s.settle().expect("settled");
    assert!(!has(&s, "spotlight-chat-input"));
    click(&mut s, "shortcut-target");
    s.shortcut('k', primary());
    s.settle().expect("settled");
    assert!(has(&s, "spotlight-chat-input"));
}

#[test]
fn spotlight_chat_lists_what_was_typed_then_matches_and_runs_the_highlighted_row() {
    let sent = Log::default();
    let ran: Rc<std::cell::Cell<usize>> = Rc::default();
    let (s2, r2) = (sent.clone(), ran.clone());
    let (mut s, _) = rig(900, 700, move |chat| spotlight(chat, &s2, &r2));
    assert!(has(&s, "spotlight-chat-trigger"));
    s.shortcut('k', primary());
    s.settle().expect("settled");
    assert!(has(&s, "spotlight-chat"));
    type_text(&mut s, "dark");
    assert_eq!(
        option_labels(&mut s),
        ["Ask \u{201c}dark\u{201d}".to_owned(), "Switch to dark mode".to_owned()]
    );
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert_eq!(ran.get(), 1, "an action with its own handler runs instead of asking");
    assert!(sent.borrow().is_empty());
    type_text(&mut s, "billing");
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().as_slice(), ["Which invoices are overdue?".to_owned()]);
    assert!(has(&s, "spotlight-chat-answer"), "asking grows the bar into the answer");
}

#[test]
fn spotlight_chat_escape_steps_back_one_level_at_a_time() {
    let sent = Log::default();
    let s2 = sent.clone();
    let (mut s, chat) = rig(900, 700, move |chat| {
        spotlight(chat, &s2, &Rc::default()).default_open(true)
    });
    type_text(&mut s, "what changed this week?");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().len(), 1);
    act(&mut s, || {
        chat.messages.set(vec![user("u1", "what changed this week?")]);
        chat.status.set(StreamStatus::Streaming);
    });
    assert_eq!(text_in(&s, "spotlight-chat-next").as_deref(), Some("Esc to stop"));
    act(&mut s, || {
        chat.messages.update(|m| m.push(reply("a1", "Two new briefs.")));
        chat.status.set(StreamStatus::Ready);
    });
    assert_eq!(text_in(&s, "spotlight-chat-next").as_deref(), Some("Esc to collapse"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "spotlight-chat-answer"));
    assert!(has(&s, "spotlight-chat-show"), "the answer is kept behind the bar");
    press(&mut s, NamedKey::ArrowDown);
    assert!(
        has(&s, "spotlight-chat-answer"),
        "Down on the bar shows the kept answer"
    );
    press(&mut s, NamedKey::Escape);
    type_text(&mut s, "x");
    assert_eq!(text_in(&s, "spotlight-chat-next").as_deref(), Some("Esc to clear"));
    press(&mut s, NamedKey::Escape);
    assert!(has(&s, "spotlight-chat"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "spotlight-chat"));
    // Focus is back on the closed line: Enter opens the bar again.
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "spotlight-chat"));
}

// --- review round 2 ---

fn nth_centre(s: &gui::Scenario, name: &str, index: usize) -> (f32, f32) {
    let b = branch_bounds(s, name, index);
    (b.x + b.width / 2.0, b.y + b.height / 2.0)
}

#[test]
fn mini_chat_keeps_a_half_typed_draft_across_a_close_and_reopen() {
    let sent = Log::default();
    let s2 = sent.clone();
    let (mut s, _) = rig(900, 600, move |chat| mini(chat, &s2, &Log::default()));
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "half typed");
    press(&mut s, NamedKey::Escape);
    assert!(has(&s, "mini-chat-pill"));
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "mini-chat"));
    // Sending what is there now: the draft is the field's, kept outside the window's branch.
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().as_slice(), ["half typed".to_owned()]);
}

#[test]
fn threaded_chat_keeps_one_draft_per_thread() {
    let (open, replies) = (Log::default(), Log::default());
    let (mut s, _) = rig(1000, 600, threaded(&open, &replies));
    click(&mut s, "threaded-chat-link");
    type_text(&mut s, "first draft");
    let (x, y) = nth_centre(&s, "threaded-chat-link", 1);
    s.hover(x, y);
    s.settle().expect("settled");
    let (x, y) = nth_centre(&s, "threaded-chat-link", 1);
    s.click(x, y);
    s.settle().expect("settled");
    assert_eq!(open.borrow().last().cloned().flatten().as_deref(), Some("a2"));
    // The other thread starts empty: what is typed there is all that it sends (opening focuses its reply field).
    type_text(&mut s, "second");
    press(&mut s, NamedKey::Enter);
    assert_eq!(replies.borrow().as_slice(), [("a2".to_owned(), "second".to_owned())]);
    let (x, y) = nth_centre(&s, "threaded-chat-link", 0);
    s.click(x, y);
    s.settle().expect("settled");
    assert_eq!(open.borrow().last().cloned().flatten().as_deref(), Some("a1"));
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        replies.borrow().last().cloned(),
        Some(("a1".to_owned(), "first draft".to_owned())),
        "the first thread's draft came back with it"
    );
}

#[test]
fn copilot_drawer_closing_while_a_chip_is_pointed_takes_the_ring_away() {
    let (mut s, _) = rig(1000, 600, move |chat| {
        copilot(chat, &Sent::default()).default_open(true)
    });
    let (x, y) = centre(&s, "copilot-drawer-chip");
    s.hover(x, y);
    step(&mut s, 400);
    assert!(has(&s, "copilot-drawer-ring"));
    s.shortcut('i', primary());
    s.settle().expect("settled");
    step(&mut s, 400);
    assert!(!has(&s, "copilot-drawer"));
    assert!(!has(&s, "copilot-drawer-ring"), "the ring goes with its chip");
}

#[test]
fn notch_chat_a_hold_left_from_before_a_close_does_not_collapse_the_reopened_island() {
    let (mut s, chat) = rig(900, 600, move |chat| notch(chat, &Log::default(), &Rc::default()));
    s.shortcut('j', primary());
    s.settle().expect("settled");
    act(&mut s, || chat.status.set(StreamStatus::Streaming));
    act(&mut s, || {
        chat.messages.set(vec![user("u1", "Hi"), reply("a1", "Hello there.")]);
        chat.status.set(StreamStatus::Ready);
    });
    // The hold started; the user closes and opens again before it ends.
    step(&mut s, 1000);
    press(&mut s, NamedKey::Escape);
    step(&mut s, 400);
    assert!(!has(&s, "notch-chat-open"));
    s.shortcut('j', primary());
    s.settle().expect("settled");
    assert!(has(&s, "notch-chat-open"));
    step(&mut s, 3000);
    assert!(
        has(&s, "notch-chat-open"),
        "the old hold was cancelled when the island closed"
    );
}

#[test]
fn spotlight_chat_down_and_up_move_through_the_follow_ups_and_enter_asks_one() {
    let sent = Log::default();
    let s2 = sent.clone();
    let (mut s, chat) = rig(900, 700, move |chat| {
        spotlight(chat, &s2, &Rc::default())
            .follow_ups(vec!["And last month?".to_owned(), "By customer?".to_owned()])
            .default_open(true)
    });
    type_text(&mut s, "Revenue this month?");
    press(&mut s, NamedKey::Enter);
    act(&mut s, || {
        chat.messages
            .set(vec![user("u1", "Revenue this month?"), reply("a1", "$42k.")]);
        chat.status.set(StreamStatus::Submitted);
    });
    act(&mut s, || chat.status.set(StreamStatus::Ready));
    assert!(has(&s, "spotlight-chat-follow-ups"));
    assert_eq!(count(&s, "spotlight-chat-follow-up"), 2);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowUp);
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        sent.borrow().as_slice(),
        ["Revenue this month?".to_owned(), "And last month?".to_owned()]
    );
}

#[test]
fn terminal_chat_builds_only_the_lines_near_the_window() {
    let (mut s, chat, _) = term_rig();
    act(&mut s, || {
        chat.messages.set(
            (0..1000)
                .map(|i| user(&format!("u{i}"), &format!("line {i}")))
                .collect(),
        );
    });
    step(&mut s, 100);
    let built = count(&s, "terminal-chat-prompt");
    assert!(
        built > 0 && built < 200,
        "a long transcript is windowed: {built} lines built"
    );
    assert!(shows(&s, "line 999"), "it opens at the end");
}

#[test]
fn spotlight_chat_a_caller_held_value_is_not_cleared_by_a_send() {
    let sent = Log::default();
    let heard: Log<String> = Log::default();
    let (s2, h2) = (sent.clone(), heard.clone());
    let (mut s, chat) = rig(900, 700, move |chat| {
        let h = h2.clone();
        spotlight(chat, &s2, &Rc::default())
            .value("kept by the caller")
            .on_value_change(move |t| h.borrow_mut().push(t))
            .default_open(true)
    });
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.borrow().as_slice(), ["kept by the caller".to_owned()]);
    assert_eq!(
        heard.borrow().last().map(String::as_str),
        Some(""),
        "the bar asks the caller to empty it"
    );
    act(&mut s, || {
        chat.messages
            .set(vec![user("u1", "kept by the caller"), reply("a1", "Done.")]);
        chat.status.set(StreamStatus::Submitted);
    });
    act(&mut s, || chat.status.set(StreamStatus::Ready));
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        sent.borrow().len(),
        2,
        "the field still shows what the caller holds: {:?}",
        sent.borrow()
    );
}
