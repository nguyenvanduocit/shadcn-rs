//! Agent elements, as a user meets them: a tool call on a scripted stream, its approval, its failure, its keys.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

mod support;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use std::time::Duration;

use chatcn::agents as ag;
use chatcn::agents::{ToolCallProps, ToolCallVariant, tool_call};
use chatcn::contract::{Approval, Decision, ToolDisplayState};
use chatcn::stream::{ChatcnStream, Script, script};
use gui::component::{each, once};
use gui::prelude::*;
use serde_json::json;
use support::*;

/// A run that streams an edit's input, asks to approve it, then writes.
fn edit_run() -> Script {
    script()
        .user("Cap the query at 20.")
        .assistant()
        .tool_call("edit_file")
        .stream_input(json!({ "path": "src/app/runs/page.tsx", "limit": 20 }))
        .await_approval("edit")
        .reason("Cap the runs query at 20.")
        .output(json!({ "ok": true }))
        .build()
}

/// `run` played on a stream, every tool call of it wired to the stream's resolve.
fn mount_run(run: Script) -> (gui::Scenario, ChatcnStream) {
    let slot: Rc<OnceCell<ChatcnStream>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(640, 720, move || {
        once::component(move || {
            let stream = ChatcnStream::play(run.clone());
            slot.get_or_init(|| stream);
            let ids = move || {
                stream.with_messages(|m| {
                    m.iter()
                        .flat_map(|m| m.tools().map(|t| t.tool_call_id.clone()))
                        .collect::<Vec<_>>()
                })
            };
            gui::div().width(560.0).child(each(ids, String::clone, move |row| {
                let id = row.key();
                tool_call(move || {
                    ToolCallProps::from_part(&stream.tool(&id).unwrap_or_default())
                        .on_approve(move |a, scope| {
                            let _ = stream.resolve(&a, Decision::approve(scope));
                        })
                        .on_deny(move |a, note| {
                            let _ = stream.resolve(&a, Decision::deny(note));
                        })
                })
            }))
        })
    });
    let stream = *keep.get().expect("mounted");
    (s, stream)
}

/// Step the clock until a node named `name` shows, at most `ms`.
fn until(s: &mut gui::Scenario, name: &str, ms: u64) {
    let mut left = ms;
    while !has(s, name) {
        assert!(left > 0, "{name} never showed");
        step(s, 50);
        left = left.saturating_sub(50);
    }
}

fn status(s: &gui::Scenario) -> String {
    text_in(s, "tool-call-status").unwrap_or_default()
}

#[test]
fn tool_call_asking_for_approval_opens_itself_and_allow_runs_it_to_its_output() {
    let (mut s, stream) = mount_run(edit_run());
    until(&mut s, "tool-call-allow", 5_000);
    assert_eq!(status(&s), "Needs approval");
    assert!(
        has(&s, "tool-call-body"),
        "the details opened by themselves, the question is in view"
    );
    assert!(shows(&s, "Cap the runs query at 20."), "the reason is shown");
    assert!(has(&s, "tool-call-hand"));
    assert_eq!(s.read(|| stream.awaiting()).as_deref(), Some("edit"));
    click(&mut s, "tool-call-allow");
    assert_eq!(
        s.read(|| stream.awaiting()),
        None,
        "Allow resolved the stream's approval"
    );
    assert!(shows(&s, "Allowed once"));
    until(&mut s, "tool-call-output", 2_000);
    assert!(!has(&s, "tool-call-allow"));
    let done = s.read(|| stream.tool("call-1")).map(|t| t.display_state());
    assert_eq!(done, Some(ToolDisplayState::OutputAvailable));
}

#[test]
fn tool_call_denied_with_a_note_on_enter_tells_the_stream_why_and_never_runs() {
    let (mut s, stream) = mount_run(edit_run());
    until(&mut s, "tool-call-deny", 5_000);
    click(&mut s, "tool-call-deny");
    assert!(has(&s, "tool-call-note"), "Deny asks what to do instead");
    assert!(!has(&s, "tool-call-allow"));
    type_text(&mut s, "Use 50");
    press(&mut s, gui::NamedKey::Enter);
    let t = s.read(|| stream.tool("call-1")).expect("the call");
    assert_eq!(t.display_state(), ToolDisplayState::OutputDenied);
    assert_eq!(t.decision.and_then(|d| d.reason).as_deref(), Some("Use 50"));
    step(&mut s, 2_000);
    assert_eq!(status(&s), "Denied");
    assert!(shows(&s, "Denied: Use 50"));
    assert!(!has(&s, "tool-call-output"), "a denied call never shows an output");
}

#[test]
fn tool_call_escape_leaves_the_note_and_the_question_stands() {
    let (mut s, stream) = mount_run(edit_run());
    until(&mut s, "tool-call-deny", 5_000);
    click(&mut s, "tool-call-deny");
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "tool-call-note"));
    assert!(has(&s, "tool-call-allow"), "back to Allow and Deny");
    assert_eq!(
        s.read(|| stream.awaiting()).as_deref(),
        Some("edit"),
        "nothing was decided"
    );
}

#[test]
fn tool_call_streaming_its_input_shows_it_part_way_with_a_caret() {
    let (mut s, _stream) = mount_run(edit_run());
    until(&mut s, "tool-call-status", 2_000);
    // Streaming input does not open the details; open them to watch.
    click(&mut s, "tool-call-header");
    let mut saw_part = false;
    for _ in 0..40 {
        if status(&s) != "Preparing" {
            break;
        }
        if has(&s, "tool-call-caret") && text_in(&s, "tool-call-input").is_some_and(|t| t.contains("src/")) {
            saw_part = true;
        }
        step(&mut s, 40);
    }
    assert!(saw_part, "the input read part way, with a caret, while it streamed");
    assert!(!has(&s, "tool-call-caret"), "no caret once the input is whole");
}

