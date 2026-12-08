//! What's new.

use super::capability_card::{BillingLabels, BillingLocale, card, provide_billing_text, reading, status_line};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, FocusHandle, ImageSource, NamedKey, Role, Signal, div};
use std::rc::Rc;
/// An announcement shown in the update tour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WhatsNewItem {
    /// Heading of the announcement.
    pub title: String,
    /// Body text of the announcement.
    pub body: String,
    /// Optional image and alternative text for the announcement.
    pub media: Option<WhatsNewMedia>,
    /// Optional action offered for the announcement.
    pub action: Option<WhatsNewAction>,
}

/// A release image or a poster supplied for a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct WhatsNewMedia {
    /// Image shown with the announcement.
    pub image: ImageSource,
    /// Accessible description of the image.
    pub alt: String,
}

/// Images compare as the same pixels (shared), so equality is reflexive; the view keys on the media.
impl Eq for WhatsNewMedia {}

/// An action displayed on a release item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WhatsNewAction {
    /// Label shown on the action button.
    pub label: String,
    /// Identifier passed to the action callback.
    pub id: String,
}

/// Inputs and application actions for what's new.
#[non_exhaustive]
#[derive(Clone)]
pub struct WhatsNewProps {
    labels: BillingLabels,
    locale: BillingLocale,
    items: Value<Vec<WhatsNewItem>>,
    open: Value<Option<bool>>,
    default_open: bool,
    index: Value<Option<usize>>,
    default_index: usize,
    storage_key: Value<Option<String>>,
    back_label: Value<String>,
    next_label: Value<String>,
    done_label: Value<String>,
    version: Value<String>,
    auto: Value<bool>,
    stack: Value<bool>,
    rtl: Value<bool>,
    seen_version: Value<Option<String>>,
    on_open_change: Option<Rc<dyn Fn(bool)>>,
    on_index_change: Option<Rc<dyn Fn(usize)>>,
    on_seen: Option<Rc<dyn Fn(String, String)>>,
    on_action: Option<Rc<dyn Fn(String)>>,
}

impl Default for WhatsNewProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            items: Value::Fixed(Vec::new()),
            open: Value::Fixed(None),
            default_open: true,
            index: Value::Fixed(None),
            default_index: 0,
            storage_key: Value::Fixed(None),
            back_label: Value::Fixed("Back".to_owned()),
            next_label: Value::Fixed("Next".to_owned()),
            done_label: Value::Fixed("Got it".to_owned()),
            version: Value::Fixed("".to_owned()),
            auto: Value::Fixed(true),
            stack: Value::Fixed(true),
            rtl: Value::Fixed(false),
            seen_version: Value::Fixed(None),
            on_open_change: None,
            on_index_change: None,
            on_seen: None,
            on_action: None,
        }
    }
}

impl WhatsNewProps {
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

    /// Handles a release action by its id.
    #[must_use]
    pub fn on_action(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    /// Sets the items.
    #[must_use]
    pub fn items<M>(mut self, value: impl IntoValue<Vec<WhatsNewItem>, M>) -> Self {
        self.items = value.into_value();
        self
    }

    /// Sets the open.
    #[must_use]
    pub fn open<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.open = value.into_value();
        self
    }

    /// Sets the default open.
    #[must_use]
    pub fn default_open(mut self, value: bool) -> Self {
        self.default_open = value;
        self
    }

