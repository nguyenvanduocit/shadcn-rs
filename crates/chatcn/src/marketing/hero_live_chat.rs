//! A replayable chat demonstration with visitor takeover.
use super::section::{Slot, Visibility, button, column, frame, live, row, section};
use crate::composer::{PromptEditor, PromptInputProps, SendStatus, prompt_input, prompt_input_submit};
use crate::conversation::{ConversationProps, MessageProps, conversation, message};
use crate::{ChatcnMessage, ChatcnPart, ChatcnStream, Script, StreamStatus};
use gui::component::once::component;
use gui::prelude::*;
use gui::{Callback, Element, Scope, Signal, TextField};
use std::{rc::Rc, time::Duration};

/// A custom response for a visitor's message.
pub type HeroLiveChatReply = Rc<dyn Fn(&str) -> String>;

/// The initial run and takeover behaviour.
#[derive(Clone)]
#[non_exhaustive]
pub struct HeroLiveChatProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Optional section actions.
    pub actions: Option<Slot>,
    /// Initial scripted conversation.
    pub run: Script,
    /// Generates a reply to a visitor’s question.
    pub takeover_reply: Option<HeroLiveChatReply>,
    /// Called when a visitor submits a question.
    pub on_takeover: Option<Callback<String>>,
    /// Placeholder shown in an empty input.
    pub placeholder: String,
    /// Label for the replay action.
    pub replay_label: String,
    /// Help content shown with the demo.
    pub hint: Option<Slot>,
    /// Stage height in logical pixels.
    pub height: f32,
    /// Playback speed multiplier.
    pub speed: f64,
    /// Whether to use the stacked layout.
    pub stacked: bool,
    /// Host visibility gate for playback.
    pub visible: gui::value::Value<bool>,
}
impl Default for HeroLiveChatProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            actions: None,
            run: crate::script().build(),
            takeover_reply: None,
            on_takeover: None,
            placeholder: "Ask your own question…".to_owned(),
            replay_label: "Replay".to_owned(),
            hint: None,
            height: 600.0,
            speed: 1.0,
            stacked: false,
            visible: gui::value::Value::Fixed(true),
        }
    }
}
impl HeroLiveChatProps {
    setters!(title: String, description: String, actions: Option<Slot>, run: Script, takeover_reply: Option<HeroLiveChatReply>,
        placeholder: String, replay_label: String, hint: Option<Slot>, height: f32, speed: f64, stacked: bool);
    /// Set the takeover callback.
    pub fn on_takeover(mut self, action: impl Fn(String) + 'static) -> Self {
        self.on_takeover = Some(Callback::new(action));
        self
    }
    /// Set the visible binding.
    pub fn visible<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.visible = value.into_value();
        self
    }
}