#[test]
fn tool_call_failure_shows_failed_beside_its_error_and_retry_calls_back() {
    let retries = Rc::new(Cell::new(0_u32));
    let count = retries.clone();
    let mut s = mount(move || {
        tool_call(
            ToolCallProps::new("run_command", ToolDisplayState::OutputError)
                .input(Some(json!({ "command": "pnpm build" })))
                .error_text(Some("exit code 1".to_owned()))
                .on_retry(move || count.set(count.get().saturating_add(1))),
        )
    });
    assert_eq!(status(&s), "Failed");
    assert!(has(&s, "tool-call-error"), "a failure opens its details");
    assert!(has(&s, "tool-call-failed"), "the cross, not colour alone");
    assert!(shows(&s, "exit code 1"));
    click(&mut s, "tool-call-retry");
    assert_eq!(retries.get(), 1);
}

/// A tool call whose props closure reads `variant` and whether Retry is offered, both driven by the test.
fn mount_reactive() -> (gui::Scenario, gui::Signal<ToolCallVariant>, gui::Signal<bool>) {
    let slot: Rc<OnceCell<(gui::Signal<ToolCallVariant>, gui::Signal<bool>)>> = Rc::default();
    let keep = slot.clone();
    let s = mount(move || {
        once::component(move || {
            let variant = gui::Signal::new(ToolCallVariant::Card);
            let retry = gui::Signal::new(false);
            slot.get_or_init(|| (variant, retry));
            tool_call(move || {
                let props = ToolCallProps::new("run_command", ToolDisplayState::OutputError)
                    .error_text(Some("exit code 1".to_owned()))
                    .variant(variant.get());
                if retry.get() { props.on_retry(|| ()) } else { props }
            })
        })
    });
    let (variant, retry) = *keep.get().expect("mounted");
    (s, variant, retry)
}

fn look(s: &gui::Scenario, name: &str) -> gui::layout::Look {
    s.last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .map(|n| n.look.clone())
        .expect("the node")
}

#[test]
fn tool_call_follows_a_variant_its_props_closure_changes_while_mounted() {
    let (mut s, variant, _) = mount_reactive();
    assert!(look(&s, "tool-call").border_color.is_some(), "a card has a border");
    let card_header = bounds(&s, "tool-call-header").expect("header").height;
    act(&mut s, || variant.set(ToolCallVariant::Inline));
    let inline = look(&s, "tool-call");
    assert!(
        inline.border_color.is_none() && inline.border.top == 0.0 && inline.background.is_none(),
        "inline has no card around it"
    );
    let inline_header = bounds(&s, "tool-call-header").expect("header").height;
    assert!(inline_header < card_header, "the inline header is the short one");
    act(&mut s, || variant.set(ToolCallVariant::Card));
    assert!(look(&s, "tool-call").border_color.is_some(), "and back");
    assert_eq!(bounds(&s, "tool-call-header").expect("header").height, card_header);
}

#[test]
fn tool_call_offers_retry_once_its_props_closure_gives_one() {
    let (mut s, _, retry) = mount_reactive();
    assert!(has(&s, "tool-call-error"));
    assert!(!has(&s, "tool-call-retry"), "no callback, no Retry");
    act(&mut s, || retry.set(true));
    assert!(has(&s, "tool-call-retry"), "a callback given later brings Retry");
    act(&mut s, || retry.set(false));
    assert!(!has(&s, "tool-call-retry"));
}

#[test]
fn tool_call_calls_the_retry_handler_its_props_hold_when_pressed() {
    let calls: Rc<Cell<u8>> = Rc::default();
    let slot: Rc<OnceCell<gui::Signal<u8>>> = Rc::default();
    let (seen, keep) = (calls.clone(), slot.clone());
    let mut s = mount(move || {
        once::component(move || {
            let which = gui::Signal::new(1_u8);
            slot.get_or_init(|| which);
            tool_call(move || {
                let id = which.get();
                let seen = seen.clone();
                ToolCallProps::new("run_command", ToolDisplayState::OutputError)
                    .error_text(Some("exit code 1".to_owned()))
                    .on_retry(move || seen.set(id))
            })
        })
    });
    let which = *keep.get().expect("mounted");
    click(&mut s, "tool-call-retry");
    assert_eq!(calls.get(), 1);
    act(&mut s, || which.set(2));
    click(&mut s, "tool-call-retry");
    assert_eq!(calls.get(), 2, "the handler given now, not the first one");
}

#[test]
fn tool_call_calls_the_approve_handler_its_props_hold_when_pressed() {
    let calls: Rc<Cell<u8>> = Rc::default();
    let slot: Rc<OnceCell<gui::Signal<u8>>> = Rc::default();
    let (seen, keep) = (calls.clone(), slot.clone());
    let mut s = mount(move || {
        once::component(move || {
            let which = gui::Signal::new(1_u8);
            slot.get_or_init(|| which);
            tool_call(move || {
                let id = which.get();
                let seen = seen.clone();
                ToolCallProps::new("edit_file", ToolDisplayState::ApprovalRequested)
                    .approval(Some(Approval::new("a")))
                    .on_approve(move |_, _| seen.set(id))
            })
        })
    });
    let which = *keep.get().expect("mounted");
    act(&mut s, || which.set(2));
    click(&mut s, "tool-call-allow");
    assert_eq!(calls.get(), 2, "Allow calls the handler given now");
}

