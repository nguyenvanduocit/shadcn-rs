//! Seed dice interaction.

use super::run_check::{button, column, note, pointer_motion, row, toggled};
use gui::component::dynamic_view;
use gui::component::once;
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Signal, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SeedDiceProps {
    /// seed setting.
    pub seed: Option<u64>,
    /// default seed setting.
    pub default_seed: u64,
    /// on seed change setting.
    pub on_seed_change: Option<gui::Callback<u64>>,
    /// locked setting.
    pub locked: Option<bool>,
    /// default locked setting.
    pub default_locked: bool,
    /// on locked change setting.
    pub on_locked_change: Option<gui::Callback<bool>>,
    /// digits setting.
    pub digits: u32,
    /// label setting.
    pub label: String,
}
impl Default for SeedDiceProps {
    fn default() -> Self {
        Self {
            seed: Default::default(),
            default_seed: Default::default(),
            on_seed_change: None,
            locked: Default::default(),
            default_locked: Default::default(),
            on_locked_change: None,
            digits: 6,
            label: "Seed".into(),
        }
    }
}
impl SeedDiceProps {
    setters!(seed: Option<u64>, default_seed: u64, locked: Option<bool>, default_locked: bool, digits: u32, label: String);
    /// Install the on seed change callback.
    #[must_use]
    pub fn on_seed_change(mut self, f: impl Fn(u64) + 'static) -> Self {
        self.on_seed_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on locked change callback.
    #[must_use]
    pub fn on_locked_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_locked_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the seed dice.
pub fn seed_dice<M>(props: impl IntoValue<SeedDiceProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_seed)));
        let lock = Signal::new(gui::untrack(|| p.with(|p| p.default_locked)));
        let seed = move || p.with(|p| p.seed).unwrap_or_else(|| own.get());
        let is_locked = move || p.with(|p| p.locked).unwrap_or_else(|| lock.get());
        let spin = Signal::new(None::<(u64, Duration)>);
        let generation = Signal::new(0_u64);
        let tick = crate::agents::parts::use_now(Duration::from_millis(35), move || {
            spin.get().is_some() && !crate::motion::reduced()
        });
        let timer = crate::generative_ui::parts::Timer::scoped();
        let c = crate::use_chatcn();
        let display = move || {
            let digits = p.with(|p| p.digits.clamp(1, 19));
            let width = usize::try_from(digits).unwrap_or(6);
            format!("{:0width$}", seed())
        };
        let preview = move || {
            let target = display();
            let Some((nonce, at)) = spin.get() else {
                return target;
            };
            if crate::motion::reduced() {
                return target;
            }
            let elapsed = tick.get().saturating_sub(at).as_millis();
            target
                .chars()
                .enumerate()
                .map(|(i, ch)| {
                    let i = u64::try_from(i).unwrap_or(0);
                    let stop = 260 + u128::from(i) * 24;
                    if elapsed >= stop {
                        ch
                    } else {
                        let step = u64::try_from(elapsed / 35).unwrap_or(0);
                        let n = nonce.wrapping_add(step).wrapping_add(i.wrapping_mul(3)) % 10;
                        char::from_digit(u32::try_from(n).unwrap_or(0), 10).unwrap_or(ch)
                    }
                })
                .collect::<String>()
        };
        let roll = move || {
            if is_locked() || spin.get_untracked().is_some() {
                return;
            }
            let limit = 10_u64.pow(p.with(|p| p.digits.clamp(1, 19)));
            let n = gui::random::below(limit);
            let (controlled, handler) = source.now(|p| (p.seed.is_some(), p.on_seed_change.clone()));
            if pointer_motion() {
                spin.set(Some((n, gui::clock::current_time())));
                generation.update(|n| *n = n.wrapping_add(1));
                timer.start(Duration::from_millis(760), move || spin.set(None));
            }
            if !controlled {
                own.set(n);
            }
            if let Some(f) = handler {
                let _ = f.call(n);
            }
        };
        column()
            .named("seed-dice")
            .child(note(move || p.with(|p| p.label.clone())))
            .child(
                row()
                    .child(
                        text_bound(preview)
                            .named("seed-dice-number")
                            .aria_label(display)
                            .text_size(20.0),
                    )
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::IconSm)
                            .named("seed-dice-roll")
                            .aria_label("Roll seed")
                            .disabled(move || is_locked() || spin.get().is_some())
                            .child(dynamic_view(
                                move || generation.get(),
                                move |generation| {
                                    let die = div()
                                        .size(16.0)
                                        .radius(4.0)
                                        .background(move || c.get().accent.opacity(0.24))
                                        .child(
                                            text_bound(move || format!("{}", seed() % 6 + 1))
                                                .text_size(11.0)
                                                .aria_hidden(true),
                                        );
                                    if *generation == 0 || !gui::untrack(|| spin.get().is_some()) {
                                        die
                                    } else {
                                        die.animation(gui::Animation::new(
                                            vec![
                                                Keyframe::new(
                                                    0.0,
                                                    Pose::default().rotate(Some(-720.0)).scale(Some(0.74)),
                                                ),
                                                Keyframe::new(
                                                    0.76,
                                                    Pose::default().rotate(Some(22.0)).scale(Some(1.06)),
                                                ),
                                            ],
                                            0.76,
                                            crate::motion::EASE_OUT,
                                        ))
                                    }
                                },
                            ))
                            .on_click(move |_| roll()),
                    )
                    .child(
                        button(
                            "seed-dice-lock",
                            move || {
                                if is_locked() {
                                    "Unlock seed".into()
                                } else {
                                    "Lock seed".into()
                                }
                            },
                            move || {
                                let next = !is_locked();
                                let (controlled, handler) =
                                    source.now(|p| (p.locked.is_some(), p.on_locked_change.clone()));
                                if !controlled {
                                    lock.set(next);
                                }
                                if let Some(f) = handler {
                                    let _ = f.call(next);
                                }
                            },
                        )
                        .aria_pressed(move || toggled(is_locked())),
                    ),
            )
            .into_element()
    })
    .into_element()
}
