//! Pin drop interaction.

use super::run_check::{pointer_motion, toggled};
use gui::component::dynamic_view;
use gui::component::once;
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Signal, div};

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PinDropProps {
    /// pinned setting.
    pub pinned: Option<bool>,
    /// default pinned setting.
    pub default_pinned: bool,
    /// label setting.
    pub label: String,
    /// on pinned change setting.
    pub on_pinned_change: Option<gui::Callback<bool>>,
}
impl Default for PinDropProps {
    fn default() -> Self {
        Self {
            pinned: Default::default(),
            default_pinned: Default::default(),
            label: "Conversation".into(),
            on_pinned_change: None,
        }
    }
}
impl PinDropProps {
    setters!(pinned: Option<bool>, default_pinned: bool, label: String);
    /// Install the on pinned change callback.
    #[must_use]
    pub fn on_pinned_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_pinned_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the pin drop.
pub fn pin_drop<M>(props: impl IntoValue<PinDropProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_pinned)));
        let on = move || p.with(|p| p.pinned).unwrap_or_else(|| own.get());
        let c = crate::use_chatcn();
        let action = move || p.with(|p| format!("{} {}", if on() { "Unpin" } else { "Pin" }, p.label));
        let animate = Signal::new(false);
        let _watch = gui::watch(on, move |_, _| animate.set(pointer_motion()));
        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconSm)
            .named("pin-drop")
            .aria_label(action)
            .aria_pressed(move || toggled(on()))
            .hit_slop(8.0)
            .child(dynamic_view(on, move |pinned| {
                let pinned = *pinned;
                let mark = crate::data::parts::canvas(move || {
                    let color = if pinned { c.get().accent } else { c.get().fg_muted };
                    let head = gui::Path::builder()
                        .move_to(7.0, 3.0)
                        .line_to(16.0, 3.0)
                        .line_to(14.0, 6.0)
                        .line_to(14.0, 9.4)
                        .quad_to(18.0, 11.5, 18.0, 14.0)
                        .line_to(5.0, 14.0)
                        .quad_to(5.0, 11.5, 9.0, 9.4)
                        .line_to(9.0, 6.0)
                        .close();
                    vec![
                        if pinned {
                            head.fill(color)
                        } else {
                            head.stroke(color, 1.35)
                        },
                        gui::Path::builder()
                            .move_to(11.5, 14.0)
                            .line_to(11.5, 21.0)
                            .stroke(color, 1.35),
                    ]
                })
                .size(22.0)
                .aria_hidden(true);
                if gui::untrack(|| animate.get()) {
                    let (dx, dy, angle) = if pinned { (0.0, -9.0, -28.0) } else { (1.0, 4.0, 18.0) };
                    div().child(mark).animation(gui::Animation::new(
                        vec![
                            Keyframe::new(
                                0.0,
                                Pose::default()
                                    .translate_x(Some(Calc::px(dx)))
                                    .translate_y(Some(Calc::px(dy)))
                                    .rotate(Some(angle)),
                            ),
                            Keyframe::new(0.74, Pose::default().scale(Some(if pinned { 0.88 } else { 1.0 }))),
                        ],
                        0.24,
                        crate::motion::EASE_OUT,
                    ))
                } else {
                    div().child(mark)
                }
            }))
            .on_click(move |_| {
                let next = !on();
                let (controlled, handler) = source.now(|p| (p.pinned.is_some(), p.on_pinned_change.clone()));
                if !controlled {
                    own.set(next);
                }
                if let Some(f) = handler {
                    let _ = f.call(next);
                }
            })
            .into_element()
    })
    .into_element()
}
