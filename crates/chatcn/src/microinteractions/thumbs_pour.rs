//! Thumbs pour interaction.

use super::run_check::{button, icon_mark, row, timed_phase, toggled};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div};
use std::time::Duration;

/// Answer feedback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbsPourValue {
    /// Positive.
    Up,
    /// Negative.
    Down,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ThumbsPourProps {
    /// value setting.
    pub value: Option<Option<ThumbsPourValue>>,
    /// default value setting.
    pub default_value: Option<ThumbsPourValue>,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<Option<ThumbsPourValue>>>,
    /// reasons setting.
    pub reasons: Vec<String>,
    /// on reason setting.
    pub on_reason: Option<gui::Callback<String>>,
    /// thanks setting.
    pub thanks: String,
}
impl Default for ThumbsPourProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: None,
            reasons: vec!["Inaccurate".into(), "Not helpful".into(), "Incomplete".into()],
            on_reason: None,
            thanks: "Thanks, noted".into(),
        }
    }
}
impl ThumbsPourProps {
    setters!(value: Option<Option<ThumbsPourValue>>, default_value: Option<ThumbsPourValue>, reasons: Vec<String>, thanks: String);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(Option<ThumbsPourValue>) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on reason callback.
    #[must_use]
    pub fn on_reason(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_reason = Some(gui::Callback::new(f));
        self
    }
}

/// Build the thumbs pour.
pub fn thumbs_pour<M>(props: impl IntoValue<ThumbsPourProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_value)));
        let selected = move || p.with(|p| p.value).unwrap_or_else(|| own.get());
        let reason = Signal::new(None::<String>);
        let old = Signal::new(None);
        let _watch = gui::watch(selected, move |_, previous| {
            old.set(*previous);
            reason.set(None);
        });
        let (start, tick) = timed_phase(selected, |_, next| {
            Some(Duration::from_millis(if next.is_some() { 760 } else { 420 }))
        });
        let c = crate::use_chatcn();
        let press = move |which| {
            let next = (selected() != Some(which)).then_some(which);
            let (controlled, f) = source.now(|p| (p.value.is_some(), p.on_value_change.clone()));
            if !controlled {
                own.set(next);
            }
            if let Some(f) = f {
                let _ = f.call(next);
            }
        };
        let thumb = move |which, mark, name, words: &'static str| {
            let fill = move || {
                let target = selected() == Some(which);
                if crate::motion::reduced() {
                    return if target { 1.0 } else { 0.0 };
                }
                let Some(at) = start.get() else {
                    return if target { 1.0 } else { 0.0 };
                };
                let elapsed = tick.get().saturating_sub(at).as_secs_f32();
                if target {
                    crate::motion::EASE_OUT.at((elapsed / 0.76).min(1.0))
                } else if old.get() == Some(which) {
                    1.0 - crate::motion::EASE_OUT.at((elapsed / 0.42).min(1.0))
                } else {
                    0.0
                }
            };
            shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconSm)
                .named(name)
                .aria_pressed(move || toggled(selected() == Some(which)))
                .aria_label(words)
                .child(
                    div()
                        .size(20.0)
                        .position(Position::Relative)
                        .overflow(Overflow::Hidden)
                        .child(
                            crate::data::parts::canvas(move || {
                                let fill = fill();
                                if fill <= 0.0 {
                                    return Vec::new();
                                }
                                let base = 20.0 * (1.0 - fill);
                                let wave = if start.get().is_some() && !crate::motion::reduced() {
                                    let t = tick.get().as_secs_f32() * 18.0;
                                    let amplitude = 4.0 * fill * (1.0 - fill);
                                    amplitude * t.sin()
                                } else {
                                    0.0
                                };
                                vec![
                                    gui::Path::builder()
                                        .move_to(0.0, base)
                                        .cubic_to(5.0, base - wave, 12.5, base + wave, 20.0, base)
                                        .line_to(20.0, 20.0)
                                        .line_to(0.0, 20.0)
                                        .close()
                                        .fill(c.get().accent.opacity(0.30)),
                                ]
                            })
                            .size(20.0)
                            .aria_hidden(true),
                        )
                        .child(
                            div()
                                .position(Position::Absolute)
                                .top(2.0)
                                .left(2.0)
                                .child(icon_mark(mark, 16.0)),
                        ),
                )
                .on_click(move |_| press(which))
        };
        row()
            .named("thumbs-pour")
            .child(thumb(
                ThumbsPourValue::Up,
                Icon::ThumbsUp,
                "thumbs-pour-up",
                "Good response",
            ))
            .child(thumb(
                ThumbsPourValue::Down,
                Icon::ThumbsDown,
                "thumbs-pour-down",
                "Bad response",
            ))
            .child(show(
                move || selected() == Some(ThumbsPourValue::Down) && reason.get().is_none(),
                move || {
                    row().role(Role::Group).aria_label("What went wrong?").child(each(
                        move || p.with(|p| p.reasons.clone()),
                        String::clone,
                        move |item| {
                            let value = Signal::new(item.key());
                            button(
                                "thumbs-pour-reason",
                                move || item.item(),
                                move || {
                                    if reason.get_untracked().is_some() || selected() != Some(ThumbsPourValue::Down) {
                                        return;
                                    }
                                    let key = value.get_untracked();
                                    if !source.now(|p| p.reasons.contains(&key)) {
                                        return;
                                    }
                                    reason.set(Some(key.clone()));
                                    if let Some(f) = source.now(|p| p.on_reason.clone()) {
                                        let _ = f.call(key);
                                    }
                                },
                            )
                        },
                    ))
                },
            ))
            .child(show(
                move || reason.get().is_some(),
                move || {
                    gui::text_bound(move || p.with(|p| p.thanks.clone()))
                        .named("thumbs-pour-thanks")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                },
            ))
            .into_element()
    })
    .into_element()
}