    /// Sets the index.
    #[must_use]
    pub fn index<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.index = value.into_value();
        self
    }

    /// Sets the default index.
    #[must_use]
    pub fn default_index(mut self, value: usize) -> Self {
        self.default_index = value;
        self
    }

    /// Sets the storage key.
    #[must_use]
    pub fn storage_key<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.storage_key = value.into_value();
        self
    }

    /// Sets the back label.
    #[must_use]
    pub fn back_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.back_label = value.into_value();
        self
    }

    /// Sets the next label.
    #[must_use]
    pub fn next_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.next_label = value.into_value();
        self
    }

    /// Sets the done label.
    #[must_use]
    pub fn done_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.done_label = value.into_value();
        self
    }

    /// Sets the version.
    #[must_use]
    pub fn version<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.version = value.into_value();
        self
    }

    /// Sets the auto.
    #[must_use]
    pub fn auto<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.auto = value.into_value();
        self
    }

    /// Sets the stack.
    #[must_use]
    pub fn stack<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.stack = value.into_value();
        self
    }

    /// Sets the rtl.
    #[must_use]
    pub fn rtl<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.rtl = value.into_value();
        self
    }

    /// Sets the seen version.
    #[must_use]
    pub fn seen_version<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.seen_version = value.into_value();
        self
    }

    /// Registers the on open change handler.
    #[must_use]
    pub fn on_open_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on index change handler.
    #[must_use]
    pub fn on_index_change(mut self, handler: impl Fn(usize) + 'static) -> Self {
        self.on_index_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on seen handler.
    #[must_use]
    pub fn on_seen(mut self, handler: impl Fn(String, String) + 'static) -> Self {
        self.on_seen = Some(Rc::new(handler));
        self
    }
}

