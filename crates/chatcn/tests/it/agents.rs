//! Agent elements, as a user meets them: a tool call on a scripted stream, its approval, its failure, its keys.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

use crate::support;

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
    // The handlers change before the note opens: the note still opens, and its Deny calls the new handler.
    act(&mut s, || which.set(2));
    click(&mut s, "tool-call-deny");
    assert!(has(&s, "tool-call-note"), "Deny opens the note after a props change");
    click(&mut s, "tool-call-deny-confirm");
    assert_eq!(calls.get(), 2, "Deny calls the handler given now");
}

#[test]
fn tool_call_deny_note_opens_after_its_props_re_run_to_an_equal_value() {
    // GUI-SHOW-DEDUP (issue 309): the props closure re-runs but gives equal props (the same handler), so the props
    // Computed recomputes to an equal value; the approval's own note must still open.
    let denied: Rc<Cell<u8>> = Rc::default();
    let slot: Rc<OnceCell<gui::Signal<u8>>> = Rc::default();
    let (seen, keep) = (denied.clone(), slot.clone());
    let mut s = mount(move || {
        once::component(move || {
            let tick = gui::Signal::new(0_u8);
            slot.get_or_init(|| tick);
            let seen = seen.clone();
            let on_deny = gui::Callback::new(move |_: (String, Option<String>)| seen.set(seen.get() + 1));
            tool_call(move || {
                let _ = tick.get();
                let mut p = ToolCallProps::new("edit_file", ToolDisplayState::ApprovalRequested)
                    .approval(Some(Approval::new("a")));
                p.on_deny = Some(on_deny.clone());
                p
            })
        })
    });
    let tick = *keep.get().expect("mounted");
    act(&mut s, || tick.set(1));
    click(&mut s, "tool-call-deny");
    assert!(
        has(&s, "tool-call-note"),
        "Deny opens the note after an equal props re-run"
    );
    click(&mut s, "tool-call-deny-confirm");
    assert_eq!(denied.get(), 1);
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
    rig_sized(640, 720, init, view)
}

