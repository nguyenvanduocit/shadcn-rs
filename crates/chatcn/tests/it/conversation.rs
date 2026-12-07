//! Conversation elements, as a user meets them: what they see, what the reader hears, and when.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

use crate::support;

use std::cell::OnceCell;
use std::rc::Rc;

use std::cell::Cell;
use std::time::Duration;

use chatcn::Role;
use chatcn::contract::ToolPart;
use chatcn::conversation::{
    AnswerSource, CaretStatus, CheckpointFile, CheckpointProps, CompactionMarkerProps, CompactionStatus,
    ConversationProps, EmptyStateAlign, EmptyStateProps, Feedback, LongMessageProps, MessageAvatar, MessageEditProps,
    MessageErrorKind, MessageErrorProps, MessageMeta, MessagePartsProps, MessageProps, MessageState, OpenInChatProps,
    ReasonMode, ResponseVersion, ResponseVersionsState, RetryMode, RetryModel, RetryWithModelProps,
    ScrollToBottomProps, SourcesFirstProps, SourcesStatus, StreamingCaretProps, Suggestion, SuggestionsVariant,
    SystemNoticeProps, ThinkingIndicatorProps, ThinkingVariant, branch_navigator, checkpoint, cite_text, collapse_at,
    compaction_marker, conversation, empty_state, encode_query, format_tokens, hidden_lines, long_message_content,
    message, message_action, message_action_copy, message_actions, message_edit, message_error, message_feedback,
    message_parts, open_in_chat, response_versions, retry_with_model, scroll_to_bottom, sources_first_answer,
    streaming_caret, suggestions, system_notice, thinking_indicator, use_response_versions,
};
use chatcn::{ChatcnMessage, ChatcnPart, ToolState};
use gui::prelude::*;
use gui::{Icon, NamedKey, Signal};
use support::*;

/// A thinking indicator whose `active` and label the test drives; it starts idle.
#[derive(Clone, Default)]
struct Rig {
    state: Rc<OnceCell<(Signal<bool>, Signal<String>)>>,
}

impl Rig {
    fn mount(&self, variant: ThinkingVariant) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let active = Signal::new(false);
            let label = Signal::new("Thinking".to_owned());
            // A cold rebuild runs this again; the first instance's signals are the ones the test drives.
            rig.state.get_or_init(|| (active, label));
            gui::div().padding(20.0).child(thinking_indicator(
                ThinkingIndicatorProps::default()
                    .variant(variant)
                    .active(move || active.get())
                    .label(move || label.get()),
            ))
        })
    }

    fn active(&self) -> Signal<bool> {
        self.state.get().expect("mounted").0
    }

    fn label(&self) -> Signal<String> {
        self.state.get().expect("mounted").1
    }
}

#[test]
fn thinking_indicator_shows_nothing_for_a_reply_faster_than_its_delay() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Label);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 200);
    assert!(!has(&s, "thinking-shown"), "not yet at 200 ms");
    act(&mut s, || rig.active().set(false));
    for _ in 0..10 {
        step(&mut s, 100);
        assert!(!has(&s, "thinking-shown"), "a 200 ms reply never flashes it");
    }
}

#[test]
fn thinking_indicator_appears_at_its_delay_and_holds_its_minimum() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Label);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 299);
    assert!(!has(&s, "thinking-shown"), "hidden until 300 ms");
    step(&mut s, 2);
    assert!(has(&s, "thinking-shown"), "shown at 300 ms");
    assert!(shows(&s, "Thinking"));
    // The reply lands at 350 ms; it stays 400 ms from when it showed, to 701 ms.
    step(&mut s, 49);
    act(&mut s, || rig.active().set(false));
    step(&mut s, 349);
    assert!(has(&s, "thinking-shown"), "it holds its minimum, so it does not blink");
    step(&mut s, 2);
    assert!(!has(&s, "thinking-shown"), "gone once the minimum is over");
}

#[test]
fn thinking_indicator_turned_back_on_while_holding_stays_without_a_new_delay() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Label);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 400);
    act(&mut s, || rig.active().set(false));
    step(&mut s, 100);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 1_000);
    assert!(has(&s, "thinking-shown"), "a second step of the same run keeps it up");
}

#[test]
fn thinking_indicator_region_is_always_mounted_and_announces_politely() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Motif);
    assert!(
        has(&s, "thinking-indicator"),
        "the live region exists before it has anything to say"
    );
    let region = with_role(&mut s, "Status");
    assert_eq!(region.len(), 1, "one status region");
    act(&mut s, || rig.active().set(true));
    step(&mut s, 300);
    assert!(has(&s, "thinking-motif"));
    let region = with_role(&mut s, "Status");
    assert_eq!(
        region.first().and_then(|h| h.label.as_deref()),
        Some("Thinking"),
        "the mark alone has a name"
    );
}

#[test]
fn thinking_indicator_timer_counts_seconds_hidden_from_the_reader_and_the_label_follows() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Timer);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 300);
    assert!(shows(&s, "0s"));
    step(&mut s, 2_000);
    assert!(shows(&s, "2s"), "seconds since the work started, not since it showed");
    let timer_text_heard = heard(&mut s).iter().any(|h| {
        h.label
            .as_deref()
            .is_some_and(|l| l.ends_with('s') && l.starts_with('2'))
    });
    assert!(!timer_text_heard, "the reader is not told every second");
    act(&mut s, || rig.label().set("Searching the codebase".to_owned()));
    assert!(shows(&s, "Searching the codebase"));
}

/// What a test holds across the cold rebuild: the first instance's signals.
type Slot<T> = Rc<OnceCell<T>>;

fn held<T: Copy>(slot: &Slot<T>) -> T {
    *slot.get().expect("mounted")
}

/// A counter a handler bumps.
fn counter() -> Rc<Cell<u32>> {
    Rc::default()
}

fn bump(c: &Rc<Cell<u32>>) {
    c.set(c.get().saturating_add(1));
}

/// What a handler heard, in order.
struct Log<V>(Cell<V>);

impl<V: Default> Default for Log<V> {
    fn default() -> Self {
        Self(Cell::default())
    }
}

impl<T: Clone> Log<Vec<T>> {
    fn push(&self, value: T) {
        let mut all = self.0.take();
        all.push(value);
        self.0.set(all);
    }

    fn all(&self) -> Vec<T> {
        let all = self.0.take();
        let copy = all.clone();
        self.0.set(all);
        copy
    }
}

// Streaming caret.

#[test]
fn streaming_caret_is_solid_while_tokens_arrive_and_blinks_after_600ms_without_one() {
    let slot: Slot<Signal<String>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount(move || {
        let text = Signal::new(String::from("The"));
        keep.get_or_init(|| text);
        gui::div().padding(20.0).child(streaming_caret(
            StreamingCaretProps::default().activity(move || text.get()),
        ))
    });
    assert!(has(&s, "streaming-caret-solid"), "solid as it mounts");
    step(&mut s, 500);
    act(&mut s, || held(&slot).set("The flaky".to_owned()));
    step(&mut s, 500);
    assert!(has(&s, "streaming-caret-solid"), "a token 500 ms ago keeps it solid");
    step(&mut s, 150);
    assert!(has(&s, "streaming-caret-blink"), "600 ms without a token: it blinks");
    act(&mut s, || held(&slot).set("The flaky test".to_owned()));
    assert!(has(&s, "streaming-caret-solid"), "the next token makes it solid again");
}

#[test]
fn streaming_caret_waiting_blinks_done_removes_it_and_the_reader_never_hears_it() {
    let slot: Slot<Signal<CaretStatus>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount(move || {
        let status = Signal::new(CaretStatus::Waiting);
        keep.get_or_init(|| status);
        gui::div().padding(20.0).child(streaming_caret(
            StreamingCaretProps::default().status(move || status.get()),
        ))
    });
    assert!(has(&s, "streaming-caret-blink"));
    let b = bounds(&s, "streaming-caret").expect("drawn");
    assert!((b.width - 8.0).abs() < 0.6, "0.55 of 15 px text, {}", b.width);
    assert!(
        heard(&mut s)
            .iter()
            .all(|h| h.role != "GenericContainer" || h.label.is_none())
    );
    act(&mut s, || held(&slot).set(CaretStatus::Done));
    assert!(!has(&s, "streaming-caret"), "gone when done");
}

// System notice.

#[test]
fn system_notice_reads_its_words_and_time_and_its_action_is_a_named_button() {
    let presses = counter();
    let seen = presses.clone();
    let mut s = mount(move || {
        gui::div().width(500.0).child(system_notice(
            SystemNoticeProps::new("Context compacted: 86 messages summarized".to_owned())
                .icon(Some(Icon::Layers))
                .time("14:02".to_owned())
                .action("View summary".to_owned(), move || bump(&seen)),
        ))
    });
    assert!(shows(&s, "Context compacted: 86 messages summarized"));
    assert!(shows(&s, "14:02"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("View summary") || b.label.is_none())
    );
    click(&mut s, "system-notice-action");
    assert_eq!(presses.get(), 1);
}

// Branch navigator.

#[test]
fn branch_navigator_draws_nothing_below_two_versions_and_opens_on_the_newest() {
    let slot: Slot<Signal<usize>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount(move || {
        let count = Signal::new(1_usize);
        keep.get_or_init(|| count);
        gui::div().padding(20.0).child(branch_navigator(move || count.get()))
    });
    assert!(!has(&s, "branch-navigator"), "one version: nothing to move between");
    act(&mut s, || held(&slot).set(3));
    let group = with_role(&mut s, "Group");
    assert!(
        group.iter().any(|g| g.label.as_deref() == Some("Version 3 of 3")),
        "{group:?}"
    );
    let next = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Next version"))
        .expect("next");
    assert!(next.disabled, "the end is aria-disabled");
}

#[test]
fn branch_navigator_moves_with_its_buttons_and_keys_and_calls_back() {
    let seen: Rc<Cell<usize>> = Rc::new(Cell::new(usize::MAX));
    let heard_index = seen.clone();
    let mut s = mount(move || {
        gui::div().padding(20.0).child(
            branch_navigator(3_usize)
                .default_index(1)
                .on_index_change(move |i: usize| heard_index.set(i)),
        )
    });
    assert!(shows(&s, "2"));
    click(&mut s, "branch-navigator-previous");
    assert_eq!(seen.get(), 0);
    assert!(shows(&s, "1"));
    click(&mut s, "branch-navigator-previous");
    assert_eq!(seen.get(), 0, "at the first: nothing moves");
    press(&mut s, NamedKey::End);
    assert_eq!(seen.get(), 2, "End: the last");
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(seen.get(), 1);
    press(&mut s, NamedKey::Home);
    assert_eq!(seen.get(), 0);
    let w = bounds(&s, "branch-navigator").expect("drawn").width;
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(seen.get(), 1);
    assert!(
        (bounds(&s, "branch-navigator").expect("drawn").width - w).abs() < 0.5,
        "tabular: no width change"
    );
}

// Message.

#[test]
fn message_puts_the_user_in_a_bubble_at_the_end_and_the_assistant_flat_at_the_start() {
    let s = mount(|| {
        gui::div()
            .width(600.0)
            .display(gui::Display::Flex)
            .flex_direction(gui::FlexDirection::Column)
            .child(message(MessageProps::new(Role::User)).text("Run only the tests in apps/web.".to_owned()))
            .child(message(MessageProps::new(Role::Assistant)).text("Done: 14 passed.".to_owned()))
    });
    let nodes: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("message-content"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let [user, reply] = nodes.as_slice() else {
        panic!("two contents: {nodes:?}")
    };
    assert!(user.x > 100.0, "the bubble sits at the end, {user:?}");
    assert!(user.width < 600.0 * 0.8 + 1.0, "at most 80% wide");
    assert!(reply.x < 1.0, "the reply starts at the start, {reply:?}");
    assert!(shows(&s, "Done: 14 passed."));
}

#[test]
fn message_states_have_their_lines_and_their_actions_call_back() {
    let slot: Slot<Signal<MessageState>> = Rc::default();
    let (keep, retries, resumes) = (slot.clone(), counter(), counter());
    let (r, c) = (retries.clone(), resumes.clone());
    let mut s = mount(move || {
        let state = Signal::new(MessageState::Error);
        keep.get_or_init(|| state);
        gui::div().width(600.0).child(
            message(
                MessageProps::new(Role::User)
                    .state(move || state.get())
                    .on_retry(move || bump(&r))
                    .on_continue(move || bump(&c)),
            )
            .text("Can you also check the e2e suite?".to_owned()),
        )
    });
    assert!(shows(&s, "Not sent"), "failure is said in words");
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "message-retry");
    assert_eq!(retries.get(), 1);
    act(&mut s, || held(&slot).set(MessageState::Queued));
    assert!(shows(&s, "Queued, sends after the current reply"));
    act(&mut s, || held(&slot).set(MessageState::Edited));
    assert_eq!(text_in(&s, "message-meta").as_deref(), Some("Edited"));
    act(&mut s, || held(&slot).set(MessageState::Stopped));
    click(&mut s, "message-continue");
    assert_eq!(resumes.get(), 1);
    act(&mut s, || held(&slot).set(MessageState::Done));
    assert!(!has(&s, "message-status"));
}

#[test]
fn message_meta_joins_what_is_known_and_the_avatar_keeps_its_room_when_grouped() {
    let slot: Slot<Signal<bool>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount(move || {
        let grouped = Signal::new(false);
        keep.get_or_init(|| grouped);
        gui::div().width(600.0).child(
            message(
                MessageProps::new(Role::User)
                    .layout(chatcn::conversation::MessageLayout::Flat)
                    .grouped(move || grouped.get()),
            )
            .avatar(MessageAvatar::Name("Rosa Alvarez".to_owned()))
            .text("Summarize the billing changes.".to_owned())
            .meta(
                MessageMeta::default()
                    .time(Some("4 min ago".to_owned()))
                    .tokens(Some(412))
                    .duration(Some(Duration::from_millis(3_400))),
            ),
        )
    });
    assert!(shows(&s, "RA"));
    let meta = text_in(&s, "message-meta").expect("meta");
    assert!(meta.starts_with("4 min ago") && meta.contains("412 tokens"), "{meta}");
    let before = bounds(&s, "message-content").expect("content");
    act(&mut s, || held(&slot).set(true));
    let after = bounds(&s, "message-content").expect("content");
    assert!((before.x - after.x).abs() < 0.5, "the avatar's room stays");
    assert!(has(&s, "message-avatar"));
    assert_eq!(chatcn::conversation::initials("cher"), "C");
}

// Message actions.

#[test]
fn message_actions_are_a_named_toolbar_of_named_buttons_that_call_back() {
    let presses = counter();
    let seen = presses.clone();
    let mut s = mount(move || {
        gui::div().width(600.0).child(
            message(MessageProps::new(Role::Assistant).latest(true))
                .text("Done.".to_owned())
                .child(
                    message_actions()
                        .child(message_action_copy("Copy response", || "Done.".to_owned()))
                        .child(message_action("Retry response", Icon::RotateCcw, move || bump(&seen))),
                ),
        )
    });
    let bar = with_role(&mut s, "Toolbar");
    assert_eq!(bar.first().and_then(|b| b.label.as_deref()), Some("Message actions"));
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|b| b.label)
        .collect();
    assert!(
        names.contains(&"Copy response".to_owned()) && names.contains(&"Retry response".to_owned()),
        "{names:?}"
    );
    click(&mut s, "message-action");
    assert_eq!(presses.get(), 1);
}

#[test]
fn message_actions_hide_while_the_message_streams_but_stay_in_the_tab_order_otherwise() {
    let slot: Slot<Signal<MessageState>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount(move || {
        let state = Signal::new(MessageState::Streaming);
        keep.get_or_init(|| state);
        gui::div().width(600.0).child(
            message(MessageProps::new(Role::Assistant).state(move || state.get()))
                .text("Working".to_owned())
                .child(message_actions().child(message_action("Retry response", Icon::RotateCcw, || {}))),
        )
    });
    assert!(
        with_role(&mut s, "Toolbar").iter().all(|h| h.hidden),
        "hidden from the reader while streaming"
    );
    act(&mut s, || held(&slot).set(MessageState::Done));
    assert!(
        with_role(&mut s, "Toolbar").iter().any(|h| !h.hidden),
        "not the latest: transparent, yet reachable"
    );
    assert!(has(&s, "message-action"));
}

// Message feedback.

#[test]
fn message_feedback_thumbs_up_presses_thanks_for_a_while_and_a_second_press_clears() {
    let last: Rc<Cell<Option<Option<Feedback>>>> = Rc::default();
    let seen = last.clone();
    let mut s = mount(move || {
        gui::div()
            .padding(20.0)
            .child(message_feedback().on_value_change(move |v: Option<Feedback>| seen.set(Some(v))))
    });
    click(&mut s, "message-feedback-up");
    assert_eq!(last.get(), Some(Some(Feedback::Up)));
    let up = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Good response"))
        .expect("the thumb");
    assert!(up.label.is_some());
    assert!(shows(&s, "Thanks for the feedback"));
    step(&mut s, 2_500);
    assert!(!has(&s, "message-feedback-thanks"), "gone after 2.4 s");
    click(&mut s, "message-feedback-up");
    assert_eq!(last.get(), Some(None), "the active thumb again clears it");
}

#[test]
fn message_feedback_thumbs_down_asks_why_and_hands_over_the_picked_reasons() {
    let got: Rc<OnceCell<Vec<String>>> = Rc::default();
    let seen = got.clone();
    let mut s = mount(move || {
        gui::div()
            .width(600.0)
            .padding(20.0)
            .child(message_feedback().on_reason(move |r, _| {
                seen.get_or_init(|| r);
            }))
    });
    click(&mut s, "message-feedback-down");
    assert!(has(&s, "message-feedback-reasons"));
    ok(s.click_text("Too long"));
    s.settle().expect("settled");
    click(&mut s, "message-feedback-send");
    assert_eq!(got.get().cloned(), Some(vec!["Too long".to_owned()]));
    assert!(!has(&s, "message-feedback-reasons"));
    assert!(shows(&s, "Thanks for the feedback"));
}

#[test]
fn message_feedback_follows_a_rating_set_by_the_caller() {
    let slot: Slot<Signal<Option<Feedback>>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount(move || {
        let rating = Signal::new(None);
        keep.get_or_init(|| rating);
        gui::div()
            .width(600.0)
            .padding(20.0)
            .child(message_feedback().value(rating))
    });
    act(&mut s, || held(&slot).set(Some(Feedback::Down)));
    assert!(
        has(&s, "message-feedback-reasons"),
        "the caller's thumbs down asks why too"
    );
    act(&mut s, || held(&slot).set(None));
    assert!(!has(&s, "message-feedback-reasons"));
    act(&mut s, || held(&slot).set(Some(Feedback::Up)));
    assert!(shows(&s, "Thanks for the feedback"));
}

// Message edit.

#[test]
fn message_edit_saves_the_trimmed_change_on_enter_and_warns_what_it_replaces() {
    let saved: Rc<OnceCell<String>> = Rc::default();
    let seen = saved.clone();
    let mut s = mount(move || {
        gui::div().width(560.0).child(message_edit(
            MessageEditProps::default()
                .default_value("Write a migration.".to_owned())
                .replies(3_usize)
                .on_save(move |t| {
                    seen.get_or_init(|| t);
                }),
        ))
    });
    assert!(shows(&s, "Saving replaces 3 replies"));
    // No click: the field has focus as it opens, so typing goes straight in.
    type_text(&mut s, " Add an index.  ");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        saved.get().map(String::as_str),
        Some("Write a migration. Add an index.")
    );
}

#[test]
fn message_edit_enter_during_a_composition_does_not_save() {
    let saves = counter();
    let seen = saves.clone();
    let mut s = mount(move || {
        gui::div().width(560.0).child(message_edit(
            MessageEditProps::default()
                .default_value("Book seats".to_owned())
                .on_save(move |_| bump(&seen)),
        ))
    });
    let _ = s.compose(" nihon");
    s.settle().expect("settled");
    press(&mut s, NamedKey::Enter);
    assert_eq!(saves.get(), 0, "Enter that ends a composition is the input method's");
    let _ = s.commit(" 日本");
    s.settle().expect("settled");
    press(&mut s, NamedKey::Enter);
    assert_eq!(saves.get(), 1);
}

#[test]
fn message_edit_cancels_on_escape_and_on_saving_unchanged_text() {
    let (cancels, saves) = (counter(), counter());
    let (c, v) = (cancels.clone(), saves.clone());
    let mut s = mount(move || {
        gui::div().width(560.0).child(message_edit(
            MessageEditProps::default()
                .default_value("Same".to_owned())
                .on_cancel(move || bump(&c))
                .on_save(move |_| bump(&v)),
        ))
    });
    click(&mut s, "message-edit-save");
    assert_eq!((cancels.get(), saves.get()), (1, 0), "unchanged text cancels");
    click(&mut s, "message-edit-field");
    press(&mut s, NamedKey::Escape);
    assert_eq!(cancels.get(), 2);
    assert!(!has(&s, "message-edit-warning"), "no replies, no warning");
}

// Message error.