/// Mount the chat hero.
#[must_use]
pub fn hero_live_chat(props: HeroLiveChatProps) -> Element {
    component(move || {
        let p = props;
        let run = ChatcnStream::new(p.run);
        let takeover = Signal::new(None::<ChatcnStream>);
        let previous = Signal::new(Vec::<ChatcnMessage>::new());
        let reply_scope = Signal::new(None::<Scope>);
        let viewport = Visibility::new();
        let field = TextField::new("");
        let guard = crate::evals::scores_parts::OnePress::new(|| ());
        let announcement = Signal::new(String::new());
        let turn = Signal::new(0_u64);
        let scope = Scope::new();
        let initial_played = Signal::new(false);
        let start = move || {
            if !initial_played.get_untracked() {
                initial_played.set(true);
                run.start();
            }
        };
        let visible = p.visible;
        let showing = move || viewport.share() > 0.0 && crate::read(&visible);
        let initial_visible = showing.clone();
        gui::on_mounted(move || {
            if initial_visible() {
                start();
            }
        });
        let _watch = gui::watch(showing, move |visible, _| {
            if *visible {
                start();
            }
        });
        let messages = move || {
            let mut messages = run.messages();
            messages.extend(previous.get());
            if let Some(reply) = takeover.get() {
                let turn = turn.get();
                messages.extend(reply.messages().into_iter().map(|mut message| {
                    message.id = format!("takeover-{turn}/{}", message.id);
                    message
                }));
            }
            messages
        };
        let status = move || takeover.get().map_or_else(|| run.status(), ChatcnStream::status);
        let stop = move || {
            if let Some(reply) = takeover.get_untracked() {
                reply.stop();
            } else {
                run.stop();
            }
        };
        let _draft = gui::watch(
            move || field.with_value(|draft| !draft.trim().is_empty()),
            move |typed, _| {
                if *typed && takeover.get_untracked().is_none() {
                    initial_played.set(true);
                    run.stop();
                }
            },
        );
        let reply = p.takeover_reply;
        let on_takeover = p.on_takeover;
        let speed = if p.speed.is_finite() {
            p.speed.clamp(0.01, 100.0)
        } else {
            1.0
        };
        let input = prompt_input(
            PromptInputProps::default()
                .placeholder(p.placeholder)
                .status(move || SendStatus::from(status()))
                .on_stop(stop)
                .on_submit(move |request| {
                    guard.run(|| {
                        stop();
                        if let Some(old) = takeover.get_untracked() {
                            previous.update(|history| {
                                history.extend(old.messages().into_iter().map(|mut message| {
                                    message.id = format!("takeover-{}/{}", turn.get_untracked(), message.id);
                                    message
                                }))
                            });
                        }
                        let answer = reply.as_ref().map_or_else(
                            || "This demo plays a recorded conversation.".to_owned(),
                            |reply| reply(&request.text),
                        );
                        if !scope.is_alive() {
                            return;
                        }
                        turn.update(|turn| *turn = turn.wrapping_add(1));
                        let tick = Duration::from_millis(if gui::environment::reduced_motion() { 1 } else { 28 })
                            .div_f64(speed);
                        let script = crate::script()
                            .tick(tick)
                            .user(request.text.clone())
                            .assistant()
                            .text(&answer)
                            .build();
                        let next_scope = scope.run(Scope::new);
                        let next = next_scope.run(|| ChatcnStream::play(script));
                        let old_scope = reply_scope.get_untracked();
                        gui::batch(|| {
                            takeover.replace(Some(next));
                            reply_scope.set(Some(next_scope));
                        });
                        if let Some(old_scope) = old_scope {
                            old_scope.dispose();
                        }
                        if let Some(callback) = &on_takeover {
                            callback.call(request.text);
                        }
                    })
                }),
        )
        .editor(PromptEditor::default().field(field))
        .actions(prompt_input_submit);
        let thread = conversation(ConversationProps::default().anchor(false), messages, move |item| {
            // A message keeps its author under its id; the row reads it once.
            let author = gui::untrack(|| item.with(|message| message.role));
            let text = move || item.with(ChatcnMessage::text);
            message(MessageProps::new(author))
                .text(text)
                .child(gui::component::each(
                    move || {
                        item.with(|message| {
                            message
                                .parts
                                .iter()
                                .filter_map(|part| match part {
                                    ChatcnPart::Tool(tool) => Some(tool.clone()),
                                    _ => None,
                                })
                                .collect::<Vec<_>>()
                        })
                    },
                    |tool| tool.tool_call_id.clone(),
                    move |row| crate::agents::tool_call(move || crate::agents::ToolCallProps::from_part(&row.item())),
                ))
                .child(crate::agents::sources(move || {
                    crate::agents::SourcesProps::default()
                        .sources(item.with(|message| crate::agents::sources_from_parts(&message.parts)))
                }))
        });
        let _complete = gui::watch(status, move |status, before| {
            if *status == StreamStatus::Ready && before.is_busy() {
                let last = messages()
                    .into_iter()
                    .rfind(|message| message.role == crate::Role::Assistant);
                announcement.set(last.map_or_else(String::new, |message| message.text()));
            }
        });
        let mut toolbar = row(8.0).child(button(
            "hero-live-chat-replay",
            move || p.replay_label.clone(),
            move || {
                stop();
                let old_scope = reply_scope.get_untracked();
                gui::batch(|| {
                    takeover.replace(None);
                    reply_scope.set(None);
                });
                if let Some(old_scope) = old_scope {
                    old_scope.dispose();
                }
                previous.set(Vec::new());
                announcement.set(String::new());
                initial_played.set(true);
                run.start();
            },
        ));
        if let Some(hint) = p.hint {
            toolbar = toolbar.child(hint());
        }
        let stage = frame()
            .named("hero-live-chat")
            .on_measured(move |gui::Placed { bounds, .. }| viewport.update(bounds))
            .child(column(0.0).height(p.height).child(thread))
            .child(input)
            .child(toolbar)
            .child(live(move || announcement.get()));
        section(
            &p.title,
            &p.description,
            p.actions.as_ref(),
            stage,
            true,
            !p.stacked,
            false,
        )
    })
    .into_element()
}