/// Mounts what's new.
#[must_use]
pub fn whats_new(props: WhatsNewProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let items = Computed::new(move || crate::read(&props.items));
        let open = Computed::new(move || crate::read(&props.open));
        let default_open = props.default_open;
        let index = Computed::new(move || crate::read(&props.index));
        let default_index = props.default_index;
        let storage_key = Computed::new(move || crate::read(&props.storage_key));
        let back_label = Computed::new(move || crate::read(&props.back_label));
        let next_label = Computed::new(move || crate::read(&props.next_label));
        let done_label = Computed::new(move || crate::read(&props.done_label));
        let version = Computed::new(move || crate::read(&props.version));
        let auto = Computed::new(move || crate::read(&props.auto));
        let stack = Computed::new(move || crate::read(&props.stack));
        let rtl = Computed::new(move || crate::read(&props.rtl));
        let seen_version = Computed::new(move || crate::read(&props.seen_version));
        let on_open_change = props.on_open_change;
        let on_index_change = props.on_index_change;
        let on_seen = props.on_seen;
        let on_action = props.on_action;
        let dismissed = Signal::new(None::<String>);
        let local_index = Signal::new(default_index);
        let visible = move || {
            open.get().unwrap_or_else(|| {
                let version = version.get();
                default_open
                    && auto.get()
                    && dismissed.get().as_ref() != Some(&version)
                    && (version.is_empty() || seen_version.get().as_ref() != Some(&version))
            })
        };
        let current = move || {
            index
                .get()
                .unwrap_or_else(|| local_index.get())
                .min(items.with(Vec::len).saturating_sub(1))
        };
        let entry = Computed::new(move || items.with(|rows| rows.get(current()).cloned()));
        let media = move || entry.with(|entry| entry.as_ref().and_then(|entry| entry.media.clone()));
        let _reset_page = gui::watch(move || version.get(), move |_, _| local_index.set(default_index));
        let is_last = move || current().saturating_add(1) >= items.with(Vec::len);
        let set_page = Rc::new(move |next| {
            if index.get().is_none() {
                local_index.set(next);
            }
            if let Some(handler) = &on_index_change {
                handler(next);
            }
        });
        let guard = crate::evals::scores_parts::OnePress::new(visible);
        let close = Rc::new(move |complete| {
            if !visible() || !guard.take() {
                return;
            }
            if open.get().is_none() {
                dismissed.set(Some(version.get()));
            }
            if let Some(handler) = &on_open_change {
                handler(false);
            }
            if complete && let (Some(key), Some(handler)) = (storage_key.get(), &on_seen) {
                handler(key, version.get());
            }
        });
        card("whats-new").child(show(
            move || visible() && entry.get().is_some(),
            move || {
                let back = set_page.clone();
                let forward = set_page.clone();
                let keyboard = set_page.clone();
                let done = close.clone();
                let escape = close.clone();
                let on_action = on_action.clone();
                let focus = FocusHandle::new();
                let previous_focus = gui::untrack(gui::focus::focused);
                gui::component::on_mounted(move || focus.focus());
                gui::component::on_unmounted(move || {
                    if focus.is_focused() || gui::focus::focused().is_none() {
                        gui::focus::set_focus(previous_focus, false);
                    }
                });
                let theme = crate::theme::use_chatcn();
                let remaining = move || items.with(Vec::len).saturating_sub(current().saturating_add(1));
                let sheet = move |depth: f32| {
                    div()
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .height(30.0)
                        .left(depth)
                        .right(depth)
                        .bottom(0.0)
                        .radius(move || theme.get().radius.lg)
                        .background(move || theme.get().inset)
                        .border(1.0)
                        .border_color(move || theme.get().border)
                        .exit_animation(crate::motion::exit(0.28))
                };
                div()
                    .position(Position::Relative)
                    .padding_bottom(move || {
                        if stack.get() && remaining() > 1 {
                            12.0
                        } else if stack.get() && remaining() > 0 {
                            6.0
                        } else {
                            0.0
                        }
                    })
                    .child(show(move || stack.get() && remaining() > 1, move || sheet(14.0)))
                    .child(show(
                        move || stack.get() && remaining() > 0,
                        move || sheet(7.0).bottom(5.0),
                    ))
                    .child(
                        card("whats-new-note")
                            .position(Position::Relative)
                            .role(Role::Dialog)
                            .aria_label(move || Some(words.message("What's new · {0}", &[("0", version.get())])))
                            .on_key_down(move |event| {
                                let right = event.is(NamedKey::ArrowRight);
                                let left = event.is(NamedKey::ArrowLeft);
                                if event.is(NamedKey::Escape) {
                                    escape(false);
                                } else if right || left {
                                    if right != rtl.get() {
                                        if !is_last() {
                                            keyboard(current().saturating_add(1));
                                        }
                                    } else if current() > 0 {
                                        keyboard(current().saturating_sub(1));
                                    }
                                } else {
                                    return false;
                                }
                                true
                            })
                            .child(reading(move || version.get()))
                            .child(
                                status_line(move || {
                                    words.message(
                                        "{0} of {1}",
                                        &[
                                            ("0", format!("{}", current().saturating_add(1))),
                                            ("1", format!("{}", items.with(Vec::len))),
                                        ],
                                    )
                                })
                                .role(Role::Image),
                            )
                            .child(
                                reading(move || {
                                    entry.with(|entry| {
                                        entry.as_ref().map_or_else(String::new, |entry| entry.title.clone())
                                    })
                                })
                                .font_weight(600),
                            )
                            .child(reading(move || {
                                entry.with(|entry| entry.as_ref().map_or_else(String::new, |entry| entry.body.clone()))
                            }))
                            .child(gui::component::dynamic_view(media, |media| {
                                media.clone().map(|media| {
                                    gui::image(media.image)
                                        .role(Role::Image)
                                        .aria_label(Some(media.alt))
                                        .width(pct(100.0))
                                        .height(132.0)
                                        .animation(crate::motion::enter(0.22))
                                })
                            }))
                            .child(show(
                                move || entry.with(|entry| entry.as_ref().is_some_and(|entry| entry.action.is_some())),
                                move || {
                                    let callback = on_action.clone();
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .disabled(callback.is_none())
                                        .on_click(move |_| {
                                            if let (Some(handler), Some(action)) = (
                                                &callback,
                                                entry.with(|entry| {
                                                    entry.as_ref().and_then(|entry| entry.action.clone())
                                                }),
                                            ) {
                                                handler(action.id);
                                            }
                                        })
                                        .child(reading(move || {
                                            entry.with(|entry| {
                                                entry
                                                    .as_ref()
                                                    .and_then(|entry| entry.action.as_ref())
                                                    .map_or_else(String::new, |action| action.label.clone())
                                            })
                                        }))
                                },
                            ))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                    .named("whats-new-back")
                                    .disabled(move || current() == 0)
                                    .on_click(move |_| back(current().saturating_sub(1)))
                                    .child(reading(move || back_label.get())),
                            )
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                                    .named("whats-new-next")
                                    .track_focus(focus)
                                    .on_click(move |_| {
                                        if is_last() {
                                            done(true);
                                        } else {
                                            forward(current().saturating_add(1));
                                        }
                                    })
                                    .child(reading(
                                        move || if is_last() { done_label.get() } else { next_label.get() },
                                    )),
                            ),
                    )
            },
        ))
    })
    .into_element()
}