#[test]
fn tool_call_calls_the_deny_handler_its_props_hold_when_pressed() {
    let calls: Rc<Cell<u8>> = Rc::default();
    let slot: Rc<OnceCell<gui::Signal<u8>>> = Rc::default();
    let (seen, keep) = (calls.clone(), slot.clone());
    let mut s = mount(move || {
        once::component(move || {
            let which = gui::Signal::new(1_u8);
            slot.get_or_init(|| which);
            tool_call(move || {
                let id = which.get();
                let seen = seen.clone();
                ToolCallProps::new("edit_file", ToolDisplayState::ApprovalRequested)
                    .approval(Some(Approval::new("a")))
                    .on_deny(move |_, _| seen.set(id))
            })
        })
    });
    let which = *keep.get().expect("mounted");
    // The note opens under handler 1, then the handlers change. (Deny is pressed first: a props change that
    // leaves the props equal stops the note from opening, a gui bug filed by CHATCN-F r3.)
    click(&mut s, "tool-call-deny");
    act(&mut s, || which.set(2));
    click(&mut s, "tool-call-deny-confirm");
    assert_eq!(calls.get(), 2, "Deny calls the handler given now");
}

#[test]
fn tool_call_status_reads_each_state_in_words() {
    let cases = [
        (ToolDisplayState::InputStreaming, "Preparing"),
        (ToolDisplayState::InputAvailable, "Running"),
        (ToolDisplayState::ApprovalRequested, "Needs approval"),
        (ToolDisplayState::OutputAvailable, "Done"),
        (ToolDisplayState::OutputError, "Failed"),
        (ToolDisplayState::OutputDenied, "Denied"),
        (ToolDisplayState::Cancelled, "Cancelled"),
    ];
    for (state, word) in cases {
        let mut s = mount(move || {
            let props = ToolCallProps::new("edit_file", state);
            let props = if state == ToolDisplayState::ApprovalRequested {
                props.approval(Some(Approval::new("a")))
            } else if state == ToolDisplayState::OutputDenied {
                props.decision(Some(Decision::deny(None)))
            } else {
                props
            };
            tool_call(props)
        });
        assert_eq!(status(&s), word, "{state:?}");
        let live = with_role(&mut s, "Status");
        assert!(!live.is_empty(), "{state:?}: the status is a live region");
    }
}

#[test]
fn tool_call_header_opens_and_closes_from_the_keyboard() {
    let mut s = mount(|| {
        tool_call(
            ToolCallProps::new("read_file", ToolDisplayState::OutputAvailable)
                .input(Some(json!({ "path": "README.md" })))
                .output(Some(json!("# readme"))),
        )
    });
    assert!(!has(&s, "tool-call-body"), "a finished call starts closed");
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert!(has(&s, "tool-call-body"), "Enter opens it");
    assert!(
        heard(&mut s).iter().any(|h| h.expanded == Some(true)),
        "the reader hears it expanded"
    );
    press(&mut s, gui::NamedKey::Space);
    step(&mut s, 400);
    assert!(!has(&s, "tool-call-body"), "Space closes it");
}

/// `view` mounted over a value `init` makes once (signals the test drives); the first one made is kept, so a cold
/// rebuild reads the same signals.
fn rig<S: Copy + 'static, E: IntoElement>(
    init: impl Fn() -> S + Clone + 'static,
    view: impl Fn(S) -> E + Clone + 'static,
) -> (gui::Scenario, S) {
    let slot: Rc<OnceCell<S>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(640, 720, move || {
        once::component(move || {
            let made = init();
            let held = *slot.get_or_init(|| made);
            view(held)
        })
    });
    let held = *keep.get().expect("mounted");
    (s, held)
}

/// A counter a handler bumps.
fn counter() -> (Rc<Cell<u32>>, Rc<Cell<u32>>) {
    let c = Rc::new(Cell::new(0));
    (c.clone(), c)
}

fn bump(c: &Rc<Cell<u32>>) {
    c.set(c.get().saturating_add(1));
}

// Step timer

#[test]
fn step_timer_shows_the_placeholder_then_whole_seconds_then_the_duration() {
    let (mut s, running) = rig(
        || gui::Signal::new(true),
        |running| {
            ag::step_timer(move || {
                ag::StepTimerProps::default()
                    .running(running.get())
                    .placeholder(Some("Running".to_owned()))
            })
        },
    );
    assert_eq!(
        text_in(&s, "step-timer").as_deref(),
        Some("Running"),
        "hidden under a second"
    );
    assert!(!with_role(&mut s, "Timer").is_empty(), "a timer while it runs");
    step(&mut s, 999);
    assert_eq!(text_in(&s, "step-timer").as_deref(), Some("Running"));
    step(&mut s, 2);
    assert_eq!(
        text_in(&s, "step-timer").as_deref(),
        Some("1 s"),
        "turns over exactly at one second"
    );
    step(&mut s, 1_300);
    assert_eq!(text_in(&s, "step-timer").as_deref(), Some("2 s"));
    act(&mut s, || running.set(false));
    assert_eq!(
        text_in(&s, "step-timer").as_deref(),
        Some("2.3 s"),
        "the measured duration"
    );
    assert!(with_role(&mut s, "Timer").is_empty(), "no timer once done");
    step(&mut s, 3_000);
    assert_eq!(
        text_in(&s, "step-timer").as_deref(),
        Some("2.3 s"),
        "no tick after it stopped"
    );
}

