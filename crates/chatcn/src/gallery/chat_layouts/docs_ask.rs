//! Docs ask: empty with starters, a cited answer to a quote, not on this page, not in the docs, and an error.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::chat_layouts::{DocsQuote, DocsScope, docs_ask};
use crate::contract::{ChatcnMessage, ChatcnPart, Role};
use crate::gallery::{example, page_frame};
use crate::stream::StreamStatus;
use crate::theme::use_chatcn;

fn say(id: &str, role: Role, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, role).part(ChatcnPart::text(text))
}

fn source(n: &str, url: &str, title: &str) -> ChatcnPart {
    ChatcnPart::SourceUrl {
        source_id: n.to_owned(),
        url: url.to_owned(),
        title: Some(title.to_owned()),
    }
}

fn cited() -> Vec<ChatcnMessage> {
    vec![
        say("u1", Role::User, "How do I verify a webhook signature?"),
        ChatcnMessage::new("a1", Role::Assistant)
            .part(ChatcnPart::text(
                "Compute an HMAC SHA-256 of the raw body with your endpoint secret and compare it to the \
                 Signature header [1]. Reject events older than five minutes to stop replays [2].",
            ))
            .part(source("s1", "#verifying-signatures", "Verifying signatures"))
            .part(source("s2", "#replay-protection", "Replay protection")),
    ]
}

fn not_found(id: &str) -> Vec<ChatcnMessage> {
    vec![
        say("u1", Role::User, "Can I send webhooks over SMS?"),
        ChatcnMessage::new(id, Role::Assistant).part(ChatcnPart::Data {
            name: "docs-not-found".to_owned(),
            id: None,
            data: crate::Json::Null,
        }),
    ]
}

fn demo(
    messages: Vec<ChatcnMessage>,
    scope: DocsScope,
    quote: Option<DocsQuote>,
    status: StreamStatus,
    error: Option<&str>,
) -> gui::Div {
    let c = use_chatcn();
    let error = error.map(str::to_owned);
    stack(0.0)
        .height(420.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(12.0)
        .overflow(Overflow::Hidden)
        .child(
            docs_ask()
                .page("Webhooks")
                .default_scope(scope)
                .default_quote(quote)
                .messages(messages)
                .status(status)
                .error(error)
                .on_retry(|| {})
                .suggestions(vec![
                    "How do I verify a signature?".to_owned(),
                    "Which events can I subscribe to?".to_owned(),
                ])
                .follow_ups(vec!["What if my endpoint is down?".to_owned()])
                .on_navigate(|_| {})
                .on_send(|_, _| {}),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let quote =
            DocsQuote::new("Retries back off exponentially for up to three days.").section("retries", "Retries");
        page_frame(
            "Docs ask",
            "Ask the docs beside the page: answers from this page or all docs, numbered citations that lead to \
             their heading, a quoted passage, and a plain answer when the docs do not cover it.",
            [
                example(
                    "Empty with starters",
                    demo(Vec::new(), DocsScope::Page, None, StreamStatus::Ready, None),
                ),
                example(
                    "A cited answer",
                    demo(cited(), DocsScope::Page, None, StreamStatus::Ready, None),
                ),
                example(
                    "A quoted passage",
                    demo(Vec::new(), DocsScope::Page, Some(quote), StreamStatus::Ready, None),
                ),
                example(
                    "Not on this page",
                    demo(not_found("a2"), DocsScope::Page, None, StreamStatus::Ready, None),
                ),
                example(
                    "Not in the docs",
                    demo(not_found("a3"), DocsScope::All, None, StreamStatus::Ready, None),
                ),
                example(
                    "An error",
                    demo(
                        vec![say("u1", Role::User, "How do I verify a webhook signature?")],
                        DocsScope::Page,
                        None,
                        StreamStatus::Error,
                        Some("The docs search is not answering. Try again in a moment."),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// The states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    s.wait(Duration::from_millis(400));
    s.frame("settled")?;
    Ok(())
}