#[test]
fn message_error_rate_limit_counts_down_and_offers_retry_only_once_it_ends() {
    let retries = counter();
    let seen = retries.clone();
    let mut s = mount(move || {
        let at = gui::clock::current_time().saturating_add(Duration::from_secs(3));
        gui::div().width(600.0).child(message_error(
            MessageErrorProps::new(MessageErrorKind::RateLimit)
                .retry_at(at)
                .on_retry(move || bump(&seen))
                .on_switch_model(|| {}),
        ))
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(shows(&s, "Retry in 3 s"));
    click(&mut s, "message-error-retry");
    assert_eq!(retries.get(), 0, "not before the countdown ends");
    step(&mut s, 1_000);
    assert!(shows(&s, "Retry in 2 s"));
    step(&mut s, 2_000);
    assert!(shows(&s, "Retry"));
    click(&mut s, "message-error-retry");
    assert_eq!(retries.get(), 1);
    assert!(has(&s, "message-error-switch"));
}

#[test]
fn message_error_kinds_offer_only_the_fixes_given_and_details_behind_a_disclosure() {
    let mut s = mount(|| {
        gui::div()
            .width(600.0)
            .display(gui::Display::Flex)
            .flex_direction(gui::FlexDirection::Column)
            .child(message_error(
                MessageErrorProps::new(MessageErrorKind::Filtered).on_edit(|| {}),
            ))
            .child(message_error(
                MessageErrorProps::new(MessageErrorKind::Generic).details(Some("HTTP 500 · req_8f2".to_owned())),
            ))
    });
    assert!(shows(&s, "Reply withheld") && shows(&s, "The reply failed"));
    assert!(has(&s, "message-error-edit"));
    assert!(!has(&s, "message-error-retry"), "no handler, no button");
    assert!(!has(&s, "message-error-details"));
    click(&mut s, "message-error-details-toggle");
    assert!(shows(&s, "HTTP 500 · req_8f2"));
}

// Suggestions and the empty state.

#[test]
fn suggestions_are_a_named_group_and_picking_one_hands_over_its_value() {
    let got: Rc<OnceCell<String>> = Rc::default();
    let seen = got.clone();
    let mut s = mount(move || {
        gui::div().width(600.0).child(
            suggestions(vec![
                Suggestion::new("Show me the diff").value(Some("Show me the diff for src/lib/runs.ts".to_owned())),
                Suggestion::new("Add the index").description(Some("created_at on runs".to_owned())),
            ])
            .variant(SuggestionsVariant::Rows)
            .label("Follow-ups")
            .on_select(move |v| {
                seen.get_or_init(|| v);
            }),
        )
    });
    let group = with_role(&mut s, "Group");
    assert!(group.iter().any(|g| g.label.as_deref() == Some("Follow-ups")));
    assert!(shows(&s, "created_at on runs"));
    click(&mut s, "suggestion");
    assert_eq!(
        got.get().map(String::as_str),
        Some("Show me the diff for src/lib/runs.ts")
    );
}

#[test]
fn empty_state_greets_with_a_heading_and_offers_at_most_four_suggestions() {
    let got: Rc<OnceCell<String>> = Rc::default();
    let seen = got.clone();
    let mut s = mount_sized(800, 600, move || {
        let items: Vec<Suggestion> = ["One", "Two", "Three", "Four", "Five"]
            .into_iter()
            .map(Suggestion::new)
            .collect();
        empty_state(
            EmptyStateProps::default()
                .title("Good evening, Daniel".to_owned())
                .description("Ask about the web app.".to_owned())
                .suggestions(items)
                .align(EmptyStateAlign::Center)
                .on_suggestion(move |p| {
                    seen.get_or_init(|| p);
                }),
            gui::div().named("composer-stand-in").height(96.0),
        )
    });
    assert!(
        with_role(&mut s, "Heading")
            .iter()
            .any(|h| h.label.is_none() || h.label.as_deref() == Some("Good evening, Daniel"))
    );
    assert_eq!(count(&s, "suggestion"), 4, "more are ignored");
    assert!(has(&s, "composer-stand-in"));
    click(&mut s, "suggestion");
    assert_eq!(got.get().map(String::as_str), Some("One"));
}

// Checkpoint.

#[test]
fn checkpoint_asks_first_says_what_is_lost_and_rewinds_on_confirm() {
    let rewinds = counter();
    let seen = rewinds.clone();
    let mut s = mount_sized(700, 480, move || {
        gui::div().width(600.0).padding(20.0).child(checkpoint(
            CheckpointProps::default()
                .time("15:42".to_owned())
                .messages(4_usize)
                .files(vec![
                    CheckpointFile::new("src/app/settings/page.tsx")
                        .additions(Some(18))
                        .deletions(Some(64)),
                ])
                .on_restore(move || bump(&seen)),
        ))
    });
    assert!(shows(&s, "15:42"));
    click(&mut s, "checkpoint-rewind");
    step(&mut s, 300);
    assert_eq!(
        text_in(&s, "checkpoint-summary").as_deref(),
        Some("This removes the 4 messages after it and undoes the changes to 1 file.")
    );
    let file = heard(&mut s)
        .into_iter()
        .find(|h| h.role == "ListItem")
        .expect("the file");
    assert_eq!(
        file.label.as_deref(),
        Some("src/app/settings/page.tsx: 18 lines added, 64 lines removed")
    );
    assert_eq!(rewinds.get(), 0, "nothing before the confirmation");
    click(&mut s, "checkpoint-confirm-rewind");
    assert_eq!(rewinds.get(), 1);
    step(&mut s, 300);
    assert!(!has(&s, "checkpoint-confirm"));
}

#[test]
fn checkpoint_does_not_open_while_disabled() {
    let mut s = mount(|| {
        gui::div()
            .width(600.0)
            .child(checkpoint(CheckpointProps::default().disabled(true)))
    });
    click(&mut s, "checkpoint-rewind");
    step(&mut s, 300);
    assert!(!has(&s, "checkpoint-confirm"));
}

// Conversation and scroll to bottom.

fn turn(id: usize) -> ChatcnMessage {
    let role = if id.is_multiple_of(2) {
        Role::User
    } else {
        Role::Assistant
    };
    ChatcnMessage::new(format!("m{id}"), role).part(ChatcnPart::text(format!(
        "Turn {id}: a paragraph long enough to take a few lines of the thread, so that the conversation scrolls."
    )))
}

fn thread_view(messages: Signal<Vec<ChatcnMessage>>) -> impl gui::IntoElement {
    conversation(
        ConversationProps::default(),
        move || messages.get(),
        |m| {
            let from = gui::untrack(|| m.get().role);
            message(MessageProps::new(from)).text(move || m.get().text())
        },
    )
    .overlay(|| scroll_to_bottom(ScrollToBottomProps::default()))
}

#[test]
fn conversation_is_a_named_log_that_opens_at_the_bottom_with_the_pill_hidden() {
    let mut s = mount_sized(480, 400, || {
        let messages = Signal::new((0..12).map(turn).collect::<Vec<_>>());
        gui::div().size(gui::pct(100.0)).child(thread_view(messages))
    });
    let log = with_role(&mut s, "Log");
    assert_eq!(log.first().and_then(|l| l.label.as_deref()), Some("Conversation"));
    assert!(shows(&s, &turn(11).text()), "opens at the latest turn");
    assert!(
        !heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Scroll to latest") && !h.hidden),
        "at the bottom the pill is hidden from the reader"
    );
}

#[test]
fn conversation_counts_turns_landing_below_a_reader_scrolled_away_and_the_pill_brings_them_back() {
    let slot: Slot<Signal<Vec<ChatcnMessage>>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(480, 400, move || {
        let messages = Signal::new((0..12).map(turn).collect::<Vec<_>>());
        keep.get_or_init(|| messages);
        gui::div().size(gui::pct(100.0)).child(thread_view(messages))
    });
    let b = bounds(&s, "conversation").expect("the thread");
    s.hover(b.x + b.width / 2.0, b.y + b.height / 2.0);
    for _ in 0..8 {
        s.wheel(-400.0);
        step(&mut s, 16);
    }
    // Where the reader is: the first turn in view, and its top.
    let (seen, top) = (0..12)
        .find_map(|i| {
            turn_top(&s, &turn(i).text())
                .filter(|y| (0.0..400.0).contains(y))
                .map(|y| (i, y))
        })
        .expect("a turn in view");
    assert!(
        turn_top(&s, &turn(11).text()).is_none_or(|y| y >= 400.0),
        "scrolled away from the latest"
    );
    // Two replies land below (a new user turn would be brought into view instead).
    act(&mut s, || held(&slot).update(|m| m.extend([turn(13), turn(15)])));
    step(&mut s, 200);
    assert_eq!(
        turn_top(&s, &turn(seen).text()),
        Some(top),
        "the reader stays where they were"
    );
    let pill = heard(&mut s)
        .into_iter()
        .find(|h| h.label.as_deref() == Some("2 new messages, scroll to latest"));
    assert!(
        pill.as_ref().is_some_and(|p| !p.hidden),
        "the pill counts what landed below: {:?}",
        heard(&mut s).iter().filter(|h| h.label.is_some()).collect::<Vec<_>>()
    );
    click(&mut s, "scroll-to-bottom");
    step(&mut s, 200);
    assert!(shows(&s, &turn(15).text()), "back at the latest");
    let last = turn_top(&s, &turn(15).text()).expect("the latest in view");
    assert!((0.0..400.0).contains(&last), "the latest turn is on screen: {last}");
    assert!(
        !heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref().is_some_and(|l| l.ends_with("scroll to latest")) && !h.hidden)
    );
}

// Message parts.

fn tool(id: &str, name: &str, state: ToolState) -> ChatcnPart {
    let mut t = ToolPart::new(id, name);
    t.state = state;
    ChatcnPart::Tool(Box::new(t))
}

#[test]
fn message_parts_groups_tools_and_sources_and_folds_the_reasoning() {
    let mut s = mount_sized(700, 700, || {
        let m = ChatcnMessage::new("a1", Role::Assistant)
            .part(ChatcnPart::reasoning("Look at the config first."))
            .part(tool("t1", "read_file", ToolState::OutputAvailable))
            .part(tool("t2", "grep", ToolState::OutputAvailable))
            .part(ChatcnPart::text("The flag is set in two places."))
            .part(ChatcnPart::SourceUrl {
                source_id: "s1".to_owned(),
                url: "https://docs.example.com/flags".to_owned(),
                title: Some("Flags".to_owned()),
            })
            .part(ChatcnPart::SourceUrl {
                source_id: "s2".to_owned(),
                url: "https://example.org/config".to_owned(),
                title: None,
            });
        gui::div().width(600.0).child(message_parts(MessagePartsProps::new(m)))
    });
    assert_eq!(count(&s, "message-tool-group"), 1, "two calls in a row are one group");
    assert_eq!(count(&s, "message-sources"), 1);
    assert_eq!(count(&s, "message-source"), 2);
    assert!(texts(&s).iter().any(|t| t.contains("The flag is set in two places.")));
    assert!(has(&s, "message-reasoning-toggle"));
    assert!(!has(&s, "message-reasoning-text"), "finished reasoning is folded");
    click(&mut s, "message-reasoning-toggle");
    step(&mut s, 300);
    assert!(has(&s, "message-reasoning-text"));
}

#[test]
fn message_parts_shows_stopped_tools_as_cancelled() {
    let mut s = mount_sized(700, 500, || {
        let m = ChatcnMessage::new("a1", Role::Assistant).part(tool("t1", "search", ToolState::InputAvailable));
        gui::div()
            .width(600.0)
            .child(message_parts(MessagePartsProps::new(m).stopped(true)))
    });
    assert!(texts(&s).iter().any(|t| t.contains("Cancelled")), "{:?}", texts(&s));
    step(&mut s, 100);
}

// Open in chat.

#[test]
fn open_in_chat_shows_the_prompt_first_and_hands_over_the_encoded_address() {
    let opened: Rc<Log<Vec<(String, String)>>> = Rc::default();
    let seen = opened.clone();
    let mut s = mount_sized(700, 600, move || {
        gui::div().padding(20.0).child(open_in_chat(
            OpenInChatProps::new("how to proof dough".to_owned()).on_open(move |id, url| seen.push((id, url))),
        ))
    });
    click(&mut s, "open-in-chat");
    step(&mut s, 300);
    assert_eq!(text_in(&s, "open-in-chat-query").as_deref(), Some("how to proof dough"));
    assert_eq!(
        with_role(&mut s, "MenuItem").len(),
        6,
        "five assistants and Copy prompt"
    );
    assert!(
        shows(&s, ", opens in a new tab"),
        "each assistant says it leaves the page"
    );
    ok(s.click_text("Claude"));
    step(&mut s, 300);
    assert_eq!(
        opened.all().as_slice(),
        &[(
            "claude".to_owned(),
            "https://claude.ai/new?q=how%20to%20proof%20dough".to_owned()
        )]
    );
    assert_eq!(encode_query("a&b c/é"), "a%26b%20c%2F%C3%A9");
}

// Compaction marker.

#[test]
fn compaction_marker_says_what_it_summarizes_and_opens_the_summary() {
    let slot: Slot<Signal<CompactionStatus>> = Rc::default();
    let keep = slot.clone();
    let originals = counter();
    let seen = originals.clone();
    let mut s = mount_sized(700, 500, move || {
        let status = Signal::new(CompactionStatus::Compacting);
        keep.get_or_init(|| status);
        gui::div().width(600.0).child(compaction_marker(
            CompactionMarkerProps::default()
                .status(move || status.get())
                .messages(31_usize)
                .tokens(Some((182_400_u64, 23_900_u64, 200_000_u64)))
                .summary(vec![
                    "The roof hatch latch is broken.".to_owned(),
                    "Survey the stair.".to_owned(),
                ])
                .on_show_originals(move || bump(&seen)),
        ))
    });
    let status = heard(&mut s)
        .into_iter()
        .find(|h| h.role == "Status")
        .expect("a live label");
    assert_eq!(
        status.label.as_deref(),
        Some("Summarizing 31 earlier messages, 182k tokens")
    );
    act(&mut s, || held(&slot).set(CompactionStatus::Done));
    step(&mut s, 400);
    let trigger = with_role(&mut s, "Button").into_iter().next().expect("the marker");
    assert_eq!(
        trigger.label.as_deref(),
        Some("Earlier messages summarized, 31 messages, 182k to 24k tokens")
    );
    assert_eq!(trigger.expanded, Some(false));
    assert!(!has(&s, "compaction-summary"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    assert_eq!(count(&s, "compaction-summary-paragraph"), 2, "the keyboard opens it");
    click(&mut s, "compaction-show-originals");
    assert_eq!(originals.get(), 1);
    assert_eq!(format_tokens(6_100), "6.1k");
    assert_eq!(format_tokens(900), "900");
}

#[test]
fn compaction_marker_failure_is_an_alert_with_a_retry_and_what_to_do() {
    let retries = counter();
    let seen = retries.clone();
    let mut s = mount_sized(700, 400, move || {
        gui::div().width(600.0).child(compaction_marker(
            CompactionMarkerProps::default()
                .status(CompactionStatus::Error)
                .on_retry(move || bump(&seen)),
        ))
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(shows(
        &s,
        "The thread is near its limit, so retry before you send more."
    ));
    click(&mut s, "compaction-marker-retry");
    assert_eq!(retries.get(), 1);
}

// Long message collapse.

fn long_text(paragraphs: usize) -> String {
    (0..paragraphs)
        .map(|i| {
            format!("Paragraph {i}: the east stair has a crack above the second landing and comes back every winter.")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[test]
fn long_message_folds_says_what_is_hidden_and_opens_by_key() {
    let mut s = mount_sized(700, 1400, || {
        // The root fills the window; the column inside it is the message's width.
        gui::div().child(
            gui::div()
                .width(360.0)
                .child(long_message_content(LongMessageProps::new(long_text(8)))),
        )
    });
    step(&mut s, 50);
    let folded = bounds(&s, "long-message-text").expect("the text").height;
    assert!(
        folded <= 288.0 + 24.0 + 0.5,
        "folded to the break plus a line: {folded}"
    );
    let toggle = with_role(&mut s, "Button").into_iter().next().expect("Show all");
    assert_eq!(toggle.expanded, Some(false));
    assert!(
        toggle
            .label
            .as_deref()
            .is_some_and(|l| l.starts_with("Show all, ") && l.ends_with("more lines"))
    );
    // The reader hears the whole message, fade or not.
    assert!(texts(&s).iter().any(|t| t.starts_with("Paragraph 7")));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 50);
    let open = bounds(&s, "long-message-text").expect("the text").height;
    assert!(open > folded + 100.0, "{open} after {folded}");
    let toggle = with_role(&mut s, "Button").into_iter().next().expect("Show less");
    assert_eq!(toggle.label.as_deref(), Some("Show less"));
    click(&mut s, "long-message-toggle");
    step(&mut s, 50);
    assert!((bounds(&s, "long-message-text").expect("the text").height - folded).abs() < 0.5);
}

#[test]
fn long_message_short_or_off_has_no_toggle() {
    let mut s = mount_sized(700, 1400, || {
        gui::div()
            .width(360.0)
            .child(long_message_content(LongMessageProps::new(
                "Can you check the load limit?".to_owned(),
            )))
            .child(long_message_content(
                LongMessageProps::new(long_text(8)).collapsible(false),
            ))
    });
    step(&mut s, 50);
    assert!(!has(&s, "long-message-toggle"));
}

#[test]
fn long_message_streaming_is_never_folded_and_keeps_show_less_after() {
    let slot: Slot<Signal<bool>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(700, 1400, move || {
        let streaming = Signal::new(false);
        keep.get_or_init(|| streaming);
        gui::div().width(360.0).child(long_message_content(
            LongMessageProps::new(long_text(8)).streaming(move || streaming.get()),
        ))
    });
    step(&mut s, 50);
    assert!(has(&s, "long-message-toggle"), "history arrives folded");
    act(&mut s, || held(&slot).set(true));
    step(&mut s, 50);
    assert!(
        !has(&s, "long-message-toggle"),
        "not folded under the reader while it streams"
    );
    act(&mut s, || held(&slot).set(false));
    step(&mut s, 50);
    let toggle = with_role(&mut s, "Button").into_iter().next().expect("Show less");
    assert_eq!(toggle.label.as_deref(), Some("Show less"));
    assert_eq!(toggle.expanded, Some(true));
}

#[test]
fn long_message_cut_lands_on_a_break_in_range_or_a_line() {
    let rows = [(0.0, 48.0), (72.0, 168.0), (192.0, 264.0), (288.0, 360.0)];
    assert_eq!(collapse_at(&rows, 360.0, 288.0, 0.4), Some(312.0));
    assert_eq!(collapse_at(&rows, 360.0, 60.0, 0.4), Some(72.0));
    assert_eq!(hidden_lines(&rows, 312.0), 3);
}

// Retry with model.

fn models() -> Vec<RetryModel> {
    vec![
        RetryModel::new("sonnet", "Claude Sonnet 5.5").note(Some("Balanced".to_owned())),
        RetryModel::new("opus", "Claude Opus 5.5"),
        RetryModel::new("astra", "GPT-6.1 Astra"),
    ]
}

#[test]
fn retry_with_model_names_the_model_and_hands_over_the_choice() {
    let picked: Rc<Log<Vec<(String, RetryMode)>>> = Rc::default();
    let seen = picked.clone();
    let mut s = mount_sized(700, 600, move || {
        gui::div().padding(20.0).child(retry_with_model(
            RetryWithModelProps::new(models(), "sonnet".to_owned()).on_retry(move |id, mode| seen.push((id, mode))),
        ))
    });
    let trigger = with_role(&mut s, "Button").into_iter().next().expect("the trigger");
    assert_eq!(trigger.label.as_deref(), Some("Retry response"));
    click(&mut s, "retry-with-model");
    step(&mut s, 300);
    assert_eq!(
        text_in(&s, "retry-same-model-name").as_deref(),
        Some("Claude Sonnet 5.5")
    );
    assert_eq!(
        with_role(&mut s, "MenuItem").len(),
        4,
        "the seed retry and three models"
    );
    assert_eq!(count(&s, "retry-model-current"), 1, "one model is read as current");
    ok(s.click_text("GPT-6.1 Astra"));
    step(&mut s, 300);
    click(&mut s, "retry-with-model");
    step(&mut s, 300);
    ok(s.click_text("Same model, new seed"));
    assert_eq!(
        picked.all().as_slice(),
        &[
            ("astra".to_owned(), RetryMode::Model),
            ("sonnet".to_owned(), RetryMode::Seed)
        ]
    );
}

#[test]
fn retry_with_model_does_not_open_while_disabled() {
    let mut s = mount_sized(700, 600, || {
        gui::div().padding(20.0).child(retry_with_model(
            RetryWithModelProps::new(models(), "sonnet".to_owned()).disabled(true),
        ))
    });
    click(&mut s, "retry-with-model");
    step(&mut s, 300);
    assert!(with_role(&mut s, "MenuItem").is_empty());
}

#[test]
fn response_versions_add_shows_writing_fail_goes_back_and_settle_keeps_it() {
    let slot: Slot<ResponseVersionsState> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(700, 400, move || {
        let v = use_response_versions(vec![ResponseVersion::new("v1", "Claude Sonnet 5.5")]);
        keep.get_or_init(|| v);
        gui::div()
            .padding(20.0)
            .child(response_versions(move || v.versions()).state(v))
    });
    assert!(shows(&s, "Claude Sonnet 5.5"));
    assert!(!has(&s, "branch-navigator"), "one version: the label alone");
    act(&mut s, || {
        held(&slot).add(ResponseVersion::new("v2", "Claude Opus 5.5"))
    });
    step(&mut s, 200);
    assert!(shows(&s, "Writing with Claude Opus 5.5"));
    assert!(
        with_role(&mut s, "Group")
            .iter()
            .any(|g| g.label.as_deref() == Some("Version 2 of 2"))
    );
    act(&mut s, || held(&slot).fail("v2"));
    step(&mut s, 200);
    assert!(shows(&s, "Claude Sonnet 5.5"));
    assert_eq!(gui::untrack(|| held(&slot).versions().len()), 1);
    act(&mut s, || {
        held(&slot).add(ResponseVersion::new("v3", "Claude Sonnet 5.5").seed(true));
        held(&slot).add(ResponseVersion::new("v3", "Claude Sonnet 5.5").seed(true));
    });
    act(&mut s, || held(&slot).settle("v3", "The coast bus at 08:15."));
    step(&mut s, 200);
    assert_eq!(gui::untrack(|| held(&slot).versions().len()), 2, "an id is kept once");
    assert!(shows(&s, "new seed"));
    assert!(
        with_role(&mut s, "Group")
            .iter()
            .any(|g| g.label.as_deref() == Some("Version 2 of 2"))
    );
}

// Sources first answer.

fn bake_sources(n: usize) -> Vec<AnswerSource> {
    (0..n)
        .map(|i| {
            AnswerSource::new(
                format!("Bulk fermentation note {i}"),
                format!("https://site{i}.example.net/a"),
            )
        })
        .collect()
}

#[test]
fn sources_first_answer_holds_skeletons_while_searching_and_fills_them_in() {
    let slot: Slot<Signal<Vec<AnswerSource>>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(900, 600, move || {
        let sources = Signal::new(Vec::new());
        keep.get_or_init(|| sources);
        gui::div().width(800.0).child(
            sources_first_answer(
                SourcesFirstProps::new(move || sources.get())
                    .status(SourcesStatus::Searching)
                    .expected(Some(4)),
            )
            .child(gui::text("At 24 °C, plan on four hours.")),
        )
    });
    assert!(shows(&s, "Searching"));
    assert_eq!(count(&s, "sources-first-skeleton"), 4);
    act(&mut s, || held(&slot).set(bake_sources(2)));
    step(&mut s, 50);
    assert_eq!(count(&s, "sources-first-card"), 2);
    assert_eq!(count(&s, "sources-first-skeleton"), 2, "the geometry holds");
}

#[test]
fn sources_first_answer_folds_the_rest_into_one_card_and_opens_them_in_place() {
    let opened: Rc<Log<Vec<(usize, String)>>> = Rc::default();
    let seen = opened.clone();
    let mut s = mount_sized(900, 800, move || {
        gui::div().width(800.0).child(
            sources_first_answer(
                SourcesFirstProps::new(bake_sources(7))
                    .read(Some(19))
                    .on_open(move |i, url| seen.push((i, url))),
            )
            .child(cite_text(
                "Plan on four to five hours [1]. Each degree warmer shortens it [2].".to_owned(),
            )),
        )
    });
    assert_eq!(count(&s, "sources-first-card"), 3);
    let list = with_role(&mut s, "List").into_iter().next().expect("the cards");
    assert_eq!(list.label.as_deref(), Some("7 sources"));
    let link = with_role(&mut s, "Link").into_iter().next().expect("a card");
    assert_eq!(
        link.label.as_deref(),
        Some("Source 1: Bulk fermentation note 0, site0.example.net")
    );
    let more = with_role(&mut s, "Button").into_iter().next().expect("the rest");
    assert_eq!(more.label.as_deref(), Some("4 more sources"));
    assert_eq!(more.expanded, Some(false));
    click(&mut s, "sources-first-more");
    step(&mut s, 50);
    assert_eq!(count(&s, "sources-first-card"), 7);
    click(&mut s, "sources-first-card");
    assert_eq!(opened.all().first().map(|(i, _)| *i), Some(0));
}

#[test]
fn sources_first_answer_failure_and_no_search_say_so() {
    let retries = counter();
    let seen = retries.clone();
    let mut s = mount_sized(900, 600, move || {
        gui::div()
            .width(800.0)
            .child(sources_first_answer(
                SourcesFirstProps::default()
                    .status(SourcesStatus::Error)
                    .on_retry(move || bump(&seen)),
            ))
            .child(sources_first_answer(SourcesFirstProps::default()))
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "sources-first-retry");
    assert_eq!(retries.get(), 1);
    assert!(shows(&s, "Answered without searching"));
    assert!(!has(&s, "sources-first-cards"));
}

// Round 2 regressions (CHATCN-B01 r1 review).

fn sourced(url: &str) -> ChatcnMessage {
    ChatcnMessage::new("a1", Role::Assistant).part(ChatcnPart::SourceUrl {
        source_id: "source".to_owned(),
        url: url.to_owned(),
        title: Some("Timetable".to_owned()),
    })
}

#[test]
fn message_parts_source_follows_a_new_url_under_the_same_id() {
    let slot: Slot<Signal<ChatcnMessage>> = Rc::default();
    let keep = slot.clone();
    let opened: Rc<Log<Vec<String>>> = Rc::default();
    let seen = opened.clone();
    let mut s = mount_sized(700, 400, move || {
        let m = Signal::new(sourced("https://old.example.com/"));
        keep.get_or_init(|| m);
        gui::div().width(600.0).child(message_parts(
            MessagePartsProps::new(move || m.get()).on_open_url(move |u| seen.push(u)),
        ))
    });
    act(&mut s, || held(&slot).set(sourced("https://new.example.com/")));
    click(&mut s, "message-source");
    assert_eq!(opened.all().as_slice(), &["https://new.example.com/".to_owned()]);
}

#[test]
fn sources_first_card_follows_a_source_changed_in_place() {
    let slot: Slot<Signal<Vec<AnswerSource>>> = Rc::default();
    let keep = slot.clone();
    let opened: Rc<Log<Vec<String>>> = Rc::default();
    let seen = opened.clone();
    let mut s = mount_sized(900, 600, move || {
        let sources = Signal::new(vec![AnswerSource::new("Old", "https://old.example.com/a")]);
        keep.get_or_init(|| sources);
        gui::div().width(800.0).child(sources_first_answer(
            SourcesFirstProps::new(move || sources.get()).on_open(move |_, url| seen.push(url)),
        ))
    });
    act(&mut s, || {
        held(&slot).set(vec![AnswerSource::new("New", "https://new.example.com/a")])
    });
    click(&mut s, "sources-first-card");
    assert_eq!(opened.all().as_slice(), &["https://new.example.com/a".to_owned()]);
    let link = with_role(&mut s, "Link").into_iter().next().expect("the card");
    assert_eq!(link.label.as_deref(), Some("Source 1: New, new.example.com"));
}

#[test]
fn checkpoint_file_follows_new_counts_under_the_same_path() {
    let slot: Slot<Signal<u32>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(700, 480, move || {
        let added = Signal::new(18_u32);
        keep.get_or_init(|| added);
        gui::div().width(600.0).padding(20.0).child(checkpoint(
            CheckpointProps::default()
                .messages(4_usize)
                .files(move || vec![CheckpointFile::new("src/app.rs").additions(Some(added.get()))]),
        ))
    });
    click(&mut s, "checkpoint-rewind");
    step(&mut s, 300);
    act(&mut s, || held(&slot).set(20));
    step(&mut s, 50);
    let file = heard(&mut s)
        .into_iter()
        .find(|h| h.role == "ListItem")
        .expect("the file");
    assert_eq!(file.label.as_deref(), Some("src/app.rs: 20 lines added"));
}

#[test]
fn message_actions_cannot_be_pressed_by_key_while_the_message_streams() {
    let retries = counter();
    let seen = retries.clone();
    let mut s = mount(move || {
        gui::div().width(600.0).child(
            message(MessageProps::new(Role::Assistant).state(MessageState::Streaming))
                .text("Working".to_owned())
                .child(message_actions().child(message_action("Retry response", Icon::RotateCcw, move || bump(&seen)))),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    press(&mut s, NamedKey::Space);
    assert_eq!(retries.get(), 0, "hidden actions do not run");
}

#[test]
fn response_versions_fail_goes_back_to_the_version_it_came_from_by_id() {
    let slot: Slot<ResponseVersionsState> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(700, 400, move || {
        let v = use_response_versions(vec![
            ResponseVersion::new("a", "Model A").pending(true),
            ResponseVersion::new("b", "Model B"),
            ResponseVersion::new("c", "Model C"),
        ]);
        keep.get_or_init(|| v);
        gui::div()
            .padding(20.0)
            .child(response_versions(move || v.versions()).state(v))
    });
    act(&mut s, || held(&slot).set_index(1));
    act(&mut s, || held(&slot).add(ResponseVersion::new("d", "Model D")));
    act(&mut s, || held(&slot).fail("a"));
    act(&mut s, || held(&slot).fail("d"));
    assert_eq!(
        gui::untrack(|| held(&slot).current()).map(|v| v.id).as_deref(),
        Some("b")
    );
}

#[test]
fn response_versions_uncontrolled_moves_with_the_arrow_keys() {
    let mut s = mount_sized(700, 400, || {
        gui::div().padding(20.0).child(response_versions(vec![
            ResponseVersion::new("a", "Model A"),
            ResponseVersion::new("b", "Model B"),
            ResponseVersion::new("c", "Model C"),
        ]))
    });
    assert!(shows(&s, "Model C"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowLeft);
    step(&mut s, 200);
    assert!(shows(&s, "Model B"), "{:?}", texts(&s));
    assert!(
        with_role(&mut s, "Group")
            .iter()
            .any(|g| g.label.as_deref() == Some("Version 2 of 3"))
    );
}

#[test]
fn message_feedback_popover_thumbs_down_twice_clears_the_rating() {
    let last: Rc<Cell<Option<Option<Feedback>>>> = Rc::default();
    let seen = last.clone();
    let mut s = mount_sized(700, 500, move || {
        gui::div().padding(20.0).child(
            message_feedback()
                .reason_mode(ReasonMode::Popover)
                .on_value_change(move |v| seen.set(Some(v))),
        )
    });
    click(&mut s, "message-feedback-down");
    step(&mut s, 300);
    assert_eq!(last.get(), Some(Some(Feedback::Down)));
    press(&mut s, NamedKey::Escape);
    step(&mut s, 300);
    click(&mut s, "message-feedback-down");
    step(&mut s, 300);
    assert_eq!(last.get(), Some(None), "the same toggle rule as the chips");
}

#[test]
fn message_feedback_popover_note_starts_empty_each_time() {
    let notes: Rc<Log<Vec<Option<String>>>> = Rc::default();
    let heard = notes.clone();
    let mut s = mount_sized(700, 500, move || {
        gui::div().padding(20.0).child(
            message_feedback()
                .reason_mode(ReasonMode::Popover)
                .on_reason(move |_, n| heard.push(n)),
        )
    });
    click(&mut s, "message-feedback-down");
    step(&mut s, 300);
    click(&mut s, "message-feedback-note");
    type_text(&mut s, "too long");
    press(&mut s, NamedKey::Escape);
    step(&mut s, 300);
    // Clear, then ask again: a new session starts from an empty note, so sending it sends no note.
    click(&mut s, "message-feedback-down");
    step(&mut s, 300);
    click(&mut s, "message-feedback-down");
    step(&mut s, 300);
    click(&mut s, "message-feedback-send");
    step(&mut s, 300);
    assert_eq!(
        *notes.all(),
        vec![None],
        "the abandoned note leaked into the next session"
    );
}

#[test]
fn conversation_does_not_count_history_prepended_above_as_unread() {
    let slot: Slot<(Signal<Vec<ChatcnMessage>>, Signal<usize>)> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(480, 400, move || {
        let messages = Signal::new((10..22).map(turn).collect::<Vec<_>>());
        let unread = Signal::new(0_usize);
        keep.get_or_init(|| (messages, unread));
        gui::div().size(gui::pct(100.0)).child(
            conversation(
                ConversationProps::default(),
                move || messages.get(),
                |m| {
                    let from = gui::untrack(|| m.get().role);
                    message(MessageProps::new(from)).text(move || m.get().text())
                },
            )
            .overlay(move || {
                let handle = chatcn::conversation::use_conversation().expect("inside");
                gui::Effect::new(move || unread.set(handle.unread()));
                gui::div()
            }),
        )
    });
    let b = bounds(&s, "conversation").expect("the thread");
    s.hover(b.x + b.width / 2.0, b.y + b.height / 2.0);
    for _ in 0..8 {
        s.wheel(-400.0);
        step(&mut s, 16);
    }
    let (messages, unread) = held(&slot);
    act(&mut s, || {
        messages.update(|m| m.splice(0..0, (0..10).map(turn)).for_each(drop))
    });
    step(&mut s, 100);
    assert_eq!(gui::untrack(|| unread.get()), 0, "older history is not new");
    act(&mut s, || messages.update(|m| m.push(turn(23))));
    step(&mut s, 100);
    assert_eq!(gui::untrack(|| unread.get()), 1);
}

/// The top of the turn whose text is `text`, from the conversation's top.
fn turn_top(s: &gui::Scenario, text: &str) -> Option<f32> {
    let nodes = &s.last().nodes;
    let top = bounds(s, "conversation")?.y;
    let at = nodes.iter().position(|n| match &n.content {
        gui::layout::Content::Text { content, .. } => content.as_ref() == text,
        _ => false,
    })?;
    let mut i = at;
    loop {
        let n = nodes.get(i)?;
        if n.name == Some("conversation-turn") {
            return Some(n.bounds(gui::inspect::OUTSIDE).y - top);
        }
        i = n.parent?;
    }
}

#[test]
fn conversation_brings_a_new_user_turn_to_its_anchor_offset() {
    let slot: Slot<Signal<Vec<ChatcnMessage>>> = Rc::default();
    let keep = slot.clone();
    let mut s = mount_sized(480, 600, move || {
        let messages = Signal::new((0..12).map(turn).collect::<Vec<_>>());
        keep.get_or_init(|| messages);
        gui::div().size(gui::pct(100.0)).child(thread_view(messages))
    });
    act(&mut s, || held(&slot).update(|m| m.push(turn(12))));
    step(&mut s, 600);
    assert_eq!(turn_top(&s, &turn(12).text()), Some(24.0));
}

/// Conversation 2 (CHATCN-B02).
mod conversation_2 {
    use super::*;
    use chatcn::conversation::{
        ConversationDividerProps, DividerAlign, DividerDate, conversation_divider, format_divider_date, group_digits,
    };

    #[test]
    fn conversation_divider_dates_read_today_yesterday_then_the_day() {
        let now = Some(DividerDate::new(2026, 10, 14));
        assert_eq!(format_divider_date(DividerDate::new(2026, 10, 14), now), "Today");
        assert_eq!(format_divider_date(DividerDate::new(2026, 10, 13), now), "Yesterday");
        assert_eq!(format_divider_date(DividerDate::new(2026, 10, 12), now), "Mon 12 Oct");
        assert_eq!(
            format_divider_date(DividerDate::new(2025, 12, 31), now),
            "Wed 31 Dec 2025"
        );
        assert_eq!(
            format_divider_date(DividerDate::new(2026, 1, 1), Some(DividerDate::new(2025, 12, 31))),
            "Thu 1 Jan 2026"
        );
        assert_eq!(group_digits(12_480), "12,480");
        assert_eq!(group_digits(999), "999");
    }

    #[test]
    fn conversation_divider_date_is_a_level_3_heading_and_unread_counts_in_words() {
        let mut s = mount(|| {
            gui::div()
                .width(500.0)
                .child(conversation_divider(ConversationDividerProps::date_of(
                    DividerDate::new(2026, 10, 13),
                    Some(DividerDate::new(2026, 10, 14)),
                )))
                .child(conversation_divider(ConversationDividerProps::unread(1_234_u64)))
        });
        assert!(shows(&s, "Yesterday"));
        assert!(shows(&s, "1,234 new messages"));
        assert_eq!(with_role(&mut s, "Heading").len(), 1);
        assert!(has(&s, "conversation-divider-dot"));
    }

    #[test]
    fn conversation_divider_follows_a_count_and_shows_its_action_as_a_button() {
        let slot: Slot<Signal<u64>> = Rc::default();
        let keep = slot.clone();
        let pressed = Rc::new(Cell::new(0));
        let p = pressed.clone();
        let mut s = mount(move || {
            let n = Signal::new(3_u64);
            keep.get_or_init(|| n);
            gui::div()
                .width(500.0)
                .child(conversation_divider(ConversationDividerProps::unread(move || n.get())))
                .child(conversation_divider(
                    ConversationDividerProps::resume()
                        .align(DividerAlign::Start)
                        .action("Jump to latest".to_owned(), move || p.set(p.get() + 1)),
                ))
        });
        assert!(shows(&s, "3 new messages"));
        act(&mut s, || held(&slot).set(4));
        assert!(shows(&s, "4 new messages"));
        assert!(shows(&s, "You left off here"));
        click(&mut s, "conversation-divider-action");
        assert_eq!(pressed.get(), 1);
        assert_eq!(with_role(&mut s, "Button").len(), 1);
    }

    #[test]
    fn conversation_divider_pinned_takes_a_surface_without_moving_its_line() {
        let slot: Slot<Signal<bool>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let pinned = Signal::new(false);
            keep.get_or_init(|| pinned);
            gui::div().width(500.0).child(conversation_divider(
                ConversationDividerProps::date_of(DividerDate::new(2026, 10, 14), None)
                    .sticky(true)
                    .pinned(move || pinned.get()),
            ))
        });
        let before = bounds(&s, "conversation-divider").expect("divider");
        act(&mut s, || held(&slot).set(true));
        step(&mut s, 200);
        let after = bounds(&s, "conversation-divider").expect("divider");
        assert_eq!(before.height, after.height);
        assert!(shows(&s, "Wed 14 Oct 2026"));
    }

    use chatcn::conversation::{MessageSkeletonItem, MessageSkeletonProps, message_skeleton};

    #[test]
    fn message_skeleton_holds_its_room_hidden_for_200_ms_then_shows() {
        let mut s = mount_sized(640, 800, || {
            gui::div()
                .width(600.0)
                .child(message_skeleton(MessageSkeletonProps::default()))
        });
        let held = bounds(&s, "message-skeleton").expect("skeleton");
        assert!(held.height > 100.0, "the room is held from the first frame");
        assert_eq!(count(&s, "message"), 4);
        let status = with_role(&mut s, "Status");
        assert!(
            status
                .iter()
                .any(|h| h.label.as_deref() == Some("Loading earlier messages"))
        );
        step(&mut s, 190);
        let shown = |s: &gui::Scenario| {
            s.last()
                .nodes
                .iter()
                .find(|n| n.name == Some("message-skeleton"))
                .map(|n| n.look.opacity)
        };
        assert_eq!(shown(&s), Some(0.0));
        step(&mut s, 200);
        assert_eq!(shown(&s), Some(1.0));
        assert_eq!(bounds(&s, "message-skeleton").map(|b| b.height), Some(held.height));
    }

    #[test]
    fn message_skeleton_draws_the_same_lines_for_a_seed_and_the_lines_an_item_asks() {
        let a = MessageSkeletonProps::default().seed(5).shape();
        assert_eq!(a, MessageSkeletonProps::default().seed(5).shape());
        assert_ne!(a, MessageSkeletonProps::default().seed(6).shape());
        assert_eq!(a.first().map(|m| m.0), Some(Role::User));
        assert_eq!(a.get(1).map(|m| m.0), Some(Role::Assistant));
        let items = MessageSkeletonProps::default()
            .items(vec![
                MessageSkeletonItem::new(Role::Assistant).lines(Some(3)),
                MessageSkeletonItem::new(Role::User).chars(Some(130)),
            ])
            .shape();
        assert_eq!(items.iter().map(|m| m.1.len()).collect::<Vec<_>>(), vec![3, 3]);
    }

    use chatcn::conversation::{FollowUp, FollowUpsProps, follow_ups};

    fn questions() -> Vec<FollowUp> {
        ["First question?", "Second question?", "Third question?"]
            .into_iter()
            .map(FollowUp::from)
            .collect()
    }

    #[test]
    fn follow_ups_send_on_click_and_by_key_with_one_tab_stop() {
        let got: Rc<Log<Vec<String>>> = Rc::default();
        let g = got.clone();
        let mut s = mount(move || {
            gui::div().width(500.0).child(follow_ups(
                FollowUpsProps::new(questions()).on_select(move |t, _| g.push(t)),
            ))
        });
        assert_eq!(count(&s, "follow-up"), 3);
        assert!(shows(&s, "Related"));
        click(&mut s, "follow-up");
        assert_eq!(got.all().as_slice(), ["First question?"]);
        press(&mut s, NamedKey::ArrowDown);
        press(&mut s, NamedKey::Enter);
        assert_eq!(got.all().last().map(String::as_str), Some("Second question?"));
        press(&mut s, NamedKey::End);
        press(&mut s, NamedKey::Space);
        assert_eq!(got.all().last().map(String::as_str), Some("Third question?"));
        press(&mut s, NamedKey::Home);
        press(&mut s, NamedKey::Enter);
        assert_eq!(got.all().last().map(String::as_str), Some("First question?"));
        let rows = bounds(&s, "follow-up").expect("row");
        assert!(rows.height >= 44.0);
    }

    #[test]
    fn follow_ups_streaming_holds_room_and_the_partial_row_cannot_be_chosen() {
        let slot: Slot<(Signal<Vec<FollowUp>>, Signal<bool>)> = Rc::default();
        let keep = slot.clone();
        let got = Rc::new(Cell::new(0));
        let g = got.clone();
        let mut s = mount(move || {
            let items = Signal::new(vec![FollowUp::new("Half a")]);
            let streaming = Signal::new(true);
            keep.get_or_init(|| (items, streaming));
            gui::div().width(500.0).child(follow_ups(
                FollowUpsProps::new(move || items.get())
                    .streaming(move || streaming.get())
                    .expected(3)
                    .on_select(move |_, _| g.set(g.get() + 1)),
            ))
        });
        assert_eq!(count(&s, "follow-up-placeholder"), 2);
        assert!(has(&s, "follow-up-caret"));
        let tall = bounds(&s, "follow-ups").expect("list").height;
        click(&mut s, "follow-up");
        assert_eq!(got.get(), 0, "the partial row waits until it is complete");
        let (items, streaming) = held(&slot);
        act(&mut s, || {
            items.set(vec![FollowUp::new("Half a question?"), FollowUp::new("Next")])
        });
        assert_eq!(count(&s, "follow-up-placeholder"), 1);
        assert_eq!(bounds(&s, "follow-ups").map(|b| b.height), Some(tall));
        act(&mut s, || streaming.set(false));
        assert!(!has(&s, "follow-up-caret"));
        assert_eq!(count(&s, "follow-up-placeholder"), 0);
        let said = with_role(&mut s, "Status");
        assert!(said.iter().any(|h| h.label.as_deref() == Some("2 related questions")));
        click(&mut s, "follow-up");
        assert_eq!(got.get(), 1);
    }

    use chatcn::conversation::{
        ChatcnQuote, QuoteReplyBlockProps, QuoteReplyTriggerProps, create_quote, quote_reply_block, quote_reply_chip,
        quote_reply_trigger, with_quote,
    };

    #[test]
    fn quote_reply_helpers_collapse_cap_and_prepend_a_blockquote() {
        let q = create_quote("  three   attempts\n with backoff ", Some("m-1".to_owned()), 1200);
        assert_eq!(q.text, "three attempts with backoff");
        assert_eq!(q.message_id.as_deref(), Some("m-1"));
        assert_eq!(create_quote("abcdefghij", None, 5).text, "abcd…");
        assert_eq!(with_quote("Why?", Some(&q)), "> three attempts with backoff\n\nWhy?");
        assert_eq!(with_quote("Why?", None), "Why?");
    }

    #[test]
    fn quote_reply_toolbar_follows_its_selection_and_replies_by_key() {
        let slot: Slot<Signal<String>> = Rc::default();
        let keep = slot.clone();
        let got: Rc<Log<Vec<ChatcnQuote>>> = Rc::default();
        let g = got.clone();
        let mut s = mount(move || {
            let sel = Signal::new(String::new());
            keep.get_or_init(|| sel);
            gui::div().padding_top(60.0).width(500.0).child(quote_reply_trigger(
                QuoteReplyTriggerProps::default()
                    .selection(move || sel.get())
                    .message_id(Some("m-9".to_owned()))
                    .on_reply(move |q| g.push(q)),
                gui::text("Some answer text"),
            ))
        });
        assert!(!has(&s, "quote-reply-toolbar"));
        let sel = held(&slot);
        act(&mut s, || sel.set("a".to_owned()));
        assert!(!has(&s, "quote-reply-toolbar"), "shorter than the minimum");
        act(&mut s, || sel.set("answer text".to_owned()));
        assert!(has(&s, "quote-reply-toolbar"));
        assert_eq!(with_role(&mut s, "Toolbar").len(), 1);
        press(&mut s, NamedKey::Tab);
        press(&mut s, NamedKey::Escape);
        assert!(!has(&s, "quote-reply-toolbar"), "Escape closes it");
        act(&mut s, || sel.set("answer".to_owned()));
        assert!(has(&s, "quote-reply-toolbar"), "a new selection opens it again");
        click(&mut s, "quote-reply-reply");
        assert_eq!(got.all().len(), 1);
        assert_eq!(got.all().first().map(|q| q.text.clone()), Some("answer".to_owned()));
        assert_eq!(
            got.all().first().and_then(|q| q.message_id.clone()),
            Some("m-9".to_owned())
        );
        assert!(!has(&s, "quote-reply-toolbar"));
    }

    #[test]
    fn quote_reply_chip_offers_a_toggle_only_when_the_quote_runs_longer() {
        let removed = Rc::new(Cell::new(0));
        let r = removed.clone();
        let long = "word ".repeat(80);
        let mut s = mount(move || {
            let r = r.clone();
            gui::div()
                .width(400.0)
                .child(quote_reply_chip(ChatcnQuote::new("short")).on_remove(move || r.set(r.get() + 1)))
                .child(quote_reply_chip(ChatcnQuote::new(&long)))
        });
        step(&mut s, 50);
        assert_eq!(count(&s, "quote-reply-toggle"), 1);
        assert_eq!(count(&s, "quote-reply-remove"), 1);
        let groups = with_role(&mut s, "Group");
        assert!(
            groups
                .iter()
                .filter(|g| g.label.as_deref() == Some("Replying to"))
                .count()
                == 2
        );
        let before = bounds(&s, "quote-reply-text").map(|b| b.height);
        let clamped: Vec<f32> = s
            .last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("quote-reply-text"))
            .map(|n| n.bounds(gui::inspect::OUTSIDE).height)
            .collect();
        assert_eq!(clamped.get(1).copied(), Some(40.0), "two lines");
        click(&mut s, "quote-reply-toggle");
        let open: Vec<f32> = s
            .last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("quote-reply-text"))
            .map(|n| n.bounds(gui::inspect::OUTSIDE).height)
            .collect();
        assert!(open.get(1).copied().unwrap_or(0.0) > 40.0);
        assert_eq!(bounds(&s, "quote-reply-text").map(|b| b.height), before);
        click(&mut s, "quote-reply-remove");
        assert_eq!(removed.get(), 1);
    }

    #[test]
    fn quote_reply_block_with_on_select_is_a_jump_button() {
        let jumped = Rc::new(Cell::new(0));
        let j = jumped.clone();
        let mut s = mount(move || {
            gui::div().width(400.0).child(quote_reply_block(
                QuoteReplyBlockProps::new(ChatcnQuote::new("the quote")).on_select(move |_| j.set(j.get() + 1)),
            ))
        });
        let buttons = with_role(&mut s, "Button");
        assert!(
            buttons
                .iter()
                .any(|b| b.label.as_deref() == Some("Jump to quoted message"))
        );
        click(&mut s, "quote-reply-block");
        assert_eq!(jumped.get(), 1);
    }

    use chatcn::conversation::{
        ReadAloudJob, format_clock, format_rate, read_aloud, read_aloud_sentences, sentence_at, spread_timings,
        use_message_audio,
    };

    #[test]
    fn read_aloud_splits_sentences_and_spreads_timings_by_length() {
        let s = read_aloud_sentences("One two. Three four five six! Done? v1.2 stays");
        assert_eq!(s, ["One two.", "Three four five six!", "Done?", "v1.2 stays"]);
        let t = spread_timings(&s, 10.0);
        assert_eq!(t.len(), 4);
        assert_eq!(sentence_at(&t, 0.1), Some(0));
        assert_eq!(sentence_at(&t, 9.9), Some(3));
        assert_eq!(sentence_at(&t, 10.5), None);
        assert_eq!(format_rate(1.25), "1.25×");
        assert_eq!(format_rate(2.0), "2×");
        assert_eq!(format_clock(64.4), "1:04");
    }

    #[test]
    fn read_aloud_plays_its_length_on_the_clock_and_reports_sentences() {
        let heard: Rc<Log<Vec<Option<usize>>>> = Rc::default();
        let ended = Rc::new(Cell::new(0));
        let (h, e) = (heard.clone(), ended.clone());
        let mut s = mount(move || {
            gui::div().width(500.0).child(
                read_aloud("First one. Second one.".to_owned())
                    .duration(2.0)
                    .on_sentence_change(move |i| h.push(i))
                    .on_end(move || e.set(e.get() + 1)),
            )
        });
        assert!(has(&s, "read-aloud-button"));
        click(&mut s, "read-aloud-button");
        assert!(has(&s, "read-aloud-player"));
        assert!(
            with_role(&mut s, "Group")
                .iter()
                .any(|g| g.label.as_deref() == Some("Read aloud"))
        );
        step(&mut s, 1_500);
        assert_eq!(heard.all().as_slice(), [Some(0), Some(1)]);
        click(&mut s, "read-aloud-play");
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|b| b.label.as_deref() == Some("Play")),
            "paused"
        );
        click(&mut s, "read-aloud-play");
        step(&mut s, 1_000);
        assert_eq!(ended.get(), 1);
        assert!(has(&s, "read-aloud-button"), "back to the button at the end");
        assert_eq!(heard.all().last().copied(), Some(None));
    }

    #[test]
    fn read_aloud_speed_cycles_and_names_the_next() {
        let mut s = mount(|| {
            gui::div()
                .width(500.0)
                .child(read_aloud("Hello there.".to_owned()).duration(30.0))
        });
        click(&mut s, "read-aloud-button");
        let named = |s: &mut gui::Scenario| {
            with_role(s, "Button")
                .into_iter()
                .filter_map(|b| b.label)
                .find(|l| l.starts_with("Speed"))
        };
        assert_eq!(named(&mut s).as_deref(), Some("Speed 1×, change to 1.25×"));
        click(&mut s, "read-aloud-rate");
        click(&mut s, "read-aloud-rate");
        click(&mut s, "read-aloud-rate");
        assert_eq!(named(&mut s).as_deref(), Some("Speed 2×, change to 1×"));
        click(&mut s, "read-aloud-stop");
        assert!(has(&s, "read-aloud-button"));
    }

    #[test]
    fn read_aloud_synthesizes_once_and_a_stop_cancels_the_job() {
        let jobs: Rc<Log<Vec<ReadAloudJob>>> = Rc::default();
        let j = jobs.clone();
        let mut s = mount(move || {
            gui::div()
                .width(500.0)
                .child(read_aloud("Hello there.".to_owned()).on_synthesize(move |job| j.push(job)))
        });
        click(&mut s, "read-aloud-button");
        assert_eq!(jobs.all().len(), 1);
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|b| b.label.as_deref() == Some("Preparing audio"))
        );
        click(&mut s, "read-aloud-stop");
        let first = jobs.all().first().copied().expect("a job");
        assert!(first.is_cancelled());
        act(&mut s, || first.resolve(5.0, Vec::new()));
        assert!(has(&s, "read-aloud-button"), "a late answer is ignored");
        click(&mut s, "read-aloud-button");
        let second = jobs.all().get(1).copied().expect("a second job");
        act(&mut s, || second.resolve(5.0, Vec::new()));
        step(&mut s, 200);
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|b| b.label.as_deref() == Some("Pause"))
        );
        click(&mut s, "read-aloud-play");
        click(&mut s, "read-aloud-play");
        assert_eq!(jobs.all().len(), 2, "the audio is reused");
    }

    #[test]
    fn read_aloud_without_a_voice_is_inert() {
        let mut s = mount(|| gui::div().width(500.0).child(read_aloud("Hello.".to_owned())));
        click(&mut s, "read-aloud-button");
        assert!(!has(&s, "read-aloud-player"));
        assert!(with_role(&mut s, "Button").iter().any(|b| b.disabled));
    }

    #[test]
    fn message_audio_pauses_seeks_and_changes_speed_in_step() {
        let slot: Slot<chatcn::conversation::MessageAudio> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let a = use_message_audio(10.0);
            keep.get_or_init(|| a);
            gui::div()
        });
        let a = held(&slot);
        act(&mut s, || a.play());
        step(&mut s, 1_000);
        let at = gui::untrack(|| a.position());
        assert!((at - 1.0).abs() < 0.06, "{at}");
        act(&mut s, || a.set_rate(2.0));
        step(&mut s, 1_000);
        let at = gui::untrack(|| a.position());
        assert!((at - 3.0).abs() < 0.11, "{at}");
        act(&mut s, || a.pause());
        step(&mut s, 1_000);
        assert!((gui::untrack(|| a.position()) - at).abs() < 0.001);
        act(&mut s, || a.seek(9.9));
        act(&mut s, || a.play());
        step(&mut s, 500);
        assert!(!gui::untrack(|| a.playing()));
        assert_eq!(gui::untrack(|| a.ends()), 1);
    }

    use chatcn::conversation::{
        ExportFormat, ExportLinkJob, ExportOptions, export_filename, export_menu, from_json, to_json, to_markdown,
    };

    fn export_thread() -> Vec<ChatcnMessage> {
        let mut tool = ToolPart::new("t1", "edit_file");
        tool.state = ToolState::OutputAvailable;
        tool.input = Some(serde_json::json!({ "path": "src/queue/webhooks.ts" }));
        vec![
            ChatcnMessage::new("m1", Role::User).part(ChatcnPart::text("Retry webhooks.")),
            ChatcnMessage::new("m2", Role::Assistant)
                .part(ChatcnPart::reasoning("Bursts."))
                .part(ChatcnPart::Tool(Box::new(tool)))
                .part(ChatcnPart::text("Done."))
                .part(ChatcnPart::Data {
                    name: "plan".to_owned(),
                    id: None,
                    data: serde_json::json!({ "steps": 2 }),
                }),
        ]
    }

    #[test]
    fn export_markdown_summarizes_tools_and_keeps_reasoning_only_when_asked() {
        let md = to_markdown(
            &export_thread(),
            &ExportOptions::default().title(Some("Retries".to_owned())),
        );
        assert_eq!(
            md,
            "# Retries\n\n**You**\n\nRetry webhooks.\n\n---\n\n**Assistant**\n\nUsed `edit_file` on \
             `src/queue/webhooks.ts`, done.\n\nDone.\n"
        );
        let with = to_markdown(&export_thread(), &ExportOptions::default().include_reasoning(true));
        assert!(with.contains("> Bursts."));
        assert_eq!(export_filename("Webhook retries: v2!", "md"), "webhook-retries-v2.md");
        assert_eq!(export_filename("", "json"), "conversation.json");
    }

    #[test]
    fn export_json_reads_back_as_the_same_messages() {
        let t = export_thread();
        assert_eq!(from_json(&to_json(&t)), Some(t));
        assert_eq!(from_json("not json"), None);
        assert_eq!(
            from_json(r#"[{"id":"x","role":"user","parts":[{"type":"mystery"},{"type":"text","text":"hi"}]}]"#)
                .map(|m| m.len()),
            Some(1)
        );
    }

    #[test]
    fn export_menu_copies_confirms_in_place_and_closes_after_900_ms() {
        let got: Rc<Log<Vec<ExportFormat>>> = Rc::default();
        let g = got.clone();
        let mut s = mount(move || {
            gui::div()
                .width(500.0)
                .child(export_menu(export_thread()).on_export(move |f, _| g.push(f)))
        });
        click(&mut s, "export-menu-trigger");
        assert_eq!(count(&s, "export-menu-label"), 5);
        assert!(shows(&s, "Include reasoning"));
        click(&mut s, "export-menu-label");
        assert_eq!(got.all().as_slice(), [ExportFormat::CopyMarkdown]);
        assert!(shows(&s, "Copied"));
        step(&mut s, 800);
        assert!(has(&s, "export-menu-label"), "still open");
        step(&mut s, 200);
        step(&mut s, 200);
        assert!(!has(&s, "export-menu-label"), "closed 900 ms after");
    }

    #[test]
    fn export_menu_link_spins_then_fails_open_and_ignores_a_stale_answer() {
        let jobs: Rc<Log<Vec<ExportLinkJob>>> = Rc::default();
        let j = jobs.clone();
        let mut s = mount_sized(640, 600, move || {
            gui::div()
                .width(500.0)
                .child(export_menu(export_thread()).on_create_link(move |job| j.push(job)))
        });
        click(&mut s, "export-menu-trigger");
        let link = s
            .last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("export-menu-label"))
            .nth(4)
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .expect("link item");
        s.click(link.x + 4.0, link.y + link.height / 2.0);
        ok(s.settle());
        assert!(shows(&s, "Creating link"));
        let job = jobs.all().first().copied().expect("job");
        act(&mut s, || job.fail());
        assert!(shows(&s, "Link failed, try again"));
        step(&mut s, 1_500);
        assert!(has(&s, "export-menu-label"), "a failure stays open");
        // Retry, then close before the answer: the late answer copies nothing.
        s.click(link.x + 4.0, link.y + link.height / 2.0);
        ok(s.settle());
        let second = jobs.all().get(1).copied().expect("a second job");
        press(&mut s, NamedKey::Escape);
        assert!(!has(&s, "export-menu-label"));
        act(&mut s, || second.resolve("https://late"));
        step(&mut s, 50);
        assert!(
            !with_role(&mut s, "Status")
                .iter()
                .any(|h| h.label.as_deref() == Some("Link copied"))
        );
    }

    #[test]
    fn export_menu_is_disabled_with_no_messages() {
        let mut s = mount(|| gui::div().width(500.0).child(export_menu(Vec::new())));
        click(&mut s, "export-menu-trigger");
        assert!(!has(&s, "export-menu-label"));
    }

    use chatcn::conversation::{
        FileChange, SummaryFile, SummaryPoint, ThreadSummaryProps, ThreadSummaryStatus, thread_summary,
    };

    fn summary_props() -> ThreadSummaryProps {
        ThreadSummaryProps::default()
            .summary(vec![SummaryPoint::new("One.").at("m-1"), SummaryPoint::new("Two.")])
            .decisions(vec![SummaryPoint::new("Decided.")])
            .questions(vec![SummaryPoint::new("Asked?")])
            .files(vec![SummaryFile::new("src/a/b.ts", Some(FileChange::Modified))])
    }

    #[test]
    fn thread_summary_collapsed_shows_three_and_counts_the_rest() {
        let mut s = mount_sized(640, 800, || {
            gui::div().width(600.0).child(thread_summary(summary_props()))
        });
        assert_eq!(count(&s, "thread-summary-point"), 3);
        assert!(shows(&s, "Show 2 more"));
        assert!(
            with_role(&mut s, "Region")
                .iter()
                .any(|r| r.label.as_deref() == Some("Catch up"))
        );
        click(&mut s, "thread-summary-toggle");
        assert_eq!(count(&s, "thread-summary-point"), 5);
        assert!(shows(&s, "Show less"));
        assert!(shows(&s, "Open questions"));
        assert_eq!(count(&s, "thread-summary-change"), 1);
        assert!(
            with_role(&mut s, "Group")
                .iter()
                .any(|g| g.label.as_deref() == Some("Files touched"))
        );
        click(&mut s, "thread-summary-toggle");
        assert_eq!(count(&s, "thread-summary-point"), 3);
    }

    #[test]
    fn thread_summary_jumps_to_a_point_by_click_and_key() {
        let got: Rc<Log<Vec<String>>> = Rc::default();
        let g = got.clone();
        let mut s = mount_sized(640, 800, move || {
            gui::div()
                .width(600.0)
                .child(thread_summary(summary_props()).on_jump(move |id| g.push(id)))
        });
        assert_eq!(count(&s, "thread-summary-jump"), 1, "only points with a message");
        assert!(
            with_role(&mut s, "Link")
                .iter()
                .any(|l| l.label.as_deref() == Some("Jump to: One."))
        );
        click(&mut s, "thread-summary-jump");
        press(&mut s, NamedKey::Enter);
        assert_eq!(got.all().as_slice(), ["m-1", "m-1"]);
    }

    #[test]
    fn thread_summary_follows_its_status_from_loading_to_streaming_to_done() {
        let slot: Slot<Signal<ThreadSummaryProps>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount_sized(640, 800, move || {
            let p = Signal::new(ThreadSummaryProps::default().status(ThreadSummaryStatus::Loading));
            keep.get_or_init(|| p);
            gui::div().width(600.0).child(thread_summary(move || p.get()))
        });
        assert_eq!(count(&s, "thread-summary-bar"), 3);
        let p = held(&slot);
        act(&mut s, || {
            p.set(summary_props().status(ThreadSummaryStatus::Streaming));
        });
        assert_eq!(count(&s, "thread-summary-point"), 5, "streaming shows everything");
        assert!(has(&s, "thread-summary-caret"));
        assert!(!has(&s, "thread-summary-footer"));
        act(&mut s, || p.set(summary_props()));
        step(&mut s, 300);
        assert!(
            !has(&s, "thread-summary-caret"),
            "{:?} {}",
            texts(&s),
            count(&s, "thread-summary-point")
        );
        assert_eq!(count(&s, "thread-summary-point"), 3);
        act(&mut s, || {
            p.set(ThreadSummaryProps::default().status(ThreadSummaryStatus::Error))
        });
        assert_eq!(with_role(&mut s, "Alert").len(), 1);
        act(&mut s, || p.set(ThreadSummaryProps::default()));
        assert!(has(&s, "thread-summary-empty"));
    }

    #[test]
    fn thread_summary_offers_update_with_new_messages() {
        let n = Rc::new(Cell::new(0));
        let m = n.clone();
        let mut s = mount_sized(640, 800, move || {
            gui::div()
                .width(600.0)
                .child(thread_summary(summary_props().new_messages(12)).on_regenerate(move || m.set(m.get() + 1)))
        });
        assert!(shows(&s, "12 new messages since"));
        click(&mut s, "thread-summary-update");
        click(&mut s, "thread-summary-regenerate");
        assert_eq!(n.get(), 2);
    }

    use chatcn::conversation::{ReceiptLine, ReceiptMeta, ReceiptStatus, barcode, receipt_chat, receipt_lines};

    #[test]
    fn receipt_lines_print_tables_as_rows_and_hold_a_row_until_it_arrives() {
        let text = "Split.\n\n| Item | € |\n|---|---|\n| Cake | 64.00 |\n| **Each** | **21.34** |\n| Half";
        let done = receipt_lines(text, false);
        assert_eq!(
            done,
            vec![
                ReceiptLine::Text("Split.".to_owned()),
                ReceiptLine::Gap,
                ReceiptLine::Head("Item".to_owned(), "€".to_owned()),
                ReceiptLine::Row("Cake".to_owned(), "64.00".to_owned()),
                ReceiptLine::Total("Each".to_owned(), "21.34".to_owned()),
                ReceiptLine::Row(String::new(), "Half".to_owned()),
            ]
        );
        let streaming = receipt_lines(text, true);
        assert_eq!(streaming.len(), 5, "the partial row is held back");
        assert_eq!(barcode("m-1"), barcode("m-1"));
        assert_ne!(barcode("m-1"), barcode("m-2"));
    }

    #[test]
    fn receipt_chat_prints_a_receipt_per_answer_with_its_foot_and_sends_on_enter() {
        let sent: Rc<Log<Vec<String>>> = Rc::default();
        let g = sent.clone();
        let mut s = mount_sized(400, 700, move || {
            gui::div().size(gui::pct(100.0)).child(
                receipt_chat(vec![
                    ChatcnMessage::new("u1", Role::User).part(ChatcnPart::text("Split 64 by 3")),
                    ChatcnMessage::new("a1", Role::Assistant).part(ChatcnPart::text("| A | 1 |\n| **T** | **2** |")),
                ])
                .title("Pocket ledger")
                .meta(|_| ReceiptMeta::default().tokens(Some(38)).stopped(true))
                .on_send(move |t| g.push(t)),
            )
        });
        assert_eq!(count(&s, "receipt-chat-receipt"), 1);
        assert!(
            with_role(&mut s, "Article")
                .iter()
                .any(|a| a.label.as_deref() == Some("Receipt 0001"))
        );
        assert!(
            with_role(&mut s, "Log")
                .iter()
                .any(|l| l.label.as_deref() == Some("Receipts"))
        );
        assert!(shows(&s, "Stopped early"));
        assert!(shows(&s, "38"));
        assert!(has(&s, "receipt-chat-barcode"));
        click(&mut s, "receipt-chat-input");
        type_text(&mut s, "Again");
        press(&mut s, NamedKey::Enter);
        assert_eq!(sent.all().as_slice(), ["Again"]);
    }

    #[test]
    fn receipt_chat_foot_follows_a_message_that_changes_after_it_printed() {
        let slot: Slot<Signal<Vec<ChatcnMessage>>> = Rc::default();
        let keep = slot.clone();
        let answer =
            |text: &str| vec![ChatcnMessage::new("a1", Role::Assistant).part(ChatcnPart::text(text.to_owned()))];
        let mut s = mount_sized(400, 700, move || {
            let messages = Signal::new(answer("Short"));
            keep.get_or_init(|| messages);
            gui::div().size(gui::pct(100.0)).child(
                receipt_chat(move || messages.get())
                    .meta(|m| {
                        let n = u64::try_from(m.text().len()).unwrap_or(0);
                        ReceiptMeta::default()
                            .tokens(Some(n))
                            .duration_ms(Some(n.saturating_mul(100)))
                    })
                    .barcode(true),
            )
        });
        assert!(shows(&s, "0.5 s"));
        let bars = count(&s, "receipt-chat-barcode");
        act(&mut s, || held(&slot).set(answer("A longer answer")));
        assert!(shows(&s, "15"), "tokens follow the message");
        assert!(shows(&s, "1.5 s"), "time follows the message");
        assert!(!shows(&s, "0.5 s"));
        assert_eq!(count(&s, "receipt-chat-barcode"), bars);
    }

    #[test]
    fn receipt_chat_stops_on_escape_while_printing_and_offers_retry_on_error() {
        let slot: Slot<Signal<ReceiptStatus>> = Rc::default();
        let keep = slot.clone();
        let (stops, retries) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let (st, rt) = (stops.clone(), retries.clone());
        let mut s = mount_sized(400, 700, move || {
            let status = Signal::new(ReceiptStatus::Streaming);
            keep.get_or_init(|| status);
            gui::div().size(gui::pct(100.0)).child(
                receipt_chat(vec![ChatcnMessage::new("a1", Role::Assistant).part(ChatcnPart::Text {
                    text: "Line".to_owned(),
                    state: chatcn::contract::TextState::Streaming,
                })])
                .status(move || status.get())
                .on_stop(move || st.set(st.get() + 1))
                .on_retry(move || rt.set(rt.get() + 1)),
            )
        });
        assert!(!has(&s, "receipt-chat-foot"), "no foot while printing");
        click(&mut s, "receipt-chat-input");
        press(&mut s, NamedKey::Escape);
        assert_eq!(stops.get(), 1);
        act(&mut s, || held(&slot).set(ReceiptStatus::Error));
        assert_eq!(with_role(&mut s, "Alert").len(), 1);
        click(&mut s, "receipt-chat-retry");
        assert_eq!(retries.get(), 1);
    }

    #[test]
    fn follow_ups_empty_and_not_streaming_draws_nothing() {
        let s = mount(|| {
            gui::div()
                .width(500.0)
                .child(follow_ups(FollowUpsProps::new(Vec::new())))
        });
        assert!(!has(&s, "follow-ups"));
    }

    // Translate toggle.

    use chatcn::conversation::{TranslateLanguage, TranslateStatus, translate_toggle};

    const FR: &str = "Le colis est arrivé ouvert. Il manque deux pièces de la commande.";
    const EN: &str = "The parcel arrived open. Two parts of the order are missing, and the box was damaged on one \
                      side, so we would like to know whether we should keep it for the claim.";

    fn french() -> TranslateLanguage {
        TranslateLanguage::new("fr", "French")
    }

    fn english() -> TranslateLanguage {
        TranslateLanguage::new("en", "English")
    }

    fn opacity_of(s: &gui::Scenario, name: &str) -> Option<f32> {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .map(|n| n.look.opacity)
    }

    #[test]
    fn translate_toggle_switches_in_place_without_moving_anything() {
        let mut s = mount(|| {
            gui::div()
                .width(360.0)
                .child(translate_toggle(FR.to_owned(), french(), english()).translation(Some(EN.to_owned())))
                .child(gui::div().named("below").height(10.0))
        });
        let text = bounds(&s, "translate-toggle-text").expect("text");
        let below = bounds(&s, "below").expect("below");
        let button = bounds(&s, "translate-toggle-button").expect("button");
        assert!(shows(&s, "Translated from French"));
        assert_eq!(opacity_of(&s, "translate-toggle-translation"), Some(1.0));
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|h| h.label.as_deref() == Some("Show original"))
        );
        click(&mut s, "translate-toggle-button");
        step(&mut s, 250);
        assert_eq!(opacity_of(&s, "translate-toggle-original"), Some(1.0));
        assert_eq!(opacity_of(&s, "translate-toggle-translation"), Some(0.0));
        assert!(shows(&s, "French"));
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|h| h.label.as_deref() == Some("Show translation"))
        );
        assert_eq!(
            bounds(&s, "translate-toggle-text"),
            Some(text),
            "as tall as the longer version"
        );
        assert_eq!(bounds(&s, "below"), Some(below), "nothing below moves");
        assert_eq!(
            bounds(&s, "translate-toggle-button").map(|b| (b.width, b.height)),
            Some((button.width, button.height)),
            "the button keeps its size"
        );
        // The hidden version is out of the reader's tree.
        assert!(
            !heard(&mut s)
                .iter()
                .any(|h| h.label.as_deref() == Some(EN) && !h.hidden)
        );
        press(&mut s, NamedKey::Enter);
        step(&mut s, 250);
        assert_eq!(opacity_of(&s, "translate-toggle-translation"), Some(1.0));
    }

    #[test]
    fn translate_toggle_asks_once_says_translating_and_shows_the_translation_when_it_arrives() {
        let slot: Slot<Signal<Option<String>>> = Rc::default();
        let keep = slot.clone();
        let asked = counter();
        let a = asked.clone();
        let mut s = mount(move || {
            let translation = Signal::new(None::<String>);
            keep.get_or_init(|| translation);
            gui::div().width(500.0).child(
                translate_toggle(FR.to_owned(), french(), english())
                    .translation(move || translation.get())
                    .on_translate(move || bump(&a)),
            )
        });
        assert!(shows(&s, "Translate to English"));
        assert_eq!(opacity_of(&s, "translate-toggle-original"), Some(1.0));
        click(&mut s, "translate-toggle-button");
        assert_eq!(asked.get(), 1);
        assert!(shows(&s, "Translating to English"));
        assert!(
            !has(&s, "translate-toggle-button"),
            "no second request while one is out"
        );
        assert_eq!(
            opacity_of(&s, "translate-toggle-original"),
            Some(1.0),
            "the original stays readable"
        );
        act(&mut s, || held(&slot).set(Some(EN.to_owned())));
        step(&mut s, 250);
        assert_eq!(opacity_of(&s, "translate-toggle-translation"), Some(1.0));
        assert!(shows(&s, "Translated from French"));
        assert_eq!(asked.get(), 1);
    }

    #[test]
    fn translate_toggle_failure_is_an_alert_with_try_again_and_disabled_does_nothing() {
        let asked = counter();
        let a = asked.clone();
        let mut s = mount(move || {
            gui::div()
                .width(500.0)
                .child(
                    translate_toggle(FR.to_owned(), french(), english())
                        .status(TranslateStatus::Error)
                        .on_translate(move || bump(&a)),
                )
                .child(
                    translate_toggle(FR.to_owned(), french(), english())
                        .translation(Some(EN.to_owned()))
                        .disabled(true),
                )
        });
        assert!(
            with_role(&mut s, "Alert")
                .iter()
                .any(|h| h.label.as_deref().is_some_and(|l| l.contains("Could not translate")))
                || shows(&s, "Could not translate this message.")
        );
        assert_eq!(with_role(&mut s, "Alert").len(), 1);
        click(&mut s, "translate-toggle-retry");
        assert_eq!(asked.get(), 1);
        click(&mut s, "translate-toggle-button");
        step(&mut s, 250);
        let last = s
            .last()
            .nodes
            .iter()
            .rev()
            .find(|n| n.name == Some("translate-toggle-translation"))
            .map(|n| n.look.opacity);
        assert_eq!(last, Some(1.0), "disabled keeps its view");
    }

    // Message reactions.

    use chatcn::conversation::{Reaction, ReactionOption, message_reactions, reaction_people};

    fn reaction_options() -> Vec<ReactionOption> {
        vec![
            ReactionOption::new("agree", Icon::ThumbsUp, "Agree"),
            ReactionOption::new("done", Icon::Check, "Done"),
            ReactionOption::new("looking", Icon::Eye, "Looking"),
            ReactionOption::new("question", Icon::CircleHelp, "Question"),
            ReactionOption::new("thanks", Icon::Heart, "Thanks"),
        ]
    }

    #[test]
    fn reaction_people_names_at_most_two_and_counts_the_rest() {
        let people = vec!["Bao Tran".to_owned(), "Ines Duarte".to_owned()];
        let r = Reaction::new("agree", Icon::ThumbsUp, "Agree", 4)
            .reacted(true)
            .people(people.clone());
        assert_eq!(reaction_people(&r, "You"), "You, Bao Tran and 2 others");
        let r = Reaction::new("agree", Icon::ThumbsUp, "Agree", 2).people(people);
        assert_eq!(reaction_people(&r, "You"), "Bao Tran and Ines Duarte");
        let r = Reaction::new("agree", Icon::ThumbsUp, "Agree", 1).reacted(true);
        assert_eq!(reaction_people(&r, "You"), "You");
        let r = Reaction::new("agree", Icon::ThumbsUp, "Agree", 3).people(vec!["Bao Tran".to_owned()]);
        assert_eq!(reaction_people(&r, "You"), "Bao Tran and 2 others");
    }

    #[test]
    fn message_reactions_chips_are_named_toggles_and_a_new_digit_column_keeps_the_ones() {
        let slot: Slot<Signal<Vec<Reaction>>> = Rc::default();
        let keep = slot.clone();
        let got: Rc<Log<Vec<String>>> = Rc::default();
        let g = got.clone();
        let mut s = mount(move || {
            let list = Signal::new(vec![
                Reaction::new("agree", Icon::ThumbsUp, "Agree", 9).reacted(true),
                Reaction::new("done", Icon::Check, "Done", 1),
            ]);
            keep.get_or_init(|| list);
            gui::div().width(500.0).padding(20.0).child(
                message_reactions(move || list.get())
                    .options(reaction_options())
                    .on_toggle(move |id| g.push(id)),
            )
        });
        assert_eq!(count(&s, "message-reaction"), 2);
        let buttons = with_role(&mut s, "Button");
        assert!(buttons.iter().any(|b| b.label.as_deref() == Some("Agree, 9")));
        assert!(buttons.iter().any(|b| b.label.as_deref() == Some("Add reaction")));
        assert!(!shows(&s, "9") || !heard(&mut s).iter().any(|h| h.label.as_deref() == Some("9")));
        click(&mut s, "message-reaction");
        press(&mut s, NamedKey::Enter);
        assert_eq!(got.all().as_slice(), ["agree", "agree"]);
        let digits = count(&s, "message-reaction-digit");
        act(&mut s, || {
            held(&slot).update(|rs| {
                if let Some(r) = rs.first_mut() {
                    r.count = 10;
                }
            });
        });
        step(&mut s, 250);
        assert_eq!(
            count(&s, "message-reaction-digit"),
            digits.saturating_add(1),
            "a column is added"
        );
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|b| b.label.as_deref() == Some("Agree, 10"))
        );
        // A chip that arrives after mount grows in; the row keeps the old ones in place.
        let first = bounds(&s, "message-reaction").expect("chip");
        act(&mut s, || {
            held(&slot).update(|rs| rs.push(Reaction::new("thanks", Icon::Heart, "Thanks", 1).reacted(true)));
        });
        step(&mut s, 250);
        assert_eq!(count(&s, "message-reaction"), 3);
        assert_eq!(bounds(&s, "message-reaction"), Some(first));
    }

    #[test]
    fn message_reactions_picker_shows_your_choices_and_picks_by_key() {
        let got: Rc<Log<Vec<String>>> = Rc::default();
        let g = got.clone();
        let mut s = mount_sized(600, 500, move || {
            gui::div().padding(40.0).child(
                message_reactions(vec![Reaction::new("done", Icon::Check, "Done", 1).reacted(true)])
                    .options(reaction_options())
                    .on_toggle(move |id| g.push(id)),
            )
        });
        click(&mut s, "message-reaction-add");
        step(&mut s, 250);
        assert_eq!(count(&s, "message-reaction-option"), 5);
        click(&mut s, "message-reaction-option");
        assert_eq!(got.all().as_slice(), ["agree"]);
        step(&mut s, 300);
        assert_eq!(count(&s, "message-reaction-option"), 0, "a pick closes the picker");
        click(&mut s, "message-reaction-add");
        step(&mut s, 250);
        // The picker takes focus on its first option.
        press(&mut s, NamedKey::ArrowRight);
        press(&mut s, NamedKey::End);
        press(&mut s, NamedKey::Enter);
        assert_eq!(got.all().last().map(String::as_str), Some("thanks"));
    }

    #[test]
    fn message_reactions_disabled_chips_do_nothing() {
        let got: Rc<Log<Vec<String>>> = Rc::default();
        let g = got.clone();
        let mut s = mount(move || {
            gui::div().padding(20.0).child(
                message_reactions(vec![Reaction::new("agree", Icon::ThumbsUp, "Agree", 2)])
                    .options(reaction_options())
                    .on_toggle(move |id| g.push(id))
                    .disabled(true),
            )
        });
        click(&mut s, "message-reaction");
        assert!(got.all().is_empty());
    }
}

