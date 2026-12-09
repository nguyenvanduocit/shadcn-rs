//! Keep moderated media concealed until its reveal policy permits showing it.

use super::generation_parts::{StudioAnswer, modal};
use super::studio_parts::{action, button, card, col, finite, picture_height, row};
use super::studio_parts::{binding, handler, reactive};
use super::variation_actions::ActionStatus;
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Role, Signal, text, text_bound};

/// Rule for the moderated media.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModerationPolicy {
    /// User can show the image directly.
    #[default]
    Reveal,
    /// Confirm age before showing media.
    AgeGate,
    /// Never mount the media.
    Blocked,
}
/// Configuration for moderation blur gate.
#[non_exhaustive]
#[derive(Clone)]
pub struct ModerationBlurGateProps {
    /// Media to reveal.
    pub src: Value<Option<gui::ImageSource>>,
    /// Description of the revealed media.
    pub alt: Value<String>,
    /// Custom media.
    pub children: Option<Element>,
    /// Moderation reason.
    pub reason: Value<String>,
    /// Filter explanation.
    pub detail: Value<String>,
    /// Reveal policy.
    pub policy: Value<ModerationPolicy>,
    /// Policy destination.
    pub policy_href: Value<Option<String>>,
    /// Policy link label.
    pub policy_label: Value<String>,
    /// Navigate to the host policy page.
    pub on_policy_open: Option<Callback<String>>,
    /// Requested reveal state.
    pub revealed: Bind<bool>,
    /// Request review.
    pub on_appeal: Option<Callback<StudioAnswer<()>>>,
    /// Frame ratio.
    pub aspect_ratio: Value<f32>,
    /// Concealment styling intensity.
    pub blur: Value<f32>,
}

impl Default for ModerationBlurGateProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            children: None,
            reason: Value::Fixed("Sensitive content".into()),
            detail: Value::Fixed("This image may contain sensitive material.".into()),
            policy: Value::Fixed(ModerationPolicy::Reveal),
            policy_href: Value::Fixed(None),
            policy_label: Value::Fixed("View policy".into()),
            on_policy_open: None,
            revealed: Bind::default_value(false),
            on_appeal: None,
            aspect_ratio: Value::Fixed(1.0),
            blur: Value::Fixed(32.0),
        }
    }
}

impl ModerationBlurGateProps {
    setters!(children: Option<Element>);
    reactive!(src: Option<gui::ImageSource>, alt: String, reason: String, detail: String, policy: ModerationPolicy, policy_href: Option<String>, policy_label: String, aspect_ratio: f32, blur: f32);
    handler!(on_policy_open: String, on_appeal: StudioAnswer<()>);
    binding!(revealed, bool, revealed_model, default_revealed, on_revealed_change);
}