/// [`rig`] in a `width` by `height` window.
fn rig_sized<S: Copy + 'static, E: IntoElement>(
    width: u32,
    height: u32,
    init: impl Fn() -> S + Clone + 'static,
    view: impl Fn(S) -> E + Clone + 'static,
) -> (gui::Scenario, S) {
    let slot: Rc<OnceCell<S>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(width, height, move || {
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
    let b = bounds(s, name);
    assert!(b.is_some(), "a node named {name}");
    let Some(b) = b else { return };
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
    let mut s = mount(move || one_citation(None, keep, Rc::default()));
    touch_tap(&mut s, "citation");
    assert!(has(&s, "citation-card"), "the first tap opens the card");
    assert_eq!(opened.get(), 0, "and does not leave for the source");
    touch_tap(&mut s, "citation");
    assert_eq!(opened.get(), 1, "a tap while it is open opens the source");
}

#[test]
fn citation_mouse_click_opens_the_source_at_once() {
    let (opened, keep) = counter();
    let mut s = mount(move || one_citation(None, keep, Rc::default()));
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
    let mut s = mount(move || ag::tool_web_search_part(call).default_open(true));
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
    let s = mount(move || ag::tool_file_read_part(call).default_open(true));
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
    let s = mount(move || ag::tool_search_code_part(call).default_open(true));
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

// Tool fallback (CHATCN-B06)

#[test]
fn tool_fallback_reads_as_fields_first_and_show_json_swaps_in_the_raw_json() {
    let mut s = mount(|| {
        ag::tool_fallback(
            ag::ToolFallbackProps::new("schedule_deploy", ToolDisplayState::OutputAvailable)
                .input(Some(
                    json!({ "project": "web", "notify": ["a", "b"], "checks": { "e2e": true } }),
                ))
                .output(Some(json!({ "id": "dpl_1" }))),
        )
        .default_open(true)
    });
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Schedule deploy"));
    let fields: Vec<_> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    for f in ["project: web", "notify: 2 items", "checks: 1 field", "id: dpl_1"] {
        assert!(fields.iter().any(|l| l == f), "{f} in {fields:?}");
    }
    assert!(!has(&s, "tool-fallback-input-json"));
    click(&mut s, "tool-fallback-json");
    assert!(has(&s, "tool-fallback-input-json") && has(&s, "tool-fallback-output-json"));
    assert!(!has(&s, "tool-fallback-input-fields"));
    assert!(shows(&s, "Hide JSON"));
    click(&mut s, "tool-fallback-json");
    assert!(
        has(&s, "tool-fallback-input-fields"),
        "Hide JSON goes back to the fields"
    );
}

#[test]
fn tool_fallback_shows_a_long_value_as_json_from_the_start() {
    let long = "x".repeat(80);
    let s = mount(move || {
        ag::tool_fallback(
            ag::ToolFallbackProps::new("query_database", ToolDisplayState::OutputAvailable)
                .input(Some(json!({ "sql": long }))),
        )
        .default_open(true)
    });
    assert!(has(&s, "tool-fallback-input-json"));
    assert!(!has(&s, "tool-fallback-json"), "nothing to swap: no Show JSON");
}

#[test]
fn tool_renderers_match_names_blind_to_case_and_separators_and_send_mcp_tools_to_mcp() {
    let m = ag::ToolRenderers::new().with("read_file", |s: ag::ToolSource| tool_call(move || s.get()));
    for n in ["read_file", "readFile", "read-file", "READ_FILE"] {
        assert!(m.get(n).is_some(), "{n} matches read_file");
    }
    assert!(m.get("read_files").is_none());
    let all = ag::ToolRenderers::all();
    assert!(
        all.get("mcp__linear__create_issue").is_some(),
        "an MCP tool lands on mcp"
    );
    assert!(ag::ToolRenderers::new().get("mcp__linear__x").is_none());
    let s = mount(move || {
        gui::div().child(ag::render_tool_part(
            ToolCallProps::new("lighthouse_audit", ToolDisplayState::OutputAvailable)
                .input(Some(json!({ "url": "https://a.dev" }))),
            &ag::ToolRenderers::all(),
        ))
    });
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Lighthouse audit"));
    let s = mount(move || {
        ag::render_tool_part(
            ToolCallProps::new("lighthouse_audit", ToolDisplayState::OutputError).input(Some(json!({ "url": "a" }))),
            &ag::ToolRenderers::all(),
        )
    });
    assert!(has(&s, "tool-fallback"), "an unknown tool draws as the fallback");
}

// MCP tool

#[test]
fn tool_mcp_heads_with_the_server_and_tool_and_reads_text_content_as_text() {
    let s = mount(|| {
        ag::render_tool_part(
            ToolCallProps::new("mcp__linear__create_issue", ToolDisplayState::OutputAvailable)
                .input(Some(json!({ "team": "WEB" })))
                .output(Some(
                    json!({ "content": [{ "type": "text", "text": "Created WEB-1482" }] }),
                )),
            &ag::ToolRenderers::all(),
        )
    });
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Linear"));
    assert_eq!(text_in(&s, "tool-call-detail").as_deref(), Some("create_issue"));
    let mut s = s;
    click(&mut s, "tool-call-header");
    let out = text_in(&s, "tool-mcp-output").unwrap_or_default();
    assert!(out.contains("Created WEB-1482") && !out.contains("content"), "{out}");
}

#[test]
fn tool_mcp_asks_to_always_allow_that_tool_on_that_server() {
    let (allowed, keep) = counter();
    let mut s = mount(move || {
        ag::tool_mcp(
            ag::ToolMcpProps::new("GitHub", "create_pull_request", ToolDisplayState::ApprovalRequested)
                .input(Some(json!({ "repo": "a/b" })))
                .approval(Some(Approval::new("pr")))
                .on_approve(move |_, _| bump(&keep)),
        )
    });
    assert_eq!(
        text_in(&s, "tool-call-always-label").as_deref(),
        Some("Always allow create_pull_request on GitHub")
    );
    click(&mut s, "tool-call-allow");
    assert_eq!(allowed.get(), 1);
}

// Browser tool

fn browser_plan() -> Vec<ag::BrowserStep> {
    vec![
        ag::BrowserStep::navigate("https://shop.dev/login"),
        ag::BrowserStep::click("Email").at(0.5, 0.25),
        ag::BrowserStep::type_into("Password", "hunter22").secret(true),
        ag::BrowserStep::press("Enter"),
    ]
}

#[test]
fn tool_browser_lists_its_steps_with_their_status_in_words_and_the_last_one_running() {
    let mut s = mount(|| {
        ag::tool_browser(ag::ToolBrowserProps::new(
            browser_plan(),
            ToolDisplayState::InputAvailable,
        ))
    });
    assert!(has(&s, "tool-browser"), "opens by itself while it runs");
    assert_eq!(text_in(&s, "tool-call-title").as_deref(), Some("Browsing"));
    assert_eq!(text_in(&s, "tool-browser-count").as_deref(), Some("4 of 4"));
    let items: Vec<_> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        items,
        [
            "Open shop.dev/login, Done",
            "Click Email, Done",
            "Type “••••••••” into Password, Done",
            "Pressing Enter, In progress",
        ]
    );
    assert!(
        !texts(&s).iter().any(|t| t.contains("hunter22")),
        "a secret never reaches the tree"
    );
    assert_eq!(count(&s, "tool-browser-spinner"), 1);
}

#[test]
fn tool_browser_failure_marks_the_step_that_failed() {
    let mut s = mount(|| {
        ag::tool_browser(
            ag::ToolBrowserProps::new(
                vec![
                    ag::BrowserStep::navigate("https://shop.dev/checkout"),
                    ag::BrowserStep::wait_for("#payment-form"),
                ],
                ToolDisplayState::OutputError,
            )
            .error_text(Some("Timed out".to_owned())),
        )
    });
    assert_eq!(text_in(&s, "tool-call-status").as_deref(), Some("Failed"));
    let items: Vec<_> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(items.last().map(String::as_str), Some("Wait for #payment-form, Failed"));
    assert_eq!(text_in(&s, "tool-browser-count").as_deref(), Some("2 steps"));
}

#[test]
fn tool_browser_reads_a_single_playwright_action_from_its_tool_name() {
    let p = ag::ToolBrowserProps::from_call(
        &ToolCallProps::new("browser_click", ToolDisplayState::OutputAvailable)
            .input(Some(json!({ "element": "Sign in", "ref": "e12" }))),
    );
    assert_eq!(p.steps.len(), 1);
    assert_eq!(p.steps.first().map(|s| s.kind), Some(ag::BrowserStepKind::Click));
    assert_eq!(
        p.steps.first().map(|s| s.words(false)),
        Some(("Click".to_owned(), "Sign in".to_owned()))
    );
    let p = ag::ToolBrowserProps::from_call(
        &ToolCallProps::new("browser_use", ToolDisplayState::InputAvailable).input(Some(json!({
            "actions": [{ "action": "goto", "url": "https://a.dev/x" }, { "action": "scroll_down" }]
        }))),
    );
    assert_eq!(p.steps.len(), 2);
    assert_eq!(p.shown_url(), "https://a.dev/x");
    assert_eq!(
        p.steps.get(1).and_then(|s| s.direction.clone()).as_deref(),
        Some("down")
    );
    assert!(ag::ToolRenderers::all().get("browser_click").is_some());
}

#[test]
fn tool_browser_thumbnail_is_a_named_button_that_opens_the_full_view_and_escape_closes_it() {
    let mut s = mount_sized(900, 720, || {
        ag::tool_browser(
            ag::ToolBrowserProps::new(browser_plan(), ToolDisplayState::OutputAvailable)
                .page_title(Some("Sign in".to_owned()))
                .screenshot(Some(ag::BrowserScreen::View(ag::BrowserView::new(gui::div)))),
        )
        .default_open(true)
    });
    let names: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(names.iter().any(|n| n == "Screenshot of shop.dev/login"), "{names:?}");
    assert!(has(&s, "tool-browser-cursor"), "the cursor marks the last point");
    click(&mut s, "tool-browser-thumb");
    step(&mut s, 400);
    assert!(has(&s, "tool-browser-full"));
    assert!(shows(&s, "Sign in"), "the dialog is titled with the page");
    press(&mut s, gui::NamedKey::Escape);
    step(&mut s, 400);
    assert!(!has(&s, "tool-browser-full"));
}

// Session state badge

#[test]
fn session_state_badge_says_its_state_in_a_live_word_and_the_glyph_alone_keeps_it_for_readers() {
    let (mut s, state) = rig(
        || gui::Signal::new(ag::SessionState::Active),
        |state| ag::session_state_badge(move || ag::SessionStateBadgeProps::new(state.get())),
    );
    assert_eq!(text_in(&s, "session-state-badge-label").as_deref(), Some("Working"));
    assert_eq!(with_role(&mut s, "Status").len(), 1, "the word is a live region");
    act(&mut s, || state.set(ag::SessionState::AwaitingInput));
    assert_eq!(text_in(&s, "session-state-badge-label").as_deref(), Some("Needs you"));
    assert!(has(&s, "session-state-glyph-layer"));
    let s2 = mount(|| {
        ag::session_state_badge(
            ag::SessionStateBadgeProps::new(ag::SessionState::Stale).variant(ag::SessionStateVariant::Icon),
        )
    });
    assert_eq!(
        text_in(&s2, "session-state-badge-label").as_deref(),
        Some("Stale"),
        "kept for readers"
    );
    let b = bounds(&s2, "session-state-badge-label").expect("label");
    assert!(b.width <= 1.0, "the glyph alone shows: {b:?}");
}

#[test]
fn session_state_ring_is_one_image_named_for_the_agent_and_its_state_with_a_corner_mark() {
    let (mut s, state) = rig(
        || gui::Signal::new(ag::SessionState::Active),
        |state| {
            ag::session_state_ring(move || {
                ag::SessionStateRingProps::new(state.get(), "RN").name(Some("Release agent".to_owned()))
            })
        },
    );
    let images: Vec<_> = with_role(&mut s, "Image").into_iter().filter_map(|h| h.label).collect();
    assert!(images.iter().any(|l| l == "Release agent, Working"), "{images:?}");
    assert!(!has(&s, "session-state-ring-mark"), "working draws no mark");
    act(&mut s, || state.set(ag::SessionState::Error));
    assert!(has(&s, "session-state-ring-mark"), "error adds a mark");
    let images: Vec<_> = with_role(&mut s, "Image").into_iter().filter_map(|h| h.label).collect();
    assert!(images.iter().any(|l| l == "Release agent, Error"), "{images:?}");
}

#[test]
fn session_state_summary_ranks_busiest_first_and_describes_the_split_in_words() {
    let p = ag::SessionStateSummaryProps::new(vec![
        (ag::SessionState::Complete, 1),
        (ag::SessionState::Active, 3),
        (ag::SessionState::Error, 1),
    ])
    .title(Some("Agents".to_owned()));
    assert_eq!(p.words(), "3 working, 1 error, 1 done");
    let mut s = mount(move || ag::session_state_summary(p));
    assert_eq!(count(&s, "session-state-summary-segment"), 3);
    assert_eq!(text_in(&s, "session-state-summary-total").as_deref(), Some("5"));
    let images: Vec<_> = with_role(&mut s, "Image").into_iter().filter_map(|h| h.label).collect();
    assert!(
        images.iter().any(|l| l == "Agents: 3 working, 1 error, 1 done"),
        "{images:?}"
    );
    let compact = mount(|| {
        ag::session_state_summary(ag::SessionStateSummaryProps::new(vec![(ag::SessionState::Active, 1)]).compact(true))
    });
    assert!(!has(&compact, "session-state-summary-legend"));
}

#[test]
fn session_state_timeline_calls_out_the_wait_and_an_open_span_runs_to_now_on_the_clock() {
    let mut s = mount(|| {
        ag::session_state_timeline(ag::SessionStateTimelineProps::new(vec![
            ag::SessionSpan::new(ag::SessionState::Active, Duration::ZERO, Some(Duration::from_secs(60))),
            ag::SessionSpan::new(
                ag::SessionState::AwaitingInput,
                Duration::from_secs(60),
                Some(Duration::from_secs(240)),
            ),
            ag::SessionSpan::new(ag::SessionState::Active, Duration::from_secs(240), None),
        ]))
    });
    step(&mut s, 300_000);
    assert_eq!(
        text_in(&s, "session-state-timeline-waited").as_deref(),
        Some("Waited for you 3 min")
    );
    let total = text_in(&s, "session-state-timeline-total").unwrap_or_default();
    assert!(total.ends_with("min"), "{total}");
    assert!(shows(&s, "Now"));
    assert_eq!(count(&s, "session-state-timeline-block"), 3);
}

// Agent heartbeat

#[test]
fn agent_heartbeat_ticks_up_then_goes_stale_once_and_says_so_in_words_and_a_glyph() {
    let mut s = mount(|| ag::agent_heartbeat(ag::AgentHeartbeatProps::new(Some(Duration::ZERO))));
    assert_eq!(
        text_in(&s, "agent-heartbeat-text").as_deref(),
        Some("Last activity just now")
    );
    step(&mut s, 6_000);
    assert_eq!(
        text_in(&s, "agent-heartbeat-text").as_deref(),
        Some("Last activity 6 s ago")
    );
    let b = bounds(&s, "agent-heartbeat-stale").map_or(0.0, |b| b.width);
    assert!(b < 1.0, "no hourglass while fresh");
    step(&mut s, 3_900);
    assert!(
        text_in(&s, "agent-heartbeat-text")
            .unwrap_or_default()
            .starts_with("Last activity")
    );
    step(&mut s, 300);
    assert_eq!(
        text_in(&s, "agent-heartbeat-text").as_deref(),
        Some("No activity for 10 s"),
        "stale within 250 ms"
    );
    assert!(bounds(&s, "agent-heartbeat-stale").is_some_and(|b| b.width > 1.0));
    let heard_live: Vec<_> = with_role(&mut s, "Status")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(heard_live, ["gone quiet"]);
}

#[test]
fn agent_heartbeat_frozen_stops_the_tick() {
    let mut s = mount(|| ag::agent_heartbeat(ag::AgentHeartbeatProps::new(Some(Duration::ZERO)).frozen(true)));
    step(&mut s, 30_000);
    assert_eq!(
        text_in(&s, "agent-heartbeat-text").as_deref(),
        Some("Last activity just now")
    );
}

#[test]
fn agent_heartbeat_trace_draws_the_window_and_its_head_turns_amber_when_quiet() {
    let mut s = mount_sized(400, 100, || {
        ag::agent_heartbeat_trace(
            ag::AgentHeartbeatTraceProps::new(vec![
                ag::HeartbeatEvent::token(Duration::ZERO),
                ag::HeartbeatEvent::new(Duration::from_millis(500), ag::HeartbeatKind::Tool),
            ])
            .name(Some("Checkout fix".to_owned())),
        )
    });
    step(&mut s, 1_000);
    assert_eq!(count(&s, "agent-heartbeat-blip"), 2);
    let images: Vec<_> = with_role(&mut s, "Image").into_iter().filter_map(|h| h.label).collect();
    assert_eq!(images, ["Checkout fix activity"]);
    step(&mut s, 10_000);
    let images: Vec<_> = with_role(&mut s, "Image").into_iter().filter_map(|h| h.label).collect();
    assert_eq!(images, ["Checkout fix activity, gone quiet"]);
    step(&mut s, 30_000);
    assert_eq!(count(&s, "agent-heartbeat-blip"), 0, "out of the window");
}

// Reasoning budget bar

#[test]
fn reasoning_budget_bar_is_a_named_meter_read_in_words_and_says_when_the_budget_is_spent() {
    let (mut s, used) = rig(
        || gui::Signal::new(240_u64),
        |used| {
            ag::reasoning_budget_bar(move || {
                ag::ReasoningBudgetProps::new(used.get(), 1_024)
                    .effort(Some("Low".to_owned()))
                    .marks(vec![512, 4_096])
            })
        },
    );
    assert_eq!(
        text_in(&s, "reasoning-budget-words").as_deref(),
        Some("240 of 1,024 tokens")
    );
    let meters = with_role(&mut s, "Meter");
    assert_eq!(meters.len(), 1);
    assert_eq!(
        meters.first().and_then(|m| m.label.clone()).as_deref(),
        Some("Reasoning tokens")
    );
    assert_eq!(
        count(&s, "reasoning-budget-mark"),
        1,
        "marks past the budget are not drawn"
    );
    act(&mut s, || used.set(1_024));
    assert_eq!(
        text_in(&s, "reasoning-budget-words").as_deref(),
        Some("Budget used, answering now")
    );
    let bare = mount(|| ag::reasoning_budget_bar(ag::ReasoningBudgetProps::new(1, 2).bare(true)));
    assert!(!has(&bare, "reasoning-budget-words"));
}

#[test]
fn reasoning_budget_ring_shows_the_count_in_compact_form() {
    let mut s = mount(|| ag::reasoning_budget_ring(ag::ReasoningBudgetProps::new(5_243, 8_192)));
    assert_eq!(text_in(&s, "reasoning-budget-ring-count").as_deref(), Some("5.2K"));
    assert_eq!(with_role(&mut s, "Meter").len(), 1);
    assert_eq!(ag::format_tokens_compact(32_768), "32.8K");
    assert_eq!(ag::format_tokens_compact(1_024), "1K");
    assert_eq!(ag::format_tokens_compact(999), "999");
    assert_eq!(ag::format_count(5_243), "5,243");
}

#[test]
fn reasoning_effort_picker_with_nothing_chosen_takes_keys_from_its_first_choice() {
    for (key, want) in [
        (gui::NamedKey::End, "max"),
        (gui::NamedKey::Home, "low"),
        (gui::NamedKey::ArrowRight, "medium"),
        (gui::NamedKey::ArrowLeft, "max"),
    ] {
        let heard: Rc<Cell<Vec<String>>> = Rc::default();
        let keep = heard.clone();
        let mut s = mount(move || {
            ag::reasoning_effort_picker(ag::ReasoningEffortPickerProps::default())
                .on_change(move |v: String| push(&keep, v))
        });
        press(&mut s, gui::NamedKey::Tab);
        assert_eq!(
            focused_label(&mut s).as_deref(),
            Some("Low"),
            "the first choice holds the tab stop"
        );
        press(&mut s, key);
        assert_eq!(all(&heard), [want], "{key:?} from nothing chosen");
    }
}

#[test]
fn reasoning_effort_picker_moves_by_arrows_home_and_end_with_only_the_choice_in_the_tab_order() {
    let heard: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = heard.clone();
    let mut s = mount(move || {
        ag::reasoning_effort_picker(ag::ReasoningEffortPickerProps::default())
            .default_value("medium")
            .on_change(move |v: String| push(&keep, v))
    });
    let radios = with_role(&mut s, "RadioButton");
    assert_eq!(radios.len(), 4);
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    ok(s.settle());
    press(&mut s, gui::NamedKey::ArrowRight);
    press(&mut s, gui::NamedKey::End);
    press(&mut s, gui::NamedKey::Home);
    assert_eq!(
        all(&heard),
        ["high", "max", "low"],
        "the first Tab lands on the choice, then keys move it"
    );
    click(&mut s, "reasoning-effort-choice");
    assert_eq!(all(&heard).len(), 3, "clicking the chosen effort changes nothing");
}

#[test]
fn reasoning_effort_picker_disabled_ignores_clicks() {
    let heard: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = heard.clone();
    let mut s = mount(move || {
        ag::reasoning_effort_picker(ag::ReasoningEffortPickerProps::default().disabled(true))
            .default_value("high")
            .on_change(move |v: String| push(&keep, v))
    });
    click(&mut s, "reasoning-effort-choice");
    assert!(all(&heard).is_empty());
}

// Tool registry

fn registry_tools() -> Vec<ag::RegistryTool> {
    vec![
        ag::RegistryTool::new("search_docs", "Search the docs")
            .schema(Some(json!({ "type": "object" })))
            .calls(18_420)
            .error_rate(0.002)
            .p50_ms(Some(140))
            .enabled(true),
        ag::RegistryTool::new("query_postgres", "SQL")
            .calls(10)
            .error_rate(0.031)
            .p50_ms(Some(820)),
        ag::RegistryTool::new("refund_order", "Refunds")
            .calls(37)
            .error_rate(0.081)
            .p50_ms(Some(1_200))
            .risk(ag::ToolRisk::Destructive),
        ag::RegistryTool::new("send_email", "Mail").risk(ag::ToolRisk::Writes),
    ]
}

#[test]
fn tool_registry_is_a_table_with_named_switches_and_error_rates_in_words_and_glyphs() {
    let flips: Rc<Cell<Vec<(String, bool)>>> = Rc::default();
    let keep = flips.clone();
    let mut s = mount_sized(900, 600, move || {
        ag::tool_registry(
            ag::ToolRegistryProps::new(registry_tools()).on_enabled_change(move |n, on| push(&keep, (n, on))),
        )
    });
    assert_eq!(with_role(&mut s, "Table").len(), 1);
    assert_eq!(with_role(&mut s, "ColumnHeader").len(), 5);
    let switches: Vec<_> = with_role(&mut s, "Switch")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        switches,
        [
            "Enable search_docs",
            "Enable query_postgres",
            "Enable refund_order",
            "Enable send_email"
        ]
    );
    let rates: Vec<_> = texts(&s)
        .into_iter()
        .filter(|t| t.ends_with('%') || t == "None")
        .collect();
    assert_eq!(rates, ["0.2%", "3.1%", "8.1%", "None", "None"]);
    assert!(shows(&s, "Destructive") && shows(&s, "Writes"));
    assert!(shows(&s, "1.2 s") && shows(&s, "18,420"));
    click(&mut s, "tool-registry-switch");
    assert_eq!(all(&flips), [("search_docs".to_owned(), false)]);
    click(&mut s, "tool-registry-disclosure");
    assert!(has(&s, "tool-registry-schema"), "the row opens to its schema");
    press(&mut s, gui::NamedKey::Enter);
    assert!(!has(&s, "tool-registry-schema"), "Enter on the disclosure closes it");
}

#[test]
fn tool_registry_without_a_handler_is_read_only_and_search_can_be_cleared() {
    let mut s = mount_sized(900, 600, || {
        ag::tool_registry(ag::ToolRegistryProps::new(registry_tools()))
    });
    assert!(with_role(&mut s, "Switch").iter().all(|h| h.disabled), "read only");
    click(&mut s, "tool-registry-search");
    type_text(&mut s, "zzz");
    assert!(has(&s, "tool-registry-no-match"));
    click(&mut s, "tool-registry-clear");
    assert_eq!(count(&s, "tool-registry-row"), 4);
    type_text(&mut s, "");
    let empty = mount(|| ag::tool_registry(ag::ToolRegistryProps::new(Vec::new())));
    assert!(has(&empty, "tool-registry-empty"));
    assert_eq!(ag::format_error_rate(0, 0.0), "None");
    assert_eq!(ag::format_latency(Some(140)), "140 ms");
}

// MCP server manager

#[test]
fn mcp_server_manager_offers_the_one_action_each_state_needs_and_hears_status_changes() {
    let calls: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = calls.clone();
    let (mut s, status) = rig(
        || gui::Signal::new(ag::McpServerStatus::NeedsAuth),
        move |status| {
            let keep = keep.clone();
            ag::mcp_server_manager(move || {
                let (a, b, d) = (keep.clone(), keep.clone(), keep.clone());
                ag::McpServerManagerProps::new(vec![
                    ag::McpServer::new("cal", "Calendar", "https://cal.dev/mcp").status(status.get()),
                    ag::McpServer::new("drive", "Drive", "https://drive.dev/mcp")
                        .status(ag::McpServerStatus::Error)
                        .error(Some("Token expired. Rotate it, then retry.".to_owned())),
                ])
                .on_authenticate(move |id| push(&a, format!("auth {id}")))
                .on_reconnect(move |id| push(&b, format!("retry {id}")))
                .on_remove(move |id| push(&d, format!("remove {id}")))
            })
        },
    );
    assert_eq!(count(&s, "mcp-server-sign-in"), 1);
    assert_eq!(count(&s, "mcp-server-retry"), 1);
    assert!(shows(&s, "Token expired. Rotate it, then retry."));
    click(&mut s, "mcp-server-sign-in");
    click(&mut s, "mcp-server-retry");
    assert_eq!(all(&calls), ["auth cal", "retry drive"]);
    assert_eq!(
        with_role(&mut s, "Status").len(),
        2,
        "each row's state is a live status"
    );
    assert_eq!(text_in(&s, "mcp-server-status").as_deref(), Some("Sign in needed"));
    act(&mut s, || status.set(ag::McpServerStatus::Connected));
    assert!(!has(&s, "mcp-server-sign-in"), "connected needs no action");
    let buttons: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(buttons.iter().any(|b| b == "More for Calendar"), "{buttons:?}");
}

#[test]
fn mcp_server_manager_row_opens_to_its_tools() {
    let mut s = mount_sized(700, 400, || {
        ag::mcp_server_manager(ag::McpServerManagerProps::new(vec![
            ag::McpServer::new("a", "Analytics", "npx pg-mcp")
                .tools(vec!["query".to_owned(), "describe".to_owned()])
                .latency_ms(Some(12)),
        ]))
    });
    assert!(shows(&s, "2 tools · 12 ms"));
    assert!(!has(&s, "mcp-server-tools"));
    click(&mut s, "mcp-server-disclosure");
    assert!(shows(&s, "query") && shows(&s, "describe"));
    let empty = mount(|| ag::mcp_server_manager(ag::McpServerManagerProps::new(Vec::new())));
    assert!(has(&empty, "mcp-server-empty"));
}

#[test]
fn tool_registry_and_mcp_server_manager_forget_an_open_row_once_its_id_leaves_the_data() {
    let (mut s, tools) = rig_sized(
        900,
        600,
        || gui::Signal::new(registry_tools()),
        |tools| ag::tool_registry(move || ag::ToolRegistryProps::new(tools.get())),
    );
    click(&mut s, "tool-registry-disclosure");
    assert!(has(&s, "tool-registry-schema"));
    act(&mut s, || tools.update(|v| v.retain(|t| t.name != "search_docs")));
    act(&mut s, || tools.set(registry_tools()));
    assert!(!has(&s, "tool-registry-schema"), "a tool that comes back starts closed");

    let server = || {
        ag::McpServer::new("a", "Analytics", "npx pg-mcp")
            .tools(vec!["query".to_owned()])
            .latency_ms(Some(12))
    };
    let (mut s, servers) = rig_sized(
        700,
        400,
        move || gui::Signal::new(vec![server()]),
        |servers| ag::mcp_server_manager(move || ag::McpServerManagerProps::new(servers.get())),
    );
    click(&mut s, "mcp-server-disclosure");
    assert!(has(&s, "mcp-server-tools"));
    act(&mut s, || servers.set(Vec::new()));
    act(&mut s, || servers.set(vec![server()]));
    assert!(!has(&s, "mcp-server-tools"), "a server that comes back starts closed");
}

// Memory inspector

/// Click the `n`th node named `name` (from 0) and settle.
fn click_nth(s: &mut gui::Scenario, name: &str, n: usize) {
    let b = s
        .last()
        .nodes
        .iter()
        .filter(|node| node.name == Some(name))
        .nth(n)
        .map(|node| node.bounds(gui::inspect::OUTSIDE));
    assert!(b.is_some(), "node {n} named {name}");
    let Some(b) = b else { return };
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    ok(s.settle());
}

fn two_memories() -> Vec<ag::InspectedMemory> {
    vec![
        ag::InspectedMemory::new("a", "SQL first")
            .created_by("Assistant".to_owned())
            .uses(31)
            .last_used_at(Some(Duration::from_secs(86_400)))
            .source_detail(Some("Revenue".to_owned())),
        ag::InspectedMemory::new("b", "Fiscal year starts in February")
            .source(ag::MemorySource::Manual)
            .created_by("Tomas".to_owned())
            .scope(ag::MemoryScope::Global),
    ]
}

#[test]
fn memory_inspector_says_source_author_and_use_and_filters_by_scope() {
    let mut s = mount_sized(900, 500, || {
        ag::memory_inspector(ag::MemoryInspectorProps::new(two_memories()).now(Some(Duration::from_secs(2 * 86_400))))
    });
    assert!(shows(&s, "Conversation: Revenue"));
    assert!(shows(&s, "Written by Assistant, 2 d ago"));
    assert!(shows(&s, "Used 31 times, last 1 d ago"));
    assert!(shows(&s, "Never used"));
    assert!(!has(&s, "memory-inspector-delete"), "read only without on_delete");
    // The fourth scope button is Global.
    click_nth(&mut s, "memory-inspector-scope", 3);
    assert_eq!(count(&s, "memory-inspector-row"), 1);
    assert!(shows(&s, "Fiscal year starts in February"));
}

#[test]
fn memory_inspector_deletes_only_after_the_undo_window_and_undo_restores() {
    let deleted: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = deleted.clone();
    let mut s = mount_sized(900, 500, move || {
        ag::memory_inspector(
            ag::MemoryInspectorProps::new(two_memories())
                .now(Some(Duration::from_secs(86_400)))
                .on_delete(move |id| push(&keep, id)),
        )
    });
    click(&mut s, "memory-inspector-delete");
    assert_eq!(count(&s, "memory-inspector-row"), 1, "hidden at once");
    assert!(has(&s, "memory-inspector-undo"));
    step(&mut s, 4_900);
    assert!(all(&deleted).is_empty(), "not before the window closes");
    click(&mut s, "memory-inspector-undo-button");
    assert_eq!(count(&s, "memory-inspector-row"), 2, "undo restores it");
    step(&mut s, 2_000);
    assert!(all(&deleted).is_empty(), "an undone delete never reaches on_delete");
    click(&mut s, "memory-inspector-delete");
    step(&mut s, 5_100);
    assert_eq!(all(&deleted), ["a"]);
    assert!(!has(&s, "memory-inspector-undo"));
}

#[test]
fn memory_inspector_never_reports_a_delete_for_a_memory_that_left_the_data_in_the_undo_window() {
    let deleted: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = deleted.clone();
    let (mut s, memories) = rig_sized(
        900,
        500,
        || gui::Signal::new(two_memories()),
        move |memories| {
            let keep = keep.clone();
            ag::memory_inspector(move || {
                let keep = keep.clone();
                ag::MemoryInspectorProps::new(memories.get())
                    .now(Some(Duration::from_secs(86_400)))
                    .on_delete(move |id| push(&keep, id))
            })
        },
    );
    click(&mut s, "memory-inspector-delete");
    assert!(has(&s, "memory-inspector-undo"));
    // Another device deleted "a" meanwhile.
    act(&mut s, || memories.update(|v| v.retain(|m| m.id != "a")));
    assert!(!has(&s, "memory-inspector-undo"), "nothing left to undo");
    step(&mut s, 5_100);
    assert!(
        all(&deleted).is_empty(),
        "a memory no longer in the data is not reported"
    );
    assert_eq!(count(&s, "memory-inspector-row"), 1);
}

// Agent schedule

/// Thursday 29 October 2026, 09:40 UTC.
fn schedule_now() -> std::time::SystemTime {
    std::time::SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(1_793_266_800))
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
}