mod low_confidence {
    use super::*;
    use chatcn::conversation::{LowConfidencePart, Unsure, low_confidence};

    fn lease() -> Vec<LowConfidencePart> {
        vec![
            LowConfidencePart::text("The earliest you can leave is "),
            LowConfidencePart::unsure(Unsure::new("31 August", "The move in date differs.")),
            LowConfidencePart::text(", and "),
            LowConfidencePart::unsure(Unsure::new(
                "the deposit comes back",
                "Clause 9 and the annex disagree.",
            )),
            LowConfidencePart::text("."),
        ]
    }

    /// The descriptions the reader hears.
    fn described(s: &mut gui::Scenario) -> Vec<String> {
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
        tree.nodes
            .iter()
            .filter_map(|(_, n)| n.description().map(str::to_owned))
            .collect()
    }

    #[test]
    fn low_confidence_counts_its_parts_and_each_is_described_by_its_reason() {
        let mut s = mount(|| gui::div().width(560.0).padding(20.0).child(low_confidence(lease())));
        assert_eq!(count(&s, "low-confidence-part"), 2);
        assert!(shows(&s, "2\u{a0}parts may need checking"));
        let d = described(&mut s);
        assert!(d.iter().any(|d| d == "Not sure about this. The move in date differs."));
        assert!(
            d.iter()
                .any(|d| d == "Not sure about this. Clause 9 and the annex disagree.")
        );
    }