#[test]
fn step_timer_formats_finished_steps_as_the_table_says() {
    for (ms, precise, prefix, want) in [
        (84, true, None, "84 ms"),
        (1_320, true, None, "1.3 s"),
        (12_400, true, None, "12 s"),
        (124_000, true, None, "2 m 4 s"),
        (12_400, false, Some("Thought for"), "Thought for 12 s"),
    ] {
        let s = mount(move || {
            ag::step_timer(
                ag::StepTimerProps::default()
                    .duration(Some(Duration::from_millis(ms)))
                    .precise(precise)
                    .prefix(prefix.map(str::to_owned)),
            )
        });
        assert_eq!(text_in(&s, "step-timer").as_deref(), Some(want));
    }
}

// Run status

#[test]
fn run_status_says_each_state_in_a_word_beside_its_glyph() {
    for (state, word, glyph) in [
        (ag::RunState::Idle, "Idle", "run-status-idle"),
        (ag::RunState::Running, "Running", "run-status-spinner"),
        (ag::RunState::Waiting, "Waiting for input", "run-status-waiting"),
        (ag::RunState::Done, "Done", "run-status-done"),
        (ag::RunState::Failed, "Failed", "run-status-failed"),
        (ag::RunState::Stopped, "Stopped", "run-status-stopped"),
    ] {
        let mut s =
            mount(move || ag::run_status(ag::RunStatusProps::new(state).duration(Some(Duration::from_secs(48)))));
        assert_eq!(text_in(&s, "run-status-label").as_deref(), Some(word));
        assert!(has(&s, glyph), "{word}: the glyph beside the word");
        assert!(
            with_role(&mut s, "Status")
                .iter()
                .any(|h| h.label.is_none() || h.label.is_some())
        );
    }
}

#[test]
fn run_status_runs_its_clock_through_waiting_and_keeps_it_when_done() {
    let (mut s, status) = rig(
        || gui::Signal::new(ag::RunState::Running),
        |status| ag::run_status(move || ag::RunStatusProps::new(status.get())),
    );
    step(&mut s, 2_050);
    assert_eq!(text_in(&s, "run-status-time").as_deref(), Some("2 s"));
    act(&mut s, || status.set(ag::RunState::Waiting));
    assert_eq!(text_in(&s, "run-status-label").as_deref(), Some("Waiting for input"));
    step(&mut s, 1_000);
    assert_eq!(
        text_in(&s, "run-status-time").as_deref(),
        Some("3 s"),
        "waiting still counts"
    );
    act(&mut s, || status.set(ag::RunState::Done));
    step(&mut s, 5_000);
    assert_eq!(
        text_in(&s, "run-status-time").as_deref(),
        Some("3 s"),
        "the run's time, held"
    );
}

// Trace

#[test]
fn trace_rows_end_with_their_status_in_words_and_are_heard_status_first() {
    let mut s = mount(|| {
        ag::trace()
            .child(ag::trace_step(
                ag::TraceStepProps::new(ag::TraceStatus::Error, "Fetch").detail(Some("api.tallyline.app".to_owned())),
            ))
            .child(ag::trace_step(
                ag::TraceStepProps::new(ag::TraceStatus::Retrying, "Fetch").attempt(Some(ag::Attempt::new(2, Some(3)))),
            ))
            .child(ag::trace_step(
                ag::TraceStepProps::new(ag::TraceStatus::Done, "Read").duration(Some(Duration::from_millis(84))),
            ))
    });
    assert!(shows(&s, "Failed"));
    assert!(shows(&s, "Retry 2 of 3"));
    assert!(shows(&s, "84 ms"));
    assert!(has(&s, "trace-failed"), "the red cross beside the word");
    let items = with_role(&mut s, "ListItem");
    assert!(
        items
            .iter()
            .any(|h| h.label.as_deref() == Some("Failed: Fetch api.tallyline.app")),
        "{items:?}"
    );
    assert!(!with_role(&mut s, "List").is_empty(), "an ordered list");
    assert_eq!(count(&s, "trace-header"), 0, "plain rows carry no disclosure");
}

#[test]
fn trace_step_with_details_opens_itself_on_failure_and_toggles_by_key() {
    let (mut s, status) = rig(
        || gui::Signal::new(ag::TraceStatus::Running),
        |status| {
            ag::trace().child(
                ag::trace_step(move || ag::TraceStepProps::new(status.get(), "Fetch"))
                    .details(|| gui::text("Request timed out.")),
            )
        },
    );
    assert!(!has(&s, "trace-details"), "closed while it runs");
    act(&mut s, || status.set(ag::TraceStatus::Error));
    assert!(has(&s, "trace-details"), "a failure opens its details");
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    step(&mut s, 400);
    assert!(!has(&s, "trace-details"), "Enter closes it");
    press(&mut s, gui::NamedKey::Space);
    assert!(has(&s, "trace-details"), "Space opens it");
}

#[test]
fn trace_step_times_itself_while_it_runs_and_keeps_the_duration() {
    let (mut s, status) = rig(
        || gui::Signal::new(ag::TraceStatus::Running),
        |status| ag::trace().child(ag::trace_step(move || ag::TraceStepProps::new(status.get(), "Run"))),
    );
    assert!(shows(&s, "Running"));
    step(&mut s, 3_000);
    assert!(shows(&s, "3 s"));
    act(&mut s, || status.set(ag::TraceStatus::Done));
    assert!(shows(&s, "3.0 s"), "{:?}", texts(&s));
    assert!(has(&s, "trace-done"));
}

