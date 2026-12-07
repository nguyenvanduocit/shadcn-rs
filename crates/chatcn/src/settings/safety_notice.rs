//! Safety-notice.
use super::parts::{action, button_label, card, heading, quiet, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal};
/// What kind of notice it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SafetyNoticeKind {
    /// The assistant declined the request.
    #[default]
    Refusal,
    /// A caution about the answer.
    Warning,
    /// Content hidden until the user reveals it.
    Sensitive,
    /// A standing note (not advice).
    Disclaimer,
}
/// Something the user can do instead.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct SafetyAlternative {
    /// Its words.
    pub label: String,
    /// The prompt it sends, when it sends one.
    pub prompt: Option<String>,
}

impl SafetyAlternative {
    setters!(label: String, prompt: Option<String>);
}
/// Options and live data for safety-notice.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SafetyNoticeProps {
    /// What kind of notice it is.
    pub kind: SafetyNoticeKind,
    /// Its heading.
    pub title: String,
    /// Its body text.
    pub children: String,
    /// Prompts the user can send instead.
    pub alternatives: Vec<SafetyAlternative>,
    /// Called with the prompt (or label) of the alternative picked.
    pub on_alternative: Option<gui::Callback<String>>,
    /// Further actions.
    pub actions: Vec<SafetyAlternative>,
    /// Called with the label of the action picked.
    pub on_action: Option<gui::Callback<String>>,
    /// The address of the policy it cites.
    pub learn_more_href: Option<String>,
    /// The words of the policy link.
    pub learn_more_label: String,
    /// Open the policy; called with its address.
    pub on_open_link: Option<gui::Callback<String>>,
    /// The hidden content of a sensitive notice.
    pub content: String,
    /// Whether the content is shown, when the app owns it.
    pub revealed: Option<bool>,
    /// Whether it starts shown, when the notice owns it.
    pub default_revealed: bool,
    /// Called with the new shown state.
    pub on_revealed_change: Option<gui::Callback<bool>>,
}
impl Default for SafetyNoticeProps {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            title: Default::default(),
            children: Default::default(),
            alternatives: Default::default(),
            on_alternative: Default::default(),
            actions: Default::default(),
            on_action: Default::default(),
            learn_more_href: Default::default(),
            learn_more_label: "Learn more".into(),
            on_open_link: Default::default(),
            content: Default::default(),
            revealed: Default::default(),
            default_revealed: Default::default(),
            on_revealed_change: Default::default(),
        }
    }
}
impl SafetyNoticeProps {
    setters!(kind: SafetyNoticeKind, title: String, children: String, alternatives: Vec<SafetyAlternative>, actions: Vec<SafetyAlternative>, learn_more_href: Option<String>, learn_more_label: String, content: String, revealed: Option<bool>, default_revealed: bool);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_alternative(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_alternative = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_action(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_action = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_revealed_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_revealed_change = Some(gui::Callback::new(f));
        self
    }
}
/// Build the safety-notice.
pub fn safety_notice<M>(props: impl IntoValue<SafetyNoticeProps, M>) -> Element {
    let props: Value<SafetyNoticeProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let reveal = Signal::new(data.with_untracked(|p| p.default_revealed));
        let reveal_requested = Signal::new(false);
        let is_revealed = move || data.with(|p| p.revealed).unwrap_or_else(|| reveal.get());
        let sensitive = move || data.with(|p| p.kind) == SafetyNoticeKind::Sensitive;
        let choices = Computed::new(move || {
            data.with(|p| match p.kind {
                SafetyNoticeKind::Refusal => p.alternatives.clone(),
                SafetyNoticeKind::Warning => p.actions.clone(),
                _ => Vec::new(),
            })
        });
        card("safety-notice")
            .role(move || {
                if data.with(|p| p.kind) == SafetyNoticeKind::Warning {
                    Role::Alert
                } else {
                    Role::Group
                }
            })
            .child(heading(move || data.with(|p| p.title.clone())))
            .child(quiet(c, move || data.with(|p| p.children.clone())))
            .child(windowed(
                34.0,
                180.0,
                choices,
                |a| a.label.clone(),
                move |item| {
                    button_label("safety-notice-alternative", move || item.with(|a| a.label.clone())).on_click(
                        move |_| {
                            let prompt = item.with_untracked(|a| a.prompt.clone().unwrap_or_else(|| a.label.clone()));
                            if let Some(f) = latest.now(|p| {
                                if p.kind == SafetyNoticeKind::Warning {
                                    p.on_action.clone()
                                } else {
                                    p.on_alternative.clone()
                                }
                            }) {
                                f.call(prompt);
                            }
                        },
                    )
                },
            ))
            .child(show(
                move || sensitive() && !is_revealed(),
                move || {
                    action("safety-notice-reveal", "Show content", move || {
                        let (value, change) = latest.now(|p| (p.revealed, p.on_revealed_change.clone()));
                        reveal_requested.set(true);
                        if value.is_none() {
                            reveal.set(true);
                        }
                        if let Some(f) = change {
                            f.call(true);
                        }
                    })
                },
            ))
            .child(show(
                move || sensitive() && is_revealed(),
                move || {
                    let focus = gui::FocusHandle::new();
                    if reveal_requested.get_untracked() {
                        gui::component::after_layout(move || focus.focus());
                    }
                    gui::div()
                        .named("safety-notice-content")
                        .focusable()
                        .track_focus(focus)
                        .child(quiet(c, move || data.with(|p| p.content.clone())))
                },
            ))
            .child(show(
                move || data.with(|p| p.learn_more_href.is_some() && p.on_open_link.is_some()),
                move || {
                    button_label("safety-notice-link", move || data.with(|p| p.learn_more_label.clone()))
                        .role(Role::Link)
                        .on_click(move |_| {
                            if let (Some(url), Some(f)) =
                                latest.now(|p| (p.learn_more_href.clone(), p.on_open_link.clone()))
                            {
                                f.call(url);
                            }
                        })
                },
            ))
    })
    .into_element()
}
