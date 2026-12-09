//! Number scrub interaction.

use super::run_check::{column, note};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Key, NamedKey, Role, Signal, TextField, ValueRange, div, text_bound};
use std::time::Duration;

/// Pure display formatter for a scrubbed number.
#[derive(Clone)]
pub struct NumberScrubFormat(std::rc::Rc<dyn Fn(f64) -> String>);
impl NumberScrubFormat {
    /// Format a value for the readout and screen reader.
    pub fn new(f: impl Fn(f64) -> String + 'static) -> Self {
        Self(std::rc::Rc::new(f))
    }
}
impl std::fmt::Debug for NumberScrubFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NumberScrubFormat")
    }
}
impl PartialEq for NumberScrubFormat {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}
fn limits(min: f64, max: f64, step: f64) -> (f64, f64, f64) {
    let lo = if min.is_finite() { min } else { 0.0 };
    let hi = if max.is_finite() && (max - lo).is_finite() {
        max.max(lo)
    } else {
        lo
    };
    let step = if step.is_finite() && step > 0.0 { step } else { 1.0 };
    (lo, hi, step)
}
fn normalize(value: f64, min: f64, max: f64, step: f64) -> f64 {
    if !value.is_finite() {
        return min;
    }
    if value >= max {
        return max;
    }
    if value <= min {
        return min;
    }
    let offset = (value - min) / step;
    if !offset.is_finite() {
        return value;
    }
    (min + offset.round() * step).clamp(min, max)
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct NumberScrubProps {
    /// label setting.
    pub label: String,
    /// value setting.
    pub value: Option<f64>,
    /// default value setting.
    pub default_value: f64,
    /// min setting.
    pub min: f64,
    /// max setting.
    pub max: f64,
    /// step setting.
    pub step: f64,
    /// detents setting.
    pub detents: Vec<f64>,
    /// format setting.
    pub format: Option<NumberScrubFormat>,
    /// travel setting.
    pub travel: f32,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<f64>>,
}
impl Default for NumberScrubProps {
    fn default() -> Self {
        Self {
            label: "Value".into(),
            value: Default::default(),
            default_value: Default::default(),
            min: Default::default(),
            max: 1.0,
            step: 0.01,
            detents: Default::default(),
            format: Default::default(),
            travel: 240.0,
            on_value_change: None,
        }
    }
}
impl NumberScrubProps {
    setters!(label: String, value: Option<f64>, default_value: f64, min: f64, max: f64, step: f64, detents: Vec<f64>, format: Option<NumberScrubFormat>, travel: f32);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the number scrub.
pub fn number_scrub<M>(props: impl IntoValue<NumberScrubProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = Signal::new(gui::untrack(|| p.with(|p| p.default_value)));
        let dragging = Signal::new(None::<(f32, f64)>);
        let editing = Signal::new(false);
        let fine = Signal::new(false);
        let previous_click = Signal::new(None::<Duration>);
        let field = TextField::new("");
        let slider_focus = gui::FocusHandle::new();
        let bounds = move || p.with(|p| limits(p.min, p.max, p.step));
        let value = move || {
            p.with(|p| {
                let (lo, hi, step) = bounds();
                normalize(p.value.unwrap_or_else(|| local.get()), lo, hi, step)
            })
        };
        let change = move |raw: f64| {
            if !raw.is_finite() {
                return;
            }
            let (min, max, step) = bounds();
            let next = normalize(raw, min, max, step);
            if next == value() {
                return;
            }
            let (controlled, handler) = source.now(|p| (p.value.is_some(), p.on_value_change.clone()));
            if !controlled {
                local.set(next);
            }
            if let Some(f) = handler {
                let _ = f.call(next);
            }
        };
        let format = move || {
            p.with(|p| {
                let v = value();
                p.format.as_ref().map_or_else(
                    || {
                        let (_, _, step) = bounds();
                        let mut power = step;
                        let mut digits = 0;
                        while digits < 12 && (power - power.round()).abs() > 1e-9 {
                            digits += 1;
                            power *= 10.0;
                        }
                        format!("{v:.digits$}")
                    },
                    |formatter| (formatter.0)(v),
                )
            })
        };
        let begin = move || {
            field.set_text(value().to_string());
            editing.set(true);
            field.focus.focus();
        };
        let end = move || {
            editing.set(false);
            slider_focus.focus();
        };
        column()
            .named("number-scrub")
            .child(note(move || p.with(|p| p.label.clone())))
            .child(
                show(
                    move || editing.get(),
                    move || {
                        shadcn::input()
                            .field(field)
                            .named("number-scrub-edit")
                            .map(move |node| {
                                node.aria_label(move || p.with(|p| p.label.clone()))
                                    .on_key_down(move |event| match event.key {
                                        Key::Named(NamedKey::Enter)
                                            if field.edit.with_untracked(|e| e.preedit().is_none()) =>
                                        {
                                            if let Ok(next) = field.text().trim().parse::<f64>()
                                                && next.is_finite()
                                            {
                                                change(next);
                                                end();
                                            }
                                            true
                                        }
                                        Key::Named(NamedKey::Escape) => {
                                            end();
                                            true
                                        }
                                        _ => false,
                                    })
                            })
                    },
                )
                .or_else(move || {
                    div()
                        .named("number-scrub-slider")
                        .focusable()
                        .track_focus(slider_focus)
                        .role(Role::Slider)
                        .aria_label(move || p.with(|p| p.label.clone()))
                        .aria_value_range(move || {
                            let (lo, hi, _) = bounds();
                            ValueRange::default()
                                .min(lo)
                                .max(hi)
                                .now(Some(value()))
                                .text(Some(format()))
                        })
                        .padding(8.0)
                        .min_width(88.0)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.sm)
                        .background(move || c.get().card)
                        .on_key_up(move |event| {
                            fine.set(event.modifiers.shift);
                            false
                        })
                        .on_key_down(move |event| {
                            fine.set(event.modifiers.shift);
                            let (lo, hi, step) = bounds();
                            let delta = if event.modifiers.shift { 10.0 * step } else { step };
                            match event.key {
                                Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => change(value() - delta),
                                Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => change(value() + delta),
                                Key::Named(NamedKey::Home) => change(lo),
                                Key::Named(NamedKey::End) => change(hi),
                                Key::Named(NamedKey::Enter) => begin(),
                                _ => return false,
                            }
                            true
                        })
                        .on_click(move |_| {
                            let now = gui::clock::current_time();
                            if previous_click
                                .get_untracked()
                                .is_some_and(|at| now.saturating_sub(at) <= Duration::from_millis(320))
                            {
                                previous_click.set(None);
                                begin();
                            } else {
                                previous_click.set(Some(now));
                            }
                        })
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start => dragging.set(Some((e.x, value()))),
                            DragPhase::Move => {
                                let Some((x, from)) = dragging.get_untracked() else {
                                    return;
                                };
                                let dx = e.x - x;
                                if dx.abs() <= primitives::carousel::CLICK_SLOP {
                                    return;
                                }
                                gui::interact::claim_press();
                                previous_click.set(None);
                                let (lo, hi, step) = bounds();
                                let travel = p.with(|p| if p.travel.is_finite() { p.travel.max(1.0) } else { 240.0 });
                                let sensitivity = if fine.get_untracked() { 0.1 } else { 1.0 };
                                let raw = from + f64::from(dx / travel) * (hi - lo) * sensitivity;
                                let target = p.with(|p| {
                                    p.detents
                                        .iter()
                                        .copied()
                                        .filter(|v| v.is_finite() && (lo..=hi).contains(v))
                                        .filter(|v| (v - raw).abs() <= step.max((hi - lo) / f64::from(travel) * 3.0))
                                        .min_by(|a, b| (a - raw).abs().total_cmp(&(b - raw).abs()))
                                        .unwrap_or(raw)
                                });
                                change(target);
                            }
                            DragPhase::Cancel | DragPhase::End => dragging.set(None),
                        })
                        .child(text_bound(format).named("number-scrub-value"))
                        .child(
                            div()
                                .height(2.0)
                                .width(move || {
                                    let (lo, hi, _) = bounds();
                                    pct(crate::generative_ui::parts::narrow(if hi > lo {
                                        (value() - lo) / (hi - lo) * 100.0
                                    } else {
                                        0.0
                                    }))
                                })
                                .background(move || c.get().accent)
                                .aria_hidden(true),
                        )
                }),
            )
            .into_element()
    })
    .into_element()
}