// Trace group

#[test]
fn trace_group_shows_what_it_does_now_and_mounts_its_steps_only_when_open() {
    let (mut s, n) = rig(
        || gui::Signal::new(1_usize),
        |n| {
            ag::trace().child(ag::trace_group(
                move || {
                    let k = n.get();
                    ag::TraceGroupProps::new(
                        if k >= 3 {
                            ag::TraceStatus::Done
                        } else {
                            ag::TraceStatus::Running
                        },
                        format!("Read {k} files"),
                    )
                    .active_title(Some(format!("Reading {k} files")))
                    .current(Some(format!("file-{k}.ts")))
                },
                || {
                    vec![
                        ag::trace_step(ag::TraceStepProps::new(ag::TraceStatus::Done, "Read")),
                        ag::trace_step(ag::TraceStepProps::new(ag::TraceStatus::Done, "Read")),
                    ]
                },
            ))
        },
    );
    assert!(shows(&s, "Reading 1 files"));
    assert!(shows(&s, "file-1.ts"));
    assert_eq!(count(&s, "trace-step"), 0, "collapsed: no steps mounted");
    act(&mut s, || n.set(2));
    assert!(shows(&s, "file-2.ts"), "the line swaps in place");
    act(&mut s, || n.set(3));
    assert!(shows(&s, "Read 3 files"));
    assert!(!shows(&s, "file-3.ts"), "no doing-now line once done");
    let said: Vec<_> = with_role(&mut s, "Status")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        said.iter().any(|l| l == "Read 3 files"),
        "the finished title is said: {said:?}"
    );
    click(&mut s, "trace-header");
    assert_eq!(count(&s, "trace-step"), 2, "open: the steps mount");
}

// Reasoning

#[test]
fn reasoning_thinks_with_a_summary_then_says_how_long_and_stays_as_the_user_left_it() {
    let (mut s, text) = rig(
        || gui::Signal::new(Some("**Reading the layout**\nIt awaits the projects.".to_owned())),
        |text| {
            ag::reasoning(move || match text.get() {
                Some(t) => ag::ReasoningProps::new(t, ag::ReasoningState::Streaming),
                None => ag::ReasoningProps::new("done", ag::ReasoningState::Done),
            })
        },
    );
    assert!(has(&s, "reasoning-thinking"));
    assert_eq!(text_in(&s, "reasoning-summary").as_deref(), Some("Reading the layout"));
    assert!(!has(&s, "reasoning-body"), "collapsed by default");
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert!(has(&s, "reasoning-body"), "Enter opens it");
    step(&mut s, 12_100);
    act(&mut s, || text.set(None));
    assert_eq!(text_in(&s, "reasoning-thought").as_deref(), Some("Thought for 12 s"));
    assert!(has(&s, "reasoning-body"), "nothing closes it by itself");
    let said: Vec<_> = with_role(&mut s, "Status")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(said.iter().any(|l| l == "Thought for 12 seconds"), "{said:?}");
}

#[test]
fn reasoning_hidden_by_the_provider_keeps_its_duration_and_says_why() {
    let s = mount(|| {
        ag::reasoning(
            ag::ReasoningProps::new("", ag::ReasoningState::Done)
                .redacted(true)
                .duration(Some(Duration::from_secs(8))),
        )
        .default_open(true)
    });
    assert_eq!(text_in(&s, "reasoning-thought").as_deref(), Some("Thought for 8 s"));
    assert!(has(&s, "reasoning-redacted"));
    assert!(has(&s, "reasoning-redacted-note"));
}

// Sources and citations

fn three_sources() -> Vec<ag::Source> {
    [
        "https://nextjs.org/docs",
        "https://react.dev/use",
        "https://github.com/vercel",
    ]
    .map(|u| ag::Source::new(u).title(Some(format!("About {u}"))))
    .into()
}

#[test]
fn sources_open_into_a_numbered_list_of_links_that_enter_opens() {
    let opened: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = opened.clone();
    let mut s = mount(move || ag::sources(ag::SourcesProps::new(three_sources()).on_open(move |u| push(&keep, u))));
    assert_eq!(text_in(&s, "sources-label").as_deref(), Some("3 sources"));
    assert_eq!(count(&s, "source-tile"), 3);
    assert_eq!(count(&s, "sources-item"), 0, "collapsed by default");
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(count(&s, "sources-item"), 3);
    let links = with_role(&mut s, "Link");
    assert!(
        links
            .iter()
            .any(|h| h.label.as_deref() == Some("Source 1: About https://nextjs.org/docs")),
        "{links:?}"
    );
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(all(&opened), ["https://nextjs.org/docs"]);
}

/// `v` added to what `c` holds.
fn push<T>(c: &Cell<Vec<T>>, v: T) {
    let mut held = c.take();
    held.push(v);
    c.set(held);
}

/// What `c` holds.
fn all<T: Clone>(c: &Cell<Vec<T>>) -> Vec<T> {
    let held = c.take();
    c.set(held.clone());
    held
}

#[test]
fn sources_read_the_open_handler_their_props_hold_when_pressed() {
    let calls: Rc<Cell<u8>> = Rc::default();
    let seen = calls.clone();
    let (mut s, which) = rig(
        || gui::Signal::new(1_u8),
        move |which| {
            let seen = seen.clone();
            ag::sources(move || {
                let id = which.get();
                let seen = seen.clone();
                ag::SourcesProps::new(three_sources()).on_open(move |_| seen.set(id))
            })
            .default_open(true)
        },
    );
    act(&mut s, || which.set(2));
    click(&mut s, "sources-item");
    assert_eq!(calls.get(), 2, "the handler given now");
}

