//! What the message scroller demos share: shadcn-vue's
//! `lib/message-scroller-demo.ts` (a scripted conversation that shows a user
//! turn at once and streams the reply after it, standing in for `useChat`)
//! and `components/MessageAnimated.vue` (one turn as a scroller item).

use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::{Div, Signal, clock, text_bound};
use shadcn::{BubbleAlign, BubbleProps, BubbleVariant, MessageProps, bubble, message};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoMessage {
    pub id: String,
    pub role: Role,
    pub text: Signal<String>,
}

/// A conversation's turns, in order.
pub type Turns = &'static [(Role, &'static str)];

/// `useDemoChat`: the turns shown so far, and whether a reply is streaming.
#[derive(Clone)]
pub struct DemoChat {
    turns: Turns,
    script: Rc<[DemoMessage]>,
    /// Turns shown before the first send.
    initial: usize,
    /// Delay between streamed chunks.
    chunk_delay: Duration,
    pub messages: Signal<Vec<DemoMessage>>,
    pub streaming: Signal<bool>,
    /// Bumped by `reset`, so the stream it cut stops.
    run: Signal<u64>,
}

/// Characters revealed per chunk.
const CHUNK_SIZE: usize = 3;

fn script(turns: Turns) -> Rc<[DemoMessage]> {
    turns
        .iter()
        .enumerate()
        .map(|(i, (role, text))| DemoMessage {
            id: format!("demo-{i}"),
            role: *role,
            text: Signal::labeled("message text", (*text).to_owned()),
        })
        .collect()
}

impl DemoChat {
    pub fn new(turns: Turns, initial: usize, chunk_delay_ms: u64) -> Self {
        let script = script(turns);
        let initial = initial.min(script.len());
        let messages = Signal::labeled("demo chat messages", script.iter().take(initial).cloned().collect());
        Self {
            turns,
            script,
            initial,
            chunk_delay: Duration::from_millis(chunk_delay_ms),
            messages,
            streaming: Signal::labeled("demo chat streaming", false),
            run: Signal::new(0),
        }
    }

    /// The next user turn to send, if the script has one.
    pub fn next_message(&self) -> Option<&'static str> {
        match self.turns.get(self.messages.with(Vec::len)) {
            Some((Role::User, text)) => Some(text),
            _ => None,
        }
    }

    /// Show the next user turn and stream the reply after it.
    pub fn send(&self) {
        if self.streaming.get() {
            return;
        }
        let index = self.messages.with(Vec::len);
        let Some(user) = self.script.get(index).filter(|m| m.role == Role::User) else {
            return;
        };
        self.messages.update(|messages| messages.push(user.clone()));
        let next = index.saturating_add(1);
        if let (Some((Role::Assistant, reply)), Some(message)) = (self.turns.get(next), self.script.get(next)) {
            message.text.set(String::new());
            self.messages.update(|messages| messages.push(message.clone()));
            self.streaming.set(true);
            self.tick(message.text, reply, self.run.get());
        }
    }

    /// One `setInterval` tick: `CHUNK_SIZE` more characters of `reply`.
    fn tick(&self, text: Signal<String>, remaining: &'static str, run: u64) {
        let me = self.clone();
        clock::after(self.chunk_delay, move || {
            if me.run.get() != run {
                return;
            }
            let end = remaining
                .char_indices()
                .nth(CHUNK_SIZE)
                .map_or(remaining.len(), |(i, _)| i);
            let (chunk, rest) = remaining.split_at(end);
            text.update(|s| s.push_str(chunk));
            if rest.is_empty() {
                me.streaming.set(false);
            } else {
                me.tick(text, rest, run);
            }
        });
    }

    pub fn reset(&self) {
        self.run.set(self.run.get().wrapping_add(1));
        self.streaming.set(false);
        self.messages
            .set(self.script.iter().take(self.initial).cloned().collect());
    }
}

/// `MessageAnimated.vue`: `m` as a scroller message, its paragraphs (split
/// on blank lines) in one bubble, a user turn at the end. Vue names an
/// entrance animation per preset in a class no stylesheet defines, so
/// nothing animates there or here.
pub fn animated(m: &DemoMessage, user: BubbleVariant, assistant: BubbleVariant) -> Div {
    let is_user = m.role == Role::User;
    let (align, variant) = if is_user {
        (BubbleAlign::End, user)
    } else {
        (BubbleAlign::Start, assistant)
    };
    let p = MessageProps {
        align,
        bubble: variant,
        ..MessageProps::default()
    };
    let b = BubbleProps { variant, align };
    let body = m.text;
    let paragraphs = gui::component::each(
        move || {
            body.with(|s| {
                s.split("\n\n")
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .enumerate()
                    .map(|(i, p)| (i, p.to_owned()))
                    .collect()
            })
        },
        |(i, _)| *i,
        |row| text_bound(move || row.with_item(|(_, p)| p.clone())).when(row.key() > 0, |t| t.margin_top(8.0)),
    );
    message(p, |root| root.content(|content| content.child(bubble(b, paragraphs))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::{Scenario, ScenarioError};

    #[test]
    fn a_stream_tick_reaches_only_the_active_paragraph() -> Result<(), ScenarioError> {
        let chat = DemoChat::new(
            &[(Role::User, "Question"), (Role::Assistant, "one\n\ntwo🙂three")],
            0,
            20,
        );
        let messages = chat.messages;
        let mut scene = Scenario::measuring(
            move || {
                gui::div()
                    .child(gui::component::each(
                        move || messages.get(),
                        |m| m.id.clone(),
                        |row| row.with_item(|m| animated(m, BubbleVariant::Muted, BubbleVariant::Ghost)),
                    ))
                    .into_element()
            },
            360,
            320,
            1.0,
        )?;
        scene.act("send", || chat.send());
        scene.settle()?;
        for _ in 0..3 {
            scene.wait(Duration::from_millis(20));
            scene.frame("stream")?;
        }
        let before = gui::component::stats();
        scene.wait(Duration::from_millis(20));
        let frame = scene.frame("grow second paragraph")?;
        let bindings = frame.bindings;
        let after = gui::component::stats();
        assert_eq!(
            (after.setups - before.setups, after.unmounts - before.unmounts, bindings),
            (0, 0, 1)
        );
        let words: Vec<_> = scene
            .last()
            .nodes
            .iter()
            .filter_map(|node| match &node.content {
                gui::layout::Content::Text { content, .. } => Some(content.as_ref()),
                _ => None,
            })
            .collect();
        assert_eq!(words, ["Question", "one", "two🙂thr"]);
        scene.act("reset", || chat.reset());
        scene.wait(Duration::from_millis(20));
        scene.settle()?;
        assert!(messages.with(Vec::is_empty));
        Ok(())
    }
}
