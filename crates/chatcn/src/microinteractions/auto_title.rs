//! Auto title interaction.

use super::run_check::timed_phase;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct AutoTitleProps {
    /// title setting.
    pub title: String,
    /// placeholder setting.
    pub placeholder: String,
}
impl Default for AutoTitleProps {
    fn default() -> Self {
        Self {
            title: "".into(),
            placeholder: "New chat".into(),
        }
    }
}
impl AutoTitleProps {
    setters!(title: String, placeholder: String);
}

/// Build the auto title.
pub fn auto_title<M>(props: impl IntoValue<AutoTitleProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let title = move || p.with(|p| p.title.clone());
        let (began, tick) = timed_phase(title, |_, new| {
            let chars = u64::try_from(new.chars().count()).unwrap_or(u64::MAX);
            Some(Duration::from_millis(chars.saturating_mul(40).min(960)))
        });
        let c = crate::use_chatcn();
        let revealing = move || {
            let Some(start) = began.get() else {
                return None;
            };
            if crate::motion::reduced() {
                return None;
            }
            let elapsed = tick.get().saturating_sub(start).as_millis();
            let chars = title().chars().count();
            let interval = 960_u128
                .checked_div(u128::try_from(chars.max(1)).unwrap_or(1))
                .unwrap_or(1)
                .clamp(1, 40);
            let count = usize::try_from(elapsed / interval).unwrap_or(usize::MAX);
            (count < chars).then_some(count)
        };
        div()
            .named("auto-title")
            .child(
                text_bound(move || {
                    p.with(|p| {
                        if p.title.is_empty() {
                            p.placeholder.clone()
                        } else {
                            p.title.clone()
                        }
                    })
                })
                .truncate(true)
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .text_color(move || {
                    if revealing().is_some() {
                        c.get().fg.opacity(0.0)
                    } else if title().is_empty() {
                        c.get().fg_muted
                    } else {
                        c.get().fg
                    }
                }),
            )
            .child(gui::component::show(
                move || revealing().is_some(),
                move || {
                    div()
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .child(
                            text_bound(move || {
                                let count = revealing().unwrap_or_default();
                                let visible = title().chars().take(count).collect::<String>();
                                format!("{visible}▪")
                            })
                            .truncate(true)
                            .text_color(move || c.get().fg),
                        )
                },
            ))
            .position(Position::Relative)
            .into_element()
    })
    .into_element()
}