#[test]
fn citation_is_a_named_link_whose_card_focus_opens_at_once() {
    let (opened, keep) = counter();
    let mut s = mount(move || {
        gui::text("A claim").child(ag::citation(
            ag::CitationProps::new(
                1,
                ag::CitationSource::new("https://nextjs.org/docs")
                    .title(Some("Loading UI".to_owned()))
                    .snippet(Some("loading.js wraps the page in Suspense.".to_owned()))
                    .quote(Some("wraps the page".to_owned())),
            )
            .on_open(move |_| bump(&keep)),
        ))
    });
    assert!(
        with_role(&mut s, "Link")
            .iter()
            .any(|h| h.label.as_deref() == Some("Source 1: Loading UI")),
        "a link named for its source"
    );
    assert!(!has(&s, "citation-card"));
    press(&mut s, gui::NamedKey::Tab);
    assert!(has(&s, "citation-card"), "focus opens the card at once");
    assert!(shows(&s, "Loading UI"));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(opened.get(), 1, "Enter opens the source");
    press(&mut s, gui::NamedKey::Escape);
    step(&mut s, 400);
    assert!(!has(&s, "citation-card"), "Escape closes it");
}

fn one_citation(open: Option<gui::Signal<bool>>, keep: Rc<Cell<u32>>, heard: Rc<Cell<Vec<bool>>>) -> impl IntoElement {
    let c = ag::citation(
        ag::CitationProps::new(
            1,
            ag::CitationSource::new("https://nextjs.org/docs").title(Some("Loading UI".to_owned())),
        )
        .on_open(move |_| bump(&keep)),
    )
    .on_open_change(move |v: bool| push(&heard, v));
    let c = match open {
        Some(m) => c.open(m),
        None => c,
    };
    gui::text("A claim").child(c)
}

#[test]
fn citation_opened_by_focus_tells_the_callers_model_and_its_handler() {
    let heard: Rc<Cell<Vec<bool>>> = Rc::default();
    let told = heard.clone();
    let (mut s, open) = rig(
        || gui::Signal::new(false),
        move |open| one_citation(Some(open), Rc::default(), told.clone()),
    );
    press(&mut s, gui::NamedKey::Tab);
    assert!(
        s.read(|| open.get()),
        "focus opened the card through the caller's model"
    );
    assert!(has(&s, "citation-card"));
    assert_eq!(all(&heard), [true], "on_open_change heard it");
    step(&mut s, 400);
    act(&mut s, || open.set(false));
    step(&mut s, 400);
    assert!(
        !has(&s, "citation-card"),
        "the caller closes it: model {} heard {:?}",
        s.read(|| open.get()),
        all(&heard)
    );
}

fn touch_tap(s: &mut gui::Scenario, name: &str) {
    use gui::events::{TouchEvent, TouchPhase};
    let b = bounds(s, name).unwrap_or_else(|| panic!("a node named {name}"));
    let (x, y) = (b.x + b.width / 2.0, b.y + b.height / 2.0);
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        let ev = TouchEvent::for_test(1, gui::PointerKind::Touch, phase, x, y);
        drop(s.send(gui::window::Input::Touch(ev)));
    }
    s.settle().expect("settled");
}

#[test]
fn citation_first_touch_tap_opens_the_card_and_the_second_opens_the_source() {
    let (opened, keep) = counter();
    let mut s = mount(move || one_citation(None, keep.clone(), Rc::default()));
    touch_tap(&mut s, "citation");
    assert!(has(&s, "citation-card"), "the first tap opens the card");
    assert_eq!(opened.get(), 0, "and does not leave for the source");
    touch_tap(&mut s, "citation");
    assert_eq!(opened.get(), 1, "a tap while it is open opens the source");
}

#[test]
fn citation_mouse_click_opens_the_source_at_once() {
    let (opened, keep) = counter();
    let mut s = mount(move || one_citation(None, keep.clone(), Rc::default()));
    click(&mut s, "citation");
    assert_eq!(opened.get(), 1);
}

#[test]
fn tool_file_edit_reads_dashes_and_pluses_inside_a_hunk_as_changes() {
    let mut s = mount(|| {
        ag::render_tool_part(
            ToolCallProps::new("edit_file", ToolDisplayState::ApprovalRequested)
                .input(Some(json!({
                    "path": "a.txt",
                    "diff": "--- a/a.txt\n+++ b/a.txt\n@@ -1 +1 @@\n---old\n+++new\n"
                })))
                .approval(Some(Approval::new("e")))
                .on_approve(|_, _| ()),
            &ag::ToolRenderers::all(),
        )
    });
    assert_eq!(text_in(&s, "tool-file-edit-counts").as_deref(), Some("+1 -1"));
    let items: Vec<_> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(items.iter().any(|l| l == "Removed: --old"), "{items:?}");
    assert!(items.iter().any(|l| l == "Added: ++new"), "{items:?}");
}

// Renderers

