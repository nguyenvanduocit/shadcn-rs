//! Regenerate stack interaction.

use super::run_check::{button, column, note, phase, row};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div};
use std::time::Duration;

/// One version, with its own retained subtree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegenerateStackVersion {
    /// Stable key.
    pub id: String,
    /// None while the version streams in.
    pub content: Option<MicrointeractionContent>,
}
impl RegenerateStackVersion {
    /// A ready version.
    pub fn new(id: impl Into<String>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: Some(MicrointeractionContent::new(content)),
        }
    }
    /// A version whose answer has not arrived.
    pub fn pending(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            content: None,
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RegenerateStackProps {
    /// versions setting.
    pub versions: Vec<RegenerateStackVersion>,
    /// index setting.
    pub index: Option<usize>,
    /// default index setting.
    pub default_index: Option<usize>,
    /// on index change setting.
    pub on_index_change: Option<gui::Callback<usize>>,
    /// on regenerate setting.
    pub on_regenerate: Option<gui::Callback<()>>,
    /// pending label setting.
    pub pending_label: String,
}
impl Default for RegenerateStackProps {
    fn default() -> Self {
        Self {
            versions: Default::default(),
            index: Default::default(),
            default_index: Default::default(),
            on_index_change: None,
            on_regenerate: None,
            pending_label: "Writing another version".into(),
        }
    }
}
impl RegenerateStackProps {
    setters!(versions: Vec<RegenerateStackVersion>, index: Option<usize>, default_index: Option<usize>, pending_label: String);
    /// Install the on index change callback.
    #[must_use]
    pub fn on_index_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_index_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on regenerate callback.
    #[must_use]
    pub fn on_regenerate(mut self, f: impl Fn() + 'static) -> Self {
        self.on_regenerate = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the regenerate stack.
pub fn regenerate_stack<M>(props: impl IntoValue<RegenerateStackProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = Signal::new(None::<String>);
        let front = move || {
            p.with(|p| {
                let fallback = p.versions.len().saturating_sub(1);
                p.index
                    .or_else(|| {
                        local
                            .get()
                            .and_then(|id| p.versions.iter().position(|v| v.id == id))
                            .or(p.default_index)
                    })
                    .unwrap_or(fallback)
                    .min(fallback)
            })
        };
        let current = move || p.with(|p| p.versions.get(front()).map(|v| v.id.clone()));
        let (began, tick) = phase(current, Duration::from_millis(380), |_, next| next.is_some());
        let enter = move || {
            if crate::motion::reduced() {
                return 1.0;
            }
            began.get().map_or(1.0, |at| {
                let elapsed = tick.get().saturating_sub(at).as_secs_f32();
                crate::motion::EASE_OUT.at((elapsed / 0.38).clamp(0.0, 1.0))
            })
        };
        let count = move || p.with(|p| p.versions.len());
        let waiting = move || p.with(|p| p.versions.get(front()).is_some_and(|v| v.content.is_none()));
        let change = move |index: usize| {
            let (id, controlled, call) = source.now(|p| {
                (
                    p.versions.get(index).map(|v| v.id.clone()),
                    p.index.is_some(),
                    p.on_index_change.clone(),
                )
            });
            if let Some(id) = id {
                if !controlled {
                    local.set(Some(id));
                }
                if let Some(f) = call {
                    let _ = f.call(index);
                }
            }
        };
        let guard = crate::evals::scores_parts::OnePress::new(|| ());
        column()
            .named("regenerate-stack")
            .child(
                div()
                    .position(Position::Relative)
                    .padding_bottom(14.0)
                    .child(show(
                        move || count() > 1,
                        move || {
                            div()
                                .position(Position::Absolute)
                                .bottom(5.0)
                                .left(12.0)
                                .right(12.0)
                                .height(25.0)
                                .radius(move || c.get().radius.md)
                                .background(move || c.get().fill_active)
                                .aria_hidden(true)
                        },
                    ))
                    .child(show(
                        move || count() > 2,
                        move || {
                            div()
                                .position(Position::Absolute)
                                .bottom(0.0)
                                .left(24.0)
                                .right(24.0)
                                .height(11.0)
                                .radius(move || c.get().radius.sm)
                                .background(move || c.get().fill)
                                .aria_hidden(true)
                        },
                    ))
                    .child(each(
                        move || p.with(|p| p.versions.clone()),
                        |v| v.id.clone(),
                        move |item| {
                            let id = Signal::new(item.key());
                            let visible = move || current().as_ref() == Some(&id.get());
                            div()
                                .named("regenerate-stack-card")
                                .display(move || if visible() { Display::Flex } else { Display::None })
                                .inert(move || !visible())
                                .aria_hidden(move || !visible())
                                .opacity(move || if visible() { 0.5 + 0.5 * enter() } else { 0.0 })
                                .scale(move || if visible() { 0.96 + 0.04 * enter() } else { 1.0 })
                                .translate_y(move || {
                                    gui::style::Calc::px(if visible() { -8.0 * (1.0 - enter()) } else { 0.0 })
                                })
                                .padding(12.0)
                                .min_height(60.0)
                                .radius(move || c.get().radius.md)
                                .background(move || c.get().card)
                                .border(1.0)
                                .border_color(move || c.get().border)
                                .child(dynamic_view(
                                    move || item.with_item(|v| v.content.clone()),
                                    move |content| {
                                        content.as_ref().map_or_else(
                                            || {
                                                column()
                                                    .child(
                                                        note(move || p.with(|p| p.pending_label.clone()))
                                                            .role(Role::Status),
                                                    )
                                                    .child(crate::generative_ui::parts::block(c, Some(160.0), 8.0))
                                                    .child(crate::generative_ui::parts::block(c, Some(120.0), 8.0))
                                                    .into_element()
                                            },
                                            MicrointeractionContent::render,
                                        )
                                    },
                                ))
                        },
                    )),
            )
            .child(
                row()
                    .child(
                        button(
                            "regenerate-stack-previous",
                            || "Previous".into(),
                            move || change(front().saturating_sub(1)),
                        )
                        .disabled(move || front() == 0),
                    )
                    .child(
                        note(move || format!("{} / {}", if count() == 0 { 0 } else { front() + 1 }, count()))
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite),
                    )
                    .child(
                        button(
                            "regenerate-stack-next",
                            || "Next".into(),
                            move || change(front().saturating_add(1)),
                        )
                        .disabled(move || front().saturating_add(1) >= count()),
                    )
                    .child(show(
                        move || p.with(|p| p.on_regenerate.is_some()),
                        move || {
                            button(
                                "regenerate-stack-regenerate",
                                || "Regenerate".into(),
                                move || {
                                    guard.run(|| {
                                        if !waiting()
                                            && let Some(f) = source.now(|p| p.on_regenerate.clone())
                                        {
                                            let _ = f.call(());
                                        }
                                    })
                                },
                            )
                            .disabled(waiting)
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
