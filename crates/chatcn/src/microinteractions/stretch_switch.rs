//! Stretch switch interaction.

use super::run_check::{phase, toggled};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Key, NamedKey, Role, Signal, div};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct StretchSwitchProps {
    /// checked setting.
    pub checked: Option<bool>,
    /// default checked setting.
    pub default_checked: bool,
    /// on checked change setting.
    pub on_checked_change: Option<gui::Callback<bool>>,
    /// color setting.
    pub color: Option<gui::Color>,
    /// label setting.
    pub label: String,
    /// disabled setting.
    pub disabled: bool,
}
impl Default for StretchSwitchProps {
    fn default() -> Self {
        Self {
            checked: Default::default(),
            default_checked: Default::default(),
            on_checked_change: None,
            color: Default::default(),
            label: "Toggle".into(),
            disabled: Default::default(),
        }
    }
}
impl StretchSwitchProps {
    setters!(checked: Option<bool>, default_checked: bool, color: Option<gui::Color>, label: String, disabled: bool);
    /// Install the on checked change callback.
    #[must_use]
    pub fn on_checked_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_checked_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the stretch switch.
pub fn stretch_switch<M>(props: impl IntoValue<StretchSwitchProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_checked)));
        let on = move || p.with(|p| p.checked).unwrap_or_else(|| own.get());
        let origins = Signal::new(None::<f32>);
        let drag = Signal::new(None::<f32>);
        let (start, tick) = phase(on, Duration::from_millis(300), |_, _| true);
        let commit = move |next| {
            if next == on() || source.now(|p| p.disabled) {
                return;
            }
            let (controlled, handler) = source.now(|p| (p.checked.is_some(), p.on_checked_change.clone()));
            if !controlled {
                own.set(next);
            }
            if let Some(f) = handler {
                let _ = f.call(next);
            }
        };
        let target = move || if on() { 1.0 } else { 0.0 };
        let current = move || {
            if let Some(x) = drag.get() {
                return x;
            }
            let to = target();
            if crate::motion::reduced() {
                return to;
            }
            start.get().map_or(to, |a| {
                let t = crate::motion::EASE_OUT.at((tick.get().saturating_sub(a).as_secs_f32() / 0.30).clamp(0.0, 1.0));
                if to > 0.0 { t } else { 1.0 - t }
            })
        };
        let width = move || {
            let x = current();
            if crate::motion::reduced() {
                18.0
            } else {
                18.0 + 9.0 * x * (1.0 - x) * 4.0
            }
        };
        let tint = move || p.with(|p| p.color).unwrap_or_else(|| c.get().accent);
        div()
            .named("stretch-switch")
            .role(Role::Switch)
            .aria_label(move || p.with(|p| p.label.clone()))
            .aria_checked(move || toggled(on()))
            .focusable()
            .disabled(move || p.with(|p| p.disabled))
            .hit_slop(9.0)
            .width(46.0)
            .height(25.0)
            .radius(13.0)
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .background(move || c.get().fill_active)
            .on_key_down(move |e| {
                if matches!(e.key, Key::Named(NamedKey::Space | NamedKey::Enter)) {
                    if !e.repeat {
                        commit(!on());
                    }
                    true
                } else {
                    false
                }
            })
            .on_click(move |_| commit(!on()))
            .on_drag(move |e| match e.phase {
                DragPhase::Start => origins.set(Some(e.x)),
                DragPhase::Move => {
                    if let Some(x) = origins.get_untracked() {
                        let dx = e.x - x;
                        if drag.get_untracked().is_some() || dx.abs() > primitives::carousel::CLICK_SLOP {
                            gui::interact::claim_press();
                            drag.set(Some((target() + dx / 21.0).clamp(0.0, 1.0)));
                        }
                    }
                }
                DragPhase::End => {
                    if let Some(x) = drag.get_untracked() {
                        commit(x >= 0.5);
                    }
                    drag.set(None);
                    origins.set(None);
                }
                DragPhase::Cancel => {
                    drag.set(None);
                    origins.set(None);
                }
            })
            .child(
                crate::data::parts::canvas(move || {
                    let edge = current() * 46.0;
                    let bg = tint();
                    let mut out = vec![gui::Path::rect(0.0, 0.0, (edge - 4.0).max(0.0), 25.0).fill(bg)];
                    for y in 0..12_u8 {
                        for x in 0..4_u8 {
                            let cx = edge - 4.0 + f32::from(x) * 2.0;
                            if cx >= 0.0 && cx < 46.0 && (x + y) % 4 < 4 - x {
                                out.push(gui::Path::rect(cx, f32::from(y) * 2.0, 2.0, 2.0).fill(bg));
                            }
                        }
                    }
                    out
                })
                .width(46.0)
                .height(25.0)
                .aria_hidden(true),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .left(move || 3.5 + current() * (39.0 - width()))
                    .top(3.5)
                    .width(width)
                    .height(18.0)
                    .radius(9.0)
                    .background(move || c.get().card)
                    .aria_hidden(true),
            )
            .into_element()
    })
    .into_element()
}
