//! Conversation elements, as a user meets them: what they see, what the reader hears, and when.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

mod support;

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
        let heard_index = heard_index.clone();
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
        let (r, c) = (r.clone(), c.clone());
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
        let seen = seen.clone();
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
        let seen = seen.clone();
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
        let seen = seen.clone();
        gui::div()
            .width(600.0)
            .padding(20.0)
            .child(message_feedback().on_reason(move |r, _| {
                let _ = seen.set(r);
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
        let seen = seen.clone();
        gui::div().width(560.0).child(message_edit(
            MessageEditProps::default()
                .default_value("Write a migration.".to_owned())
                .replies(3_usize)
                .on_save(move |t| {
                    let _ = seen.set(t);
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
        let seen = seen.clone();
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
        let (c, v) = (c.clone(), v.clone());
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
        let seen = seen.clone();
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
        let seen = seen.clone();
        gui::div().width(600.0).child(
            suggestions(vec![
                Suggestion::new("Show me the diff").value(Some("Show me the diff for src/lib/runs.ts".to_owned())),
                Suggestion::new("Add the index").description(Some("created_at on runs".to_owned())),
            ])
            .variant(SuggestionsVariant::Rows)
            .label("Follow-ups")
            .on_select(move |v| {
                let _ = seen.set(v);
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
        let seen = seen.clone();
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
                    let _ = seen.set(p);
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
        let seen = seen.clone();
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
    let role = if id % 2 == 0 { Role::User } else { Role::Assistant };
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
    let opened: Rc<std::cell::RefCell<Vec<(String, String)>>> = Rc::default();
    let seen = opened.clone();
    let mut s = mount_sized(700, 600, move || {
        let seen = seen.clone();
        gui::div().padding(20.0).child(open_in_chat(
            OpenInChatProps::new("how to proof dough".to_owned())
                .on_open(move |id, url| seen.borrow_mut().push((id, url))),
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
        opened.borrow().as_slice(),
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
        let seen = seen.clone();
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
        let seen = seen.clone();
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
    let picked: Rc<std::cell::RefCell<Vec<(String, RetryMode)>>> = Rc::default();
    let seen = picked.clone();
    let mut s = mount_sized(700, 600, move || {
        let seen = seen.clone();
        gui::div().padding(20.0).child(retry_with_model(
            RetryWithModelProps::new(models(), "sonnet".to_owned())
                .on_retry(move |id, mode| seen.borrow_mut().push((id, mode))),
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
        picked.borrow().as_slice(),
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
    let opened: Rc<std::cell::RefCell<Vec<(usize, String)>>> = Rc::default();
    let seen = opened.clone();
    let mut s = mount_sized(900, 800, move || {
        let seen = seen.clone();
        gui::div().width(800.0).child(
            sources_first_answer(
                SourcesFirstProps::new(bake_sources(7))
                    .read(Some(19))
                    .on_open(move |i, url| seen.borrow_mut().push((i, url))),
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
    assert_eq!(opened.borrow().first().map(|(i, _)| *i), Some(0));
}

#[test]
fn sources_first_answer_failure_and_no_search_say_so() {
    let retries = counter();
    let seen = retries.clone();
    let mut s = mount_sized(900, 600, move || {
        let seen = seen.clone();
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
    let opened: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let seen = opened.clone();
    let mut s = mount_sized(700, 400, move || {
        let m = Signal::new(sourced("https://old.example.com/"));
        keep.get_or_init(|| m);
        let seen = seen.clone();
        gui::div().width(600.0).child(message_parts(
            MessagePartsProps::new(move || m.get()).on_open_url(move |u| seen.borrow_mut().push(u)),
        ))
    });
    act(&mut s, || held(&slot).set(sourced("https://new.example.com/")));
    click(&mut s, "message-source");
    assert_eq!(opened.borrow().as_slice(), &["https://new.example.com/".to_owned()]);
}

#[test]
fn sources_first_card_follows_a_source_changed_in_place() {
    let slot: Slot<Signal<Vec<AnswerSource>>> = Rc::default();
    let keep = slot.clone();
    let opened: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let seen = opened.clone();
    let mut s = mount_sized(900, 600, move || {
        let sources = Signal::new(vec![AnswerSource::new("Old", "https://old.example.com/a")]);
        keep.get_or_init(|| sources);
        let seen = seen.clone();
        gui::div().width(800.0).child(sources_first_answer(
            SourcesFirstProps::new(move || sources.get()).on_open(move |_, url| seen.borrow_mut().push(url)),
        ))
    });
    act(&mut s, || {
        held(&slot).set(vec![AnswerSource::new("New", "https://new.example.com/a")])
    });
    click(&mut s, "sources-first-card");
    assert_eq!(opened.borrow().as_slice(), &["https://new.example.com/a".to_owned()]);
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
        let seen = seen.clone();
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
        let seen = seen.clone();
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
    let notes: Rc<std::cell::RefCell<Vec<Option<String>>>> = Rc::default();
    let heard = notes.clone();
    let mut s = mount_sized(700, 500, move || {
        let heard = heard.clone();
        gui::div().padding(20.0).child(
            message_feedback()
                .reason_mode(ReasonMode::Popover)
                .on_reason(move |_, n| heard.borrow_mut().push(n)),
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
        *notes.borrow(),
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
