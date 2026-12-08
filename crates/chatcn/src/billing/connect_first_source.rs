//! Connect first source.

use super::capability_card::{
    BillingLabels, BillingLocale, action, billing_rows, card, meter, ordered_ids, provide_billing_text, reading,
    status_line,
};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Role, div, icon};
use std::rc::Rc;
/// Current stage of connecting and using the first source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FirstSourceStatus {
    /// The user can choose a source provider.
    #[default]
    Pick,
    /// The source is being connected.
    Connecting,
    /// Content is being read from the source.
    Reading,
    /// An answer is being prepared from the source.
    Answering,
    /// The source is ready or the answer is available.
    Ready,
    /// The connection or subsequent operation failed.
    Error,
}
/// A provider offered for the first source connection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FirstSourceProvider {
    /// Identifier sent when the provider is selected.
    pub id: String,
    /// Display name of the provider.
    pub name: String,
    /// Short description of the provider.
    pub description: String,
    /// Optional icon for the provider.
    pub icon: Option<gui::Icon>,
}
/// Progress while reading content from the source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FirstSourceProgress {
    /// Number of items read so far.
    pub read: u32,
    /// Total number of items to read, if known.
    pub total: Option<u32>,
    /// Name of the item currently being read.
    pub current: String,
}

/// Inputs and application actions for connect first source.
#[non_exhaustive]
#[derive(Clone)]
pub struct ConnectFirstSourceProps {
    labels: BillingLabels,
    locale: BillingLocale,
    providers: Value<Vec<FirstSourceProvider>>,
    status: Value<FirstSourceStatus>,
    source: Value<String>,
    progress: Value<Option<FirstSourceProgress>>,
    suggestions: Value<Vec<String>>,
    question: Value<String>,
    answer: Value<String>,
    citations: Value<Vec<String>>,
    error: Value<String>,
    on_pick: Option<Rc<dyn Fn(String)>>,
    on_upload: Option<Rc<dyn Fn()>>,
    on_cancel: Option<Rc<dyn Fn()>>,
    on_ask: Option<Rc<dyn Fn(String)>>,
    on_retry: Option<Rc<dyn Fn()>>,
    on_continue: Option<Rc<dyn Fn()>>,
    on_skip: Option<Rc<dyn Fn()>>,
}

impl Default for ConnectFirstSourceProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            providers: Value::Fixed(Vec::new()),
            status: Value::Fixed(FirstSourceStatus::Pick),
            source: Value::Fixed("".to_owned()),
            progress: Value::Fixed(None),
            suggestions: Value::Fixed(Vec::new()),
            question: Value::Fixed("".to_owned()),
            answer: Value::Fixed("".to_owned()),
            citations: Value::Fixed(Vec::new()),
            error: Value::Fixed("Could not connect this source".to_owned()),
            on_pick: None,
            on_upload: None,
            on_cancel: None,
            on_ask: None,
            on_retry: None,
            on_continue: None,
            on_skip: None,
        }
    }
}

impl ConnectFirstSourceProps {
    /// Overrides the default Billing copy.
    #[must_use]
    pub fn labels(mut self, labels: BillingLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Supplies the application's locale formatters.
    #[must_use]
    pub fn locale(mut self, locale: BillingLocale) -> Self {
        self.locale = locale;
        self
    }

    /// Sets the providers.
    #[must_use]
    pub fn providers<M>(mut self, value: impl IntoValue<Vec<FirstSourceProvider>, M>) -> Self {
        self.providers = value.into_value();
        self
    }

    /// Sets the status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<FirstSourceStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets the source.
    #[must_use]
    pub fn source<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.source = value.into_value();
        self
    }

    /// Sets the progress.
    #[must_use]
    pub fn progress<M>(mut self, value: impl IntoValue<Option<FirstSourceProgress>, M>) -> Self {
        self.progress = value.into_value();
        self
    }