    #[test]
    fn low_confidence_tab_opens_a_reason_at_once_and_escape_closes_it() {
        let mut s = mount_sized(640, 400, || {
            gui::div().width(560.0).padding(20.0).child(low_confidence(lease()))
        });
        press(&mut s, NamedKey::Tab);
        assert!(
            has(&s, "low-confidence-reason"),
            "focus from the keyboard opens it without a delay"
        );
        assert!(shows(&s, "The move in date differs."));
        press(&mut s, NamedKey::Escape);
        step(&mut s, 150);
        assert!(!has(&s, "low-confidence-reason"));
    }

    #[test]
    fn low_confidence_review_steps_through_the_parts_in_reading_order() {
        let mut s = mount_sized(640, 400, || {
            gui::div()
                .width(560.0)
                .padding_x(20.0)
                .padding_top(200.0)
                .child(low_confidence(lease()))
        });
        assert!(shows(&s, "Review"));
        click(&mut s, "low-confidence-review");
        step(&mut s, 200);
        assert!(shows(&s, "The move in date differs."), "the first reason opens");
        assert!(shows(&s, "Next"));
        let summary = bounds(&s, "low-confidence-summary").expect("summary");
        let card = bounds(&s, "low-confidence-reason").expect("card");
        assert!(
            card.y + card.height <= summary.y,
            "the reason opens above, clear of Review"
        );
        click(&mut s, "low-confidence-review");
        step(&mut s, 200);
        assert!(shows(&s, "Clause 9 and the annex disagree."), "then the second");
        assert!(!shows(&s, "The move in date differs."), "one reason at a time");
    }

