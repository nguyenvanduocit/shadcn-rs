//! Lock grant interaction.

use super::run_check::{column, icon_mark, note, pointer_motion, row, toggled};
use gui::component::dynamic_view;
use gui::component::once;
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div, text_bound};

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct LockGrantProps {
    /// label setting.
    pub label: String,
    /// detail setting.
    pub detail: String,
    /// granted setting.
    pub granted: Option<bool>,
    /// default granted setting.
    pub default_granted: bool,
    /// on granted change setting.
    pub on_granted_change: Option<gui::Callback<bool>>,
}
impl Default for LockGrantProps {
    fn default() -> Self {
        Self {
            label: "Permission".into(),
            detail: "".into(),
            granted: Default::default(),
            default_granted: Default::default(),
            on_granted_change: None,
        }
    }
}
impl LockGrantProps {
    setters!(label: String, detail: String, granted: Option<bool>, default_granted: bool);
    /// Install the on granted change callback.
    #[must_use]
    pub fn on_granted_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_granted_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the lock grant.
pub fn lock_grant<M>(props: impl IntoValue<LockGrantProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_granted)));
        let on = move || p.with(|p| p.granted).unwrap_or_else(|| own.get());
        let moving = Signal::new(false);
        let _watch = gui::watch(on, move |_, _| moving.set(pointer_motion()));
        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
            .named("lock-grant")
            .role(Role::Switch)
            .aria_checked(move || toggled(on()))
            .aria_label(move || p.with(|p| p.label.clone()))
            .padding(10.0)
            .height(gui::prelude::Length::Auto)
            .transition(move || {
                if pointer_motion() {
                    Properties::BACKGROUND
                } else {
                    Properties::NONE
                }
            })
            .duration_ms(300.0)
            .ease(crate::motion::EASE_OUT)
            .background(move || if on() { c.get().status.green.bg } else { c.get().card })
            .child(
                row()
                    .child(
                        div()
                            .size(23.0)
                            .position(Position::Relative)
                            .aria_hidden(true)
                            .child(dynamic_view(on, move |on| {
                                let shackle = div()
                                    .width(12.0)
                                    .height(12.0)
                                    .border(2.0)
                                    .border_color(move || c.get().fg)
                                    .radius(6.0)
                                    .position(Position::Absolute)
                                    .left(5.5)
                                    .top(2.0)
                                    .translate_y(Calc::px(if *on { -3.0 } else { 0.0 }))
                                    .rotate(if *on { -32.0 } else { 0.0 });
                                if gui::untrack(|| moving.get()) {
                                    let (from, turn) = if *on { (0.0, 0.0) } else { (-3.0, -32.0) };
                                    shackle.animation(gui::Animation::new(
                                        vec![
                                            Keyframe::new(
                                                0.0,
                                                Pose::default().translate_y(Some(Calc::px(from))).rotate(Some(turn)),
                                            ),
                                            Keyframe::new(
                                                0.5,
                                                Pose::default().translate_y(Some(Calc::px(-3.0))).rotate(Some(0.0)),
                                            ),
                                        ],
                                        0.32,
                                        crate::motion::EASE_OUT,
                                    ))
                                } else {
                                    shackle
                                }
                            }))
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .left(3.5)
                                    .top(10.0)
                                    .width(16.0)
                                    .height(11.0)
                                    .radius(3.0)
                                    .background(move || {
                                        if on() {
                                            c.get().status.green.fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    }),
                            ),
                    )
                    .child(
                        column()
                            .gap(2.0)
                            .child(text_bound(move || p.with(|p| p.label.clone())))
                            .child(note(move || p.with(|p| p.detail.clone()))),
                    )
                    .child(icon_mark(Icon::Check, 14.0).opacity(move || if on() { 1.0 } else { 0.0 })),
            )
            .on_click(move |_| {
                let (controlled, handler) = source.now(|p| (p.granted.is_some(), p.on_granted_change.clone()));
                let new = !on();
                if !controlled {
                    own.set(new);
                }
                if let Some(f) = handler {
                    let _ = f.call(new);
                }
            })
            .into_element()
    })
    .into_element()
}