    /// Sets the suggestions.
    #[must_use]
    pub fn suggestions<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
        self.suggestions = value.into_value();
        self
    }

    /// Sets the question.
    #[must_use]
    pub fn question<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.question = value.into_value();
        self
    }

    /// Sets the answer.
    #[must_use]
    pub fn answer<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.answer = value.into_value();
        self
    }

    /// Sets the citations.
    #[must_use]
    pub fn citations<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
        self.citations = value.into_value();
        self
    }

    /// Sets the error.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Registers the on pick handler.
    #[must_use]
    pub fn on_pick(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }

    /// Registers the on upload handler.
    #[must_use]
    pub fn on_upload(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_upload = Some(Rc::new(handler));
        self
    }

    /// Registers the on cancel handler.
    #[must_use]
    pub fn on_cancel(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// Registers the on ask handler.
    #[must_use]
    pub fn on_ask(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_ask = Some(Rc::new(handler));
        self
    }

    /// Registers the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    /// Registers the on continue handler.
    #[must_use]
    pub fn on_continue(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_continue = Some(Rc::new(handler));
        self
    }

    /// Registers the on skip handler.
    #[must_use]
    pub fn on_skip(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_skip = Some(Rc::new(handler));
        self
    }
}

/// Mounts connect first source.
#[must_use]
pub fn connect_first_source(props: ConnectFirstSourceProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let providers = Computed::new(move || crate::read(&props.providers));
        let status = Computed::new(move || crate::read(&props.status));
        let source = Computed::new(move || crate::read(&props.source));
        let progress = Computed::new(move || crate::read(&props.progress));
        let suggestions = Computed::new(move || crate::read(&props.suggestions));
        let question = Computed::new(move || crate::read(&props.question));
        let answer = Computed::new(move || crate::read(&props.answer));
        let citations = Computed::new(move || crate::read(&props.citations));
        let error = Computed::new(move || crate::read(&props.error));
        let on_pick = props.on_pick;
        let on_upload = props.on_upload;
        let on_cancel = props.on_cancel;
        let on_ask = props.on_ask;
        let on_retry = props.on_retry;
        let on_continue = props.on_continue;
        let on_skip = props.on_skip;
        let guard = crate::evals::scores_parts::OnePress::new(move || (status.get(), source.get(), question.get()));
        let skip_reading = on_skip.clone();
        let cancel_connect = on_cancel.clone();
        card("connect-first-source")
            .child(status_line(move || match status.get() {
                FirstSourceStatus::Pick => "Connect a source".to_owned(),
                FirstSourceStatus::Connecting => words.message("Connecting {0}", &[("0", source.get())]),
                FirstSourceStatus::Reading => words.message("Reading {0}", &[("0", source.get())]),
                FirstSourceStatus::Answering => "Answering your first question".to_owned(),
                FirstSourceStatus::Ready => "Your source is ready".to_owned(),
                FirstSourceStatus::Error => String::new(),
            }))
            .child(show(
                move || status.get() == FirstSourceStatus::Connecting,
                move || {
                    div()
                        .animation(crate::motion::enter(0.24))
                        .child(shadcn::spinner())
                        .child(reading(|| "Finish connecting in the sign-in window.".to_owned()))
                        .child(action(
                            "connect-first-source-cancel-sign-in",
                            "Cancel",
                            cancel_connect.clone(),
                            || true,
                        ))
                },
            ))
            .child(show(
                move || status.get() == FirstSourceStatus::Pick,
                move || {
                    let pick = on_pick.clone();
                    let view = crate::observability::parts::col(6.0).child(billing_rows(
                        move || ordered_ids(providers.get().into_iter().map(|item| item.id)),
                        move |id| {
                            let data_id = id.clone();
                            let data = Computed::new(move || {
                                providers.with(|rows| {
                                    rows.iter().find(|item| item.id == data_id).cloned().unwrap_or_default()
                                })
                            });
                            let pick = pick.clone();
                            shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                .named("connect-first-source-provider")
                                .disabled(pick.is_none())
                                .on_click(move |_| {
                                    if let Some(callback) = &pick {
                                        guard.run(|| callback(id.clone()));
                                    }
                                })
                                .child(gui::component::dynamic_view(
                                    move || data.with(|provider| provider.icon),
                                    move |glyph| glyph.map(|glyph| icon(glyph).aria_hidden(true).size(16.0)),
                                ))
                                .child(reading(move || {
                                    data.with(|item| format!("{} {}", item.name, item.description))
                                }))
                        },
                    ));
                    view.child(on_upload.is_some().then(|| {
                        action(
                            "connect-first-source-upload",
                            "Upload a file",
                            on_upload.clone(),
                            || true,
                        )
                    }))
                    .child(
                        on_skip
                            .is_some()
                            .then(|| action("connect-first-source-skip", "Skip", on_skip.clone(), || true)),
                    )
                },
            ))
            .child(show(
                move || matches!(status.get(), FirstSourceStatus::Reading | FirstSourceStatus::Answering),
                move || {
                    crate::observability::parts::col(4.0)
                        .child(reading(move || {
                            progress.with(|p| {
                                p.as_ref().map_or_else(String::new, |p| {
                                    words.message(
                                        "{0} items read · {1}",
                                        &[("0", p.read.to_string()), ("1", p.current.to_string())],
                                    )
                                })
                            })
                        }))
                        .child(show(
                            move || progress.with(|p| p.as_ref().and_then(|p| p.total).is_some_and(|total| total > 0)),
                            move || {
                                meter(move || {
                                    progress.with(|p| {
                                        let p = p.as_ref()?;
                                        Some(f64::from(p.read) / f64::from(p.total?))
                                    })
                                })
                                .role(Role::ProgressIndicator)
                                .aria_label(move || Some(words.message("Reading {0}", &[("0", source.get())])))
                                .aria_value(move || {
                                    progress.with(|progress| {
                                        progress.as_ref().map_or_else(String::new, |progress| {
                                            words.message(
                                                "{0} of {1} items read",
                                                &[
                                                    ("0", progress.read.to_string()),
                                                    ("1", format!("{}", progress.total.unwrap_or_default())),
                                                ],
                                            )
                                        })
                                    })
                                })
                            },
                        ))
                        .child(action(
                            "connect-first-source-cancel",
                            "Cancel",
                            on_cancel.clone(),
                            || true,
                        ))
                },
            ))
            .child(show(
                move || {
                    matches!(status.get(), FirstSourceStatus::Reading | FirstSourceStatus::Ready)
                        && question.get().is_empty()
                },
                move || {
                    let ask = on_ask.clone();
                    crate::observability::parts::col(4.0)
                        .child(show(
                            move || suggestions.with(Vec::is_empty),
                            || status_line(|| "Preparing questions…".to_owned()),
                        ))
                        .child(billing_rows(
                            move || ordered_ids(suggestions.get()),
                            move |id| {
                                let ask = ask.clone();
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                    .named("connect-first-source-question")
                                    .disabled(ask.is_none())
                                    .child(gui::text(id.clone()))
                                    .on_click(move |_| {
                                        if let Some(callback) = &ask {
                                            guard.run(|| callback(id.clone()));
                                        }
                                    })
                            },
                        ))
                        .child(skip_reading.is_some().then(|| {
                            action(
                                "connect-first-source-skip-question",
                                "Skip for now",
                                skip_reading.clone(),
                                || true,
                            )
                        }))
                },
            ))
            .child(show(
                move || !question.get().is_empty(),
                move || reading(move || question.get()).font_weight(600),
            ))
            .child(reading(move || answer.get()))
            .child(show(
                move || status.get() == FirstSourceStatus::Ready && !answer.get().is_empty(),
                || status_line(|| "Answer complete".to_owned()),
            ))
            .child(reading(move || citations.get().join(" · ")))
            .child(show(
                move || status.get() == FirstSourceStatus::Error,
                move || {
                    div()
                        .child(reading(move || error.get()).role(Role::Alert))
                        .child(action(
                            "connect-first-source-retry",
                            "Try again",
                            on_retry.clone(),
                            || true,
                        ))
                },
            ))
            .child(show(
                move || status.get() == FirstSourceStatus::Ready,
                move || {
                    action("connect-first-source-continue", "Continue", on_continue.clone(), || {
                        true
                    })
                },
            ))
    })
    .into_element()
}
