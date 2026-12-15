use chatcn::StreamStatus;
use chatcn::blocks::{BlockChatActions, ChatbotProps, CodingAgentProps, chatbot, coding_agent};
use gui::prelude::*;
use gui::{NamedKey, Signal, div, text_bound};

use crate::support::{click, has, mount, mount_sized, press, shows, text_in, type_text, with_role};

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