    #[test]
    fn low_confidence_markings_off_reads_plain_and_turns_back_on() {
        let mut s = mount(|| {
            gui::div()
                .width(560.0)
                .padding(20.0)
                .child(low_confidence(lease()).default_marked(false))
        });
        assert_eq!(count(&s, "low-confidence-part"), 0);
        assert!(!has(&s, "low-confidence-summary"));
        assert!(described(&mut s).is_empty());
        click(&mut s, "low-confidence-show");
        assert_eq!(count(&s, "low-confidence-part"), 2);
        assert!(has(&s, "low-confidence-summary"));
    }

    #[test]
    fn low_confidence_waits_for_the_answer_and_follows_parts_that_arrive() {
        let slot: Slot<Signal<(Vec<LowConfidencePart>, bool)>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let state = Signal::new((
                vec![
                    LowConfidencePart::text("Allow "),
                    LowConfidencePart::unsure(Unsure::new("40 minutes", "Tides.")),
                ],
                true,
            ));
            keep.get_or_init(|| state);
            gui::div()
                .width(560.0)
                .padding(20.0)
                .child(low_confidence(move || state.with(|s| s.0.clone())).streaming(move || state.with(|s| s.1)))
        });
        assert_eq!(count(&s, "low-confidence-part"), 1);
        assert!(!has(&s, "low-confidence-summary"), "the summary waits for the end");
        act(&mut s, || {
            held(&slot).update(|(parts, writing)| {
                parts.push(LowConfidencePart::text(" for the crossing, then "));
                parts.push(LowConfidencePart::unsure(Unsure::new(
                    "the 207 bus",
                    "Two lines stop there.",
                )));
                *writing = false;
            });
        });
        assert_eq!(count(&s, "low-confidence-part"), 2);
        assert!(shows(&s, "2\u{a0}parts may need checking"));
    }
}

mod structured_answer {
    use super::*;
    use chatcn::conversation::{FollowUp, StructuredFact, StructuredStatus, structured_answer};

    /// Every node named `name`, in tree order.
    fn all(s: &gui::Scenario, name: &str) -> Vec<gui::Bounds> {
        s.last()
            .nodes
            .iter()
            .filter(|n| n.name == Some(name))
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .collect()
    }

    fn four() -> Vec<StructuredFact> {
        ["Rent", "Payroll", "Kit", "Six months"]
            .into_iter()
            .map(|l| StructuredFact::of(l, "€1").unit(Some("a month".to_owned())))
            .collect()
    }

    #[test]
    fn structured_answer_is_an_article_named_by_its_title_with_a_list_of_facts() {
        let mut s = mount_sized(800, 600, || {
            gui::div().width(700.0).child(
                structured_answer()
                    .title(Some("About €14,000 a month".to_owned()))
                    .facts(four())
                    .child(gui::text("Payroll is most of it.")),
            )
        });
        let article = with_role(&mut s, "Article");
        assert_eq!(
            article.first().and_then(|a| a.label.as_deref()),
            Some("About €14,000 a month")
        );
        assert_eq!(with_role(&mut s, "DescriptionList").len(), 1);
        assert_eq!(with_role(&mut s, "Term").len(), 4);
        assert_eq!(with_role(&mut s, "Heading").len(), 1);
        let cells = all(&s, "structured-answer-fact");
        assert_eq!(cells.len(), 4);
        let top = cells.first().expect("a fact").y;
        assert!(
            cells.iter().all(|b| (b.y - top).abs() < 0.5),
            "one row from 640 px: {cells:?}"
        );
    }

    #[test]
    fn structured_answer_facts_take_two_columns_when_narrow() {
        // The mounted root fills the window; the narrow column is inside it.
        let s = mount_sized(640, 600, || {
            gui::div().child(gui::div().width(400.0).child(structured_answer().facts(four())))
        });
        assert!(bounds(&s, "structured-answer").is_some_and(|b| b.width <= 400.0));
        let cells = all(&s, "structured-answer-fact");
        let ys: Vec<f32> = cells.iter().map(|b| b.y).collect();
        let [a, b, c, _] = ys.as_slice() else {
            unreachable!("four facts, got {ys:?}")
        };
        assert!((b - a).abs() < 0.5);
        assert!(*c > a + 10.0, "the third fact starts a second row: {cells:?}");
    }

    #[test]
    fn structured_answer_facts_sit_in_one_row_in_a_thread_column() {
        let s = mount_sized(700, 600, || {
            gui::div().child(gui::div().width(600.0).child(structured_answer().facts(four())))
        });
        let ys: Vec<f32> = all(&s, "structured-answer-fact").iter().map(|b| b.y).collect();
        assert_eq!(ys.len(), 4);
        assert!(
            ys.iter().all(|y| ys.first().is_some_and(|a| (y - a).abs() < 0.5)),
            "four facts in one row: {ys:?}"
        );
    }

    #[test]
    fn structured_answer_figure_lands_in_a_cell_that_already_had_its_size() {
        let slot: Slot<Signal<Vec<StructuredFact>>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount_sized(800, 600, move || {
            let facts = Signal::new(vec![
                StructuredFact::of("Processing", "60 days"),
                StructuredFact::new("Fee"),
            ]);
            keep.get_or_init(|| facts);
            gui::div().width(700.0).child(
                structured_answer()
                    .title(Some("Yes, with a work visa".to_owned()))
                    .facts(move || facts.get())
                    .status(StructuredStatus::Streaming),
            )
        });
        assert_eq!(count(&s, "structured-answer-skeleton"), 1);
        assert!(
            !heard(&mut s)
                .iter()
                .any(|h| h.label.as_deref() == Some("Fee") && h.hidden),
            "the label stays readable"
        );
        let before = all(&s, "structured-answer-fact");
        let body = bounds(&s, "structured-answer-body");
        act(&mut s, || {
            held(&slot).update(|f| {
                if let Some(fee) = f.get_mut(1) {
                    fee.value = Some("€90".to_owned());
                }
            });
        });
        step(&mut s, 200);
        assert_eq!(count(&s, "structured-answer-skeleton"), 0);
        assert!(shows(&s, "€90"));
        assert_eq!(all(&s, "structured-answer-fact"), before, "the cells keep their size");
        assert_eq!(bounds(&s, "structured-answer-body"), body, "the prose does not move");
    }

    #[test]
    fn structured_answer_stopped_says_so_and_retries_once() {
        let retried = Rc::new(Cell::new(0));
        let r = retried.clone();
        let mut s = mount_sized(800, 600, move || {
            gui::div().width(700.0).child(
                structured_answer()
                    .title(Some("About €14,000 a month".to_owned()))
                    .facts(four())
                    .status(StructuredStatus::Error)
                    .on_retry(move || r.set(r.get() + 1))
                    .child(gui::text("Payroll is most of it. Three")),
            )
        });
        assert_eq!(with_role(&mut s, "Alert").len(), 1);
        assert!(shows(&s, "Payroll is most of it. Three"), "what came stays");
        click(&mut s, "structured-answer-retry");
        assert_eq!(retried.get(), 1);
    }

    #[test]
    fn structured_answer_sends_a_follow_up_by_key() {
        let got: Rc<Log<Vec<String>>> = Rc::default();
        let g = got.clone();
        let mut s = mount_sized(800, 600, move || {
            gui::div().width(700.0).child(
                structured_answer()
                    .facts(four())
                    .follow_ups(vec![
                        FollowUp::new("Is there a later bus?"),
                        FollowUp::new("Book a seat"),
                    ])
                    .on_follow_up(move |t| g.push(t)),
            )
        });
        assert!(shows(&s, "Related"));
        press(&mut s, NamedKey::Tab);
        press(&mut s, NamedKey::ArrowDown);
        press(&mut s, NamedKey::Enter);
        assert_eq!(got.all().as_slice(), ["Book a seat"]);
    }
}

mod artifact_card_inline {
    use super::*;
    use chatcn::conversation::{InlineArtifactVersion, artifact_card_inline};
    use chatcn::workspace::{ArtifactStatus, diff_lines as changes_of};

    const V1: &str = "a\nb\nc\nd";
    const V2: &str = "a\nB\nc\nd\ne";
    const V3: &str = "a\nB\nc\nd\ne\nf\ng";

