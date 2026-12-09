//! Context pour interaction.

use super::run_check::{column, note, phase};
use super::swipe_reply::fraction;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Div, Role, Signal, ValueRange, div};
use std::time::Duration;

/// Provide share handling for this component.
pub(super) fn share(used: u64, limit: u64) -> Option<f32> {
    if limit == 0 {
        return None;
    }
    Some(crate::generative_ui::parts::narrow(
        approx_u64(used) / approx_u64(limit),
    ))
}
fn approx_u64(n: u64) -> f64 {
    let hi = u32::try_from(n >> 32).unwrap_or_default();
    let lo = u32::try_from(n & u64::from(u32::MAX)).unwrap_or_default();
    f64::from(hi) * 4_294_967_296.0 + f64::from(lo)
}
/// Provide meter handling for this component.
pub(super) fn meter(
    label: impl Fn() -> String + 'static,
    words: impl Fn() -> String + 'static,
    ratio: impl Fn() -> Option<f32> + 'static,
    fill: impl Fn() -> f32 + 'static,
    ink: impl Fn() -> gui::Color + 'static,
) -> Div {
    let c = crate::use_chatcn();
    div()
        .role(Role::Meter)
        .aria_label(label)
        .aria_value_range(move || {
            ValueRange::default()
                .min(0.0)
                .max(100.0)
                .now(ratio().map(|value| f64::from(value.clamp(0.0, 1.0)) * 100.0))
                .text(Some(words()))
        })
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .width(260.0)
        .height(8.0)
        .radius(4.0)
        .background(move || c.get().fill_active)
        .child(
            div()
                .position(Position::Absolute)
                .top(0.0)
                .bottom(0.0)
                .left(0.0)
                .width(move || pct(fill().clamp(0.0, 1.0) * 100.0))
                .background(ink)
                .aria_hidden(true)
                .inert(true),
        )
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ContextPourProps {
    /// used setting.
    pub used: u64,
    /// limit setting.
    pub limit: u64,
    /// warn at setting.
    pub warn_at: f64,
    /// label setting.
    pub label: String,
}
impl Default for ContextPourProps {
    fn default() -> Self {
        Self {
            used: Default::default(),
            limit: Default::default(),
            warn_at: 0.8,
            label: "Context".into(),
        }
    }
}
impl ContextPourProps {
    setters!(used: u64, limit: u64, warn_at: f64, label: String);
}

/// Build the context pour.
pub fn context_pour<M>(props: impl IntoValue<ContextPourProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let used = move || p.with(|p| p.used);
        let limit = move || p.with(|p| p.limit);
        let ratio = move || share(used(), limit());
        let over = move || limit() > 0 && used() > limit();
        let warning = move || ratio().is_some_and(|x| x >= p.with(|p| fraction(p.warn_at)));
        let status = move || {
            p.with(|p| {
                ratio().map_or_else(
                    || format!("{} · limit unknown", p.used),
                    |r| format!("{} / {} tokens · {:.0}%", p.used, p.limit, 100.0 * r),
                )
            })
        };
        let base = Signal::new(0_u64);
        let _basis = gui::watch(used, move |_, old| base.set(*old));
        let (start, tick) = phase(used, Duration::from_millis(1300), |a, b| b > a);
        let elapsed = move || {
            if crate::motion::reduced() {
                None
            } else {
                start.get().map(|at| tick.get().saturating_sub(at).as_secs_f32())
            }
        };
        let fill = move || {
            let target = ratio().unwrap_or_default().clamp(0.0, 1.0);
            elapsed().map_or(target, |t| {
                let prior = share(base.get(), limit()).unwrap_or_default().clamp(0.0, 1.0);
                prior + (target - prior) * crate::motion::EASE_OUT.at((t / 0.32).min(1.0))
            })
        };
        column()
            .named("context-pour")
            .child(note(move || p.with(|p| p.label.clone())))
            .child(
                meter(
                    move || p.with(|p| p.label.clone()),
                    status,
                    ratio,
                    fill,
                    move || {
                        if over() {
                            c.get().status.red.fg
                        } else if warning() {
                            c.get().status.amber.fg
                        } else {
                            c.get().accent
                        }
                    },
                )
                .child(
                    div()
                        .position(Position::Absolute)
                        .top(0.0)
                        .bottom(0.0)
                        .left(move || pct(100.0 * share(base.get(), limit()).unwrap_or_default().min(1.0)))
                        .width(move || pct(100.0 * (fill() - share(base.get(), limit()).unwrap_or_default()).max(0.0)))
                        .opacity(move || elapsed().map_or(0.0, |t| (1.0 - t / 1.3).clamp(0.0, 1.0)))
                        .background(move || c.get().accent_fg)
                        .inert(true)
                        .aria_hidden(true),
                ),
            )
            .child(note(status))
            .child(gui::component::show(over, || {
                note(|| "Context limit exceeded. Remove an attachment or shorten the draft.".into()).role(Role::Status)
            }))
            .into_element()
    })
    .into_element()
}