use chatcn::composer::ScheduleZone;

fn zones() -> Vec<ScheduleZone> {
    vec![
        ScheduleZone::fixed("UTC", 0),
        ScheduleZone::eu("Europe/Berlin", 60),
        ScheduleZone::fixed("Asia/Kolkata", 330),
    ]
}

use gui::NamedKey;

/// Whether the reader hears the node labelled `label` as invalid.
fn heard_invalid(s: &mut gui::Scenario, label: &str) -> bool {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .any(|(_, n)| n.label() == Some(label) && n.invalid().is_some())
}

#[test]
fn agent_schedule_reads_plain_words_and_cron_both_ways() {
    for (words, cron) in [
        ("Every 15 minutes", "*/15 * * * *"),
        ("every minute", "* * * * *"),
        ("Every hour", "0 * * * *"),
        ("every 6 hours", "0 */6 * * *"),
        ("Every day at 7:05 pm", "5 19 * * *"),
        ("Weekdays at 09:00", "0 9 * * 1-5"),
        ("weekends at noon", "0 12 * * 0,6"),
        ("Every Friday at 17:30", "30 17 * * 5"),
        ("mondays at 9am", "0 9 * * 1"),
        ("On day 1 of every month at 06:00", "0 6 1 * *"),
        ("on the 15th at 08:30", "30 8 15 * *"),
    ] {
        assert_eq!(ag::parse_schedule_words(words).as_deref(), Some(cron), "{words}");
        let said = ag::schedule_words(cron).expect(cron);
        assert_eq!(
            ag::parse_schedule_words(&said).as_deref(),
            Some(cron),
            "{said} reads back"
        );
    }
    assert_eq!(ag::parse_schedule_words("whenever"), None);
    assert_eq!(ag::parse_schedule_words("every day at 25:00"), None);
    assert_eq!(ag::schedule_words("5 * * * *"), None, "cron the words cannot say");
    assert!(ag::check_cron("0 9 * * 1-5").is_ok());
    assert!(ag::check_cron("0 9 * *").unwrap_err().contains("five fields"));
    assert!(ag::check_cron("0 25 * * *").unwrap_err().contains("hour 25"));
    assert!(ag::check_cron("0 9 * * MON-FRI").is_ok());
}

