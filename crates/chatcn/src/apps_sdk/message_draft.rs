//! Message draft for an app response.

use super::widget_skeletons::{action, card, heading, line, row};
use crate::agents::parts::Latest;
use crate::generative_ui::parts::{ActionReply, Pending, Timer, release_on_change};
use gui::TextField;
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};
use std::time::Duration;

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MessageDraftRecipient {
    /// name value.
    pub name: String,
    /// detail value.
    pub detail: Option<String>,
    /// avatar value.
    pub avatar: Option<gui::ImageSource>,
}
impl MessageDraftRecipient {
    setters!(name: String, detail: Option<String>, avatar: Option<gui::ImageSource>);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MessageDraftProps {
    /// to setting.
    pub to: MessageDraftRecipient,
    /// channel setting.
    pub channel: MessageDraftChannel,
    /// from setting.
    pub from: String,
    /// context setting.
    pub context: Option<String>,
    /// value setting.
    pub value: Option<String>,
    /// default value setting.
    pub default_value: String,
    /// on value change setting.
    pub on_value_change: Option<Callback<String, ()>>,
    /// on send setting.
    pub on_send: Option<Callback<String, Result<(), String>>>,
    /// Delivery handler with an answer that may arrive later.
    pub on_send_request: Option<Callback<(String, ActionReply)>>,
    /// undo seconds setting.
    pub undo_seconds: u64,
    /// on open in app setting.
    pub on_open_in_app: Option<Callback<(), ()>>,
    /// app name setting.
    pub app_name: String,
    /// max length setting.
    pub max_length: usize,
    /// status setting.
    pub status: MessageDraftStatus,
    /// sent at setting.
    pub sent_at: Option<String>,
    /// send error setting.
    pub send_error: Option<String>,
    /// on retry setting.
    pub on_retry: Option<Callback<(), ()>>,
    /// disabled setting.
    pub disabled: bool,
    /// locale setting.
    pub locale: String,
    /// send label setting.
    pub send_label: String,
    /// undo label setting.
    pub undo_label: String,
}
impl Default for MessageDraftProps {
    fn default() -> Self {
        Self {
            to: Default::default(),
            channel: Default::default(),
            from: "You".to_owned(),
            context: Default::default(),
            value: Default::default(),
            default_value: "".to_owned(),
            on_value_change: None,
            on_send: None,
            on_send_request: None,
            undo_seconds: 5,
            on_open_in_app: None,
            app_name: "App".to_owned(),
            max_length: 4000,
            status: Default::default(),
            sent_at: Default::default(),
            send_error: Default::default(),
            on_retry: None,
            disabled: Default::default(),
            locale: "en".to_owned(),
            send_label: "Send".to_owned(),
            undo_label: "Undo".to_owned(),
        }
    }
}
impl MessageDraftProps {
    /// Deliver a body and answer when the host finishes.
    #[must_use]
    pub fn on_send_request(mut self, f: impl Fn(String, ActionReply) + 'static) -> Self {
        self.on_send_request = Some(Callback::new(move |(body, reply)| f(body, reply)));
        self
    }

