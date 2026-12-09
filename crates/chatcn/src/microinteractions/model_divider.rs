//! Model divider interaction.

use super::run_check::{note, pointer_motion, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div, text_bound};

fn arrow(p: Computed<ModelDividerProps>) -> gui::Text {
    note(|| "→".into()).aria_hidden(true).animation(move || {
        (p.with(|x| x.animate) && pointer_motion()).then(|| crate::motion::fade_in(0.20).delay(0.24))
    })
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ModelDividerProps {
    /// from setting.
    pub from: String,
    /// to setting.
    pub to: String,
    /// note setting.
    pub note: String,
    /// animate setting.
    pub animate: bool,
}
impl Default for ModelDividerProps {
    fn default() -> Self {
        Self {
            from: "".into(),
            to: "".into(),
            note: "".into(),
            animate: true,
        }
    }
}
impl ModelDividerProps {
    setters!(from: String, to: String, note: String, animate: bool);
}

/// Build the model divider.
pub fn model_divider<M>(props: impl IntoValue<ModelDividerProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let rule = || {
            div()
                .flex_grow(1.0)
                .height(1.0)
                .background(move || c.get().border)
                .animation(move || {
                    (p.with(|x| x.animate) && pointer_motion()).then(|| {
                        gui::Animation::new(
                            vec![gui::motion::Keyframe::new(
                                0.0,
                                gui::motion::Pose::default().scale(Some(0.0)),
                            )],
                            0.52,
                            crate::motion::EASE_OUT,
                        )
                    })
                })
        };
        row()
            .named("model-divider")
            .role(Role::Separator)
            .aria_label(move || p.with(|x| format!("Switched from {} to {}", x.from, x.to)))
            .padding_y(8.0)
            .child(rule())
            .child(note(move || p.with(|x| x.from.clone())).aria_hidden(true))
            .child(arrow(p))
            .child(
                text_bound(move || p.with(|x| x.to.clone()))
                    .font_weight(600)
                    .text_size(12.0)
                    .aria_hidden(true)
                    .animation(move || {
                        (p.with(|x| x.animate) && pointer_motion()).then(|| crate::motion::enter(0.42).delay(0.38))
                    }),
            )
            .child(show(
                move || p.with(|x| !x.note.is_empty()),
                move || note(move || p.with(|x| x.note.clone())),
            ))
            .child(rule())
            .into_element()
    })
    .into_element()
}
