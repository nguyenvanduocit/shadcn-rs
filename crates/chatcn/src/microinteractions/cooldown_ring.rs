//! Cooldown ring interaction.

use super::run_check::{icon_mark, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Signal, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct CooldownRingProps {
    /// until setting.
    pub until: std::time::SystemTime,
    /// total setting.
    pub total: Duration,
    /// on retry setting.
    pub on_retry: Option<gui::Callback<()>>,
    /// ready label setting.
    pub ready_label: String,
}
impl Default for CooldownRingProps {
    fn default() -> Self {
        Self {
            until: std::time::UNIX_EPOCH,
            total: Duration::from_secs(60),
            on_retry: None,
            ready_label: "Send again".into(),
        }
    }
}
impl CooldownRingProps {
    setters!(until: std::time::SystemTime, total: Duration, ready_label: String);
    /// Install the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the cooldown ring.
pub fn cooldown_ring<M>(props: impl IntoValue<CooldownRingProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let deadline = move || p.with(|p| p.until);
        let left_now = move || deadline().duration_since(gui::clock::wall_time()).unwrap_or_default();
        let waiting = Signal::new(gui::untrack(|| !left_now().is_zero()));
        let timer = crate::generative_ui::parts::Timer::scoped();
        let arm = move || {
            timer.stop();
            let left = left_now();
            if !left.is_zero() {
                timer.start(left, move || waiting.set(!left_now().is_zero()));
            }
        };
        gui::untrack(&arm);
        let _watch = gui::watch(deadline, move |_, _| {
            waiting.set(!left_now().is_zero());
            arm();
        });
        let tick = crate::agents::parts::use_now(Duration::from_millis(100), move || waiting.get());
        let _elapsed = gui::watch(
            move || {
                let _ = tick.get();
                waiting.get() && left_now().is_zero()
            },
            move |expired, _| {
                if *expired {
                    waiting.set(false);
                }
            },
        );
        let second = Computed::new(move || {
            let _ = tick.get();
            let left = left_now();
            left.as_secs()
                .saturating_add(u64::from(u8::from(left.subsec_nanos() != 0)))
        });
        let name = move || {
            if waiting.get() {
                format!("{} seconds remaining", second.get())
            } else {
                p.with(|p| p.ready_label.clone())
            }
        };
        let guard = crate::evals::scores_parts::OnePress::new(deadline);
        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
            .named("cooldown-ring")
            .aria_label(name)
            .child(
                row()
                    .child(
                        show(
                            move || waiting.get(),
                            move || {
                                crate::data::parts::canvas(move || {
                                    let _ = tick.get();
                                    let total = p.with(|p| p.total.as_secs_f32());
                                    let ratio = if total > 0.0 {
                                        (left_now().as_secs_f32() / total).clamp(0.0, 1.0)
                                    } else {
                                        1.0
                                    };
                                    vec![
                                        gui::Path::circle(10.0, 10.0, 7.5).stroke(c.get().border, 1.8),
                                        crate::agents::parts::arc(10.0, 10.0, 7.5, 0.0, ratio)
                                            .stroke(c.get().accent, 1.8),
                                    ]
                                })
                                .size(20.0)
                                .aria_hidden(true)
                            },
                        )
                        .or_else(|| icon_mark(Icon::RefreshCw, 15.0)),
                    )
                    .child(text_bound(move || {
                        if waiting.get() {
                            format!("{}s", second.get())
                        } else {
                            p.with(|p| p.ready_label.clone())
                        }
                    })),
            )
            .into_div()
            .unavailable(move || waiting.get() || p.with(|p| p.on_retry.is_none()) || guard.held())
            .on_click(move |_| {
                if left_now().is_zero()
                    && let Some(f) = source.now(|p| p.on_retry.clone())
                    && guard.take()
                {
                    let _ = f.call(());
                }
            })
            .into_element()
    })
    .into_element()
}
