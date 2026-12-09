//! Slide to approve interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, run_check};
use super::run_check::{icon_mark, pointer_motion, row};
use super::swipe_reply::fraction;
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Icon, Key, NamedKey, Role, Signal, ValueRange, div, text_bound};

/// Host status of the approval.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlideToApproveStatus {
    /// Ready.
    #[default]
    Idle,
    /// In progress.
    Working,
    /// Approved.
    Done,
    /// Rejected.
    Error,
}
/// Accessible and visible status copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideToApproveLabels {
    /// In progress.
    pub working: String,
    /// Approved.
    pub done: String,
    /// Rejected.
    pub error: String,
}
impl Default for SlideToApproveLabels {
    fn default() -> Self {
        Self {
            working: "Working".into(),
            done: "Approved".into(),
            error: "Approval failed".into(),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SlideToApproveProps {
    /// label setting.
    pub label: String,
    /// on confirm setting.
    pub on_confirm: Option<gui::Callback<()>>,
    /// status setting.
    pub status: SlideToApproveStatus,
    /// labels setting.
    pub labels: SlideToApproveLabels,
    /// threshold setting.
    pub threshold: f64,
    /// disabled setting.
    pub disabled: bool,
    /// rtl setting.
    pub rtl: bool,
}
impl Default for SlideToApproveProps {
    fn default() -> Self {
        Self {
            label: "Slide to confirm".into(),
            on_confirm: None,
            status: Default::default(),
            labels: Default::default(),
            threshold: 0.86,
            disabled: Default::default(),
            rtl: Default::default(),
        }
    }
}
impl SlideToApproveProps {
    setters!(label: String, status: SlideToApproveStatus, labels: SlideToApproveLabels, threshold: f64, disabled: bool, rtl: bool);
    /// Install the on confirm callback.
    #[must_use]
    pub fn on_confirm(mut self, f: impl Fn() + 'static) -> Self {
        self.on_confirm = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the slide to approve.
pub fn slide_to_approve<M>(props: impl IntoValue<SlideToApproveProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let state = move || p.with(|p| (p.status, p.disabled, p.label.clone()));
        let guard = crate::evals::scores_parts::OnePress::new(state);
        let ready = move || {
            p.with(|p| !p.disabled && p.status == SlideToApproveStatus::Idle && p.on_confirm.is_some()) && !guard.held()
        };
        let start = Signal::new(None::<(f32, f32)>);
        let position = Signal::new(0.0_f32);
        let drag = Signal::new(false);
        let velocity = Signal::new((0.0_f32, std::time::Duration::ZERO));
        let threshold = move || {
            p.with(|p| {
                if p.threshold.is_finite() {
                    fraction(p.threshold).clamp(0.1, 1.0)
                } else {
                    0.86
                }
            })
        };
        let words = move || {
            p.with(|p| match p.status {
                SlideToApproveStatus::Idle if guard.held() => p.labels.working.clone(),
                SlideToApproveStatus::Idle => p.label.clone(),
                SlideToApproveStatus::Working => p.labels.working.clone(),
                SlideToApproveStatus::Done => p.labels.done.clone(),
                SlideToApproveStatus::Error => p.labels.error.clone(),
            })
        };
        let active = move || guard.held() || p.with(|p| p.status != SlideToApproveStatus::Idle);
        let progress = move || if active() { 1.0 } else { position.get().clamp(0.0, 1.0) };
        let thumb = move || if active() { 1.0 } else { position.get() };
        let rtl = move || p.with(|p| p.rtl);
        let reset = move || {
            start.set(None);
            drag.set(false);
            position.set(0.0);
        };
        let _reset = gui::watch(move || (state(), rtl(), threshold()), move |_, _| reset());
        let confirm = move || {
            if ready()
                && let Some(f) = source.now(|p| p.on_confirm.clone())
                && guard.take()
            {
                let _ = f.call(());
            }
        };
        div()
            .named("slide-to-approve")
            .focusable()
            .role(Role::Slider)
            .aria_label(move || p.with(|p| p.label.clone()))
            .aria_value_range(move || {
                ValueRange::default()
                    .min(0.0)
                    .max(100.0)
                    .now(Some(f64::from(progress()) * 100.0))
                    .text(Some(words()))
            })
            .unavailable(move || !ready())
            .position(Position::Relative)
            .height(42.0)
            .min_width(210.0)
            .radius(21.0)
            .overflow(Overflow::Hidden)
            .background(move || c.get().inset)
            .on_key_down(move |e| {
                if !e.repeat && matches!(e.key, Key::Named(NamedKey::Enter | NamedKey::End)) {
                    confirm();
                    true
                } else {
                    false
                }
            })
            .on_drag(move |e| match e.phase {
                DragPhase::Start => {
                    if !ready() {
                        return;
                    }
                    let offset = e.x - e.bounds.x;
                    if (!rtl() && offset > 48.0) || (rtl() && offset < e.bounds.width - 48.0) {
                        return;
                    }
                    start.set(Some((e.x, (e.bounds.width - 42.0).max(1.0))));
                    velocity.set((0.0, gui::clock::current_time()));
                }
                DragPhase::Move => {
                    let Some((x, width)) = start.get_untracked() else {
                        return;
                    };
                    let dx = (e.x - x) * if rtl() { -1.0 } else { 1.0 };
                    if !drag.get_untracked() && dx.abs() <= primitives::carousel::CLICK_SLOP {
                        return;
                    }
                    gui::interact::claim_press();
                    drag.set(true);
                    let now = gui::clock::current_time();
                    velocity.set((position.get_untracked(), now));
                    let fraction = dx / width;
                    position.set(if fraction < 0.0 {
                        0.12 * fraction.tanh()
                    } else if fraction > 1.0 {
                        1.0 + 0.12 * (fraction - 1.0).tanh()
                    } else {
                        fraction
                    });
                }
                DragPhase::End => {
                    let current = position.get_untracked();
                    let (last, at) = velocity.get_untracked();
                    let flick = gui::clock::current_time().saturating_sub(at) < std::time::Duration::from_millis(90);
                    if drag.get_untracked()
                        && (current >= threshold()
                            || (current >= 0.45 && flick && current + (current - last).max(0.0) * 1.2 >= threshold()))
                    {
                        confirm();
                    }
                    reset();
                }
                DragPhase::Cancel => reset(),
            })
            .child(
                div()
                    .position(Position::Absolute)
                    .top(0.0)
                    .bottom(0.0)
                    .left(move || if rtl() { Length::Auto } else { px(0.0) })
                    .right(move || if rtl() { px(0.0) } else { Length::Auto })
                    .width(move || pct(progress() * 100.0))
                    .background(move || c.get().accent.opacity(0.34))
                    .aria_hidden(true),
            )
            .child(
                row()
                    .height(42.0)
                    .justify_content(Justify::Center)
                    .child(text_bound(words)),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .top(3.0)
                    .left(move || {
                        pct(if rtl() {
                            100.0 * (1.0 - thumb())
                        } else {
                            100.0 * thumb()
                        })
                    })
                    .translate_x(move || gui::style::Calc::px(-36.0 * if rtl() { 1.0 - thumb() } else { thumb() }))
                    .transition(move || {
                        if !drag.get() && pointer_motion() {
                            Properties::INSET | Properties::TRANSFORM
                        } else {
                            Properties::NONE
                        }
                    })
                    .duration_ms(220.0)
                    .ease(crate::motion::EASE_OUT)
                    .size(36.0)
                    .radius(18.0)
                    .background(move || c.get().primary)
                    .text_color(move || c.get().primary_fg)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .aria_hidden(true)
                    .child(
                        show(active, move || {
                            run_check(move || {
                                RunCheckProps::default().status(p.with(|p| match p.status {
                                    SlideToApproveStatus::Idle | SlideToApproveStatus::Working => {
                                        RunCheckStatus::Running
                                    }
                                    SlideToApproveStatus::Done => RunCheckStatus::Done,
                                    SlideToApproveStatus::Error => RunCheckStatus::Error,
                                }))
                            })
                        })
                        .or_else(move || {
                            gui::component::dynamic_view(rtl, |rtl| {
                                icon_mark(if *rtl { Icon::ArrowLeft } else { Icon::ArrowRight }, 17.0)
                            })
                        }),
                    ),
            )
            .into_element()
    })
    .into_element()
}