#[test]
fn render_tool_part_draws_a_known_tool_with_its_renderer_and_the_rest_as_a_tool_call() {
    let renderers = ag::ToolRenderers::all();
    for name in [
        "web_search",
        "web_fetch",
        "read_file",
        "edit_file",
        "write_file",
        "grep",
        "bash",
        "code_execution",
    ] {
        assert!(renderers.get(name).is_some(), "{name} has a renderer");
    }
    let s = mount(move || {
        gui::div()
            .child(ag::render_tool_part(
                ToolCallProps::new("bash", ToolDisplayState::OutputAvailable)
                    .input(Some(json!({ "command": "ls" })))
                    .output(Some(json!({ "stdout": "a\nb", "exit_code": 0 }))),
                &renderers,
            ))
            .child(ag::render_tool_part(
                ToolCallProps::new("deploy", ToolDisplayState::OutputAvailable),
                &renderers,
            ))
    });
    let titles: Vec<String> = texts(&s);
    assert!(
        titles.iter().any(|t| t == "Ran"),
        "bash draws as a shell call: {titles:?}"
    );
    assert!(
        titles.iter().any(|t| t == "Deploy"),
        "an unknown tool falls back to a tool call"
    );
}

#[test]
fn tool_renderers_extend_with_the_later_renderer_winning() {
    let m = ag::ToolRenderers::new()
        .extend(ag::tool_bash_renderers())
        .with("bash", |s: ag::ToolSource| tool_call(move || s.get()));
    assert!(m.get("bash").is_some());
    assert!(m.get("BASH").is_some(), "names match case-blind as a fallback");
    assert_eq!(m.names().filter(|n| *n == "bash").count(), 1, "one renderer per name");
}

// Shell

#[test]
fn tool_bash_opens_while_running_stays_closed_once_closed_and_stop_calls_back() {
    let (stops, keep) = counter();
    let (mut s, lines) = rig(
        || gui::Signal::new(String::from("one")),
        move |lines| {
            let keep = keep.clone();
            ag::tool_bash(move || {
                let keep = keep.clone();
                ag::ToolBashProps::new("pnpm build", ToolDisplayState::InputAvailable)
                    .output(lines.get())
                    .on_stop(move || bump(&keep))
            })
        },
    );
    assert!(has(&s, "tool-bash"), "open while it runs");
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Running"));
    click(&mut s, "tool-bash-stop");
    assert_eq!(stops.get(), 1);
    click(&mut s, "tool-call-header");
    step(&mut s, 400);
    assert!(!has(&s, "tool-bash"));
    act(&mut s, || lines.set("one\ntwo".to_owned()));
    assert!(!has(&s, "tool-bash"), "closed by the user, it stays closed");
}

#[test]
fn tool_bash_failure_shows_its_exit_code_in_red_and_runs_again() {
    let (retries, keep) = counter();
    let s0 = mount(move || {
        let keep = keep.clone();
        ag::tool_bash(
            ag::ToolBashProps::new("pnpm typecheck", ToolDisplayState::OutputAvailable)
                .output("error TS2322".to_owned())
                .exit_code(Some(2))
                .on_retry(move || bump(&keep)),
        )
        .default_open(true)
    });
    let mut s = s0;
    assert_eq!(text_in(&s, "tool-bash-exit").as_deref(), Some("exit 2"));
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Ran"));
    assert_eq!(text_in(&s, "tool-bash-exit-code").as_deref(), Some("Exit code 2"));
    click(&mut s, "tool-bash-retry");
    assert_eq!(retries.get(), 1);
}

#[test]
fn tool_bash_reads_the_stop_handler_its_props_hold_when_pressed() {
    let calls: Rc<Cell<u8>> = Rc::default();
    let seen = calls.clone();
    let (mut s, which) = rig(
        || gui::Signal::new(1_u8),
        move |which| {
            let seen = seen.clone();
            ag::tool_bash(move || {
                let id = which.get();
                let seen = seen.clone();
                ag::ToolBashProps::new("sleep 9", ToolDisplayState::InputAvailable).on_stop(move || seen.set(id))
            })
        },
    );
    act(&mut s, || which.set(2));
    click(&mut s, "tool-bash-stop");
    assert_eq!(calls.get(), 2);
}

// Web search and fetch

#[test]
fn tool_web_search_reads_its_part_counts_results_and_shows_all_on_demand() {
    let results: Vec<serde_json::Value> = (1..=7)
        .map(
            |i| json!({ "link": format!("https://site{i}.dev/a"), "title": format!("Result {i}"), "description": "d" }),
        )
        .collect();
    let call = ToolCallProps::new("web_search", ToolDisplayState::OutputAvailable)
        .input(Some(json!({ "query": "loading tsx" })))
        .output(Some(json!({ "results": results })));
    let mut s = mount(move || ag::tool_web_search_part(call.clone()).default_open(true));
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Searched the web"));
    assert_eq!(text_in(&s, "tool-web-search-count").as_deref(), Some("7 results"));
    assert_eq!(count(&s, "tool-web-search-result"), 5, "five before Show all");
    click(&mut s, "tool-web-search-all");
    assert_eq!(count(&s, "tool-web-search-result"), 7);
    assert!(
        with_role(&mut s, "Link")
            .iter()
            .any(|h| h.label.as_deref() == Some("Result 7"))
    );
}

#[test]
fn tool_web_fetch_says_a_failed_status_and_shows_the_excerpt() {
    let s = mount(|| {
        gui::div()
            .child(
                ag::tool_web_fetch(
                    ag::ToolWebFetchProps::new(
                        "https://nextjs.org/docs/loading?x=1",
                        ToolDisplayState::OutputAvailable,
                    )
                    .page_title(Some("Loading".to_owned()))
                    .excerpt(Some("What the agent read.".to_owned())),
                )
                .default_open(true),
            )
            .child(ag::tool_web_fetch(
                ag::ToolWebFetchProps::new("https://api.x.app/v2", ToolDisplayState::OutputAvailable).status(Some(503)),
            ))
    });
    assert!(shows(&s, "nextjs.org/docs/loading"), "host and path in the header");
    assert!(shows(&s, "HTTP 503"));
    assert!(shows(&s, "What the agent read."));
}