#[test]
fn agent_schedule_counts_runs_in_the_zone() {
    let berlin = ScheduleZone::eu("Europe/Berlin", 60);
    let runs: Vec<_> = ag::next_runs("0 9 * * 1-5", schedule_now(), &berlin, 5)
        .into_iter()
        .map(|t| ag::format_run(t, &berlin))
        .collect();
    assert_eq!(
        runs,
        [
            "Fri, Oct 30, 09:00 AM",
            "Mon, Nov 2, 09:00 AM",
            "Tue, Nov 3, 09:00 AM",
            "Wed, Nov 4, 09:00 AM",
            "Thu, Nov 5, 09:00 AM"
        ]
    );
    let kolkata = ScheduleZone::fixed("Asia/Kolkata", 330);
    let monthly = ag::next_runs("0 6 1 * *", schedule_now(), &kolkata, 3);
    let monthly: Vec<_> = monthly.into_iter().map(|t| ag::format_run(t, &kolkata)).collect();
    assert_eq!(
        monthly,
        ["Sun, Nov 1, 06:00 AM", "Tue, Dec 1, 06:00 AM", "Fri, Jan 1, 06:00 AM"]
    );
    let utc = ScheduleZone::fixed("UTC", 0);
    let quarter = ag::next_runs("*/15 * * * *", schedule_now(), &utc, 2);
    let quarter: Vec<_> = quarter.into_iter().map(|t| ag::format_run(t, &utc)).collect();
    assert_eq!(quarter, ["Thu, Oct 29, 09:45 AM", "Thu, Oct 29, 10:00 AM"]);
    assert_eq!(ag::next_runs("5 * * * *", schedule_now(), &utc, 5).len(), 5);
    // The 29th of February on a Monday is years away, and still found.
    assert_eq!(ag::next_runs("0 0 29 2 1", schedule_now(), &utc, 1).len(), 1);
}

