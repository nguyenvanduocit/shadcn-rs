//! A support assistant mounted inside a live site frame.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Div, Element, NamedKey, Role, Signal, div, text, text_bound};
use std::time::Duration;

/// Configuration for SiteWidget.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SiteWidgetProps {
    /// The assistant.
    pub assistant: String,
    /// The initials.
    pub initials: String,
    /// The site.
    pub site: Option<FrameSlot>,
    /// The chrome.
    pub chrome: FrameChrome,
    /// The address.
    pub address: String,
    /// The open.
    pub open: Bind<bool>,
    /// The nudge.
    pub nudge: Option<String>,
    /// The nudge after.
    pub nudge_after: Duration,
    /// The chips.
    pub chips: Vec<String>,
    /// The on chip.
    pub on_chip: Option<Callback<String>>,
    /// The composer.
    pub composer: FrameComposer,
    /// The on send.
    pub on_send: Option<Callback<String>>,
    /// The placeholder.
    pub placeholder: String,
    /// The welcome.
    pub welcome: bool,
    /// The intro.
    pub intro: String,
    /// The stamp.
    pub stamp: String,
    /// The frame.
    pub frame: FrameOptions,
}
impl Default for SiteWidgetProps {
    fn default() -> Self {
        Self {
            assistant: "Wren".into(),
            initials: "W".into(),
            site: Default::default(),
            chrome: Default::default(),
            address: "support.example".into(),
            open: Default::default(),
            nudge: Default::default(),
            nudge_after: Duration::from_millis(800),
            chips: Default::default(),
            on_chip: Default::default(),
            composer: Default::default(),
            on_send: Default::default(),
            placeholder: "Ask a question…".into(),
            welcome: Default::default(),
            intro: Default::default(),
            stamp: "Today".into(),
            frame: FrameOptions::desktop(1280.0, 800.0),
        }
    }
}
impl SiteWidgetProps {
    setters!(assistant: String, initials: String, site: Option<FrameSlot>, chrome: FrameChrome, address: String, open: Bind<bool>, nudge: Option<String>, nudge_after: Duration, chips: Vec<String>, on_chip: Option<Callback<String>>, composer: FrameComposer, on_send: Option<Callback<String>>, placeholder: String, welcome: bool, intro: String, stamp: String, frame: FrameOptions);
}

/// A visitor, assistant or human teammate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetAuthor {
    /// Visitor.
    User,
    /// Automated assistant.
    #[default]
    Assistant,
    /// Human teammate.
    Person,
}
/// Link metadata shown below a reply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WidgetSource {
    /// Link title.
    pub title: String,
    /// Link destination.
    pub href: String,
}

/// A bounded reply bubble with delayed pending feedback.
pub fn widget_message(
    from: WidgetAuthor,
    author: impl Into<String>,
    pending: impl Fn() -> bool + Clone + 'static,
    content: impl IntoElement,
) -> Element {
    let content = content.into_element();
    let author = author.into();
    component(move || {
        let c = use_chatcn();
        let busy = pending.clone();
        let wait = crate::conversation::thinking_indicator(
            crate::conversation::ThinkingIndicatorProps::default().active(pending),
        );
        col(5.0)
            .role(Role::Article)
            .aria_label(author)
            .align_self(if from == WidgetAuthor::User {
                Align::End
            } else {
                Align::Start
            })
            .max_width(pct(90.0))
            .padding(8.0)
            .radius(move || c.get().radius.lg)
            .background(move || {
                if from == WidgetAuthor::User {
                    c.get().fill_active
                } else {
                    c.get().inset
                }
            })
            .child(wait)
            .child(show(move || !busy(), move || content.clone()))
    })
    .into_element()
}

