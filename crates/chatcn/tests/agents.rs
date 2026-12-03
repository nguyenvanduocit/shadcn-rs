//! Agent elements, as a user meets them: a tool call on a scripted stream, its approval, its failure, its keys.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

mod support;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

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