// Files

#[test]
fn tool_file_read_shows_its_range_and_a_numbered_preview() {
    let call = ToolCallProps::new("read_file", ToolDisplayState::OutputAvailable)
        .input(Some(json!({ "path": "src/lib/runs.ts", "offset": 40, "limit": 3 })))
        .output(Some(json!("a\nb\nc")));
    let s = mount(move || ag::tool_file_read_part(call.clone()).default_open(true));
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Read"));
    assert_eq!(text_in(&s, "tool-file-read-range").as_deref(), Some("L40-42"));
    assert!(shows(&s, "40"), "numbered from the first line read");
}

#[test]
fn tool_file_edit_counts_its_lines_and_names_each_change_for_readers() {
    let mut s = mount(|| {
        ag::tool_file_edit(
            ag::ToolFileEditProps::new("next.config.ts", ToolDisplayState::ApprovalRequested)
                .old_text(Some("a\nstrict: false\nb".to_owned()))
                .new_text(Some("a\nstrict: true\nppr: true\nb".to_owned()))
                .approval(Some(Approval::new("e")))
                .on_approve(|_, _| ()),
        )
    });
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Edit"));
    assert_eq!(text_in(&s, "tool-file-edit-counts").as_deref(), Some("+2 -1"));
    assert!(has(&s, "tool-file-edit-diff"), "the diff is what the user approves");
    assert!(has(&s, "tool-call-allow"));
    let items: Vec<_> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(items.iter().any(|l| l == "Removed: strict: false"), "{items:?}");
    assert!(items.iter().any(|l| l == "Added: ppr: true"));
}

#[test]
fn tool_file_write_says_created_or_wrote_and_shows_its_card() {
    for (overwrite, title) in [(false, "Created"), (true, "Wrote")] {
        let s = mount(move || {
            ag::tool_file_write(
                ag::ToolFileWriteProps::new("src/components/header.tsx", ToolDisplayState::OutputAvailable)
                    .content(Some("export {}\n".to_owned()))
                    .overwrite(overwrite),
            )
            .default_open(true)
        });
        assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some(title));
        assert!(shows(&s, "header.tsx"), "the card names the file");
    }
}

#[test]
fn tool_search_code_groups_ripgrep_text_by_file_and_counts_it() {
    let call = ToolCallProps::new("grep", ToolDisplayState::OutputAvailable)
        .input(Some(json!({ "pattern": "getProjects(" })))
        .output(Some(json!(
            "src/a.ts:5:const p = await getProjects()\nsrc/b.ts:3:getProjects()\nsrc/a.ts:9:x"
        )));
    let s = mount(move || ag::tool_search_code_part(call.clone()).default_open(true));
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Searched"));
    assert_eq!(
        text_in(&s, "tool-search-code-count").as_deref(),
        Some("3 matches in 2 files")
    );
    assert_eq!(count(&s, "tool-search-code-file"), 2);
    assert_eq!(count(&s, "tool-search-code-line"), 3);
}

#[test]
fn tool_code_exec_shows_each_stream_only_when_present_and_runs_again() {
    let (retries, keep) = counter();
    let mut s = mount(move || {
        let keep = keep.clone();
        ag::tool_code_exec(
            ag::ToolCodeExecProps::new("python", "print(1)", ToolDisplayState::OutputAvailable)
                .stderr(Some("KeyError: 'duration'".to_owned()))
                .on_retry(move || bump(&keep)),
        )
        .default_open(true)
    });
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Ran Python"));
    assert!(has(&s, "tool-code-exec-stderr"));
    assert!(!has(&s, "tool-code-exec-stdout"), "no output, no Output section");
    click(&mut s, "tool-code-exec-retry");
    assert_eq!(retries.get(), 1);
}

#[test]
fn tool_file_edit_drawn_by_the_map_leaves_approval_once_its_part_runs_to_its_output() {
    let (mut s, state) = rig(
        || gui::Signal::new(ToolDisplayState::ApprovalRequested),
        |state| {
            ag::render_tool_part(
                move || {
                    let st = state.get();
                    ToolCallProps::new("edit_file", st)
                        .input(Some(json!({ "path": "a.ts", "old_string": "x", "new_string": "y" })))
                        .approval(Some(Approval::new("e")))
                        .decision(
                            (st != ToolDisplayState::ApprovalRequested)
                                .then(|| Decision::approve(chatcn::contract::ApprovalScope::Once)),
                        )
                        .on_approve(|_, _| ())
                },
                &ag::ToolRenderers::all(),
            )
        },
    );
    assert!(has(&s, "tool-call-allow"));
    assert!(has(&s, "tool-call-hand"));
    act(&mut s, || state.set(ToolDisplayState::ApprovalResponded));
    assert!(
        !has(&s, "tool-call-allow"),
        "allowed: the question goes {:?}",
        texts(&s)
    );
    act(&mut s, || state.set(ToolDisplayState::OutputAvailable));
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Edited"));
    assert!(!has(&s, "tool-call-hand"), "done: the tool's own glyph");
    assert!(!has(&s, "tool-call-allow"));
}