/// Sources associated with a widget reply. The app handles link activation.
pub fn widget_sources(sources: Vec<WidgetSource>, open: impl Fn(String) + Clone + 'static) -> Div {
    col(4.0)
        .role(Role::List)
        .aria_label("Sources")
        .children(sources.into_iter().map(|s| {
            let open = open.clone();
            div()
                .role(Role::Link)
                .focusable()
                .on_click(move |_| open(s.href.clone()))
                .child(text(s.title))
        }))
}
/// A horizontal strip of suggested next actions.
pub fn widget_chips(labels: Vec<String>, select: impl Fn(String) + Clone + 'static) -> Div {
    row(6.0)
        .overflow(Overflow::Scroll)
        .children(labels.into_iter().map(|label| {
            let copy = label.clone();
            let select = select.clone();
            button(
                "site-widget-chip",
                move || label.clone(),
                || false,
                move || select(copy.clone()),
            )
        }))
}
/// An inline status when a human joins the conversation.
pub fn widget_handoff(initials: impl Into<String>, name: impl Into<String>) -> Div {
    let name = name.into();
    row(8.0)
        .role(Role::Status)
        .justify_content(Justify::Center)
        .child(text(initials))
        .child(text(format!("{name} joined")))
}

/// Wrap a support conversation in a host page and its accessible launcher.
pub fn site_widget<M>(props: impl IntoValue<SiteWidgetProps, M>, messages: impl IntoElement) -> Element {
    let props = props.into_value();
    let messages = messages.into_element();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let open = use_model(initial.open);
        let is_open = move || open.get().unwrap_or(false);
        let launcher = gui::FocusHandle::new();
        let dialog = gui::FocusHandle::new();
        let owner = gui::Owner::current();
        let nudge = Signal::new(false);
        let dismissed = Signal::new(gui::untrack(is_open));
        let own_timer = std::rc::Rc::new(std::cell::Cell::new(None));
        let cancel = own_timer.clone();
        gui::on_unmounted(move || {
            if let Some(id) = cancel.take() {
                gui::clock::cancel(id);
            }
        });
        let _nudge = gui::Effect::new(move || {
            let visible = !is_open() && !dismissed.get() && data.with(|p| p.nudge.is_some());
            let delay = data.with(|p| p.nudge_after);
            if let Some(id) = own_timer.take() {
                gui::clock::cancel(id);
            }
            nudge.set(false);
            if visible {
                own_timer.set(Some(gui::clock::after(delay, move || nudge.set(true))));
            }
        });
        let _opened = gui::watch(is_open, move |open, _| {
            if *open {
                dismissed.set(true);
            }
        });
        let user_open = Signal::new(false);
        let activate = move || {
            user_open.set(true);
            dismissed.set(true);
            open.set(true);
        };
        let close = move || {
            open.set(false);
            if user_open.get_untracked()
                && let Some(owner) = owner
            {
                owner.after_layout(move || launcher.focus());
            }
            user_open.set(false);
        };
        let c = use_chatcn();
        let sheet = move || data.with(|p| p.frame.viewport.width < 640.0);
        frame_viewport(
            move || data.with(|p| p.frame),
            col(0.0)
                .named("site-widget")
                .position(Position::Relative)
                .size(pct(100.0))
                .child(chrome(
                    move || data.with(|p| p.chrome),
                    move || data.with(|p| p.address.clone()),
                ))
                .child(show(
                    move || data.with(|p| p.site.is_none()),
                    move || {
                        col(16.0)
                            .padding(40.0)
                            .child(text("Support center").text_size(32.0).font_weight(600))
                            .child(muted(|| "Find answers, explore guides, or ask the assistant.".into()))
                            .children(
                                (0_u16..3).map(|i| shadcn::skeleton().height(36.0).width(220.0 + f32::from(i) * 30.0)),
                            )
                    },
                ))
                .child(slot(move || data.with(|p| p.site.clone())))
                .child(show(
                    move || !is_open(),
                    move || {
                        col(8.0)
                            .position(Position::Absolute)
                            .right(20.0)
                            .bottom(20.0)
                            .align_items(Align::End)
                            .child(show(
                                move || nudge.get() && !dismissed.get(),
                                move || {
                                    row(5.0)
                                        .child(button(
                                            "site-widget-nudge",
                                            move || data.with(|p| p.nudge.clone().unwrap_or_default()),
                                            || false,
                                            activate,
                                        ))
                                        .child(button(
                                            "site-widget-dismiss",
                                            || "Dismiss".into(),
                                            || false,
                                            move || dismissed.set(true),
                                        ))
                                },
                            ))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Lg)
                                    .named("site-widget-launcher")
                                    .track_focus(launcher)
                                    .aria_expanded(Some(false))
                                    .aria_label(move || Some(format!("Open {}", data.with(|p| p.assistant.clone()))))
                                    .on_click(move |_| activate())
                                    .child(text_bound(move || data.with(|p| p.initials.clone()))),
                            )
                    },
                ))
                .child(show(is_open, move || {
                    let messages = messages.clone();
                    gui::on_mounted(move || {
                        if user_open.get_untracked() {
                            dialog.focus();
                        }
                    });
                    let layer = gui::Layer::new()
                        .modal(gui::untrack(|| sheet() && user_open.get()))
                        .dismiss(gui::DismissPolicy::NONE.escape(true))
                        .focus_scope(
                            gui::FocusScope::new()
                                .trapped(gui::untrack(|| sheet() && user_open.get()))
                                .auto_focus(gui::AutoFocus::Keep)
                                .restore(false),
                        )
                        .on_dismiss(move |_| {
                            close();
                            gui::Dismiss::Close
                        });
                    gui::deferred_at(
                        gui::Positioning::InFlow,
                        panel(9.0)
                            .named("site-widget-dialog")
                            .layer(layer)
                            .role(Role::Dialog)
                            .focusable()
                            .track_focus(dialog)
                            .aria_label(move || Some(data.with(|p| p.assistant.clone())))
                            .position(Position::Absolute)
                            .right(move || if sheet() { 0.0 } else { 20.0 })
                            .bottom(move || if sheet() { 0.0 } else { 20.0 })
                            .width(move || {
                                if sheet() {
                                    Length::Fraction(1.0)
                                } else {
                                    Length::Px(374.0)
                                }
                            })
                            .height(move || {
                                if sheet() {
                                    Length::Fraction(1.0)
                                } else {
                                    Length::Px(520.0)
                                }
                            })
                            .animation(crate::motion::enter(0.18))
                            .exit_animation(crate::motion::exit(0.135))
                            .on_key_down(move |ev| {
                                if ev.is(NamedKey::Escape) {
                                    close();
                                    true
                                } else {
                                    false
                                }
                            })
                            .child(
                                row(8.0)
                                    .justify_content(Justify::Between)
                                    .child(text_bound(move || data.with(|p| p.assistant.clone())).font_weight(600))
                                    .child(button("site-widget-close", || "Close".into(), || false, close)),
                            )
                            .child(
                                col(8.0)
                                    .role(Role::Log)
                                    .aria_live(gui::Live::Polite)
                                    .min_height(0.0)
                                    .flex_grow(1.0)
                                    .overflow(Overflow::Scroll)
                                    .background(move || c.get().bg)
                                    .child(show(
                                        move || data.with(|p| p.welcome),
                                        move || {
                                            col(5.0)
                                                .child(text_bound(move || data.with(|p| p.intro.clone())))
                                                .child(muted(move || data.with(|p| p.stamp.clone())))
                                        },
                                    ))
                                    .child(messages),
                            )
                            .child(gui::component::dynamic_view(
                                move || data.with(|p| p.chips.clone()),
                                move |labels| {
                                    widget_chips(labels.clone(), move |label| {
                                        if let Some(cb) = latest.now(|p| p.on_chip.clone()) {
                                            cb.call(label);
                                        }
                                    })
                                },
                            ))
                            .child(composer(
                                "site-widget-input",
                                move || data.with(|p| p.composer),
                                move || data.with(|p| p.placeholder.clone()),
                                move || latest.now(|p| p.on_send.clone()),
                                false,
                            )),
                    )
                })),
        )
    })
    .into_element()
}
