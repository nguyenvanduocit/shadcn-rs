//! Done bell interaction.

use super::run_check::{icon_mark, phase, row};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct DoneBellProps {
    /// count setting.
    pub count: u64,
    /// label setting.
    pub label: String,
    /// on click setting.
    pub on_click: Option<gui::Callback<()>>,
}
impl Default for DoneBellProps {
    fn default() -> Self {
        Self {
            count: Default::default(),
            label: "finished runs".into(),
            on_click: None,
        }
    }
}
impl DoneBellProps {
    setters!(count: u64, label: String);
    /// Install the on click callback.
    #[must_use]
    pub fn on_click(mut self, f: impl Fn() + 'static) -> Self {
        self.on_click = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the done bell.
pub fn done_bell<M>(props: impl IntoValue<DoneBellProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let count = move || p.with(|p| p.count);
        let (at, tick) = phase(count, Duration::from_millis(1100), |old, new| new > old);
        let glow = move || {
            if crate::motion::reduced() {
                0.0
            } else {
                at.get().map_or(0.0, |a| {
                    (1.0 - tick.get().saturating_sub(a).as_secs_f32() / 1.1).clamp(0.0, 1.0)
                })
            }
        };
        let c = crate::use_chatcn();
        let control = shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
            .named("done-bell")
            .aria_label(move || p.with(|p| format!("{} {}", p.count, p.label)))
            .child(
                row()
                    .child(
                        div()
                            .position(Position::Relative)
                            .size(23.0)
                            .aria_hidden(true)
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .size(23.0)
                                    .border(1.0)
                                    .radius(12.0)
                                    .border_color(move || c.get().status.amber.fg)
                                    .scale(move || 1.8 - 0.8 * glow())
                                    .opacity(glow),
                            )
                            .child(
                                icon_mark(Icon::Bell, 19.0)
                                    .rotate(move || {
                                        let strength = glow();
                                        25.0 * strength
                                            * strength
                                            * ((1.0 - strength) * std::f32::consts::TAU * 4.0).sin()
                                    })
                                    .text_color(move || {
                                        if glow() > 0.0 {
                                            c.get().status.amber.fg
                                        } else {
                                            c.get().fg
                                        }
                                    }),
                            ),
                    )
                    .child(
                        text_bound(move || count().to_string())
                            .aria_hidden(true)
                            .text_size(11.0)
                            .padding_x(5.0)
                            .radius(9.0)
                            .background(move || c.get().fill_active),
                    ),
            )
            .on_click(move |_| {
                if let Some(f) = source.now(|p| p.on_click.clone()) {
                    let _ = f.call(());
                }
            });
        control.into_element()
    })
    .into_element()
}