fn utc_at(secs: u64) -> std::time::SystemTime {
    std::time::SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(secs))
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
}

#[test]
fn agent_schedule_runs_at_local_time_across_daylight_saving_changes() {
    let berlin = ScheduleZone::eu("Europe/Berlin", 60);
    // 27 March 2026, 12:00 UTC; summer time starts on the 29th at 01:00 UTC.
    let spring = utc_at(1_774_612_800);
    assert_eq!(
        ag::next_runs("0 9 * * *", spring, &berlin, 3),
        [utc_at(1_774_684_800), utc_at(1_774_767_600), utc_at(1_774_854_000)],
        "09:00 is 08:00 UTC in winter and 07:00 UTC in summer"
    );
    let words: Vec<_> = ag::next_runs("0 9 * * *", spring, &berlin, 3)
        .into_iter()
        .map(|t| ag::format_run(t, &berlin))
        .collect();
    assert_eq!(
        words,
        [
            "Sat, Mar 28, 09:00 AM",
            "Sun, Mar 29, 09:00 AM",
            "Mon, Mar 30, 09:00 AM"
        ]
    );
    // 02:30 does not exist on the 29th: it runs when the clock has moved on, at 03:30 summer time.
    let skipped = ag::next_runs("30 2 * * *", spring, &berlin, 2);
    assert_eq!(skipped.get(1).copied(), Some(utc_at(1_774_747_800)));
    assert_eq!(
        skipped.get(1).map(|t| ag::format_run(*t, &berlin)).as_deref(),
        Some("Sun, Mar 29, 03:30 AM")
    );
    // 02:30 happens twice on 25 October: it runs once, at the first.
    let autumn = utc_at(1_792_843_200);
    assert_eq!(
        ag::next_runs("30 2 * * *", autumn, &berlin, 2),
        [utc_at(1_792_888_200), utc_at(1_792_978_200)]
    );
    // New York from 6 March 2026, 07:00 EST: summer time starts on the second Sunday, the 8th.
    let new_york = ScheduleZone::us("America/New_York", -300);
    assert_eq!(
        ag::next_runs("0 9 * * *", utc_at(1_772_798_400), &new_york, 4),
        [
            utc_at(1_772_805_600),
            utc_at(1_772_892_000),
            utc_at(1_772_974_800),
            utc_at(1_773_061_200)
        ],
        "14:00 UTC on the 6th and 7th, 13:00 UTC from the 8th"
    );
    let sydney = ScheduleZone::au("Australia/Sydney", 600);
    assert_eq!(
        ag::format_run(utc_at(1_772_798_400), &sydney),
        "Fri, Mar 6, 11:00 PM",
        "summer time in March in the south"
    );
}

#[test]
fn agent_schedule_finds_every_run_however_rare_and_none_when_asked_for_none() {
    let utc = ScheduleZone::fixed("UTC", 0);
    let leap: Vec<_> = ag::next_runs("0 0 29 2 *", schedule_now(), &utc, 5)
        .into_iter()
        .map(|t| ag::format_run(t, &utc))
        .collect();
    assert_eq!(leap.len(), 5, "{leap:?}");
    assert!(leap.iter().all(|w| w.contains("Feb 29")), "{leap:?}");
    // The 29th of February that is a Sunday: decades apart.
    let rare: Vec<_> = ag::next_runs("0 0 29 2 */7", schedule_now(), &utc, 5)
        .into_iter()
        .map(|t| ag::format_run(t, &utc))
        .collect();
    assert_eq!(rare.len(), 5, "{rare:?}");
    assert!(rare.iter().all(|w| w.starts_with("Sun, Feb 29")), "{rare:?}");
    assert!(
        ag::next_runs("0 0 31 2 *", schedule_now(), &utc, 5).is_empty(),
        "never runs"
    );
    assert!(ag::next_runs("* * * * *", schedule_now(), &utc, 0).is_empty());
}

#[test]
fn agent_schedule_words_read_back_to_the_same_schedule_for_every_form_they_take() {
    let utc = ScheduleZone::fixed("UTC", 0);
    let minutes = [
        "*", "0", "5", "30", "59", "*/1", "*/5", "*/7", "*/15", "*/30", "*/59", "*/60",
    ];
    let hours = ["*", "0", "9", "23", "*/1", "*/2", "*/12", "*/23", "*/24"];
    let days = ["*", "1", "15", "29", "31"];
    let months = ["*", "2"];
    let weekdays = ["*", "0", "1", "5", "6", "7", "1-5", "0,6", "6,0"];
    let mut said = 0usize;
    for mi in minutes {
        for h in hours {
            for dom in days {
                for mon in months {
                    for dow in weekdays {
                        let cron = format!("{mi} {h} {dom} {mon} {dow}");
                        let Some(words) = ag::schedule_words(&cron) else {
                            continue;
                        };
                        said = said.saturating_add(1);
                        let back = ag::parse_schedule_words(&words);
                        assert!(back.is_some(), "{cron} says {words:?}, which does not read back");
                        let back = back.unwrap_or_default();
                        assert_eq!(
                            ag::next_runs(&back, schedule_now(), &utc, 8),
                            ag::next_runs(&cron, schedule_now(), &utc, 8),
                            "{cron} says {words:?}, read back as {back}"
                        );
                    }
                }
            }
        }
    }
    assert!(said > 50, "the forms are covered: {said}");
}

#[test]
fn agent_schedule_applies_on_enter_only_a_schedule_that_reads_and_marks_one_that_does_not() {
    let heard: Rc<Cell<Vec<ag::AgentScheduleValue>>> = Rc::default();
    let keep = heard.clone();
    let mut s = mount_sized(700, 500, move || {
        ag::agent_schedule(
            ag::AgentScheduleProps::default()
                .time_zones(zones())
                .now(Some(schedule_now())),
        )
        .default_value(ag::AgentScheduleValue::new("", "Europe/Berlin"))
        .on_value_change(move |v| push(&keep, v))
    });
    // A cron the words cannot say opens in Cron; switch to plain words, empty.
    click_nth(&mut s, "agent-schedule-mode", 0);
    click(&mut s, "agent-schedule-input");
    type_text(&mut s, "whenever");
    press(&mut s, NamedKey::Enter);
    assert!(all(&heard).is_empty(), "the caller hears only a cron that reads");
    assert!(heard_invalid(&mut s, "When to run"), "the field is marked");
    assert!(
        text_in(&s, "agent-schedule-hint").is_some_and(|h| h.starts_with("Try")),
        "says how"
    );
    for _ in 0.."whenever".len() {
        press(&mut s, NamedKey::Backspace);
    }
    type_text(&mut s, "weekdays at 9am");
    assert!(
        !heard_invalid(&mut s, "When to run"),
        "a draft that reads clears the mark"
    );
    assert_eq!(
        text_in(&s, "agent-schedule-hint").as_deref(),
        Some("Understood as 0 9 * * 1-5")
    );
    assert!(all(&heard).is_empty(), "nothing applies before Enter");
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        all(&heard),
        [ag::AgentScheduleValue::new("0 9 * * 1-5", "Europe/Berlin")]
    );
    assert_eq!(count(&s, "agent-schedule-run"), 5);
    assert_eq!(texts(&s).iter().filter(|t| t.starts_with("Fri, Oct 30")).count(), 1);
    // Cron shows the same schedule as cron.
    click_nth(&mut s, "agent-schedule-mode", 1);
    assert_eq!(text_in(&s, "agent-schedule-hint").as_deref(), Some("Weekdays at 09:00"));
}