    fn list(n: usize) -> Vec<InlineArtifactVersion> {
        [V1, V2, V3]
            .iter()
            .take(n)
            .enumerate()
            .map(|(i, v)| InlineArtifactVersion::new(format!("v{i}"), *v))
            .collect()
    }

    /// A card whose versions, status and open the test drives; it keeps what Open heard.
    /// The versions, status and disabled flag the test drives.
    type CardState = (Signal<Vec<InlineArtifactVersion>>, Signal<ArtifactStatus>, Signal<bool>);

    #[derive(Clone, Default)]
    struct Rig {
        state: Slot<CardState>,
        opened: Rc<Log<Vec<usize>>>,
    }

    impl Rig {
        fn mount(&self, n: usize) -> gui::Scenario {
            let rig = self.clone();
            mount(move || {
                let versions = Signal::new(list(n));
                let status = Signal::new(ArtifactStatus::Done);
                let off = Signal::new(false);
                rig.state.get_or_init(|| (versions, status, off));
                let opened = rig.opened;
                gui::div().padding(20.0).width(560.0).child(
                    artifact_card_inline("Reminder.tsx".to_owned(), move || versions.get())
                        .status(move || status.get())
                        .disabled(move || off.get())
                        .on_open(move |i| opened.push(i)),
                )
            })
        }

        fn versions(&self) -> Signal<Vec<InlineArtifactVersion>> {
            held(&self.state).0
        }

        fn status(&self) -> Signal<ArtifactStatus> {
            held(&self.state).1
        }

        fn off(&self) -> Signal<bool> {
            held(&self.state).2
        }
    }

    fn label_of(s: &mut gui::Scenario, name: &str) -> Option<String> {
        heard(s)
            .into_iter()
            .filter_map(|h| h.label)
            .find(|l| l.starts_with(name))
    }

    #[test]
    fn artifact_card_inline_changes_count_added_and_removed_lines() {
        let ch = changes_of(V1, V2);
        assert_eq!((ch.added, ch.removed), (2, 1));
        assert_eq!(ch.new_lines, vec![false, true, false, false, true]);
        let ch = changes_of(V2, V3);
        assert_eq!((ch.added, ch.removed), (2, 0));
        assert_eq!(changes_of("", "x").added, 1);
        assert_eq!(changes_of("same", "same").added, 0);
    }

    #[test]
    fn artifact_card_inline_shows_the_newest_and_steps_back_by_key_with_its_changes() {
        let rig = Rig::default();
        let mut s = rig.mount(3);
        assert!(shows(&s, "3 / 3"));
        assert!(shows(&s, "7 lines"));
        assert_eq!(label_of(&mut s, "Version").as_deref(), Some("Version 3 of 3"));
        assert_eq!(
            label_of(&mut s, "2 lines added").as_deref(),
            Some("2 lines added, 0 lines removed")
        );
        // Tab reaches the switcher first, then Open.
        press(&mut s, NamedKey::Tab);
        press(&mut s, NamedKey::ArrowLeft);
        step(&mut s, 200);
        assert!(shows(&s, "2 / 3") && shows(&s, "5 lines"));
        assert!(shows(&s, "+2") && shows(&s, "\u{2212}1"));
        press(&mut s, NamedKey::ArrowLeft);
        press(&mut s, NamedKey::ArrowLeft);
        assert!(shows(&s, "1 / 3"), "it stops at the first");
        assert!(
            !has(&s, "artifact-card-inline-changes"),
            "the first version changed nothing"
        );
        press(&mut s, NamedKey::Tab);
        press(&mut s, NamedKey::Enter);
        assert_eq!(rig.opened.all(), vec![0], "Open opens the version shown");
    }

    #[test]
    fn artifact_card_inline_a_new_version_takes_the_card_along_and_writing_counts_lines() {
        let rig = Rig::default();
        let mut s = rig.mount(2);
        click(&mut s, "artifact-card-inline-previous");
        assert!(shows(&s, "1 / 2"));
        act(&mut s, || {
            rig.status().set(ArtifactStatus::Streaming);
            rig.versions()
                .update(|v| v.push(InlineArtifactVersion::new("v2", "a\nB")));
        });
        step(&mut s, 200);
        assert!(shows(&s, "3 / 3"), "the new version takes the card along");
        assert!(shows(&s, "Writing\u{2026}") && shows(&s, "2 lines"));
        assert!(has(&s, "artifact-card-inline-writing"));
        act(&mut s, || {
            rig.versions().update(|v| {
                if let Some(last) = v.last_mut() {
                    last.content = Some(V3.to_owned());
                }
            });
        });
        assert!(shows(&s, "7 lines"), "the count is live");
        act(&mut s, || rig.status().set(ArtifactStatus::Done));
        step(&mut s, 200);
        let said = with_role(&mut s, "Status");
        assert!(said.iter().any(|h| h.label.as_deref() == Some("Artifact ready")));
    }

    #[test]
    fn artifact_card_inline_click_opens_and_disabled_does_nothing() {
        let rig = Rig::default();
        let mut s = rig.mount(1);
        assert!(!has(&s, "artifact-card-inline-switcher"), "one version has no switcher");
        click(&mut s, "artifact-card-inline-title");
        assert_eq!(rig.opened.all(), vec![0], "a click anywhere on the card opens it");
        let open: Vec<_> = with_role(&mut s, "Button")
            .into_iter()
            .filter(|b| b.label.as_deref() == Some("Open"))
            .collect();
        assert_eq!(open.len(), 1);
        act(&mut s, || rig.off().set(true));
        click(&mut s, "artifact-card-inline-open");
        assert_eq!(rig.opened.all().len(), 1, "disabled: nothing");
    }

    #[test]
    fn artifact_card_inline_stopped_says_so_and_retries() {
        let tried = Rc::new(Cell::new(0));
        let t = tried.clone();
        let mut s = mount(move || {
            gui::div().padding(20.0).width(560.0).child(
                artifact_card_inline("Reminder.tsx".to_owned(), list(1))
                    .status(ArtifactStatus::Error)
                    .on_retry(move || t.set(t.get() + 1)),
            )
        });
        assert!(shows(&s, "Stopped before it finished"));
        assert!(!has(&s, "artifact-card-inline-open"), "Retry takes Open's place");
        click(&mut s, "artifact-card-inline-retry");
        assert_eq!(tried.get(), 1);
    }
}

mod pinned_message {
    use super::*;
    use chatcn::conversation::{PINNED_TINT, PinnedItem, pinned_mark, pinned_message, use_pinned_marks};

    fn pins(n: usize) -> Vec<PinnedItem> {
        (1..=n)
            .map(|i| PinnedItem::new(format!("m{i}"), format!("Pin number {i}")).author("Rita"))
            .collect()
    }

    fn strip_name(s: &mut gui::Scenario) -> Option<String> {
        with_role(s, "Button")
            .into_iter()
            .filter_map(|b| b.label)
            .find(|l| l.starts_with("Pinned"))
    }

    #[test]
    fn pinned_message_strip_jumps_to_the_pin_then_steps_to_the_next_and_wraps() {
        let jumps: Rc<Log<Vec<String>>> = Rc::default();
        let j = jumps.clone();
        let mut s = mount(move || {
            gui::div()
                .width(560.0)
                .child(pinned_message(pins(3)).on_jump(move |id| j.push(id)))
        });
        assert_eq!(
            strip_name(&mut s).as_deref(),
            Some("Pinned, 1 of 3: Rita: Pin number 1")
        );
        assert_eq!(count(&s, "pinned-message-segment"), 3);
        click(&mut s, "pinned-message-jump");
        assert_eq!(
            strip_name(&mut s).as_deref(),
            Some("Pinned, 2 of 3: Rita: Pin number 2")
        );
        press(&mut s, NamedKey::Enter);
        press(&mut s, NamedKey::Space);
        assert_eq!(jumps.all().as_slice(), ["m1", "m2", "m3"]);
        assert_eq!(
            strip_name(&mut s).as_deref(),
            Some("Pinned, 1 of 3: Rita: Pin number 1"),
            "after the last it wraps to the first"
        );
    }

    #[test]
    fn pinned_message_up_and_down_change_the_pin_shown_without_jumping() {
        let jumps: Rc<Log<Vec<String>>> = Rc::default();
        let j = jumps.clone();
        let mut s = mount(move || {
            gui::div()
                .width(560.0)
                .child(pinned_message(pins(3)).on_jump(move |id| j.push(id)))
        });
        click(&mut s, "pinned-message-jump");
        press(&mut s, NamedKey::ArrowDown);
        assert_eq!(
            strip_name(&mut s).as_deref(),
            Some("Pinned, 3 of 3: Rita: Pin number 3")
        );
        press(&mut s, NamedKey::ArrowUp);
        press(&mut s, NamedKey::ArrowUp);
        assert_eq!(
            strip_name(&mut s).as_deref(),
            Some("Pinned, 1 of 3: Rita: Pin number 1")
        );
        press(&mut s, NamedKey::ArrowUp);
        assert_eq!(
            strip_name(&mut s).as_deref(),
            Some("Pinned, 3 of 3: Rita: Pin number 3"),
            "up from the first wraps"
        );
        assert_eq!(jumps.all().len(), 1, "only the press jumped");
    }

    #[test]
    fn pinned_message_rail_slides_to_follow_past_four_pins() {
        let s = mount(|| gui::div().width(560.0).child(pinned_message(pins(6)).default_index(4)));
        assert_eq!(count(&s, "pinned-message-segment"), 6);
        let rail = bounds(&s, "pinned-message-rail").expect("rail");
        let track = bounds(&s, "pinned-message-rail-track").expect("track");
        assert!(track.y < rail.y - 10.0, "the track has slid up: {track:?} in {rail:?}");
        assert!(shows(&s, "· 5 of 6"));
    }

    #[test]
    fn pinned_message_one_pin_has_no_count_or_list_and_unpins() {
        let gone: Rc<Log<Vec<String>>> = Rc::default();
        let g = gone.clone();
        let mut s = mount(move || {
            gui::div()
                .width(560.0)
                .child(pinned_message(pins(1)).on_unpin(move |id| g.push(id)))
        });
        assert_eq!(strip_name(&mut s).as_deref(), Some("Pinned: Rita: Pin number 1"));
        assert!(!has(&s, "pinned-message-list"));
        assert!(!has(&s, "pinned-message-position"));
        click(&mut s, "pinned-message-unpin");
        assert_eq!(gone.all().as_slice(), ["m1"]);
    }

    #[test]
    fn pinned_message_list_marks_the_current_pin_and_jumps_to_a_pick() {
        let jumps: Rc<Log<Vec<String>>> = Rc::default();
        let j = jumps.clone();
        let mut s = mount_sized(640, 480, move || {
            gui::div()
                .width(560.0)
                .child(pinned_message(pins(3)).default_index(1).on_jump(move |id| j.push(id)))
        });
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|b| b.label.as_deref() == Some("All pinned messages"))
        );
        click(&mut s, "pinned-message-list");
        step(&mut s, 250);
        assert_eq!(count(&s, "pinned-message-item"), 3);
        click(&mut s, "pinned-message-item");
        step(&mut s, 250);
        assert_eq!(jumps.all().as_slice(), ["m1"]);
        assert_eq!(
            strip_name(&mut s).as_deref(),
            Some("Pinned, 1 of 3: Rita: Pin number 1")
        );
        assert_eq!(count(&s, "pinned-message-item"), 0, "a pick closes the list");
    }

    #[test]
    fn pinned_message_marks_the_message_jumped_to_and_the_tint_fades() {
        let mut s = mount(|| {
            let marks = use_pinned_marks();
            gui::div()
                .width(560.0)
                .child(pinned_message(pins(2)).marks(marks))
                .child(pinned_mark(marks, "m1", gui::div().named("msg-1").height(40.0)))
                .child(pinned_mark(marks, "m2", gui::div().named("msg-2").height(40.0)))
        });
        assert_eq!(count(&s, "pinned-mark"), 0);
        click(&mut s, "pinned-message-jump");
        assert_eq!(count(&s, "pinned-mark"), 1);
        let over = |s: &gui::Scenario, msg: &str| {
            let (m, b) = (
                bounds(s, "pinned-mark").expect("mark"),
                bounds(s, msg).expect("message"),
            );
            m.y <= b.y && m.y + m.height >= b.y + b.height
        };
        assert!(over(&s, "msg-1"), "the first pin's message is marked");
        click(&mut s, "pinned-message-jump");
        assert_eq!(count(&s, "pinned-mark"), 1, "the mark moves to the next jump");
        assert!(over(&s, "msg-2"));
        const { assert!(PINNED_TINT < 1.7) };
        step(&mut s, 1_700);
        assert_eq!(count(&s, "pinned-mark"), 0, "faded and taken away");
        click(&mut s, "pinned-message-jump");
        assert!(over(&s, "msg-1"), "a new jump marks again");
    }

    #[test]
    fn pinned_message_follows_pins_that_shrink_while_mounted_and_disabled_does_nothing() {
        let slot: Slot<(Signal<Vec<PinnedItem>>, Signal<bool>)> = Rc::default();
        let keep = slot.clone();
        let jumps: Rc<Log<Vec<String>>> = Rc::default();
        let j = jumps.clone();
        let mut s = mount(move || {
            let list = Signal::new(pins(3));
            let off = Signal::new(false);
            keep.get_or_init(|| (list, off));
            gui::div().width(560.0).child(
                pinned_message(move || list.get())
                    .default_index(2)
                    .disabled(move || off.get())
                    .on_jump(move |id| j.push(id)),
            )
        });
        act(&mut s, || held(&slot).0.set(pins(2)));
        assert_eq!(
            strip_name(&mut s).as_deref(),
            Some("Pinned, 2 of 2: Rita: Pin number 2")
        );
        assert_eq!(count(&s, "pinned-message-segment"), 2);
        act(&mut s, || held(&slot).1.set(true));
        click(&mut s, "pinned-message-jump");
        assert!(jumps.all().is_empty());
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|b| b.disabled && b.label.as_deref().is_some_and(|l| l.starts_with("Pinned")))
        );
    }
}

mod voice_message {
    use super::*;
    use chatcn::conversation::{
        TranscriptStatus, VoiceMessageVariant, resample_peaks, use_message_audio, voice_message,
    };

    fn heard_label(s: &mut gui::Scenario, label: &str) -> Option<Heard> {
        heard(s).into_iter().find(|h| h.label.as_deref() == Some(label))
    }

    #[test]
    fn voice_message_peaks_resample_to_the_loudest_in_each_slice_never_below_a_floor() {
        assert_eq!(resample_peaks(&[0.0, 1.0, 0.5, 0.25], 2), vec![100, 56]);
        assert_eq!(resample_peaks(&[], 3), vec![12, 12, 12]);
        assert_eq!(resample_peaks(&[2.0], 2), vec![100, 100], "one sample fills every bar");
        assert_eq!(resample_peaks(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0], 3).len(), 3);
    }

    #[test]
    fn voice_message_plays_on_the_clock_shows_length_then_position_and_hears_its_first_play_once() {
        let played = Rc::new(Cell::new(0));
        let p = played.clone();
        let mut s = mount(move || {
            gui::div().padding(20.0).child(
                voice_message(11.0)
                    .peaks(vec![0.2, 0.9, 0.4, 1.0])
                    .unplayed(true)
                    .on_played(move || p.set(p.get() + 1)),
            )
        });
        assert!(
            text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:11")),
            "the length first"
        );
        assert!(has(&s, "voice-message-unplayed"));
        assert!(heard_label(&mut s, "Not played yet").is_some(), "the dot has words");
        assert_eq!(count(&s, "voice-message-bar"), chatcn::conversation::VOICE_MESSAGE_BARS);
        click(&mut s, "voice-message-play");
        assert_eq!(played.get(), 1);
        assert!(!has(&s, "voice-message-unplayed"), "played: the dot goes");
        assert!(heard_label(&mut s, "Pause voice message").is_some());
        step(&mut s, 2_100);
        let t = text_in(&s, "voice-message-time").unwrap_or_default();
        assert!(t.contains("0:02"), "then the position: {t}");
        click(&mut s, "voice-message-play");
        step(&mut s, 1_000);
        assert!(
            text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:02")),
            "paused stays"
        );
        click(&mut s, "voice-message-play");
        step(&mut s, 20_000);
        click(&mut s, "voice-message-play");
        assert_eq!(played.get(), 1, "only the first play is told");
    }

    #[test]
    fn voice_message_waveform_is_a_slider_that_seeks_by_pointer_and_by_key() {
        let mut s = mount(|| gui::div().padding(20.0).child(voice_message(40.0).peaks(vec![0.5; 30])));
        let slider = with_role(&mut s, "Slider");
        assert_eq!(slider.first().and_then(|h| h.label.as_deref()), Some("Seek"));
        click(&mut s, "voice-message-wave");
        let t = text_in(&s, "voice-message-time").unwrap_or_default();
        assert!(
            t.contains("0:19") || t.contains("0:20"),
            "a press seeks to where it is: {t}"
        );
        press(&mut s, NamedKey::Home);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:00")));
        press(&mut s, NamedKey::ArrowRight);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:05")));
        press(&mut s, NamedKey::PageUp);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:20")));
        press(&mut s, NamedKey::ArrowLeft);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:15")));
        press(&mut s, NamedKey::End);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:40")));
    }

    #[test]
    fn voice_message_speed_cycles_and_the_clock_follows_it() {
        let mut s = mount(|| gui::div().padding(20.0).child(voice_message(30.0)));
        assert!(heard_label(&mut s, "Playback speed, 1×").is_some());
        click(&mut s, "voice-message-rate");
        assert!(heard_label(&mut s, "Playback speed, 1.5×").is_some());
        click(&mut s, "voice-message-play");
        step(&mut s, 2_000);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:03")));
        click(&mut s, "voice-message-rate");
        click(&mut s, "voice-message-rate");
        assert!(
            heard_label(&mut s, "Playback speed, 1×").is_some(),
            "2× then back to 1×"
        );
    }

    #[test]
    fn voice_message_transcript_opens_underneath_and_says_when_there_is_none() {
        let slot: Slot<(Signal<Option<String>>, Signal<TranscriptStatus>)> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let words = Signal::new(None::<String>);
            let status = Signal::new(TranscriptStatus::Transcribing);
            keep.get_or_init(|| (words, status));
            gui::div().padding(20.0).child(
                voice_message(8.0)
                    .transcript(move || words.get())
                    .transcript_status(move || status.get()),
            )
        });
        assert!(has(&s, "voice-message-transcribing"));
        act(&mut s, || {
            let (w, st) = held(&slot);
            w.set(Some("See you at six.".to_owned()));
            st.set(TranscriptStatus::Done);
        });
        let toggle = heard_label(&mut s, "Show transcript").expect("a toggle");
        assert_eq!(toggle.expanded, Some(false));
        assert!(!shows(&s, "See you at six."));
        click(&mut s, "voice-message-transcript-toggle");
        step(&mut s, 250);
        assert!(shows(&s, "See you at six."));
        assert_eq!(
            heard_label(&mut s, "Hide transcript").and_then(|h| h.expanded),
            Some(true)
        );
        // Open from the keyboard and closed the same way.
        press(&mut s, NamedKey::Enter);
        assert!(!shows(&s, "See you at six."));
        act(&mut s, || {
            let (w, st) = held(&slot);
            w.set(None);
            st.set(TranscriptStatus::Idle);
        });
        assert!(has(&s, "voice-message-no-transcript"));
        act(&mut s, || held(&slot).1.set(TranscriptStatus::Error));
        assert!(has(&s, "voice-message-transcript-failed"));
    }

    #[test]
    fn voice_message_that_could_not_load_says_so_in_an_alert_and_does_not_play() {
        let mut s = mount(|| {
            gui::div()
                .padding(20.0)
                .child(voice_message(11.0).error(Some(String::new())))
        });
        let alert = with_role(&mut s, "Alert");
        assert_eq!(alert.len(), 1);
        assert!(shows(
            &s,
            "Could not load this voice message. Check your connection, then reload."
        ));
        assert!(heard_label(&mut s, "Play voice message").is_some_and(|h| h.disabled));
        assert!(!has(&s, "voice-message-rate"), "no speed for a note that cannot play");
        click(&mut s, "voice-message-play");
        step(&mut s, 1_000);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:11")));
    }

    #[test]
    fn voice_message_disabled_controls_do_nothing() {
        let mut s = mount(|| {
            gui::div()
                .padding(20.0)
                .child(voice_message(11.0).transcript(Some("Hi".to_owned())).disabled(true))
        });
        click(&mut s, "voice-message-play");
        click(&mut s, "voice-message-wave");
        click(&mut s, "voice-message-transcript-toggle");
        step(&mut s, 1_000);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:11")));
        assert!(!shows(&s, "Hi"));
        assert!(with_role(&mut s, "Slider").first().is_some_and(|h| h.disabled));
    }

    #[test]
    fn voice_message_follows_a_variant_and_a_disabled_flag_its_props_change_while_mounted() {
        let slot: Slot<(Signal<VoiceMessageVariant>, Signal<bool>)> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let v = Signal::new(VoiceMessageVariant::Bubble);
            let off = Signal::new(true);
            keep.get_or_init(|| (v, off));
            gui::div()
                .padding(20.0)
                .child(voice_message(11.0).variant(move || v.get()).disabled(move || off.get()))
        });
        let bubble = bounds(&s, "voice-message").expect("note");
        act(&mut s, || held(&slot).0.set(VoiceMessageVariant::Flat));
        let flat = bounds(&s, "voice-message").expect("note");
        assert!(flat.height < bubble.height, "flat drops the bubble's padding");
        act(&mut s, || held(&slot).1.set(false));
        click(&mut s, "voice-message-play");
        step(&mut s, 1_000);
        assert!(text_in(&s, "voice-message-time").is_some_and(|t| t.contains("0:01")));
    }

    #[test]
    fn voice_message_two_notes_on_one_audio_stay_in_step() {
        let mut s = mount(|| {
            let a = use_message_audio(20.0);
            gui::div()
                .padding(20.0)
                .child(voice_message(20.0).audio(a))
                .child(gui::div().named("second").child(voice_message(20.0).audio(a)))
        });
        click(&mut s, "voice-message-play");
        step(&mut s, 3_100);
        let times: Vec<String> = texts(&s).into_iter().filter(|t| t.contains("0:03")).collect();
        assert_eq!(times.len(), 2, "both show the same position: {:?}", texts(&s));
    }
}