    setters!(to: MessageDraftRecipient, channel: MessageDraftChannel, from: String, context: Option<String>, value: Option<String>, default_value: String, undo_seconds: u64, app_name: String, max_length: usize, status: MessageDraftStatus, sent_at: Option<String>, send_error: Option<String>, disabled: bool, locale: String, send_label: String, undo_label: String);
    /// Install the on value change handler.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }
    /// Install the on send handler.
    #[must_use]
    pub fn on_send(mut self, f: impl Fn(String) -> Result<(), String> + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }
    /// Install the on open in app handler.
    #[must_use]
    pub fn on_open_in_app(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open_in_app = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// Presentation of the draft.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageDraftChannel {
    /// Mobile text.
    #[default]
    Sms,
    /// Team chat.
    Chat,
}
/// Status supplied by the delivery host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageDraftStatus {
    /// Editable.
    #[default]
    Ready,
    /// Text is streaming.
    Drafting,
    /// Preparing the draft or sending.
    Loading,
    /// Delivered.
    Sent,
    /// Delivery failed.
    Error,
}

fn sms_count(body: &str) -> String {
    const BASIC: &str = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà";
    const EXTENDED: &str = "^{}\\[~]|€\u{c}";
    if let Some(c) = body.chars().find(|&c| !BASIC.contains(c) && !EXTENDED.contains(c)) {
        let units = body.encode_utf16().count();
        let parts = if units <= 70 {
            usize::from(u8::from(units > 0))
        } else {
            units.div_ceil(67)
        };
        format!("{units} UTF-16 units · {parts} SMS · ‘{c}’ requires Unicode")
    } else {
        let units = body
            .chars()
            .map(|c| if EXTENDED.contains(c) { 2 } else { 1 })
            .sum::<usize>();
        let parts = if units <= 160 {
            usize::from(units > 0)
        } else {
            units.div_ceil(153)
        };
        format!("{units} GSM units · {parts} SMS")
    }
}

/// Build the message draft.
pub fn message_draft<M>(props: impl IntoValue<MessageDraftProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let local = Signal::new(gui::untrack(|| p.with(|p| p.default_value.clone())));
        let message = move || p.with(|p| p.value.clone()).unwrap_or_else(|| local.get());
        let editing = Signal::new(false);
        let preview_focus = gui::FocusHandle::new();
        let pending = Signal::new(None::<(String, Duration)>);
        let delivery = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let sent = move || delivery.with(|s| matches!(s, Pending::Done(_)));
        let sending = move || delivery.with(|s| matches!(s, Pending::Busy(_)));
        release_on_change(move || p.with(|p| (p.status, p.disabled)), delivery);
        let timer = Timer::scoped();
        let tick = crate::agents::parts::use_now(Duration::from_millis(100), move || pending.get().is_some());
        let field = TextField::new(gui::untrack(message));
        let _edit_focus = gui::watch(
            move || editing.get(),
            move |editing, _| {
                if *editing {
                    field.focus.focus();
                } else {
                    preview_focus.focus();
                }
            },
        );
        let _sync = gui::watch(message, move |body, _| {
            if field.with_value(|old| old != body) {
                field.set_text(body.clone());
            }
        });
        let write = move |body: String| {
            if source.now(|p| p.value.is_none()) {
                local.set(body.clone());
            }
            if let Some(f) = source.now(|p| p.on_value_change.clone()) {
                let _ = f.call(body);
            }
        };
        let eligible = move || {
            !p.with(|p| {
                p.disabled
                    || p.status != MessageDraftStatus::Ready
                    || (p.on_send.is_none() && p.on_send_request.is_none())
            }) && !sent()
                && !sending()
                && pending.get().is_none()
                && field.edit.with(|e| e.preedit().is_none())
        };
        let valid = move || {
            let body = message();
            !body.trim().is_empty()
                && p.with(|p| p.channel == MessageDraftChannel::Sms || body.chars().count() <= p.max_length)
        };
        let _cancel = {
            let timer = timer.clone();
            gui::watch(
                move || p.with(|p| (p.status, p.disabled)),
                move |&(status, disabled), _| {
                    if status != MessageDraftStatus::Ready || disabled {
                        timer.stop();
                        pending.set(None);
                        editing.set(false);
                    }
                },
            )
        };
        let finish = move || {
            let Some((body, _)) = pending.get_untracked() else {
                return;
            };
            let (async_handler, handler) = source.now(|p| {
                if p.status == MessageDraftStatus::Ready && !p.disabled {
                    (p.on_send_request.clone(), p.on_send.clone())
                } else {
                    (None, None)
                }
            });
            if async_handler.is_some() || handler.is_some() {
                let reply = ActionReply::start(delivery, attempts);
                if let Some(f) = async_handler {
                    if f.call((body, reply)).is_none() {
                        reply.failed("Delivery handler is unavailable");
                    }
                } else if let Some(f) = handler {
                    match f.call(body) {
                        Some(Ok(())) => reply.done(None),
                        Some(Err(reason)) => reply.failed(reason),
                        None => reply.failed("Delivery handler is unavailable"),
                    }
                }
            }
            pending.set(None);
        };
        let send = {
            let timer = timer.clone();
            move || {
                if !eligible() || !valid() {
                    return;
                }
                let delay = Duration::from_secs(source.now(|p| p.undo_seconds));
                let deadline = gui::clock::current_time().saturating_add(delay);
                editing.set(false);
                delivery.set(Pending::Idle);
                pending.set(Some((message(), deadline)));
                if delay.is_zero() {
                    finish();
                } else {
                    timer.start(delay, finish);
                }
            }
        };
        let undo = move || {
            if let Some((_, deadline)) = pending.get_untracked() {
                if gui::clock::current_time() < deadline {
                    timer.stop();
                    pending.set(None);
                } else {
                    finish();
                }
            }
        };
        let edit_send = send.clone();
        let counter = move || {
            p.with(|p| {
                let body = message();
                match p.channel {
                    MessageDraftChannel::Sms => sms_count(&body),
                    MessageDraftChannel::Chat => format!("{} / {} characters", body.chars().count(), p.max_length),
                }
            })
        };

        card("message-draft")
            .child(gui::component::dynamic_view(
                move || crate::agents::parts::Pic(p.with(|p| p.to.avatar.clone())),
                |avatar| {
                    avatar.0.clone().map(|image| {
                        gui::image(image)
                            .width(32.0)
                            .height(32.0)
                            .radius(16.0)
                            .aria_hidden(true)
                    })
                },
            ))
            .child(heading(move || p.with(|p| format!("To {}", p.to.name))))
            .child(show(
                move || p.with(|p| p.channel == MessageDraftChannel::Chat),
                move || line(move || p.with(|p| format!("From {}", p.from))),
            ))
            .child(line(move || {
                p.with(|p| {
                    [p.to.detail.clone(), p.context.clone()]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
            }))
            .child(
                show(
                    move || editing.get(),
                    move || {
                        let edit_send = edit_send.clone();
                        shadcn::textarea()
                            .field(field)
                            .named("message-draft-edit")
                            .on_change(write)
                            .map(move |input| {
                                input.aria_label("Message body").on_key_down({
                                    let send = edit_send.clone();
                                    move |event| match event.key {
                                        Key::Named(NamedKey::Escape) => {
                                            editing.set(false);
                                            true
                                        }
                                        Key::Named(NamedKey::Enter)
                                            if event.modifiers.command || event.modifiers.control =>
                                        {
                                            send();
                                            true
                                        }
                                        _ => false,
                                    }
                                })
                            })
                    },
                )
                .or_else(move || {
                    action(
                        "message-draft-message",
                        move || {
                            let body = message();
                            if body.is_empty() {
                                "Write a message".into()
                            } else {
                                body
                            }
                        },
                        move || {
                            if eligible() {
                                editing.set(true);
                            }
                        },
                    )
                    .track_focus(preview_focus)
                    .disabled(move || !eligible())
                }),
            )
            .child(line(counter).named("message-draft-counter"))
            .child(show(
                move || pending.get().is_some(),
                move || {
                    row()
                        .child(super::widget_skeletons::status("message-draft-pending", move || {
                            let now = tick.get();
                            pending.get().map(|(_, end)| {
                                format!("Sending in {} seconds", end.saturating_sub(now).as_secs_f64().ceil())
                            })
                        }))
                        .child(action(
                            "message-draft-undo",
                            move || p.with(|p| p.undo_label.clone()),
                            {
                                let undo = undo.clone();
                                move || undo()
                            },
                        ))
                },
            ))
            .child(show(
                move || !sent() && p.with(|p| p.status == MessageDraftStatus::Ready),
                move || {
                    action(
                        "message-draft-send",
                        move || p.with(|p| p.send_label.clone()),
                        send.clone(),
                    )
                    .disabled(move || !eligible() || !valid())
                },
            ))
            .child(show(
                move || p.with(|p| p.on_open_in_app.is_some()),
                move || {
                    action(
                        "message-draft-open",
                        move || p.with(|p| format!("Open in {}", p.app_name)),
                        move || {
                            if let Some(f) = source.now(|p| (!p.disabled).then(|| p.on_open_in_app.clone()).flatten()) {
                                let _ = f.call(());
                            }
                        },
                    )
                    .disabled(move || p.with(|p| p.disabled))
                },
            ))
            .child(show(
                move || p.with(|p| p.status == MessageDraftStatus::Error && p.on_retry.is_some()),
                move || {
                    action(
                        "message-draft-retry",
                        || "Retry".into(),
                        move || {
                            if let Some(f) = source.now(|p| (!p.disabled).then(|| p.on_retry.clone()).flatten()) {
                                let _ = f.call(());
                            }
                        },
                    )
                    .disabled(move || p.with(|p| p.disabled))
                },
            ))
            .child(crate::agents::parts::announcer("message-draft-status", move || {
                p.with(|p| match p.status {
                    MessageDraftStatus::Loading => Some("Preparing message".into()),
                    MessageDraftStatus::Drafting => Some("Drafting…".into()),
                    MessageDraftStatus::Sent => Some(
                        p.sent_at
                            .as_ref()
                            .map_or_else(|| "Sent".into(), |at| format!("Sent {at}")),
                    ),
                    MessageDraftStatus::Error => p.send_error.clone().or_else(|| Some("Could not send".into())),
                    MessageDraftStatus::Ready if sent() => Some("Sent".into()),
                    MessageDraftStatus::Ready if sending() => Some("Sending…".into()),
                    MessageDraftStatus::Ready => delivery.with(|s| {
                        if let Pending::Failed(reason) = s {
                            Some(reason.clone())
                        } else {
                            None
                        }
                    }),
                })
            }))
            .into_element()
    })
    .into_element()
}
