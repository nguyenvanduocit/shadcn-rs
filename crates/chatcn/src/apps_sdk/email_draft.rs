//! Edit an email with address chips, then send after an undo window.
use super::b31_parts::list;
use super::widget_skeletons::{action, card, column, heading, line, row, status};
use crate::generative_ui::parts::{ActionReply, Pending};
use gui::prelude::*;
use gui::{Computed, Element, NamedKey, Scope, Signal, TextField};
use std::time::Duration;

/// An address in the draft.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EmailRecipient {
    /// Recipient address.
    pub email: String,
    /// Optional name.
    pub name: Option<String>,
}
/// Editable message contents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EmailDraftValue {
    /// Direct recipients.
    pub to: Vec<EmailRecipient>,
    /// Copied recipients.
    pub cc: Vec<EmailRecipient>,
    /// Subject line.
    pub subject: String,
    /// Plain text body.
    pub body: String,
}
/// Host draft state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmailDraftStatus {
    /// The body is arriving.
    Drafting,
    /// The draft can be edited or sent.
    #[default]
    Ready,
    /// The host already sent the message.
    Sent,
}
/// Draft, baseline and host delivery settings.
#[derive(Clone)]
#[non_exhaustive]
pub struct EmailDraftProps {
    /// Value.
    pub value: gui::Bind<EmailDraftValue>,
    /// Original.
    pub original: gui::value::Value<Option<EmailDraftValue>>,
    /// Status.
    pub status: gui::value::Value<EmailDraftStatus>,
    /// On send.
    pub on_send: Option<gui::Callback<(EmailDraftValue, ActionReply)>>,
    /// On open in client.
    pub on_open_in_client: Option<gui::Callback<EmailDraftValue>>,
    /// Undo seconds.
    pub undo_seconds: u16,
    /// From.
    pub from: String,
    /// Attachments.
    pub attachments: Vec<(String, Option<u64>)>,
    /// Sent at.
    pub sent_at: gui::value::Value<String>,
    /// Body lines.
    pub body_lines: usize,
    /// Locale.
    pub locale: String,
    /// Disabled.
    pub disabled: gui::value::Value<bool>,
    /// Send label.
    pub send_label: String,
    /// Undo label.
    pub undo_label: String,
    /// Open label.
    pub open_label: String,
}
impl Default for EmailDraftProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            original: gui::value::Value::Fixed(None),
            status: gui::value::Value::Fixed(EmailDraftStatus::Ready),
            on_send: None,
            on_open_in_client: None,
            undo_seconds: 5,
            from: "".to_owned(),
            attachments: Default::default(),
            sent_at: gui::value::Value::Fixed(String::new()),
            body_lines: 10,
            locale: "en-GB".to_owned(),
            disabled: gui::value::Value::Fixed(false),
            send_label: "Send".to_owned(),
            undo_label: "Undo".to_owned(),
            open_label: "Open in mail app".to_owned(),
        }
    }
}
impl EmailDraftProps {
    setters!(undo_seconds: u16, from: String, attachments: Vec<(String,Option<u64>)>, body_lines: usize, locale: String, send_label: String, undo_label: String, open_label: String);
    /// Set the controlled or default value.
    pub fn value(mut self, v: impl Into<gui::Bind<EmailDraftValue>>) -> Self {
        self.value = v.into();
        self
    }
    /// Set the original.
    pub fn original<M>(mut self, v: impl gui::value::IntoValue<Option<EmailDraftValue>, M>) -> Self {
        self.original = v.into_value();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<EmailDraftStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the on send callback.
    pub fn on_send(mut self, f: impl Fn((EmailDraftValue, ActionReply)) + 'static) -> Self {
        self.on_send = Some(gui::Callback::new(f));
        self
    }
    /// Set the on open in client callback.
    pub fn on_open_in_client(mut self, f: impl Fn(EmailDraftValue) + 'static) -> Self {
        self.on_open_in_client = Some(gui::Callback::new(f));
        self
    }
    /// Set the sent at.
    pub fn sent_at<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.sent_at = v.into_value();
        self
    }
    /// Set the disabled.
    pub fn disabled<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
}