mod read_along {
    use super::*;
    use chatcn::conversation::{
        ReadAlongStatus, TimedWord, read_along, read_along_text, time_words, use_message_audio, word_at,
    };

    /// The word the highlight is behind, if any.
    fn lit(s: &gui::Scenario) -> Option<String> {
        s.last().nodes.iter().find_map(|n| match &n.content {
            gui::layout::Content::Text { content, runs, .. } => runs
                .iter()
                .find(|r| r.background.is_some())
                .and_then(|r| content.get(r.range.clone()))
                .map(|w| w.trim().to_owned()),
            _ => None,
        })
    }

    fn words() -> Vec<TimedWord> {
        vec![
            TimedWord::new("Turn", 0.0, 0.4),
            TimedWord::new("left", 0.5, 0.9),
            TimedWord::new("here.", 1.0, 1.5),
            TimedWord::new("Then", 2.5, 2.9),
            TimedWord::new("stop.", 3.0, 3.5),
        ]
    }

    #[test]
    fn read_along_spreads_time_by_length_with_pauses_at_punctuation() {
        let w = time_words("Go now. Then wait, please.", 10.0);
        assert_eq!(w.len(), 5);
        assert_eq!(w.first().map(|w| w.start), Some(0.0));
        let gap_after_stop =
            w.get(2).map(|n| n.start).unwrap_or_default() - w.get(1).map(|n| n.end).unwrap_or_default();
        let gap_plain = w.get(1).map(|n| n.start).unwrap_or_default() - w.first().map(|n| n.end).unwrap_or_default();
        assert!(gap_after_stop > gap_plain, "a full stop pauses longer");
        assert!(w.last().is_some_and(|l| l.end <= 10.0));
        assert_eq!(word_at(&words(), 0.0), Some(0));
        assert_eq!(word_at(&words(), 2.0), Some(2), "a pause keeps the word before it");
        assert_eq!(word_at(&words(), 3.2), Some(4));
        assert_eq!(word_at(&[TimedWord::new("x", 1.0, 2.0)], 0.5), None);
    }

    #[test]
    fn read_along_lights_the_word_being_spoken_through_play_pause_and_speed() {
        let mut s = mount(|| gui::div().width(500.0).child(read_along(words())));
        assert_eq!(lit(&s), None, "plain ink before it starts");
        click(&mut s, "read-along-play");
        step(&mut s, 100);
        assert_eq!(lit(&s).as_deref(), Some("Turn"));
        step(&mut s, 500);
        assert_eq!(lit(&s).as_deref(), Some("left"));
        click(&mut s, "read-along-play");
        step(&mut s, 1_000);
        assert_eq!(lit(&s).as_deref(), Some("left"), "paused, it stays");
        click(&mut s, "read-along-rate");
        click(&mut s, "read-along-rate");
        click(&mut s, "read-along-rate");
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|b| b.label.as_deref() == Some("Playback speed, 2×"))
        );
        click(&mut s, "read-along-play");
        step(&mut s, 1_000);
        assert_eq!(lit(&s).as_deref(), Some("Then"), "2×: two seconds of speech in one");
        step(&mut s, 2_000);
        assert_eq!(lit(&s), None, "finished: plain ink again");
        assert!(text_in(&s, "read-along-time").is_some_and(|t| t == "0:03 / 0:03"));
    }

    #[test]
    fn read_along_track_moves_word_by_word_from_the_keyboard() {
        let mut s = mount(|| gui::div().width(500.0).child(read_along(words())));
        click(&mut s, "read-along-track");
        let track = with_role(&mut s, "Slider");
        assert_eq!(track.first().and_then(|h| h.label.as_deref()), Some("Reading position"));
        press(&mut s, NamedKey::Home);
        assert_eq!(lit(&s).as_deref(), Some("Turn"), "placed at the start: the first word");
        press(&mut s, NamedKey::ArrowRight);
        assert_eq!(lit(&s).as_deref(), Some("left"));
        press(&mut s, NamedKey::ArrowRight);
        assert_eq!(lit(&s).as_deref(), Some("here."));
        press(&mut s, NamedKey::ArrowLeft);
        assert_eq!(lit(&s).as_deref(), Some("left"));
        press(&mut s, NamedKey::End);
        assert_eq!(lit(&s), None);
        assert!(text_in(&s, "read-along-time").is_some_and(|t| t.starts_with("0:03")));
    }

    #[test]
    fn read_along_text_only_follows_a_shared_clock() {
        let slot: Slot<chatcn::conversation::MessageAudio> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let a = use_message_audio(3.5);
            keep.get_or_init(|| a);
            gui::div()
                .width(500.0)
                .child(read_along(words()).audio(a).controls(false))
        });
        assert!(!has(&s, "read-along-controls"));
        act(&mut s, || held(&slot).seek(3.1));
        assert_eq!(lit(&s).as_deref(), Some("stop."));
    }

    #[test]
    fn read_along_says_when_it_prepares_or_fails_and_retries() {
        let slot: Slot<Signal<ReadAlongStatus>> = Rc::default();
        let keep = slot.clone();
        let tries = Rc::new(Cell::new(0));
        let t = tries.clone();
        let mut s = mount(move || {
            let st = Signal::new(ReadAlongStatus::Preparing);
            keep.get_or_init(|| st);
            gui::div().width(500.0).child(
                read_along_text("Turn left here.".to_owned(), 2.0)
                    .status(move || st.get())
                    .on_retry(move || t.set(t.get() + 1)),
            )
        });
        assert!(has(&s, "read-along-preparing"));
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .any(|b| b.label.as_deref() == Some("Read aloud") && b.disabled)
        );
        act(&mut s, || held(&slot).set(ReadAlongStatus::Error));
        assert_eq!(with_role(&mut s, "Alert").len(), 1);
        click(&mut s, "read-along-retry");
        assert_eq!(tries.get(), 1);
        act(&mut s, || held(&slot).set(ReadAlongStatus::Ready));
        assert!(has(&s, "read-along-track"));
    }

    #[test]
    fn read_along_follows_text_its_props_change_while_mounted() {
        let slot: Slot<Signal<String>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let t = Signal::new("One two.".to_owned());
            keep.get_or_init(|| t);
            gui::div().width(500.0).child(read_along_text(move || t.get(), 4.0))
        });
        assert!(texts(&s).iter().any(|t| t.contains("One two.")));
        act(&mut s, || held(&slot).set("Three four five.".to_owned()));
        assert!(texts(&s).iter().any(|t| t.contains("Three four five.")));
        click(&mut s, "read-along-play");
        step(&mut s, 100);
        assert_eq!(lit(&s).as_deref(), Some("Three"));
    }
}

mod answer_tabs {
    use super::*;
    use chatcn::agents::Source;
    use chatcn::conversation::{AnswerImage, AnswerStatus, AnswerStep, AnswerStepStatus, AnswerTab, answer_tabs};

    fn sources(n: usize) -> Vec<Source> {
        (1..=n)
            .map(|i| Source::new(format!("https://site{i}.example/")).title(Some(format!("Guide {i}"))))
            .collect()
    }

    fn steps() -> Vec<AnswerStep> {
        vec![
            AnswerStep::new("a", "Searched")
                .status(AnswerStepStatus::Done)
                .duration_ms(Some(820)),
            AnswerStep::new("b", "Read sources").status(AnswerStepStatus::Running),
            AnswerStep::new("c", "Compare").status(AnswerStepStatus::Pending),
        ]
    }

    fn tab_names(s: &mut gui::Scenario) -> Vec<String> {
        with_role(s, "Tab").into_iter().filter_map(|t| t.label).collect()
    }

    #[test]
    fn answer_tabs_show_only_the_tabs_given_with_counts_read_after_their_names() {
        let mut s = mount_sized(700, 500, || {
            gui::div().width(600.0).child(
                answer_tabs("Start at 1:16 [1].".to_owned())
                    .sources(sources(6))
                    .steps(steps())
                    .default_value(AnswerTab::Steps),
            )
        });
        assert_eq!(with_role(&mut s, "TabList").len(), 1);
        assert_eq!(tab_names(&mut s), ["Answer", "Sources, 6 sources", "Steps, 3 steps"]);
        assert!(has(&s, "answer-tab-spinner"), "a running step spins on its tab");
        let st = heard(&mut s);
        assert!(st.iter().any(|h| h.label.as_deref() == Some("Running: Read sources")));
        assert!(st.iter().any(|h| h.label.as_deref() == Some("Up next: Compare")));
    }

    #[test]
    fn answer_tabs_arrows_move_between_tabs_and_the_frame_keeps_its_height() {
        let got: Rc<Log<Vec<AnswerTab>>> = Rc::default();
        let g = got.clone();
        let mut s = mount_sized(700, 600, move || {
            gui::div().width(600.0).child(
                answer_tabs("A short answer.".to_owned())
                    .sources(sources(4))
                    .images(Vec::<AnswerImage>::new())
                    .steps(steps())
                    .on_value_change(move |t| g.push(t)),
            )
        });
        let frame = bounds(&s, "answer-tabs-panels").expect("panels");
        press(&mut s, NamedKey::Tab);
        press(&mut s, NamedKey::ArrowRight);
        assert_eq!(got.all().as_slice(), [AnswerTab::Sources]);
        assert_eq!(
            bounds(&s, "answer-tabs-panels"),
            Some(frame),
            "switching never changes the frame"
        );
        press(&mut s, NamedKey::End);
        assert_eq!(got.all().last(), Some(&AnswerTab::Steps));
        press(&mut s, NamedKey::ArrowLeft);
        assert_eq!(got.all().last(), Some(&AnswerTab::Images));
        assert!(shows(&s, "No images came back for this question."));
        press(&mut s, NamedKey::Home);
        assert_eq!(got.all().last(), Some(&AnswerTab::Answer));
    }

    #[test]
    fn answer_tabs_citation_opens_its_source_focused() {
        let tab: Slot<Signal<AnswerTab>> = Rc::default();
        let keep = tab.clone();
        let mut s = mount_sized(700, 600, move || {
            let open = Signal::new(AnswerTab::Answer);
            keep.get_or_init(|| open);
            gui::div().width(600.0).child(
                answer_tabs("Start at 1:16 [2].".to_owned())
                    .sources(sources(3))
                    .value(open),
            )
        });
        // The tab, the panel, then the answer's links.
        press(&mut s, NamedKey::Tab);
        press(&mut s, NamedKey::Tab);
        press(&mut s, NamedKey::Tab);
        press(&mut s, NamedKey::Enter);
        assert_eq!(held(&tab).get_untracked(), AnswerTab::Sources);
        let focus = s.read(gui::focus::focused);
        let heard_focus = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
        let focused = heard_focus
            .nodes
            .iter()
            .find(|(id, _)| *id == heard_focus.focus)
            .and_then(|(_, n)| n.label().map(str::to_owned));
        assert_eq!(focused.as_deref(), Some("Source 2: Guide 2, site2.example"));
    }

    #[test]
    fn answer_tabs_stopped_answer_retries_once() {
        let n = Rc::new(Cell::new(0));
        let m = n.clone();
        let mut s = mount_sized(700, 500, move || {
            gui::div().width(600.0).child(
                answer_tabs("Start at 1:16".to_owned())
                    .status(AnswerStatus::Error)
                    .error("The connection dropped.".to_owned())
                    .on_retry(move || m.set(m.get() + 1)),
            )
        });
        assert_eq!(with_role(&mut s, "Alert").len(), 1);
        assert!(shows(&s, "The connection dropped."));
        click(&mut s, "answer-tabs-retry");
        assert_eq!(n.get(), 1);
    }

    #[test]
    fn answer_tabs_counts_follow_sources_that_arrive() {
        let slot: Slot<Signal<usize>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount_sized(700, 500, move || {
            let n = Signal::new(1_usize);
            keep.get_or_init(|| n);
            gui::div().width(600.0).child(
                answer_tabs(String::new())
                    .status(AnswerStatus::Pending)
                    .sources(move || sources(n.get()))
                    .default_value(AnswerTab::Sources),
            )
        });
        assert_eq!(count(&s, "answer-tabs-source"), 1);
        act(&mut s, || held(&slot).set(3));
        step(&mut s, 200);
        assert_eq!(count(&s, "answer-tabs-source"), 3);
        assert!(tab_names(&mut s).iter().any(|t| t == "Sources, 3 sources"));
    }
}

mod paste_chip {
    use super::*;
    use chatcn::composer::{PromptInputHandle, PromptInputProps, prompt_input, use_prompt_input};
    use chatcn::conversation::{
        PasteChips, PasteChipsOptions, PastedText, guess_language, paste_chip, paste_chip_group, paste_title,
        use_paste_chips,
    };

    const LOG: &str = "[error] upstream timed out while reading the response header
[error] upstream timed out while reading the response header
[warn] an upstream response is buffered
[error] no live upstreams
[info] client closed connection";

    fn lines(n: usize) -> String {
        (1..=n)
            .map(|i| format!("line {i} of the paste"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn paste_chip_guesses_the_language_and_names_a_paste_by_its_telling_line() {
        assert_eq!(guess_language(LOG), "Log");
        assert_eq!(guess_language("{\n  \"id\": \"evt_1\",\n  \"ok\": true\n}"), "JSON");
        assert_eq!(
            guess_language("date,merchant,gross\n2026-10-01,Padaria,1840\n2026-10-02,Bodega,610"),
            "CSV"
        );
        assert_eq!(
            guess_language("-- Totals by batch\nSELECT id, sum(total)\nFROM orders\nGROUP BY id;"),
            "SQL"
        );
        assert_eq!(
            guess_language("def load(path):\n    return open(path).read()"),
            "Python"
        );
        assert_eq!(guess_language("type Retry = {\n  attempts: number;\n};"), "TypeScript");
        assert_eq!(guess_language("Notes from the sync\nExports moved."), "Plain text");
        assert_eq!(
            paste_title("-- Split the order totals by batch\nSELECT 1;"),
            "Split the order totals by batch"
        );
        assert_eq!(paste_title("{\n  \"id\": \"evt_1\",\n}"), "\"id\": \"evt_1\",");
        assert_eq!(paste_title("#!/bin/sh\n\nnpm run build"), "npm run build");
        let p = PastedText::new("a", lines(11));
        assert_eq!(p.line_count(), 11);
    }

    #[test]
    fn paste_chip_is_a_button_named_with_its_kind_and_count_that_opens_a_preview() {
        let mut s = mount_sized(700, 600, || {
            gui::div().padding(20.0).child(
                paste_chip(PastedText::new("log", LOG))
                    .on_remove(|| {})
                    .on_insert(|| {}),
            )
        });
        let named: Vec<_> = with_role(&mut s, "Button")
            .into_iter()
            .filter_map(|b| b.label)
            .collect();
        assert!(
            named.iter().any(|n| n == "Pasted Log, 5 lines. Open preview"),
            "{named:?}"
        );
        assert!(shows(&s, "Log, 5 lines"));
        assert!(!has(&s, "paste-chip-preview"));
        click(&mut s, "paste-chip");
        step(&mut s, 250);
        assert!(has(&s, "paste-chip-preview"), "a press opens the preview");
        assert!(has(&s, "paste-chip-copy") && has(&s, "paste-chip-insert"));
        assert!(has(&s, "paste-chip-preview-remove"));
        assert!(shows(&s, "[warn] an upstream response is buffered"));
        press(&mut s, NamedKey::Escape);
        step(&mut s, 250);
        assert!(!has(&s, "paste-chip-preview"), "Escape closes it");
    }

    #[test]
    fn paste_chip_in_a_message_is_read_only() {
        let mut s = mount_sized(700, 600, || {
            gui::div()
                .padding(20.0)
                .child(paste_chip_group(vec![PastedText::new("log", LOG)]))
        });
        assert!(!has(&s, "paste-chip-remove"));
        click(&mut s, "paste-chip");
        step(&mut s, 250);
        assert!(has(&s, "paste-chip-copy"));
        assert!(!has(&s, "paste-chip-insert") && !has(&s, "paste-chip-preview-remove"));
        assert_eq!(with_role(&mut s, "List").len(), 1);
    }

    /// A composer with paste chips; the test keeps its chips and its handle.
    #[derive(Clone, Default)]
    struct Composer {
        chips: Rc<OnceCell<PasteChips>>,
        handle: Rc<OnceCell<PromptInputHandle>>,
    }

    impl Composer {
        fn mount(&self, initial: Vec<PastedText>) -> gui::Scenario {
            let rig = self.clone();
            mount_sized(700, 500, move || {
                let chips = use_paste_chips(PasteChipsOptions::default().min_lines(Some(4)).initial(initial));
                rig.chips.get_or_init(|| chips.clone());
                let shown = chips.clone();
                let handle = rig.handle;
                gui::div().padding(20.0).width(660.0).child(
                    prompt_input(PromptInputProps::default())
                        .default_value("Why does it fail?")
                        .editor(chips.editor())
                        .attachments(move || !shown.pastes().is_empty(), move || chips.tray())
                        .tools(move || {
                            if let Some(h) = use_prompt_input() {
                                handle.get_or_init(|| h);
                            }
                            gui::div()
                        }),
                )
            })
        }

        fn chips(&self) -> PasteChips {
            self.chips.get().expect("mounted").clone()
        }

        fn handle(&self) -> PromptInputHandle {
            self.handle.get().expect("mounted").clone()
        }
    }

    #[test]
    fn paste_chip_folds_a_long_paste_at_the_caret_and_lets_a_short_one_through() {
        let rig = Composer::default();
        let mut s = rig.mount(vec![PastedText::new("paste-1", LOG)]);
        let (chips, h) = (rig.chips(), rig.handle());
        let mut folded = false;
        act(&mut s, || folded = chips.on_paste(&h, "one\ntwo"));
        assert!(!folded, "a short paste goes on to the text");
        act(&mut s, || folded = chips.on_paste(&h, &lines(6)));
        assert!(folded, "six lines fold");
        step(&mut s, 250);
        assert_eq!(count(&s, "paste-chip"), 2);
        let all = chips.pastes();
        let ids: Vec<_> = all.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids.first(), ids.get(1), "a new id never repeats one already there");
        assert_eq!(all.get(1).and_then(|p| p.at), Some("Why does it fail?".len()));
        assert!(shows(&s, "Plain text, 6 lines"));
        let mut taken = Vec::new();
        act(&mut s, || taken = chips.take());
        assert_eq!(taken.len(), 2);
        step(&mut s, 250);
        assert_eq!(count(&s, "paste-chip"), 0, "take clears the tray");
    }

    #[test]
    fn paste_chip_backspace_removes_at_once_and_focus_goes_on_to_the_next_chip() {
        let rig = Composer::default();
        let mut s = rig.mount(vec![PastedText::new("a", LOG), PastedText::new("b", lines(6))]);
        click(&mut s, "paste-chip");
        press(&mut s, NamedKey::Escape);
        step(&mut s, 250);
        press(&mut s, NamedKey::Backspace);
        assert_eq!(rig.chips().pastes().len(), 1, "removed at once, no exit wait");
        step(&mut s, 50);
        press(&mut s, NamedKey::Delete);
        assert!(
            rig.chips().pastes().is_empty(),
            "focus went to the next chip, which Delete removed"
        );
    }

    #[test]
    fn paste_chip_removed_by_the_pointer_leaves_after_its_exit() {
        let rig = Composer::default();
        let mut s = rig.mount(vec![PastedText::new("a", LOG)]);
        click(&mut s, "paste-chip-remove");
        step(&mut s, 100);
        assert_eq!(rig.chips().pastes().len(), 1, "still leaving at 100 ms");
        step(&mut s, 60);
        assert!(rig.chips().pastes().is_empty(), "gone after 140 ms");
    }

    #[test]
    fn paste_chip_insert_as_text_puts_the_paste_back_where_it_was_and_selects_it() {
        let rig = Composer::default();
        let mut s = rig.mount(vec![PastedText::new("a", "one\ntwo\nthree\nfour").at(Some(4))]);
        click(&mut s, "paste-chip");
        step(&mut s, 250);
        click(&mut s, "paste-chip-insert");
        step(&mut s, 250);
        let h = rig.handle();
        assert_eq!(h.text(), "Why one\ntwo\nthree\nfourdoes it fail?");
        let sel = h.field().edit.with_untracked(|e| e.selection());
        assert_eq!(sel, (4, 4 + "one\ntwo\nthree\nfour".len()), "the paste is selected");
        assert!(rig.chips().pastes().is_empty());
    }
}

mod compare_responses {
    use super::*;
    use chatcn::conversation::{Candidate, CandidateStatus, Choice, CompareHotkeys, compare_responses};

    /// A comparison whose two answers the test drives; it keeps every choice heard.
    #[derive(Clone, Default)]
    struct Rig {
        answers: Slot<Signal<[Candidate; 2]>>,
        chose: Rc<Log<Vec<Choice>>>,
        retried: Rc<Log<Vec<String>>>,
    }

    fn writing() -> [Candidate; 2] {
        [
            Candidate::new("a", "First draft").status(CandidateStatus::Streaming),
            Candidate::new("b", "").status(CandidateStatus::Streaming),
        ]
    }

    fn done() -> [Candidate; 2] {
        [Candidate::new("a", "First draft"), Candidate::new("b", "Second draft")]
    }

    impl Rig {
        fn mount(&self, width: u32, start: [Candidate; 2], hotkeys: CompareHotkeys) -> gui::Scenario {
            let rig = self.clone();
            mount_sized(width, 700, move || {
                let answers = Signal::new(start);
                rig.answers.get_or_init(|| answers);
                let (chose, retried) = (rig.chose.clone(), rig.retried.clone());
                gui::div().padding(20.0).child(
                    compare_responses(move || answers.get())
                        .hotkeys(hotkeys)
                        .on_choose(move |c| chose.push(c))
                        .on_retry(move |id| retried.push(id)),
                )
            })
        }

        fn set(&self, s: &mut gui::Scenario, v: [Candidate; 2]) {
            act(s, || held(&self.answers).set(v));
            step(s, 50);
        }
    }

    #[test]
    fn compare_responses_waits_for_both_and_says_who_still_writes() {
        let rig = Rig::default();
        let mut s = rig.mount(900, writing(), CompareHotkeys::Focus);
        assert!(shows(&s, "Both answers are still writing"));
        assert!(has(&s, "compare-responses-thinking"), "an empty answer thinks");
        assert_eq!(count(&s, "compare-responses-spinner"), 2);
        let regions: Vec<_> = with_role(&mut s, "Region")
            .into_iter()
            .filter_map(|r| r.label)
            .collect();
        assert!(
            regions.iter().any(|r| r == "Which response do you prefer?"),
            "{regions:?}"
        );
        assert!(regions.iter().any(|r| r == "Response 1") && regions.iter().any(|r| r == "Response 2"));
        let prefer: Vec<_> = with_role(&mut s, "Button")
            .into_iter()
            .filter(|b| b.label.as_deref().is_some_and(|l| l.starts_with("I prefer")))
            .collect();
        assert_eq!(prefer.len(), 2);
        assert!(prefer.iter().all(|b| b.disabled), "no choice while they write");
        click(&mut s, "compare-responses-prefer");
        assert!(rig.chose.all().is_empty());
        rig.set(&mut s, {
            let [a, b] = writing();
            [a.status(CandidateStatus::Done), b]
        });
        assert!(shows(&s, "Response 2 is still writing"));
        rig.set(&mut s, done());
        assert!(
            with_role(&mut s, "Button")
                .iter()
                .filter(|b| b.label.as_deref().is_some_and(|l| l.starts_with("I prefer")))
                .all(|b| !b.disabled)
        );
    }

    #[test]
    fn compare_responses_two_by_key_keeps_the_second_in_the_thread_and_announces_it() {
        let rig = Rig::default();
        let mut s = rig.mount(900, done(), CompareHotkeys::Focus);
        click(&mut s, "compare-responses-scroll");
        type_text(&mut s, "2");
        step(&mut s, 400);
        assert_eq!(rig.chose.all(), vec![Choice::Pick("b".to_owned())]);
        assert!(has(&s, "compare-responses-settled") && !has(&s, "compare-responses-box"));
        assert!(shows(&s, "Second draft") && !shows(&s, "First draft"));
        assert!(shows(&s, "You preferred response 2"));
        let status = with_role(&mut s, "Status");
        assert!(
            status
                .iter()
                .any(|h| h.label.as_deref() == Some("Response 2 kept in the thread"))
        );
        click(&mut s, "compare-responses-other-toggle");
        step(&mut s, 200);
        assert!(shows(&s, "First draft"), "the other answer is one press away");
        type_text(&mut s, "1");
        assert_eq!(rig.chose.all().len(), 1, "a settled comparison takes no second choice");
    }

    #[test]
    fn compare_responses_ties_skips_and_ignores_keys_when_hotkeys_are_off() {
        let rig = Rig::default();
        let mut s = rig.mount(900, done(), CompareHotkeys::Off);
        click(&mut s, "compare-responses-scroll");
        type_text(&mut s, "1");
        assert!(rig.chose.all().is_empty());
        click(&mut s, "compare-responses-tie");
        step(&mut s, 300);
        assert_eq!(rig.chose.all(), vec![Choice::Tie]);
        assert!(shows(&s, "You rated both the same"));
        let rig = Rig::default();
        let mut s = rig.mount(900, writing(), CompareHotkeys::Focus);
        click(&mut s, "compare-responses-tie");
        assert!(rig.chose.all().is_empty(), "no tie while they write");
        click(&mut s, "compare-responses-skip");
        assert_eq!(rig.chose.all(), vec![Choice::Skip], "skip is always there");
    }

    #[test]
    fn compare_responses_failed_answer_alerts_offers_retry_and_cannot_be_preferred() {
        let rig = Rig::default();
        let failed = [
            Candidate::new("a", "First draft"),
            Candidate::new("b", "Half")
                .status(CandidateStatus::Error)
                .error(Some("The model hit its output limit.".to_owned())),
        ];
        let mut s = rig.mount(900, failed, CompareHotkeys::Focus);
        assert!(shows(&s, "The model hit its output limit."));
        assert_eq!(with_role(&mut s, "Alert").len(), 1);
        click(&mut s, "compare-responses-retry");
        assert_eq!(rig.retried.all(), vec!["b".to_owned()]);
        click(&mut s, "compare-responses-scroll");
        type_text(&mut s, "2");
        assert!(rig.chose.all().is_empty(), "a failed answer cannot be kept");
        type_text(&mut s, "1");
        assert_eq!(rig.chose.all(), vec![Choice::Pick("a".to_owned())]);
    }

    #[test]
    fn compare_responses_stacks_behind_pressed_toggles_when_narrow() {
        /// The widths of every node named `name`.
        fn widths(s: &gui::Scenario, name: &str) -> Vec<f32> {
            s.last()
                .nodes
                .iter()
                .filter(|n| n.name == Some(name))
                .map(|n| n.bounds(gui::inspect::OUTSIDE).width)
                .collect()
        }
        let rig = Rig::default();
        let mut s = rig.mount(900, done(), CompareHotkeys::Focus);
        step(&mut s, 50);
        assert!(!has(&s, "compare-responses-toggle"), "wide: no toggle");
        assert_eq!(
            widths(&s, "compare-responses-scroll")
                .iter()
                .filter(|w| **w > 0.0)
                .count(),
            2
        );
        let rig = Rig::default();
        let mut s = rig.mount(420, done(), CompareHotkeys::Focus);
        step(&mut s, 50);
        assert_eq!(
            widths(&s, "compare-responses-scroll")
                .iter()
                .filter(|w| **w > 0.0)
                .count(),
            1,
            "one answer at a time"
        );
        let toggles: Vec<_> = with_role(&mut s, "Button")
            .into_iter()
            .filter(|b| matches!(b.label.as_deref(), Some("Response 1" | "Response 2")))
            .collect();
        assert_eq!(toggles.len(), 2);
        let second = s
            .last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("compare-responses-toggle"))
            .nth(1)
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .expect("two toggles");
        s.click(second.x + second.width / 2.0, second.y + second.height / 2.0);
        step(&mut s, 50);
        assert!(
            shows(&s, "Second draft") && !shows(&s, "First draft"),
            "the toggle shows the other"
        );
    }
}

/// Review r1: identity kept across changes, props read reactively, late answers that respect newer state.
mod review_r1 {
    use super::*;
    use chatcn::composer::{PromptInputProps, prompt_input, use_prompt_input};
    use chatcn::contract::{Approval, ApprovalScope, Decision, TextState};
    use chatcn::conversation::{
        Candidate, ExportOptions, PasteChipsOptions, PinnedItem, TranslateLanguage, TranslateView, compare_responses,
        export_menu, from_json, pinned_message, to_json, to_markdown, translate_toggle, use_message_audio,
        use_paste_chips,
    };

