//! Share fold interaction.

use super::run_check::{button, column, note, pointer_motion, row};
use gui::component::once;
use gui::component::show;
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ShareFoldProps {
    /// title setting.
    pub title: String,
    /// excerpt setting.
    pub excerpt: String,
    /// url setting.
    pub url: Option<String>,
    /// on share setting.
    pub on_share: Option<gui::Callback<()>>,
    /// on reset setting.
    pub on_reset: Option<gui::Callback<()>>,
}
impl Default for ShareFoldProps {
    fn default() -> Self {
        Self {
            title: "Conversation".into(),
            excerpt: "".into(),
            url: Default::default(),
            on_share: None,
            on_reset: None,
        }
    }
}
impl ShareFoldProps {
    setters!(title: String, excerpt: String, url: Option<String>);
    /// Install the on share callback.
    #[must_use]
    pub fn on_share(mut self, f: impl Fn() + 'static) -> Self {
        self.on_share = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on reset callback.
    #[must_use]
    pub fn on_reset(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reset = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the share fold.
pub fn share_fold<M>(props: impl IntoValue<ShareFoldProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let url = move || p.with(|p| p.url.clone());
        let folding = Signal::new(false);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let _watch = gui::watch(url, move |new, old| {
            timer.stop();
            if new.is_some() && old.is_none() && pointer_motion() {
                folding.set(true);
                timer.start(Duration::from_millis(530), move || folding.set(false));
            } else {
                folding.set(false);
            }
        });
        let guard = crate::evals::scores_parts::OnePress::new(|| ());
        let ready = move || url().is_some();
        let paper = move || {
            column()
                .padding(12.0)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.md)
                .background(move || c.get().card)
                .child(text_bound(move || p.with(|p| p.title.clone())).font_weight(650))
                .child(note(move || p.with(|p| p.excerpt.clone())).line_clamp(2))
        };
        column()
            .named("share-fold")
            .child(show(
                move || !ready(),
                move || {
                    paper().child(
                        button(
                            "share-fold-share",
                            || "Share".into(),
                            move || {
                                guard.run(|| {
                                    if let Some(f) = source.now(|p| p.on_share.clone()) {
                                        let _ = f.call(());
                                    }
                                })
                            },
                        )
                        .disabled(move || p.with(|p| p.on_share.is_none())),
                    )
                },
            ))
            .child(show(
                move || folding.get(),
                move || {
                    paper().aria_hidden(true).inert(true).animation(gui::Animation::new(
                        vec![
                            Keyframe::new(0.0, Pose::default().scale(Some(1.0))),
                            Keyframe::new(
                                0.7,
                                Pose::default()
                                    .translate_y(Some(Calc::px(8.0)))
                                    .rotate(Some(-8.0))
                                    .scale(Some(0.68)),
                            ),
                            Keyframe::new(
                                1.0,
                                Pose::default()
                                    .translate_y(Some(Calc::px(12.0)))
                                    .opacity(Some(0.0))
                                    .scale(Some(0.35)),
                            ),
                        ],
                        0.53,
                        crate::motion::EASE_IN_OUT,
                    ))
                },
            ))
            .child(show(
                move || ready() && !folding.get(),
                move || {
                    row()
                        .child(
                            column()
                                .child(
                                    text_bound(|| "Link copied".into())
                                        .role(Role::Status)
                                        .aria_label("Link copied")
                                        .aria_live(gui::Live::Polite),
                                )
                                .child(note(move || url().unwrap_or_default())),
                        )
                        .child(show(
                            move || p.with(|p| p.on_reset.is_some()),
                            move || {
                                button(
                                    "share-fold-reset",
                                    || "Back".into(),
                                    move || {
                                        guard.run(|| {
                                            if let Some(f) = source.now(|p| p.on_reset.clone()) {
                                                let _ = f.call(());
                                            }
                                        })
                                    },
                                )
                            },
                        ))
                },
            ))
            .into_element()
    })
    .into_element()
}