#[test]
fn agent_schedule_leaves_enter_to_an_input_method_while_it_composes() {
    let heard: Rc<Cell<Vec<ag::AgentScheduleValue>>> = Rc::default();
    let keep = heard.clone();
    let mut s = mount_sized(700, 500, move || {
        ag::agent_schedule(ag::AgentScheduleProps::default().now(Some(schedule_now())))
            .default_value(ag::AgentScheduleValue::new("*/5 * * * *", "UTC"))
            .on_value_change(move |v| push(&keep, v))
    });
    click(&mut s, "agent-schedule-input");
    for _ in 0.."Every 5 minutes".len() {
        press(&mut s, NamedKey::Backspace);
    }
    type_text(&mut s, "every 10 minutes");
    drop(s.send(gui::window::Input::Ime(gui::events::ImeEvent::Preedit(
        gui::Preedit::default().text("x".to_owned()).cursor(Some((1, 1))),
    ))));
    ok(s.settle());
    press(&mut s, NamedKey::Enter);
    assert!(all(&heard).is_empty(), "Enter went to the input method");
    drop(s.send(gui::window::Input::Ime(gui::events::ImeEvent::Commit(String::new()))));
    ok(s.settle());
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        all(&heard).last().map(|v| v.cron.clone()).as_deref(),
        Some("*/10 * * * *")
    );
}

#[test]
fn agent_schedule_paused_says_so_and_a_schedule_set_from_outside_replaces_the_draft() {
    let (mut s, value) = rig(
        || gui::Signal::new(ag::AgentScheduleValue::new("30 17 * * 5", "UTC").enabled(false)),
        |value| ag::agent_schedule(ag::AgentScheduleProps::default().now(Some(schedule_now()))).model(value),
    );
    assert!(has(&s, "agent-schedule-paused"));
    assert_eq!(count(&s, "agent-schedule-run"), 0);
    assert_eq!(
        text_in(&s, "agent-schedule-hint").as_deref(),
        Some("Understood as 30 17 * * 5")
    );
    click(&mut s, "agent-schedule-enabled");
    assert!(value.get_untracked().enabled, "the switch writes the model");
    assert_eq!(count(&s, "agent-schedule-run"), 5);
    act(&mut s, || value.update(|v| v.cron = "5 * * * *".to_owned()));
    assert_eq!(
        text_in(&s, "agent-schedule-hint").as_deref(),
        Some("A custom schedule"),
        "a cron the words cannot say switches to Cron"
    );
    step(&mut s, 16);
    let runs = texts(&s);
    assert_eq!(
        runs.iter()
            .filter(|t| t.ends_with(":05 AM") || t.ends_with(":05 PM"))
            .count(),
        5,
        "{runs:?}"
    );
}

// Agent hierarchy

fn focused_label(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

#[test]
fn agent_hierarchy_is_a_tree_with_levels_handoffs_on_the_edges_and_one_tab_stop() {
    let mut s = mount_sized(700, 600, || {
        ag::agent_hierarchy(ag::AgentHierarchyProps::new(
            chatcn::gallery::agents::agent_hierarchy::team(),
        ))
    });
    assert_eq!(count(&s, "agent-hierarchy-node"), 5, "every node open by default");
    assert_eq!(with_role(&mut s, "Tree").len(), 1);
    let items: Vec<_> = with_role(&mut s, "TreeItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(items.first().map(String::as_str), Some("Orchestrator, Working"));
    assert!(items.iter().any(|l| l == "Tester, Needs you"), "{items:?}");
    assert!(
        shows(&s, "Reuse the customer from the session"),
        "the handoff sits on the edge"
    );
    assert!(shows(&s, "4 min") && shows(&s, "22 s"));
    assert_eq!(count(&s, "agent-hierarchy-handoff"), 4);
    assert_eq!(
        count(&s, "agent-hierarchy-guide"),
        1 + 1 + 2 + 1,
        "one guide per level above each child"
    );
    press(&mut s, NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Orchestrator, Working"));
    press(&mut s, NamedKey::Tab);
    let next = focused_label(&mut s);
    assert!(
        next.is_none() || next.as_deref() == Some("Orchestrator, Working"),
        "only one node is in the tab order: {next:?}"
    );
}

/// The names of the nodes the reader hears as selected.
fn selected_labels(s: &mut gui::Scenario) -> Vec<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .filter(|(_, n)| n.is_selected() == Some(true))
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect()
}

#[test]
fn agent_hierarchy_kept_by_the_caller_only_tells_on_select_and_shows_the_callers_choice() {
    let picked: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = picked.clone();
    let (mut s, chosen) = rig_sized(
        700,
        600,
        || gui::Signal::new("orch".to_owned()),
        move |chosen| {
            let keep = keep.clone();
            ag::agent_hierarchy(move || {
                let keep = keep.clone();
                ag::AgentHierarchyProps::new(chatcn::gallery::agents::agent_hierarchy::team())
                    .selected_id(Some(chosen.get()))
                    .on_select(move |id| push(&keep, id))
            })
        },
    );
    assert_eq!(selected_labels(&mut s), ["Orchestrator, Working"]);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert_eq!(all(&picked).len(), 1, "told once");
    assert_eq!(
        selected_labels(&mut s),
        ["Orchestrator, Working"],
        "the caller has not changed its selection"
    );
    let first = all(&picked).first().cloned().expect("told");
    act(&mut s, || chosen.set(first));
    assert_ne!(
        selected_labels(&mut s),
        ["Orchestrator, Working"],
        "the caller's change shows"
    );
    assert_eq!(selected_labels(&mut s).len(), 1);
}

#[test]
fn agent_hierarchy_forgets_an_open_node_once_it_leaves_the_tree() {
    let (mut s, root) = rig_sized(
        700,
        600,
        || gui::Signal::new(chatcn::gallery::agents::agent_hierarchy::team()),
        |root| ag::agent_hierarchy(move || ag::AgentHierarchyProps::new(root.get())),
    );
    assert_eq!(count(&s, "agent-hierarchy-node"), 5, "every node open by default");
    let coder = root.get_untracked().children.get(1).cloned().expect("the coder");
    act(&mut s, || root.update(|r| r.children.retain(|c| c.id != "coder")));
    assert_eq!(count(&s, "agent-hierarchy-node"), 3);
    act(&mut s, || root.update(|r| r.children.insert(1, coder)));
    assert_eq!(count(&s, "agent-hierarchy-node"), 4, "the coder comes back closed");
}

#[test]
fn agent_hierarchy_moves_by_arrows_opens_and_closes_and_enter_selects() {
    let picked: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = picked.clone();
    let mut s = mount_sized(700, 600, move || {
        ag::agent_hierarchy(
            ag::AgentHierarchyProps::new(chatcn::gallery::agents::agent_hierarchy::team())
                .default_expanded(Some(vec!["orch".to_owned()]))
                .on_select(move |id| push(&keep, id)),
        )
    });
    assert_eq!(count(&s, "agent-hierarchy-node"), 4, "the coder starts closed");
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Coder, Working"));
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(count(&s, "agent-hierarchy-node"), 5, "Right opens");
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Tester, Needs you"),
        "then steps in"
    );
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("Coder, Working"),
        "Left steps out"
    );
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(count(&s, "agent-hierarchy-node"), 4, "then closes");
    press(&mut s, NamedKey::End);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Writer, Pending"));
    press(&mut s, NamedKey::Enter);
    press(&mut s, NamedKey::Home);
    assert_eq!(focused_label(&mut s).as_deref(), Some("Orchestrator, Working"));
    click_nth(&mut s, "agent-hierarchy-node", 1);
    assert_eq!(all(&picked), ["writer", "research"]);
}

#[test]
fn agent_hierarchy_mirrors_right_and_left_right_to_left() {
    let mut s = mount_sized(700, 600, || {
        ag::agent_hierarchy(
            ag::AgentHierarchyProps::new(chatcn::gallery::agents::agent_hierarchy::team())
                .default_expanded(Some(Vec::new()))
                .dir(gui::Direction::Rtl),
        )
    });
    assert_eq!(count(&s, "agent-hierarchy-node"), 1, "collapsed");
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(count(&s, "agent-hierarchy-node"), 1, "Right closes, right to left");
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(count(&s, "agent-hierarchy-node"), 4, "Left opens");
}

// Agent kanban

/// A board whose moves land in its own list and in `moves`.
fn kanban(moves: Rc<Cell<Vec<(String, String)>>>) -> gui::Scenario {
    let (s, _) = rig(
        || gui::Signal::new(chatcn::gallery::agents::agent_kanban::issues()),
        move |list| {
            let moves = moves.clone();
            ag::agent_kanban(move || {
                let moves = moves.clone();
                ag::AgentKanbanProps::new(chatcn::gallery::agents::agent_kanban::columns(), list.get()).on_move(
                    move |id, to| {
                        push(&moves, (id.clone(), to.clone()));
                        list.update(|v| {
                            if let Some(i) = v.iter_mut().find(|i| i.id == id) {
                                i.column = to;
                            }
                        });
                    },
                )
            })
        },
    );
    s
}

