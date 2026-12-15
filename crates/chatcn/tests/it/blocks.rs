use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

use chatcn::StreamStatus;
use chatcn::blocks::{BlockChatActions, BlockPrompt, ChatbotProps, CodingAgentProps, chatbot, coding_agent};
use chatcn::composer::{ComposerFile, FileDrop, FileSource};
use gui::prelude::*;
use gui::{NamedKey, Signal, div, text_bound};

use crate::support::{act, click, has, mount, mount_sized, press, shows, text_in, type_text, with_role};

#[test]
fn chatbot_starter_submits_once_while_awaiting_the_runtime() {
    let mut s = mount(|| {
        let sent = Signal::new(0_u32);
        div()
            .width(460.0)
            .height(390.0)
            .child(chatbot(
                ChatbotProps::default()
                    .suggestions(vec![chatcn::conversation::Suggestion::new("Explain the checklist")])
                    .actions(BlockChatActions::default().on_send(move |_| {
                        sent.update(|n| *n += 1);
                        true
                    })),
            ))
            .child(text_bound(move || format!("Sent {}", sent.get())).named("chatbot-test-sent"))
    });
    click(&mut s, "suggestion");
    click(&mut s, "suggestion");
    assert_eq!(text_in(&s, "chatbot-test-sent").as_deref(), Some("Sent 1"));
    assert!(!with_role(&mut s, "Log").is_empty());
}

#[test]
fn coding_agent_enter_queues_a_request_while_the_active_run_continues() {
    let mut s = mount_sized(1000, 650, || {
        div().height(580.0).child(coding_agent(
            CodingAgentProps::default()
                .status(StreamStatus::Streaming)
                .actions(BlockChatActions::default().on_send(|_| false)),
        ))
    });
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Run the docs checks");
    assert!(s.last().walk().any(|node| {
        matches!(&node.content, gui::layout::Content::Input { edit, .. }
            if edit.text.as_ref() == "Run the docs checks")
    }));
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Run the docs checks"));
    assert!(has(&s, "coding-agent-changes"));
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the rig's `RefCell` records what on_send heard; only this test touches it"
)]
fn coding_agent_sends_attachments_when_enabled() {
    let sent: Rc<RefCell<Vec<BlockPrompt>>> = Rc::default();
    let slot: Rc<OnceCell<FileDrop>> = Rc::default();
    let mut s = mount_sized(1000, 650, {
        let (sent, slot) = (sent.clone(), slot.clone());
        move || {
            let drop = FileDrop::new();
            slot.get_or_init(|| drop);
            div().height(580.0).child(coding_agent(
                CodingAgentProps::default()
                    .attachments(true)
                    .file_drop(Some(drop))
                    .actions(BlockChatActions::default().on_send(move |prompt| {
                        sent.borrow_mut().push(prompt);
                        true
                    })),
            ))
        }
    });
    act(&mut s, || {
        if let Some(drop) = slot.get() {
            drop.land(
                vec![ComposerFile::new("notes.pdf", "application/pdf", 52)],
                FileSource::Drop,
            );
        }
    });
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Read the notes");
    press(&mut s, NamedKey::Enter);
    let sent = sent.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].attachments.len(), 1);
}

#[test]
fn coding_agent_offers_the_file_picker() {
    let picked = Rc::new(Cell::new(0_u32));
    let mut s = mount_sized(1000, 650, {
        let picked = picked.clone();
        move || {
            div().height(580.0).child(coding_agent(
                CodingAgentProps::default()
                    .attachments(true)
                    .on_pick_files(move |_| picked.set(picked.get() + 1))
                    .actions(BlockChatActions::default().on_send(|_| true)),
            ))
        }
    });
    click(&mut s, "prompt-input-attach");
    assert_eq!(picked.get(), 1);
}

#[test]
fn coding_agent_shows_the_error() {
    let mut s = mount_sized(1000, 650, || {
        div().height(580.0).child(coding_agent(
            CodingAgentProps::default()
                .status(StreamStatus::Error)
                .error(Some("Host is not connected".to_owned())),
        ))
    });
    assert!(has(&s, "message-error"));
    click(&mut s, "message-error-details-toggle");
    assert!(shows(&s, "Host is not connected"));
}

fn tool(id: &str, name: &str, input: serde_json::Value, output: Option<chatcn::Json>) -> chatcn::ChatcnPart {
    let mut t = chatcn::contract::ToolPart::new(id, name);
    t.state = chatcn::ToolState::OutputAvailable;
    t.input = Some(input);
    t.output = output;
    chatcn::ChatcnPart::Tool(Box::new(t))
}

#[test]
fn coding_agent_workspace_reads_claude_code_tools() {
    let s = mount_sized(1000, 650, || {
        let messages = vec![
            chatcn::ChatcnMessage::new("a1", chatcn::Role::Assistant)
                .part(tool(
                    "t1",
                    "Edit",
                    serde_json::json!({ "file_path": "src/a.rs", "old_string": "x", "new_string": "y" }),
                    None,
                ))
                .part(tool(
                    "t2",
                    "TodoWrite",
                    serde_json::json!({ "todos": [
                        { "content": "Write tests", "status": "in_progress", "activeForm": "Writing tests" }
                    ] }),
                    None,
                ))
                .part(tool(
                    "t3",
                    "Bash",
                    serde_json::json!({ "command": "cargo test" }),
                    Some(chatcn::Json::String("ok".to_owned())),
                )),
        ];
        div().height(580.0).child(coding_agent(
            CodingAgentProps::default()
                .messages(messages)
                .follow_activity(false)
                .actions(BlockChatActions::default().on_send(|_| true)),
        ))
    });
    assert!(has(&s, "changed-files-row"));
    assert!(has(&s, "todo-list"));
}

#[test]
fn coding_agent_hands_busy_sends_to_the_callers_queue() {
    let status = Rc::new(OnceCell::new());
    let (sent, queued) = (Rc::new(Cell::new(0_u32)), Rc::new(Cell::new(0_u32)));
    let mut s = mount_sized(1000, 650, {
        let (status, sent, queued) = (status.clone(), sent.clone(), queued.clone());
        move || {
            let now = Signal::new(StreamStatus::Streaming);
            status.get_or_init(|| now);
            div().height(580.0).child(coding_agent(
                CodingAgentProps::default().status(move || now.get()).actions(
                    BlockChatActions::default()
                        .on_send(move |_| {
                            sent.set(sent.get() + 1);
                            true
                        })
                        .on_enqueue(move |_| {
                            queued.set(queued.get() + 1);
                            true
                        }),
                ),
            ))
        }
    });
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "Run the docs checks");
    press(&mut s, NamedKey::Enter);
    assert_eq!(queued.get(), 1);
    assert!(!has(&s, "queued-message"));
    act(&mut s, || {
        if let Some(now) = status.get() {
            now.set(StreamStatus::Ready);
        }
    });
    assert_eq!(sent.get(), 0);
}
