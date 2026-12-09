//! FAQ and live Ask surface composed from disclosures, Markdown and PromptInput.
use crate::composer::{PromptEditor, PromptInputProps, SubmitOn, prompt_input};
use crate::content::{MarkdownProps, markdown};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, each, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, FocusHandle, NamedKey, Registry, Role, Signal, TextField};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use shadcn::{CollapsibleOptions, collapsible};
use std::collections::BTreeSet;

use super::chatbot::{column, control, row};
use crate::evals::scores_parts::OnePress;

/// A resource associated with an answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FaqLink {
    /// Link name.
    pub label: String,
    /// Host-opened address.
    pub url: String,
}
/// An editorial answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FaqItem {
    /// Stable question id.
    pub id: String,
    /// Question heading.
    pub question: String,
    /// Markdown answer.
    pub answer: String,
    /// Related resources.
    pub links: Vec<FaqLink>,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaqAskStatus {
    /// Streaming.
    #[default]
    Streaming,
    /// Answered.
    Answered,
    /// Stopped.
    Stopped,
    /// Failed.
    Failed,
}
/// A question submitted to the host and its current answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FaqAsked {
    /// Stable request id.
    pub id: String,
    /// Submitted wording.
    pub question: String,
    /// Current lifecycle.
    pub status: FaqAskStatus,
    /// Markdown received so far.
    pub answer: Option<String>,
    /// Latest work, shown while streaming.
    pub activity: Option<String>,
    /// Related resources.
    pub links: Vec<FaqLink>,
    /// Actionable failure details.
    pub error: Option<String>,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaqLayout {
    /// Split.
    #[default]
    Split,
    /// Stacked.
    Stacked,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaqVariant {
    /// Lines.
    #[default]
    Lines,
    /// Cards.
    Cards,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaqSize {
    /// Md.
    #[default]
    Md,
    /// Sm.
    Sm,
    /// Lg.
    Lg,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaqType {
    /// Single.
    #[default]
    Single,
    /// Multiple.
    Multiple,
}
/// Strings for the Ask workflow and share controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaqLabels {
    /// Ask input.
    pub placeholder: String,
    /// Ask action.
    pub ask: String,
    /// Stop action.
    pub stop: String,
    /// Retry action.
    pub retry: String,
    /// Copy action.
    pub copy_link: String,
    /// Copied confirmation.
    pub copied: String,
    /// Stopped result.
    pub stopped: String,
    /// In-flight fallback.
    pub thinking: String,
    /// Suggested questions heading.
    pub suggestions: String,
}
impl Default for FaqLabels {
    fn default() -> Self {
        Self {
            placeholder: "Ask a question".into(),
            ask: "Ask".into(),
            stop: "Stop answering".into(),
            retry: "Retry".into(),
            copy_link: "Copy link".into(),
            copied: "Copied".into(),
            stopped: "Answer stopped".into(),
            thinking: "Finding an answer".into(),
            suggestions: "Suggested questions".into(),
        }
    }
}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct FaqProps {
    /// Items.
    pub items: Value<Vec<FaqItem>>,
    /// Title.
    pub title: Value<String>,
    /// Description.
    pub description: Value<String>,
    /// Heading level.
    pub heading_level: Value<usize>,
    /// Layout.
    pub layout: Value<FaqLayout>,
    /// Variant.
    pub variant: Value<FaqVariant>,
    /// Size.
    pub size: Value<FaqSize>,
    /// Numbered.
    pub numbered: Value<bool>,
    /// Kind.
    pub kind: Value<FaqType>,
    /// Value.
    pub value: Bind<Vec<String>>,
    /// Linkable.
    pub linkable: Value<bool>,
    /// Fragment.
    pub fragment: Value<Option<String>>,
    /// Page url.
    pub page_url: Value<String>,
    /// On open link.
    pub on_open_link: Option<Callback<String>>,
    /// On ask.
    pub on_ask: Option<Callback<String>>,
    /// Asked.
    pub asked: Value<Vec<FaqAsked>>,
    /// On stop.
    pub on_stop: Option<Callback<String>>,
    /// On retry.
    pub on_retry: Option<Callback<String>>,
    /// Question.
    pub question: Bind<String>,
    /// Suggest.
    pub suggest: Value<bool>,
    /// Disabled.
    pub disabled: Value<bool>,
    /// Labels.
    pub labels: FaqLabels,
}
impl Default for FaqProps {
    fn default() -> Self {
        Self {
            items: Value::Fixed(Vec::new()),
            title: Value::Fixed("Frequently asked questions".to_owned()),
            description: Value::Fixed("".to_owned()),
            heading_level: Value::Fixed(2),
            layout: Value::Fixed(FaqLayout::Split),
            variant: Value::Fixed(FaqVariant::Lines),
            size: Value::Fixed(FaqSize::Md),
            numbered: Value::Fixed(false),
            kind: Value::Fixed(FaqType::Single),
            value: Bind::default(),
            linkable: Value::Fixed(false),
            fragment: Value::Fixed(None),
            page_url: Value::Fixed("".to_owned()),
            on_open_link: None,
            on_ask: None,
            asked: Value::Fixed(Vec::new()),
            on_stop: None,
            on_retry: None,
            question: Bind::default(),
            suggest: Value::Fixed(true),
            disabled: Value::Fixed(false),
            labels: FaqLabels::default(),
        }
    }
}
impl FaqProps {
    setters!(value: Bind<Vec<String>>, question: Bind<String>, labels: FaqLabels);
    /// Bind items to a value or getter.
    #[must_use]
    pub fn items<M>(mut self, value: impl IntoValue<Vec<FaqItem>, M>) -> Self {
        self.items = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Bind description to a value or getter.
    #[must_use]
    pub fn description<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.description = value.into_value();
        self
    }

    /// Bind heading level to a value or getter.
    #[must_use]
    pub fn heading_level<M>(mut self, value: impl IntoValue<usize, M>) -> Self {
        self.heading_level = value.into_value();
        self
    }

    /// Bind layout to a value or getter.
    #[must_use]
    pub fn layout<M>(mut self, value: impl IntoValue<FaqLayout, M>) -> Self {
        self.layout = value.into_value();
        self
    }

    /// Bind variant to a value or getter.
    #[must_use]
    pub fn variant<M>(mut self, value: impl IntoValue<FaqVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Bind size to a value or getter.
    #[must_use]
    pub fn size<M>(mut self, value: impl IntoValue<FaqSize, M>) -> Self {
        self.size = value.into_value();
        self
    }

    /// Bind numbered to a value or getter.
    #[must_use]
    pub fn numbered<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.numbered = value.into_value();
        self
    }

    /// Bind kind to a value or getter.
    #[must_use]
    pub fn kind<M>(mut self, value: impl IntoValue<FaqType, M>) -> Self {
        self.kind = value.into_value();
        self
    }

    /// Bind linkable to a value or getter.
    #[must_use]
    pub fn linkable<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.linkable = value.into_value();
        self
    }

    /// Bind fragment to a value or getter.
    #[must_use]
    pub fn fragment<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.fragment = value.into_value();
        self
    }

    /// Bind page url to a value or getter.
    #[must_use]
    pub fn page_url<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.page_url = value.into_value();
        self
    }

    /// Register the open link handler.
    #[must_use]
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(Callback::from(f));
        self
    }

    /// Register the ask handler.
    #[must_use]
    pub fn on_ask(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_ask = Some(Callback::from(f));
        self
    }

    /// Bind asked to a value or getter.
    #[must_use]
    pub fn asked<M>(mut self, value: impl IntoValue<Vec<FaqAsked>, M>) -> Self {
        self.asked = value.into_value();
        self
    }

    /// Register the stop handler.
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_stop = Some(Callback::from(f));
        self
    }

    /// Register the retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::from(f));
        self
    }

    /// Bind suggest to a value or getter.
    #[must_use]
    pub fn suggest<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.suggest = value.into_value();
        self
    }

    /// Bind disabled to a value or getter.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }
}
impl FaqProps {
    /// Initial value when locally owned.
    pub fn default_value(mut self, value: Vec<String>) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Observe value changes.
    pub fn on_value_change(mut self, action: impl Into<Callback<Vec<String>>>) -> Self {
        self.value = self.value.on_change(action);
        self
    }
}
impl FaqProps {
    /// Initial question when locally owned.
    pub fn default_question(mut self, value: String) -> Self {
        self.question = self.question.with_default(value);
        self
    }
    /// Observe question changes.
    pub fn on_question_change(mut self, action: impl Into<Callback<String>>) -> Self {
        self.question = self.question.on_change(action);
        self
    }
}