#[test]
fn agent_kanban_columns_are_named_regions_with_counts_and_the_move_menu_is_named_for_the_issue() {
    let moves: Rc<Cell<Vec<(String, String)>>> = Rc::default();
    let mut s = kanban(moves.clone());
    let regions: Vec<_> = with_role(&mut s, "Region")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        regions,
        [
            "To do, 1 issue",
            "In progress, 2 issues",
            "In review, 1 issue",
            "Done, 1 issue"
        ]
    );
    let buttons: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(buttons.iter().any(|b| b == "Move ENG-142"), "{buttons:?}");
    assert!(shows(&s, "Needs you") && shows(&s, "#431"));
    // ENG-145 (To do) moves to In review by its menu.
    click(&mut s, "agent-kanban-move");
    step(&mut s, 300);
    assert_eq!(with_role(&mut s, "MenuItem").len(), 3, "the other three columns");
    ok(s.click_text("Move to In review"));
    step(&mut s, 300);
    assert_eq!(all(&moves), [("145".to_owned(), "review".to_owned())]);
    let regions: Vec<_> = with_role(&mut s, "Region")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(regions.first().map(String::as_str), Some("To do, 0 issues"));
    assert!(has(&s, "agent-kanban-empty"));
}

#[test]
fn agent_kanban_drop_reads_the_columns_in_the_data_now_not_a_replaced_ones_box() {
    let moves: Rc<Cell<Vec<(String, String)>>> = Rc::default();
    let keep = moves.clone();
    let (mut s, cols) = rig_sized(
        1300,
        700,
        || gui::Signal::new(chatcn::gallery::agents::agent_kanban::columns()),
        move |cols| {
            let keep = keep.clone();
            ag::agent_kanban(move || {
                let keep = keep.clone();
                ag::AgentKanbanProps::new(cols.get(), chatcn::gallery::agents::agent_kanban::issues())
                    .on_move(move |id, to| push(&keep, (id, to)))
            })
        },
    );
    ok(s.settle());
    // "Done" goes and "Shipped" takes its place: same slot on screen, a new id.
    act(&mut s, || {
        cols.update(|v| {
            if let Some(last) = v.last_mut() {
                *last = ag::KanbanColumn::new("shipped", "Shipped");
            }
        });
    });
    ok(s.settle());
    let card = bounds(&s, "agent-kanban-title").expect("a card");
    let from = (card.x + 4.0, card.y + 4.0);
    let shipped = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("agent-kanban-column"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .nth(3)
        .expect("Shipped");
    s.drag(from, (shipped.x + shipped.width / 2.0, shipped.y + 60.0));
    ok(s.settle());
    assert_eq!(all(&moves), [("145".to_owned(), "shipped".to_owned())]);
}

#[test]
fn agent_kanban_card_drags_to_another_column_and_a_drop_on_its_own_moves_nothing() {
    let moves: Rc<Cell<Vec<(String, String)>>> = Rc::default();
    let mut s = mount_sized(1300, 700, {
        let moves = moves.clone();
        move || {
            ag::agent_kanban(
                ag::AgentKanbanProps::new(
                    chatcn::gallery::agents::agent_kanban::columns(),
                    chatcn::gallery::agents::agent_kanban::issues(),
                )
                .on_move(move |id, to| push(&moves, (id, to))),
            )
        }
    });
    let card = bounds(&s, "agent-kanban-title").expect("a card");
    let from = (card.x + 4.0, card.y + 4.0);
    s.drag(from, (from.0 + 10.0, from.1 + 30.0));
    ok(s.settle());
    assert!(all(&moves).is_empty(), "dropped on its own column");
    let columns: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("agent-kanban-column"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let done = columns.get(3).copied().expect("Done");
    s.drag(from, (done.x + done.width / 2.0, done.y + 60.0));
    ok(s.settle());
    assert_eq!(all(&moves), [("145".to_owned(), "done".to_owned())]);
}

#[test]
fn agent_kanban_without_on_move_is_read_only() {
    let mut s = mount_sized(1300, 700, || {
        ag::agent_kanban(ag::AgentKanbanProps::new(
            chatcn::gallery::agents::agent_kanban::columns(),
            chatcn::gallery::agents::agent_kanban::issues(),
        ))
    });
    assert!(!has(&s, "agent-kanban-move"));
    assert_eq!(count(&s, "agent-kanban-card"), 5);
    let _ = with_role(&mut s, "Region");
}

// Agent config editor

use chatcn::gallery::agents::agent_config_editor as config_page;

fn config_editor(
    draft: ag::AgentConfig,
    publish: impl Fn(ag::AgentConfig, ag::PublishReply) + Clone + 'static,
) -> (gui::Scenario, gui::Signal<ag::AgentConfig>) {
    rig(
        move || gui::Signal::new(draft.clone()),
        move |value| {
            let (models, tools) = config_page::options();
            let publish = publish.clone();
            ag::agent_config_editor(
                ag::AgentConfigEditorProps::new(config_page::versions(), models, tools)
                    .now(Some(Duration::from_secs(30 * 86_400)))
                    .on_publish(publish),
            )
            .model(value)
        },
    )
}

#[test]
fn agent_config_editor_says_what_changed_against_production_and_marks_diff_words_in_hidden_words() {
    assert_eq!(
        ag::word_diff("keep under 120 words.", "keep under 90 words. Ask"),
        [
            (ag::WordChange::Same, "keep".to_owned()),
            (ag::WordChange::Same, "under".to_owned()),
            (ag::WordChange::Removed, "120".to_owned()),
            (ag::WordChange::Added, "90".to_owned()),
            (ag::WordChange::Same, "words.".to_owned()),
            (ag::WordChange::Added, "Ask".to_owned()),
        ]
    );
    let draft = config_page::production()
        .prompt(config_page::production().prompt.replace("120 words.", "90 words."))
        .tools(vec!["search_docs".to_owned()]);
    let (mut s, value) = config_editor(draft, |_, r| r.done("Published."));
    assert_eq!(
        text_in(&s, "agent-config-summary").as_deref(),
        Some("2 changes against v12: System prompt, Tools")
    );
    assert!(
        shows(&s, "removed ") && shows(&s, "added "),
        "hidden words beside the colour"
    );
    let tools: Vec<_> = with_role(&mut s, "CheckBox")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        tools,
        ["search_docs", "create_ticket", "query_postgres", "refund_order"]
    );
    click(&mut s, "agent-config-discard");
    assert_eq!(value.get_untracked(), config_page::production());
    assert_eq!(text_in(&s, "agent-config-summary").as_deref(), Some("Matches v12."));
    assert!(!has(&s, "agent-config-diff"));
    click_nth(&mut s, "agent-config-tool", 2);
    assert!(
        value.get_untracked().tools.contains(&"query_postgres".to_owned()),
        "a chip is a checkbox"
    );
    click_nth(&mut s, "agent-config-load", 2);
    assert_eq!(value.get_untracked().max_tokens, 600, "Load puts v11 in the draft");
}

#[test]
fn agent_config_editor_publish_says_what_it_did_or_how_to_fix_it_and_drops_a_stale_answer() {
    let replies: Rc<Cell<Vec<ag::PublishReply>>> = Rc::default();
    let keep = replies.clone();
    let (mut s, value) = config_editor(config_page::production().temperature(0.9), move |_, r| {
        push(&keep, r);
    });
    assert_eq!(
        text_in(&s, "agent-config-summary").as_deref(),
        Some("1 change against v12: Temperature")
    );
    click(&mut s, "agent-config-publish");
    assert!(shows(&s, "Publishing…"));
    let first = all(&replies).first().copied().expect("asked");
    act(&mut s, || {
        first.failed("Couldn't publish: add an approval rule, then publish again.")
    });
    assert_eq!(
        text_in(&s, "agent-config-result").as_deref(),
        Some("Couldn't publish: add an approval rule, then publish again.")
    );
    assert!(!with_role(&mut s, "Status").is_empty(), "the result is a live region");
    act(&mut s, || first.done("late"));
    assert_ne!(
        text_in(&s, "agent-config-result").as_deref(),
        Some("late"),
        "an answered attempt stays answered"
    );
    click(&mut s, "agent-config-publish");
    let second = all(&replies).get(1).copied().expect("asked again");
    act(&mut s, || second.done("Published v14 to Production."));
    assert_eq!(
        text_in(&s, "agent-config-result").as_deref(),
        Some("Published v14 to Production.")
    );
    act(&mut s, || value.update(|c| c.max_tokens = 900));
    assert_eq!(
        text_in(&s, "agent-config-result").as_deref(),
        Some(""),
        "an edit clears the result"
    );
}

#[test]
fn agent_config_editor_drops_an_answer_for_a_draft_edited_while_it_published() {
    let replies: Rc<Cell<Vec<(ag::AgentConfig, ag::PublishReply)>>> = Rc::default();
    let keep = replies.clone();
    let (mut s, value) = config_editor(config_page::production().temperature(0.9), move |c, r| {
        push(&keep, (c, r));
    });
    click(&mut s, "agent-config-publish");
    let (sent, first) = all(&replies).first().cloned().expect("asked");
    assert_eq!(sent.max_tokens, config_page::production().max_tokens);
    act(&mut s, || value.update(|c| c.max_tokens = 900));
    act(&mut s, || first.done("Published v14."));
    assert_ne!(
        text_in(&s, "agent-config-result").as_deref(),
        Some("Published v14."),
        "the answer was for the draft before the edit"
    );
    click(&mut s, "agent-config-publish");
    let (sent, second) = all(&replies).get(1).cloned().expect("asked again for the new draft");
    assert_eq!(sent.max_tokens, 900);
    act(&mut s, || second.done("Published v15."));
    assert_eq!(text_in(&s, "agent-config-result").as_deref(), Some("Published v15."));
}

// Agent fleet

use chatcn::gallery::agents::agent_fleet as fleet_page;

#[test]
fn agent_fleet_sorts_waiting_then_errors_then_work_and_counts_what_needs_attention() {
    let opened: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = opened.clone();
    let mut s = mount_sized(1300, 800, move || {
        ag::agent_fleet(
            ag::AgentFleetProps::new(fleet_page::agents())
                .now(Some(fleet_page::NOW))
                .on_open(move |id| push(&keep, id)),
        )
    });
    assert_eq!(
        text_in(&s, "agent-fleet-summary").as_deref(),
        Some("2 working, 1 needs you, 1 failed")
    );
    assert_eq!(count(&s, "agent-fleet-state"), 6);
    let cards: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.contains(", "))
        .collect();
    let first_words: Vec<_> = cards.iter().map(|l| l.split(", ").next().unwrap_or("")).collect();
    assert_eq!(
        first_words,
        [
            "Release notes",
            "Migration 0042",
            "Checkout fix",
            "Flaky tests",
            "Icon audit",
            "Docs sweep"
        ],
        "cards are buttons named by their text, waiting first"
    );
    assert!(shows(&s, "Waiting on you for 4 min"));
    assert!(shows(&s, "No activity for 18 s") && shows(&s, "Last activity 2 s ago"));
    assert_eq!(count(&s, "agent-fleet-stale"), 1, "the quiet one gets the glyph");
    assert!(shows(&s, "18k tokens, $0.12") && shows(&s, "None yet"));
    assert_eq!(with_role(&mut s, "Status").len(), 1, "only the summary announces");
    click(&mut s, "agent-fleet-face");
    assert_eq!(all(&opened), ["notes"]);
}