fn valid(address: &str) -> bool {
    let Some((user, domain)) = address.split_once('@') else {
        return false;
    };
    !user.is_empty()
        && !domain.is_empty()
        && !user.chars().any(char::is_whitespace)
        && domain.split('.').count() >= 2
        && domain
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|ch| ch.is_alphanumeric() || ch == '-'))
}
fn recipients(
    model: gui::UseModel<EmailDraftValue>,
    cc: bool,
    enabled: impl Fn() -> bool + Copy + 'static,
) -> (gui::Div, TextField) {
    let field = TextField::new("");
    let invalid = Signal::new(false);
    let shown = Computed::new(move || {
        model
            .with(|mail| if cc { mail.cc.clone() } else { mail.to.clone() })
            .unwrap_or_default()
    });
    let _clear = gui::watch(move || field.text(), move |_, _| invalid.set(false));
    let field_name = if cc { "Cc" } else { "To" };
    let submit = move || {
        let value = field.text();
        let value = value.trim();
        if value.is_empty() {
            return false;
        }
        if !valid(value) {
            invalid.set(true);
            return true;
        }
        model.update(|draft| {
            let list = if cc { &mut draft.cc } else { &mut draft.to };
            if !list.iter().any(|address| address.email.eq_ignore_ascii_case(value)) {
                list.push(EmailRecipient {
                    email: value.to_owned(),
                    name: None,
                });
            }
        });
        let accepted = shown.with(|list| list.iter().any(|address| address.email.eq_ignore_ascii_case(value)));
        if accepted {
            field.set_text("");
        }
        true
    };
    let chips = list(
        shown,
        |item| item.email.to_ascii_lowercase(),
        36.0,
        112.0,
        move |item| {
            row()
                .child(line(move || {
                    item.with(|item| {
                        item.as_ref().map_or_else(String::new, |item| {
                            item.name
                                .as_ref()
                                .map_or_else(|| item.email.clone(), |name| format!("{name} <{}>", item.email))
                        })
                    })
                }))
                .child(
                    action(
                        "email-remove-address",
                        || "Remove".to_owned(),
                        move || {
                            if enabled()
                                && let Some(address) = item.get_untracked()
                            {
                                model.update(|draft| {
                                    if cc {
                                        draft.cc.retain(|item| item.email != address.email)
                                    } else {
                                        draft.to.retain(|item| item.email != address.email)
                                    }
                                });
                            }
                        },
                    )
                    .disabled(move || !enabled())
                    .aria_label(move || item.with(|item| item.as_ref().map(|item| format!("Remove {}", item.email)))),
                )
        },
    );
    let view = column()
        .child(gui::text(field_name))
        .child(chips)
        .child(
            shadcn::input()
                .field(field)
                .placeholder("name@example.com")
                .named(if cc { "email-cc" } else { "email-to" })
                .read_only(move || !enabled())
                .into_element(),
        )
        .on_key_down(move |event| {
            if !enabled() || !field.focus.is_focused() || field.edit.with(|edit| edit.preedit().is_some()) {
                return false;
            }
            if event.is(NamedKey::Backspace)
                && field.with_value(str::is_empty)
                && let Some(last) = shown.with(|list| list.last().cloned())
            {
                model.update(|draft| {
                    if cc {
                        draft.cc.pop();
                    } else {
                        draft.to.pop();
                    }
                });
                field.set_text(last.email);
                return true;
            }
            if event.is(NamedKey::Tab) {
                submit();
                return false;
            }
            if event.is(NamedKey::Enter) || matches!(&event.key,gui::Key::Character(text) if text==",") {
                return submit();
            }
            false
        })
        .child(status("email-address-error", move || {
            invalid.get().then(|| format!("Invalid address: {}", field.text()))
        }));
    (view, field)
}
/// Build a draft with controlled updates and one cancellable delivery attempt.
pub fn email_draft(props: EmailDraftProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let model = gui::use_model(p.value);
        let stage = Computed::new(move || crate::read(&p.status));
        let allowed = Computed::new(move || stage.get() == EmailDraftStatus::Ready && !crate::read(&p.disabled));
        let baseline = Signal::new(None::<EmailDraftValue>);
        let original = Computed::new(move || crate::read(&p.original));
        let pending = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let scope = Scope::new();
        let ticket = Signal::new(None::<gui::clock::TimerId>);
        let deadline = Signal::new(0_u64);
        let queued = Signal::new(false);
        let sync = move || {
            if stage.get() != EmailDraftStatus::Drafting && baseline.get_untracked().is_none() {
                baseline.set(model.get_untracked());
            }
        };
        gui::on_mounted(sync);
        let _changes = gui::watch(
            move || stage.get(),
            move |_, _| {
                sync();
                if stage.get() != EmailDraftStatus::Ready {
                    if let Some(timer) = ticket.get_untracked() {
                        gui::clock::cancel(timer);
                    }
                    ticket.set(None);
                    queued.set(false);
                    pending.set(Pending::Idle);
                }
            },
        );
        let editable =
            move || allowed.get() && !queued.get() && !matches!(pending.get(), Pending::Busy(_) | Pending::Done(_));
        let subject = TextField::new("");
        let body = TextField::new("");
        let sync_fields = move || {
            if let Some(mail) = model.get_untracked() {
                if subject.text() != mail.subject {
                    subject.set_text(mail.subject);
                }
                if body.text() != mail.body {
                    body.set_text(mail.body);
                }
            }
        };
        gui::on_mounted(sync_fields);
        let _owner = gui::watch(
            move || model.get(),
            move |_, _| {
                sync_fields();
                if queued.get_untracked() {
                    if let Some(timer) = ticket.get_untracked() {
                        gui::clock::cancel(timer);
                    }
                    ticket.set(None);
                    queued.set(false);
                }
            },
        );
        let (to, to_edit) = recipients(model, false, editable);
        let (cc, cc_edit) = recipients(model, true, editable);
        let draft = move || {
            let draft = model.get()?;
            (draft.to.iter().any(|r| valid(&r.email))
                && draft.to.iter().chain(&draft.cc).all(|r| valid(&r.email))
                && !draft.body.trim().is_empty()
                && to_edit.with_value(str::is_empty)
                && cc_edit.with_value(str::is_empty)
                && [subject, body, to_edit, cc_edit]
                    .into_iter()
                    .all(|field| field.edit.with(|edit| edit.preedit().is_none())))
            .then_some(draft)
        };
        let again = move || original.get().or_else(|| baseline.get());
        let edited = move || again().is_some_and(|baseline| model.get().as_ref() != Some(&baseline));
        let on_send = p.on_send;
        let has_send = on_send.is_some();
        let undo_seconds = p.undo_seconds;
        let send_label = p.send_label;
        let send = action(
            "email-send",
            move || send_label.clone(),
            move || {
                if !editable() {
                    return;
                }
                let Some(draft) = draft() else { return };
                let Some(send) = on_send.clone() else { return };
                let deliver = move || {
                    if !allowed.get_untracked() {
                        return;
                    }
                    queued.set(false);
                    ticket.set(None);
                    let reply = ActionReply::start(pending, attempts);
                    send.call((draft.clone(), reply));
                };
                if undo_seconds == 0 {
                    deliver();
                } else {
                    deadline.set(
                        gui::clock::current_nanos()
                            .saturating_add(u64::from(undo_seconds).saturating_mul(1_000_000_000)),
                    );
                    queued.set(true);
                    ticket.set(Some(scope.run(|| {
                        gui::clock::after(Duration::from_secs(u64::from(undo_seconds)), deliver)
                    })));
                }
            },
        )
        .disabled(move || !editable() || !has_send || draft().is_none());
        let tick = crate::agents::parts::use_now(Duration::from_secs(1), move || queued.get());
        let undo_label = p.undo_label;
        let undo = gui::component::show(
            move || queued.get(),
            move || {
                let label = undo_label.clone();
                row()
                    .aria_live(gui::Live::Polite)
                    .child(line(move || {
                        let _ = tick.get();
                        format!(
                            "Sending in {} seconds",
                            deadline
                                .get()
                                .saturating_sub(gui::clock::current_nanos())
                                .div_ceil(1_000_000_000)
                        )
                    }))
                    .child(action(
                        "email-undo",
                        move || label.clone(),
                        move || {
                            if gui::clock::current_nanos() >= deadline.get_untracked() {
                                return;
                            }
                            if let Some(timer) = ticket.get_untracked() {
                                gui::clock::cancel(timer);
                            }
                            ticket.set(None);
                            queued.set(false);
                        },
                    ))
            },
        );
        let from = p.from;
        let max_lines = p.body_lines;
        let unfolded = Signal::new(false);
        let sent = Computed::new(move || crate::read(&p.sent_at));
        let mut form = column()
            .child(line(move || format!("From {from}")))
            .child(to)
            .child(cc)
            .child(gui::text("Subject"))
            .child(
                shadcn::input()
                    .named("email-subject")
                    .field(subject)
                    .read_only(move || !editable())
                    .on_change(move |value| model.update(|mail| mail.subject = value)),
            )
            .child(gui::text("Body"))
            .child(
                column()
                    .max_height(move || {
                        if unfolded.get() {
                            f32::MAX
                        } else {
                            crate::generative_ui::parts::fcount(max_lines.max(1)) * 24.0
                        }
                    })
                    .overflow_y(Overflow::Scroll)
                    .child(
                        shadcn::textarea()
                            .named("email-body")
                            .field(body)
                            .read_only(move || !editable())
                            .on_change(move |value| model.update(|mail| mail.body = value)),
                    ),
            )
            .child(gui::component::show(
                move || body.with_value(|value| value.lines().count() > max_lines),
                move || {
                    action(
                        "email-fold",
                        move || if unfolded.get() { "Show less" } else { "Show full body" }.to_owned(),
                        move || unfolded.set(!unfolded.get_untracked()),
                    )
                },
            ))
            .children(p.attachments.into_iter().map(|(name, size)| {
                gui::text(size.map_or_else(|| name.clone(), |size| format!("{name} · {size} bytes")))
            }))
            .child(gui::component::show(edited, move || {
                row().child(gui::text("Edited")).child(
                    action(
                        "email-revert",
                        || "Revert".to_owned(),
                        move || {
                            if editable()
                                && let Some(original) = again()
                            {
                                model.set(original);
                            }
                        },
                    )
                    .disabled(move || !editable()),
                )
            }));
        if let Some(open) = p.on_open_in_client {
            form = form.child(
                action(
                    "email-open",
                    move || p.open_label.clone(),
                    move || {
                        if editable()
                            && let Some(draft) = draft()
                        {
                            open.call(draft);
                        }
                    },
                )
                .disabled(move || !editable() || draft().is_none()),
            );
        }
        card("email-draft")
            .child(heading(|| "Email draft".to_owned()))
            .child(form)
            .child(send)
            .child(undo)
            .child(status("email-status", move || match stage.get() {
                EmailDraftStatus::Drafting => Some("Drafting…".to_owned()),
                EmailDraftStatus::Sent => Some(format!("Sent {}", sent.get())),
                EmailDraftStatus::Ready => pending.with(|value| match value {
                    Pending::Busy(_) => Some("Sending…".to_owned()),
                    Pending::Done(_) => Some("Sent".to_owned()),
                    Pending::Failed(message) => Some(message.clone()),
                    Pending::Idle => None,
                }),
            }))
    })
    .into_element()
}