fn links(entries: impl Fn() -> Vec<FaqLink> + 'static, open: Option<Callback<String>>) -> impl IntoElement {
    row(8.0).flex_wrap(true).child(each(
        move || {
            let mut seen = BTreeSet::new();
            entries().into_iter().filter(|v| seen.insert(v.url.clone())).collect()
        },
        |i| i.url.clone(),
        move |entry| {
            if let Some(f) = open.clone() {
                button(ButtonVariant::Link, ButtonSize::Sm)
                    .role(Role::Link)
                    .child(text_bound(move || entry.with_item(|link| link.label.clone())))
                    .on_click(move |_| {
                        f.call(entry.key());
                    })
                    .into_element()
            } else {
                text_bound(move || entry.with_item(|link| link.label.clone())).into_element()
            }
        },
    ))
}

/// A responsive FAQ with controlled disclosure state and one Ask gate.
pub fn faq(p: FaqProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let open = use_model(p.value.clone());
        let question = use_model(p.question.clone());
        let items = p.items.clone();
        let entries = Computed::new(move || {
            let mut seen = BTreeSet::new();
            read(&items)
                .into_iter()
                .filter(|v| seen.insert(v.id.clone()))
                .collect::<Vec<_>>()
        });
        let items_state = p.clone();
        let visible_open = Computed::new(move || {
            let mut seen = BTreeSet::new();
            let valid = entries.with(|v| v.iter().map(|i| i.id.clone()).collect::<BTreeSet<_>>());
            open.get()
                .unwrap_or_default()
                .into_iter()
                .filter(|id| valid.contains(id) && seen.insert(id.clone()))
                .take(if read(&items_state.kind) == FaqType::Single {
                    1
                } else {
                    usize::MAX
                })
                .collect::<Vec<_>>()
        });
        let fragment_props = p.clone();
        let deep_link = move || {
            if read(&fragment_props.linkable) {
                read(&fragment_props.fragment)
                    .as_deref()
                    .and_then(|x| x.strip_prefix("#faq-").or_else(|| x.strip_prefix("faq-")))
                    .filter(|id| entries.with(|v| v.iter().any(|i| i.id == *id)))
                    .map(str::to_owned)
            } else {
                None
            }
        };
        let links_on_mount = deep_link.clone();
        gui::on_mounted(move || {
            if let Some(id) = links_on_mount() {
                open.set(vec![id]);
            }
        });
        let _link = gui::watch(deep_link, move |id, _| {
            if let Some(id) = id {
                open.set(vec![id.clone()]);
            }
        });
        let focus = Registry::<(String, FocusHandle)>::new();
        let wide = Signal::new(false);
        let asked_source = p.asked.clone();
        let asked = Computed::new(move || {
            let mut ids = BTreeSet::new();
            read(&asked_source)
                .into_iter()
                .rev()
                .filter(|x| ids.insert(x.id.clone()))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
        });
        let pending = Computed::new(move || {
            asked.with(|rows| {
                rows.iter()
                    .rev()
                    .find(|a| a.status == FaqAskStatus::Streaming)
                    .map(|a| a.id.clone())
            })
        });
        let field = TextField::new("");
        gui::on_mounted(move || field.set_text(question.get_untracked().unwrap_or_default()));
        let _value = gui::watch(
            move || question.get(),
            move |q, _| {
                if let Some(q) = q {
                    if field.text() != *q {
                        field.set_text(q.clone());
                    }
                }
            },
        );
        let _draft = gui::watch(
            move || field.text(),
            move |q, _| {
                if question.get_untracked().as_ref() != Some(q) {
                    question.set(q.clone());
                }
            },
        );
        let waiting = Signal::new(false);
        let _accepted = gui::watch(
            move || asked.with(|rows| rows.iter().map(|x| (x.id.clone(), x.status)).collect::<Vec<_>>()),
            move |_, _| waiting.set(false),
        );
        let ask_props = p.clone();
        let send = move |value: String| {
            if read(&ask_props.disabled)
                || value.trim().is_empty()
                || pending.get_untracked().is_some()
                || waiting.get_untracked()
                || field.edit.with_untracked(|edit| edit.preedit().is_some())
            {
                return;
            }
            if let Some(f) = &ask_props.on_ask {
                waiting.set(true);
                if f.call(value).is_some() {
                    if !question.is_controlled() {
                        field.set_text("");
                    }
                } else {
                    waiting.set(false);
                }
            }
        };
        let stop_props = p.clone();
        let stop_guard = OnePress::new(move || pending.get());
        let stop = move || {
            if let Some((id, f)) = pending.get_untracked().zip(stop_props.on_stop.as_ref()) {
                if stop_guard.take() {
                    f.call(id);
                }
            }
        };
        let answer_guard = OnePress::new(|| ());
        let (heading, items, ask, history, show_asked, layout) =
            (p.clone(), p.clone(), p.clone(), p.clone(), p.clone(), p.layout.clone());
        let qsend = send.clone();
        let question_stop = stop.clone();
        let kstop = stop.clone();
        let submit_display = ask.labels.ask.clone();
        let stop_display = ask.labels.stop.clone();
        let pending_stop = ask.on_stop.is_some();
        let allowed = ask.disabled.clone();
        let ready = ask.disabled.clone();
        let placeholder = ask.labels.placeholder.clone();
        let title = heading.title.clone();
        let desc = heading.description.clone();
        let header = column(6.0)
            .flex_grow(1.0)
            .child(
                text_bound(move || read(&title))
                    .named("faq-title")
                    .role(Role::Heading)
                    .aria_level(move || read(&heading.heading_level).clamp(1, 6))
                    .text_size(28.0)
                    .font_weight(600),
            )
            .child(text_bound(move || read(&desc)).text_color(move || c.get().fg_muted));
        let questions = column(2.0).named("faq-questions").flex_grow(2.0).child(each(
            move || entries.get(),
            |i| i.id.clone(),
            move |entry| {
                let (policy, style, level, words) =
                    (items.clone(), items.clone(), items.heading_level.clone(), items.clone());
                let k = entry.key();
                let handle = FocusHandle::new();
                focus.register((k.clone(), handle));
                let state_key = k.clone();
                let expanded =
                    Bind::value(move || visible_open.with(|x| x.contains(&state_key))).on_change(move |on| {
                        let mut keys = visible_open.get_untracked();
                        if on {
                            if read(&policy.kind) == FaqType::Single {
                                keys.clear();
                            }
                            if !keys.contains(&k) {
                                keys.push(k.clone());
                            }
                        } else {
                            keys.retain(|id| id != &k);
                        }
                        open.set(keys);
                    });
                let href = words.clone();
                let share = words.clone();
                let open_link = words.on_open_link.clone();
                let copy = crate::hooks::use_copy();
                let focus_key = entry.key();
                collapsible(expanded, CollapsibleOptions::default(), move |cx| {
                    let style = style.clone();
                    let trigger_style = style.clone();
                    let fill_style = style.clone();
                    let label = words.clone();
                    let href = href.clone();
                    let share = share.clone();
                    let active = focus_key.clone();
                    let link_callback = open_link.clone();
                    let answer = MarkdownProps::default()
                        .text(move || entry.with_item(|e| e.answer.clone()))
                        .announce(false)
                        .on_link(link_callback.clone());
                    column(0.0)
                        .padding_x(10.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || {
                            if read(&style.variant) == FaqVariant::Cards {
                                c.get().radius.lg
                            } else {
                                0.0
                            }
                        })
                        .background(move || (read(&fill_style.variant) == FaqVariant::Cards).then(|| c.get().card))
                        .child(
                            cx.column([
                                cx.trigger_in(
                                    button(ButtonVariant::Ghost, ButtonSize::Default)
                                        .into_div()
                                        .named("faq-question")
                                        .track_focus(handle)
                                        .height(move || match read(&trigger_style.size) {
                                            FaqSize::Sm => 36.0,
                                            FaqSize::Md => 44.0,
                                            FaqSize::Lg => 52.0,
                                        })
                                        .on_key_down(move |e| {
                                            let ids = entries
                                                .with_untracked(|v| v.iter().map(|i| i.id.clone()).collect::<Vec<_>>());
                                            let Some(at) = ids.iter().position(|i| i == &active) else {
                                                return false;
                                            };
                                            let next = if e.is(NamedKey::ArrowUp) {
                                                (at + ids.len() - 1) % ids.len()
                                            } else if e.is(NamedKey::ArrowDown) {
                                                (at + 1) % ids.len()
                                            } else if e.is(NamedKey::Home) {
                                                0
                                            } else if e.is(NamedKey::End) {
                                                ids.len() - 1
                                            } else {
                                                return false;
                                            };
                                            if let Some(id) = ids.get(next) {
                                                if let Some(handle) = focus
                                                    .with_untracked(|mut it| it.find(|(k, _)| k == id).map(|(_, h)| *h))
                                                {
                                                    handle.focus();
                                                }
                                            }
                                            true
                                        })
                                        .child(text_bound(move || {
                                            if read(&label.numbered) {
                                                format!(
                                                    "{:02}  {}",
                                                    entry.index() + 1,
                                                    entry.with_item(|e| e.question.clone())
                                                )
                                            } else {
                                                entry.with_item(|e| e.question.clone())
                                            }
                                        })),
                                    {
                                        let level = level.clone();
                                        move |d| {
                                            div()
                                                .role(Role::Heading)
                                                .aria_level(move || read(&level).clamp(1, 5) + 1)
                                                .child(d)
                                        }
                                    },
                                ),
                                cx.content(
                                    column(8.0)
                                        .named("faq-answer")
                                        .padding(10.0)
                                        .animation(crate::motion::fade_in(0.2))
                                        .child(markdown(answer))
                                        .child(links(move || entry.with_item(|e| e.links.clone()), link_callback))
                                        .child(show(
                                            move || read(&href.linkable),
                                            move || {
                                                let share = share.clone();
                                                let caption = share.labels.clone();
                                                button(ButtonVariant::Ghost, ButtonSize::Xs)
                                                    .named("faq-copy-link")
                                                    .child(text_bound(move || {
                                                        if copy.copied() {
                                                            caption.copied.clone()
                                                        } else {
                                                            caption.copy_link.clone()
                                                        }
                                                    }))
                                                    .on_click(move |_| {
                                                        let url = read(&share.page_url);
                                                        let base = url.split('#').next().unwrap_or_default();
                                                        copy.copy(format!("{base}#faq-{}", entry.key()));
                                                    })
                                            },
                                        )),
                                ),
                            ]),
                        )
                })
            },
        ));
        let conversation = column(10.0)
            .flex_grow(2.0)
            .child(show(
                move || asked.with(|a| !a.is_empty()),
                move || {
                    let history = history.clone();
                    column(10.0).named("faq-asked").child(each(
                        move || asked.get(),
                        |a| a.id.clone(),
                        move |entry| {
                            let p = history.clone();
                            let labels = p.labels.clone();
                            let stage = move || entry.with_item(|v| v.status);
                            let details = p.on_open_link.clone();
                            let old = p.on_retry.clone();
                            let error_copy = p.labels.clone();
                            let retry_label = p.labels.retry.clone();
                            column(6.0)
                                .named("faq-asked-answer")
                                .aria_busy(move || stage() == FaqAskStatus::Streaming)
                                .padding(10.0)
                                .radius(move || c.get().radius.lg)
                                .background(move || Some(c.get().card))
                                .child(text_bound(move || entry.with_item(|a| a.question.clone())).font_weight(600))
                                .child(markdown(
                                    MarkdownProps::default()
                                        .text(move || entry.with_item(|a| a.answer.clone().unwrap_or_default()))
                                        .streaming(move || stage() == FaqAskStatus::Streaming)
                                        .announce(false)
                                        .on_link(details.clone()),
                                ))
                                .child(links(move || entry.with_item(|a| a.links.clone()), details))
                                .child(dynamic_view(stage, move |status| match status {
                                    FaqAskStatus::Streaming => text_bound({
                                        let labels = labels.clone();
                                        move || {
                                            entry.with_item(|a| {
                                                a.activity.clone().unwrap_or_else(|| labels.thinking.clone())
                                            })
                                        }
                                    })
                                    .into_element(),
                                    FaqAskStatus::Answered => {
                                        crate::conversation::parts::announcer("faq-answer-announcement", move || {
                                            entry.with_item(|a| a.answer.clone().unwrap_or_default())
                                        })
                                        .into_element()
                                    }
                                    FaqAskStatus::Stopped | FaqAskStatus::Failed => {
                                        let copy = error_copy.clone();
                                        let retry = old.clone();
                                        let failed = *status == FaqAskStatus::Failed;
                                        column(6.0)
                                            .child(text_bound(move || {
                                                if failed {
                                                    entry.with_item(|a| {
                                                        a.error
                                                            .clone()
                                                            .unwrap_or_else(|| "The answer failed. Try again.".into())
                                                    })
                                                } else {
                                                    copy.stopped.clone()
                                                }
                                            }))
                                            .when_some(retry, |d, f| {
                                                d.child(control("faq-retry", retry_label.clone(), move || {
                                                    answer_guard.run(|| {
                                                        f.call(entry.key());
                                                    })
                                                }))
                                            })
                                            .into_element()
                                    }
                                }))
                        },
                    ))
                },
            ))
            .child(
                div()
                    .display(move || {
                        if read(&show_asked.suggest) || show_asked.on_ask.is_none() {
                            Display::Flex
                        } else {
                            Display::None
                        }
                    })
                    .flex_direction(FlexDirection::Column)
                    .child(questions),
            )
            .when(ask.on_ask.is_some(), |d| {
                let prompt = prompt_input(
                    PromptInputProps::default()
                        .label(ask.labels.ask.clone())
                        .placeholder(move || read(&placeholder))
                        .submit_on(SubmitOn::Enter)
                        .disabled(move || read(&allowed))
                        .clear_on_submit(false)
                        .ready(move || !read(&ready) && !waiting.get() && pending.get().is_none())
                        .on_submit(move |v| qsend(v.text)),
                )
                .editor(PromptEditor::default().field(field).keys(move |_, e| {
                    if e.is(NamedKey::Escape) && pending_stop && pending.get_untracked().is_some() {
                        kstop();
                        true
                    } else {
                        false
                    }
                }))
                .tools(div)
                .actions(move || {
                    let Some(input) = crate::composer::use_prompt_input() else {
                        return Element::Empty;
                    };
                    let label = submit_display.clone();
                    let stop_name = stop_display.clone();
                    let stop = question_stop.clone();
                    dynamic_view(
                        move || pending.get().is_some(),
                        move |busy| {
                            if *busy {
                                if pending_stop {
                                    control("faq-stop", stop_name.clone(), stop.clone()).into_element()
                                } else {
                                    text("Answering").into_element()
                                }
                            } else {
                                let ready = input.clone();
                                let submit = input.clone();
                                button(ButtonVariant::Default, ButtonSize::Sm)
                                    .named("faq-ask")
                                    .disabled(move || !ready.can_submit())
                                    .child(text(label.clone()))
                                    .on_click(move |_| {
                                        submit.submit();
                                    })
                                    .into_element()
                            }
                        },
                    )
                    .into_element()
                });
                d.child(prompt)
            });
        div()
            .named("faq")
            .display(Display::Flex)
            .gap(18.0)
            .flex_direction(move || {
                if wide.get() && read(&layout) == FaqLayout::Split {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                }
            })
            .on_measured(move |gui::Placed { bounds: b, .. }| wide.set(b.width >= 720.0))
            .child(header)
            .child(conversation)
    })
    .into_element()
}