#[test]
fn agent_fleet_filters_by_environment_only_when_there_is_more_than_one() {
    let mut s = mount_sized(1300, 800, || {
        ag::agent_fleet(ag::AgentFleetProps::new(fleet_page::agents()).now(Some(fleet_page::NOW)))
    });
    assert_eq!(count(&s, "agent-fleet-filter"), 5, "All and the four environments");
    click_nth(&mut s, "agent-fleet-filter", 3);
    assert_eq!(count(&s, "agent-fleet-card"), 2, "the two in the cloud");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .all(|h| !h.label.as_deref().unwrap_or("").contains("Cloud: "))
    );
    let local: Vec<_> = fleet_page::agents()
        .into_iter()
        .filter(|a| a.environment == ag::FleetEnvironment::Local)
        .collect();
    let one = mount_sized(1300, 800, move || {
        ag::agent_fleet(ag::AgentFleetProps::new(local).now(Some(fleet_page::NOW)))
    });
    assert!(!has(&one, "agent-fleet-filters"));
    let empty = mount(|| ag::agent_fleet(ag::AgentFleetProps::new(Vec::new())));
    assert!(has(&empty, "agent-fleet-empty"));
    assert_eq!(
        text_in(&empty, "agent-fleet-summary").as_deref(),
        Some("No agents running.")
    );
}

#[test]
fn agent_fleet_filter_on_an_environment_no_agent_is_in_any_more_goes_back_to_all() {
    let (mut s, agents) = rig_sized(
        1300,
        800,
        || gui::Signal::new(fleet_page::agents()),
        |agents| ag::agent_fleet(move || ag::AgentFleetProps::new(agents.get()).now(Some(fleet_page::NOW))),
    );
    click_nth(&mut s, "agent-fleet-filter", 3);
    assert_eq!(count(&s, "agent-fleet-card"), 2, "the two in the cloud");
    act(&mut s, || {
        agents.update(|v| v.retain(|a| a.environment != ag::FleetEnvironment::Cloud))
    });
    assert_eq!(count(&s, "agent-fleet-card"), 4, "every agent left, under All");
    assert_eq!(
        count(&s, "agent-fleet-filter"),
        4,
        "All and the three environments left"
    );
}

#[test]
fn agent_fleet_lays_cards_in_equal_columns_as_many_as_fit() {
    for (width, columns) in [(1300, 5), (800, 3)] {
        let mut s = mount_sized(width, 900, || {
            ag::agent_fleet(ag::AgentFleetProps::new(fleet_page::agents()).now(Some(fleet_page::NOW)))
        });
        ok(s.settle());
        let cards: Vec<gui::Bounds> = s
            .last()
            .nodes
            .iter()
            .filter(|n| n.name == Some("agent-fleet-card"))
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
            .collect();
        assert_eq!(cards.len(), 6);
        let first = cards.first().copied().expect("a card");
        assert!(
            cards.iter().all(|b| (b.width - first.width).abs() < 0.5),
            "{width}: every card has the same width, {cards:?}"
        );
        let in_first_row = cards.iter().filter(|b| (b.y - first.y).abs() < 0.5).count();
        assert_eq!(in_first_row, columns, "{width}: columns, {cards:?}");
    }
}

// Multi-model race

use chatcn::gallery::agents::multi_model_race as race_page;

#[test]
fn multi_model_race_places_by_finish_time_in_given_order_and_marks_the_winner_with_a_flag() {
    assert_eq!(
        [1, 2, 3, 4, 11, 12, 13, 21, 22, 23].map(ag::ordinal),
        [
            "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd"
        ]
    );
    let picked: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = picked.clone();
    let mut s = mount_sized(800, 700, move || {
        ag::multi_model_race(
            ag::MultiModelRaceProps::new(race_page::lanes())
                .selected_id(Some("gpt".to_owned()))
                .on_select(move |id| push(&keep, id)),
        )
    });
    let lanes: Vec<_> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        lanes,
        [
            "Claude Sonnet 5.5, 3rd, 3.0 s",
            "Claude Haiku 5.5, 1st, 1.5 s",
            "Llama 4 Maverick, 150 tokens",
            "GPT-6.1 Sol, 2nd, 2.4 s"
        ],
        "lanes keep their order; places come from finish times"
    );
    assert_eq!(count(&s, "multi-model-race-flag"), 1);
    assert_eq!(count(&s, "multi-model-race-pick"), 3, "finished lanes only");
    let picks: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(
        picks.iter().any(|p| p == "Use answer from Claude Haiku 5.5"),
        "{picks:?}"
    );
    click_nth(&mut s, "multi-model-race-pick", 1);
    assert_eq!(all(&picked), ["haiku"]);
}

#[test]
fn multi_model_race_run_again_says_the_new_races_winner() {
    let streaming = || {
        vec![
            ag::RaceLane::new("a", "Haiku").status(ag::RaceStatus::Streaming),
            ag::RaceLane::new("b", "Sol").status(ag::RaceStatus::Streaming),
        ]
    };
    let finish = |lanes: gui::Signal<Vec<ag::RaceLane>>, at: usize, ms: u64| {
        lanes.update(|v| {
            if let Some(l) = v.get_mut(at) {
                l.status = ag::RaceStatus::Done;
                l.elapsed = Duration::from_millis(ms);
            }
        });
    };
    let (mut s, lanes) = rig(
        move || gui::Signal::new(streaming()),
        |lanes| ag::multi_model_race(move || ag::MultiModelRaceProps::new(lanes.get())),
    );
    act(&mut s, || finish(lanes, 1, 2_400));
    assert_eq!(
        text_in(&s, "multi-model-race-live").as_deref(),
        Some("Sol finished first in 2.4 s")
    );
    act(&mut s, || lanes.set(streaming()));
    assert_eq!(text_in(&s, "multi-model-race-live").as_deref(), Some(""), "a new race");
    act(&mut s, || finish(lanes, 0, 1_100));
    assert_eq!(
        text_in(&s, "multi-model-race-live").as_deref(),
        Some("Haiku finished first in 1.1 s")
    );
}

#[test]
fn multi_model_race_says_the_first_finisher_once_and_a_failure_in_words() {
    let (mut s, lanes) = rig(
        || {
            gui::Signal::new(vec![
                ag::RaceLane::new("a", "Haiku")
                    .status(ag::RaceStatus::Streaming)
                    .tokens(10),
                ag::RaceLane::new("b", "Sol")
                    .status(ag::RaceStatus::Streaming)
                    .tokens(20),
            ])
        },
        |lanes| ag::multi_model_race(move || ag::MultiModelRaceProps::new(lanes.get())),
    );
    assert_eq!(text_in(&s, "multi-model-race-live").as_deref(), Some(""));
    act(&mut s, || {
        lanes.update(|v| {
            if let Some(l) = v.get_mut(1) {
                l.status = ag::RaceStatus::Done;
                l.elapsed = Duration::from_millis(2_400);
            }
        })
    });
    assert_eq!(
        text_in(&s, "multi-model-race-live").as_deref(),
        Some("Sol finished first in 2.4 s")
    );
    act(&mut s, || {
        lanes.update(|v| {
            if let Some(l) = v.get_mut(0) {
                l.status = ag::RaceStatus::Done;
                l.elapsed = Duration::from_millis(1_000);
            }
        })
    });
    assert_eq!(
        text_in(&s, "multi-model-race-live").as_deref(),
        Some("Sol finished first in 2.4 s"),
        "said once"
    );
    act(&mut s, || {
        lanes.update(|v| {
            if let Some(l) = v.get_mut(0) {
                l.status = ag::RaceStatus::Failed("Rate limited".to_owned());
            }
        })
    });
    assert_eq!(
        text_in(&s, "multi-model-race-text").as_deref(),
        Some("Failed: Rate limited")
    );
}