/// Keep moderated media concealed until its reveal policy permits showing it.
pub fn moderation_blur_gate(props: ModerationBlurGateProps) -> Element {
    component(move || {
        let reveal = use_model(props.revealed);
        let policy = Computed::new(move || read(&props.policy));
        let media = Computed::new(move || read(&props.src));
        let reason = Computed::new(move || read(&props.reason));
        let explanation = Computed::new(move || read(&props.detail));
        let age_request = use_model(Bind::default_value(false));
        let attested = Signal::new(false);
        let show_focus = FocusHandle::new();
        let hide_focus = FocusHandle::new();
        let approved = move || {
            reveal.get().unwrap_or_default()
                && match policy.get() {
                    ModerationPolicy::Blocked => false,
                    ModerationPolicy::AgeGate => attested.get(),
                    ModerationPolicy::Reveal => true,
                }
        };
        let _changed = gui::watch(
            move || (media.get(), policy.get(), reason.get()),
            move |_, _| {
                attested.set(false);
                age_request.set(false);
                reveal.set(false);
            },
        );
        let _focus = gui::watch(approved, move |on, _| {
            if *on {
                hide_focus.focus();
            } else {
                show_focus.focus();
            }
        });
        let review = props.on_appeal;
        let reviewable = review.is_some();
        let review_state = Signal::new(ActionStatus::Idle);
        let token = Signal::new(0_u64);
        let _review = gui::watch(
            move || (media.get(), reason.get(), policy.get()),
            move |_, _| {
                token.update(|n| *n = n.saturating_add(1));
                review_state.set(ActionStatus::Idle);
            },
        );
        let appeal = move || {
            if matches!(review_state.get_untracked(), ActionStatus::Running | ActionStatus::Done) {
                return;
            }
            if let Some(f) = &review {
                let id = token.get_untracked().saturating_add(1);
                token.set(id);
                review_state.set(ActionStatus::Running);
                f.call(StudioAnswer(Callback::new(move |result: Result<(), String>| {
                    if token.is_alive()
                        && token.get_untracked() == id
                        && review_state.get_untracked() == ActionStatus::Running
                    {
                        review_state.set(match result {
                            Ok(()) => ActionStatus::Done,
                            Err(error) => ActionStatus::Error(error),
                        });
                    }
                })));
            }
        };
        let reveal_media = move || match policy.get() {
            ModerationPolicy::Reveal => reveal.set(true),
            ModerationPolicy::AgeGate if attested.get() => reveal.set(true),
            ModerationPolicy::AgeGate => age_request.set(true),
            ModerationPolicy::Blocked => {}
        };
        let href = Computed::new(move || read(&props.policy_href));
        let policy_open = props.on_policy_open;
        let c = crate::use_chatcn();
        let ratio = Computed::new(move || finite(read(&props.aspect_ratio), 0.35, 3.0, 1.0));
        let blur = Computed::new(move || finite(read(&props.blur), 0.0, 64.0, 32.0));
        let age = shadcn::dialog("Age confirmation", |p| {
            p.named("moderation-blur-gate-age")
                .description("Confirm that you are 18 or older to view this image.")
                .child(
                    row(6.0)
                        .padding(12.0)
                        .child(action("moderation-blur-gate-age-cancel", "Cancel", move || {
                            age_request.set(false)
                        }))
                        .child(action(
                            "moderation-blur-gate-age-confirm",
                            "I am 18 or older",
                            move || {
                                if policy.get_untracked() == ModerationPolicy::AgeGate {
                                    attested.set(true);
                                    age_request.set(false);
                                    reveal.set(true);
                                }
                            },
                        )),
                )
        });
        card()
            .named("moderation-blur-gate")
            .child(modal(age, age_request))
            .child(show(approved, move || {
                let alt = props.alt.clone();
                col(8.0)
                    .child(props.children.clone().unwrap_or_else(|| {
                        picture_height(move || media.get(), move || read(&alt), move || 220.0 / ratio.get())
                            .into_element()
                    }))
                    .child(
                        action("moderation-blur-gate-hide", "Hide image", move || {
                            reveal.set(false);
                            if policy.get() == ModerationPolicy::AgeGate {
                                attested.set(false);
                            }
                        })
                        .track_focus(hide_focus),
                    )
            }))
            .child(show(
                move || !approved(),
                move || {
                    let appeal = appeal.clone();
                    let label = props.policy_label.clone();
                    let open = policy_open.clone();
                    col(8.0)
                        .named("moderation-blur-gate-notice")
                        .role(Role::Group)
                        .aria_label(move || Some(reason.get()))
                        .min_height(move || finite(220.0 / ratio.get(), 100.0, 360.0, 220.0))
                        .padding(move || 10.0 + blur.get() * 0.15)
                        .background(move || c.get().inset)
                        .radius(move || c.get().radius.lg)
                        .child(text_bound(move || reason.get()).font_weight(600))
                        .child(text_bound(move || explanation.get()))
                        .child(show(
                            move || policy.get() != ModerationPolicy::Blocked,
                            move || {
                                action("moderation-blur-gate-show", "Show image", reveal_media).track_focus(show_focus)
                            },
                        ))
                        .child(show(
                            move || policy.get() == ModerationPolicy::Blocked,
                            || text("This image cannot be shown.").role(Role::Status),
                        ))
                        .child(show(
                            move || reviewable,
                            move || {
                                let appeal = appeal.clone();
                                button("moderation-blur-gate-review", move || {
                                    match review_state.get() {
                                        ActionStatus::Idle => "Request review",
                                        ActionStatus::Running => "Sending…",
                                        ActionStatus::Done => "Review requested",
                                        ActionStatus::Error(_) => "Retry review",
                                    }
                                    .into()
                                })
                                .disabled(move || {
                                    matches!(review_state.get(), ActionStatus::Running | ActionStatus::Done)
                                })
                                .on_click(move |_| appeal())
                            },
                        ))
                        .child(show(
                            move || matches!(review_state.get(), ActionStatus::Error(_)),
                            move || {
                                text_bound(move || match review_state.get() {
                                    ActionStatus::Error(error) => error,
                                    _ => String::new(),
                                })
                                .role(Role::Alert)
                            },
                        ))
                        .child(show(
                            move || href.with(Option::is_some),
                            move || {
                                let label = label.clone();
                                let open = open.clone();
                                button("moderation-blur-gate-policy", move || read(&label))
                                    .role(Role::Link)
                                    .on_click(move |_| {
                                        if let (Some(f), Some(url)) = (&open, href.get_untracked()) {
                                            f.call(url);
                                        }
                                    })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