    #[test]
    fn compare_responses_settled_view_follows_the_kept_id_after_a_reorder() {
        let slot: Slot<Signal<[Candidate; 2]>> = Rc::default();
        let keep = slot.clone();
        let first = || [Candidate::new("a", "Alpha draft"), Candidate::new("b", "Beta draft")];
        let mut s = mount_sized(900, 600, move || {
            let answers = Signal::new(first());
            keep.get_or_init(|| answers);
            compare_responses(move || answers.get())
        });
        click(&mut s, "compare-responses-scroll");
        type_text(&mut s, "2");
        step(&mut s, 400);
        assert!(shows(&s, "Beta draft") && !shows(&s, "Alpha draft"));
        act(&mut s, || {
            let [a, b] = first();
            held(&slot).set([b, a]);
        });
        assert!(shows(&s, "Beta draft"), "the kept answer is still b");
        assert!(!shows(&s, "Alpha draft"), "a stays behind its toggle");
    }

    #[test]
    fn compare_responses_stacked_view_keeps_the_response_shown_after_a_reorder() {
        let slot: Slot<Signal<[Candidate; 2]>> = Rc::default();
        let keep = slot.clone();
        let first = || [Candidate::new("a", "Alpha draft"), Candidate::new("b", "Beta draft")];
        let mut s = mount_sized(500, 600, move || {
            let answers = Signal::new(first());
            keep.get_or_init(|| answers);
            gui::div().width(420.0).child(compare_responses(move || answers.get()))
        });
        let second = s
            .last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("compare-responses-toggle"))
            .nth(1)
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .expect("two toggles");
        s.click(second.x + second.width / 2.0, second.y + second.height / 2.0);
        step(&mut s, 50);
        assert!(shows(&s, "Beta draft") && !shows(&s, "Alpha draft"));
        act(&mut s, || {
            let [a, b] = first();
            held(&slot).set([b, a]);
        });
        assert!(
            shows(&s, "Beta draft") && !shows(&s, "Alpha draft"),
            "the reader still sees b"
        );
    }

    #[test]
    fn paste_chip_insert_follows_edits_before_its_anchor() {
        let slot: Rc<OnceCell<(chatcn::conversation::PasteChips, chatcn::composer::PromptInputHandle)>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let chips = use_paste_chips(PasteChipsOptions::default().min_chars(Some(5)));
            prompt_input(PromptInputProps::default())
                .default_value("abc def")
                .tools(move || {
                    if let Some(h) = use_prompt_input() {
                        keep.get_or_init(|| (chips.clone(), h));
                    }
                    gui::div()
                })
        });
        let (chips, composer) = slot.get().expect("mounted");
        let field = composer.field();
        act(&mut s, || {
            field.edit.update(|e| e.place(4, false));
            assert!(chips.on_paste(composer, "PASTE "));
            field.edit.update(|e| {
                e.place(0, false);
                e.insert("XX ");
            });
            let id = chips.pastes().first().map(|p| p.id.clone()).expect("a chip");
            chips.insert(field, &id);
        });
        assert_eq!(composer.text(), "XX abc PASTE def");
    }

    #[test]
    fn paste_chip_insert_goes_to_the_caret_when_the_text_at_its_anchor_was_replaced() {
        let slot: Rc<OnceCell<(chatcn::conversation::PasteChips, chatcn::composer::PromptInputHandle)>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let chips = use_paste_chips(PasteChipsOptions::default().min_chars(Some(5)));
            prompt_input(PromptInputProps::default())
                .default_value("abc def")
                .tools(move || {
                    if let Some(h) = use_prompt_input() {
                        keep.get_or_init(|| (chips.clone(), h));
                    }
                    gui::div()
                })
        });
        let (chips, composer) = slot.get().expect("mounted");
        let field = composer.field();
        act(&mut s, || {
            field.edit.update(|e| e.place(4, false));
            assert!(chips.on_paste(composer, "PASTE "));
            // Everything replaced: the anchor has no place left, so the paste goes where the caret is.
            field.edit.update(|e| {
                e.place(0, false);
                e.place(7, true);
                e.insert("xy");
            });
            let id = chips.pastes().first().map(|p| p.id.clone()).expect("a chip");
            chips.insert(field, &id);
        });
        assert_eq!(composer.text(), "xyPASTE ");
    }

    fn every_kind() -> Vec<ChatcnMessage> {
        let mut asked = ToolPart::new("t1", "edit_file");
        asked.state = ToolState::ApprovalRequested;
        asked.input = Some(serde_json::json!({ "path": "a.ts" }));
        asked.input_text = Some("{\"path\":\"a.ts\"}".to_owned());
        asked.approval = Some(Approval::new("ap-1").reason("Writes a file"));
        let mut allowed = ToolPart::new("t2", "run");
        allowed.state = ToolState::OutputAvailable;
        allowed.output = Some(serde_json::json!([1, "two", null]));
        allowed.decision = Some(Decision::approve(ApprovalScope::Always));
        let mut denied = ToolPart::new("t3", "delete");
        denied.state = ToolState::OutputDenied;
        denied.decision = Some(Decision::deny(Some("Keep it".to_owned())));
        let mut failed = ToolPart::new("t4", "mcp__search");
        failed.dynamic = true;
        failed.state = ToolState::OutputError;
        failed.error_text = Some("Timed out".to_owned());
        failed.cancelled = true;
        vec![
            ChatcnMessage::new("s", Role::System).part(ChatcnPart::text("Be brief.")),
            ChatcnMessage::new("u", Role::User)
                .part(ChatcnPart::text("    indented\n\tand tabbed  "))
                .part(ChatcnPart::File {
                    media_type: "image/png".to_owned(),
                    filename: None,
                    url: "https://x.test/a.png".to_owned(),
                }),
            ChatcnMessage::new("a", Role::Assistant)
                .part(ChatcnPart::StepStart)
                .part(ChatcnPart::Reasoning {
                    text: "  Thinking".to_owned(),
                    state: TextState::Streaming,
                })
                .part(ChatcnPart::Tool(Box::new(asked)))
                .part(ChatcnPart::Tool(Box::new(allowed)))
                .part(ChatcnPart::Tool(Box::new(denied)))
                .part(ChatcnPart::Tool(Box::new(failed)))
                .part(ChatcnPart::SourceUrl {
                    source_id: "s1".to_owned(),
                    url: "https://x.test".to_owned(),
                    title: None,
                })
                .part(ChatcnPart::SourceDocument {
                    source_id: "s2".to_owned(),
                    media_type: "application/pdf".to_owned(),
                    title: "Lease".to_owned(),
                    filename: Some("lease.pdf".to_owned()),
                })
                .part(ChatcnPart::Data {
                    name: "data-chart".to_owned(),
                    id: Some("chart-1".to_owned()),
                    data: serde_json::json!({ "label": "<a>, \"&\"" }),
                })
                .part(ChatcnPart::Data {
                    name: "weather".to_owned(),
                    id: None,
                    data: chatcn::Json::Null,
                })
                .part(ChatcnPart::Text {
                    text: "data-".to_owned(),
                    state: TextState::Done,
                }),
        ]
    }

    #[test]
    fn export_json_round_trips_every_part_kind() {
        let messages = every_kind();
        assert_eq!(from_json(&to_json(&messages)), Some(messages));
        let named = vec![ChatcnMessage::new("m", Role::Assistant).part(ChatcnPart::Data {
            name: "data-chart".into(),
            id: None,
            data: serde_json::json!(1),
        })];
        assert_eq!(
            from_json(&to_json(&named)),
            Some(named),
            "one prefix is stripped, not every one"
        );
    }

    #[test]
    fn export_markdown_keeps_text_verbatim() {
        let messages = [ChatcnMessage::new("m", Role::Assistant).part(ChatcnPart::text("    print(\"<b>&</b>\")"))];
        assert_eq!(
            to_markdown(&messages, &ExportOptions::default()),
            "**Assistant**\n\n    print(\"<b>&</b>\")\n"
        );
    }

    #[test]
    fn export_menu_offers_reasoning_that_arrives_after_mount() {
        let slot: Slot<Signal<Vec<ChatcnMessage>>> = Rc::default();
        let keep = slot.clone();
        let message = || ChatcnMessage::new("m", Role::Assistant).part(ChatcnPart::text("Answer"));
        let mut s = mount_sized(640, 600, move || {
            let messages = Signal::new(vec![message()]);
            keep.get_or_init(|| messages);
            gui::div().width(500.0).child(export_menu(move || messages.get()))
        });
        click(&mut s, "export-menu-trigger");
        assert!(shows(&s, "Copy as Markdown"));
        assert!(!shows(&s, "Include reasoning"), "nothing to include yet");
        assert_eq!(
            with_role(&mut s, "MenuItemCheckBox")
                .iter()
                .filter(|h| !h.hidden)
                .count(),
            0,
            "and the reader hears no box"
        );
        press(&mut s, NamedKey::Escape);
        act(&mut s, || {
            held(&slot).set(vec![message().part(ChatcnPart::Reasoning {
                text: "Reasoning".into(),
                state: TextState::Done,
            })]);
        });
        click(&mut s, "export-menu-trigger");
        assert!(shows(&s, "Include reasoning"));
        assert_eq!(
            with_role(&mut s, "MenuItemCheckBox")
                .iter()
                .filter(|h| !h.hidden)
                .count(),
            1,
            "now the reader hears it"
        );
    }

    #[test]
    fn export_menu_hidden_reasoning_box_is_out_of_the_key_order() {
        let toggled: Rc<Log<Vec<bool>>> = Rc::default();
        let t = toggled.clone();
        let slot: Slot<Signal<Vec<ChatcnMessage>>> = Rc::default();
        let keep = slot.clone();
        let message = || ChatcnMessage::new("m", Role::Assistant).part(ChatcnPart::text("Answer"));
        let mut s = mount_sized(640, 600, move || {
            let messages = Signal::new(vec![message()]);
            keep.get_or_init(|| messages);
            gui::div()
                .width(500.0)
                .child(export_menu(move || messages.get()).on_include_reasoning_change(move |v| t.push(v)))
        });
        click(&mut s, "export-menu-trigger");
        press(&mut s, NamedKey::End);
        press(&mut s, NamedKey::Enter);
        assert!(toggled.all().is_empty(), "no reasoning, no box to reach by key");
        press(&mut s, NamedKey::Escape);
        act(&mut s, || {
            held(&slot).set(vec![message().part(ChatcnPart::reasoning("Why"))])
        });
        click(&mut s, "export-menu-trigger");
        press(&mut s, NamedKey::End);
        press(&mut s, NamedKey::Enter);
        assert_eq!(toggled.all().as_slice(), [true], "with reasoning, End reaches the box");
    }

    #[test]
    fn export_menu_confirmation_timer_does_not_close_a_menu_opened_again() {
        let message = || vec![ChatcnMessage::new("m", Role::Assistant).part(ChatcnPart::text("Answer"))];
        let mut s = mount_sized(640, 600, move || gui::div().width(500.0).child(export_menu(message())));
        click(&mut s, "export-menu-trigger");
        click(&mut s, "export-menu-label");
        assert!(shows(&s, "Copied"));
        step(&mut s, 100);
        press(&mut s, NamedKey::Escape);
        step(&mut s, 200);
        assert!(!has(&s, "export-menu-label"));
        click(&mut s, "export-menu-trigger");
        assert!(has(&s, "export-menu-label"));
        step(&mut s, 800);
        assert!(has(&s, "export-menu-label"), "the old copy's timer no longer closes it");
    }

    #[test]
    fn translate_toggle_late_translation_keeps_a_newer_view() {
        let slot: Slot<(Signal<Option<String>>, Signal<TranslateView>)> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let translation = Signal::new(None::<String>);
            let view = Signal::new(TranslateView::Translation);
            keep.get_or_init(|| (translation, view));
            gui::div().width(500.0).child(
                translate_toggle(
                    "Bonjour".to_owned(),
                    TranslateLanguage::new("fr", "French"),
                    TranslateLanguage::new("en", "English"),
                )
                .translation(move || translation.get())
                .view(view)
                .on_translate(|| {}),
            )
        });
        let (translation, view) = held(&slot);
        click(&mut s, "translate-toggle-button");
        assert!(shows(&s, "Translating to English"));
        // The caller changes the view after asking, even away and back (A, B, A): the arrival must not override it.
        act(&mut s, || view.set(TranslateView::Original));
        act(&mut s, || view.set(TranslateView::Translation));
        act(&mut s, || view.set(TranslateView::Original));
        act(&mut s, || translation.set(Some("Hello".into())));
        assert_eq!(
            view.get_untracked(),
            TranslateView::Original,
            "a view the caller set after asking is kept"
        );
    }

    #[test]
    fn translate_toggle_arrival_shows_the_translation_when_nothing_changed_since_asking() {
        let slot: Slot<Signal<Option<String>>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            let translation = Signal::new(None::<String>);
            keep.get_or_init(|| translation);
            gui::div().width(500.0).child(
                translate_toggle(
                    "Bonjour".to_owned(),
                    TranslateLanguage::new("fr", "French"),
                    TranslateLanguage::new("en", "English"),
                )
                .translation(move || translation.get())
                .default_view(TranslateView::Original)
                .on_translate(|| {}),
            )
        });
        click(&mut s, "translate-toggle-button");
        act(&mut s, || held(&slot).set(Some("Hello".into())));
        step(&mut s, 250);
        assert_eq!(
            text_in(&s, "translate-toggle-lead").as_deref(),
            Some("Translated from French")
        );
    }

    #[test]
    fn pinned_message_selection_follows_its_pin_when_an_earlier_one_goes() {
        let slot: Slot<Signal<Vec<PinnedItem>>> = Rc::default();
        let keep = slot.clone();
        let jumped: Rc<Log<Vec<String>>> = Rc::default();
        let log = jumped.clone();
        let mut s = mount(move || {
            let pins = Signal::new(vec![
                PinnedItem::new("a", "Alpha"),
                PinnedItem::new("b", "Beta"),
                PinnedItem::new("c", "Gamma"),
            ]);
            keep.get_or_init(|| pins);
            gui::div().width(500.0).child(
                pinned_message(move || pins.get())
                    .default_index(1)
                    .on_jump(move |id| log.push(id)),
            )
        });
        act(&mut s, || {
            held(&slot).update(|pins| {
                pins.remove(0);
            });
        });
        click(&mut s, "pinned-message-jump");
        assert_eq!(jumped.all().as_slice(), ["b"]);
    }

    #[test]
    fn low_confidence_review_starts_again_once_the_parts_change() {
        use chatcn::conversation::{LowConfidencePart, Unsure, low_confidence};
        let parts = || {
            vec![
                LowConfidencePart::text("Leave on "),
                LowConfidencePart::unsure(Unsure::new("31 August", "The dates differ.")),
                LowConfidencePart::text(", deposit "),
                LowConfidencePart::unsure(Unsure::new("back", "The clauses disagree.")),
            ]
        };
        let slot: Slot<Signal<Vec<LowConfidencePart>>> = Rc::default();
        let keep = slot.clone();
        let mut s = mount_sized(640, 400, move || {
            let p = Signal::new(parts());
            keep.get_or_init(|| p);
            gui::div()
                .width(560.0)
                .padding_x(20.0)
                .padding_top(200.0)
                .child(low_confidence(move || p.get()))
        });
        click(&mut s, "low-confidence-review");
        step(&mut s, 200);
        assert!(shows(&s, "The dates differ."));
        // An earlier unsure part arrives: the place Review remembered now holds another part.
        act(&mut s, || {
            held(&slot).set(
                [
                    vec![LowConfidencePart::unsure(Unsure::new("Tenants", "Two names differ."))],
                    parts(),
                ]
                .concat(),
            );
        });
        step(&mut s, 200);
        assert!(shows(&s, "Review"), "Review starts again");
        click(&mut s, "low-confidence-review");
        step(&mut s, 200);
        assert!(shows(&s, "Two names differ."), "from the first part in reading order");
    }

    #[test]
    fn message_audio_shortening_clamps_the_playhead() {
        let slot: Slot<chatcn::conversation::MessageAudio> = Rc::default();
        let keep = slot.clone();
        let mut s = mount(move || {
            keep.get_or_init(|| use_message_audio(10.0));
            gui::div()
        });
        let audio = held(&slot);
        act(&mut s, || {
            audio.seek(8.0);
            audio.set_duration(4.0);
        });
        assert_eq!((audio.position_untracked(), audio.duration_untracked()), (4.0, 4.0));
    }
}
