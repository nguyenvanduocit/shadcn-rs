//! Monitor channel levels and clear latched clipping.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, col, row, use_chatcn};
use gui::component::{each, show};
use gui::{Role, Signal, clock, div, text_bound};
use std::time::Duration;

/// Direction in which level rises.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LevelMeterOrientation {
    /// From bottom to top.
    #[default]
    Vertical,
    /// From left to right.
    Horizontal,
}

/// Convert linear amplitude to a finite dB reading.
#[must_use]
pub fn level_meter_db(amplitude: f32, floor: f32) -> f32 {
    let floor = if floor.is_finite() && floor < 0.0 { floor } else { -60.0 };
    if amplitude.is_finite() && amplitude > 0.0 {
        (20.0 * amplitude.log10()).clamp(floor, 0.0)
    } else {
        floor
    }
}

/// Inputs to [level_meter].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LevelMeterProps {
    /// level.
    pub level: Vec<f32>,
    /// orientation.
    pub orientation: LevelMeterOrientation,
    /// segments.
    pub segments: u8,
    /// floor.
    pub floor: f32,
    /// peak hold.
    pub peak_hold: bool,
    /// clip light.
    pub clip_light: bool,
    /// scale.
    pub scale: bool,
    /// compact.
    pub compact: bool,
}

impl Default for LevelMeterProps {
    fn default() -> Self {
        Self {
            level: Default::default(),
            orientation: Default::default(),
            segments: 24,
            floor: -60.0,
            peak_hold: true,
            clip_light: true,
            scale: Default::default(),
            compact: Default::default(),
        }
    }
}

impl LevelMeterProps {
    /// Sets level.
    #[must_use]
    pub fn level(mut self, value: Vec<f32>) -> Self {
        self.level = value;
        self
    }

    /// Sets orientation.
    #[must_use]
    pub fn orientation(mut self, value: LevelMeterOrientation) -> Self {
        self.orientation = value;
        self
    }

    /// Sets segments.
    #[must_use]
    pub fn segments(mut self, value: u8) -> Self {
        self.segments = value;
        self
    }

    /// Sets floor.
    #[must_use]
    pub fn floor(mut self, value: f32) -> Self {
        self.floor = value;
        self
    }

    /// Sets peak hold.
    #[must_use]
    pub fn peak_hold(mut self, value: bool) -> Self {
        self.peak_hold = value;
        self
    }

    /// Sets clip light.
    #[must_use]
    pub fn clip_light(mut self, value: bool) -> Self {
        self.clip_light = value;
        self
    }

    /// Sets scale.
    #[must_use]
    pub fn scale(mut self, value: bool) -> Self {
        self.scale = value;
        self
    }

    /// Sets compact.
    #[must_use]
    pub fn compact(mut self, value: bool) -> Self {
        self.compact = value;
        self
    }
}

/// Monitor channel levels and clear latched clipping.
pub fn level_meter<M>(props: impl IntoValue<LevelMeterProps, M>) -> Element {
    let props: Value<LevelMeterProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let clipping = move || data.with(|p| p.level.iter().any(|x| *x >= 1.0 && x.is_finite()));
        let clip = Signal::new(false);
        gui::component::on_mounted(move || clip.set(gui::untrack(clipping)));
        gui::watch(clipping, move |active, _| {
            if *active {
                clip.set(true);
            }
        });
        let vertical = move || data.with(|p| p.orientation == LevelMeterOrientation::Vertical);
        let animate_until = Signal::new(Duration::ZERO);
        let animation_time = crate::agents::parts::use_now(Duration::from_millis(32), move || {
            animate_until.get() > clock::current_time()
        });
        gui::watch(
            move || data.with(|p| p.level.clone()),
            move |_, _| {
                if !gui::environment::reduced_motion() {
                    animate_until.set(clock::current_time().saturating_add(Duration::from_secs(4)));
                }
            },
        );
        gui::watch(
            move || animation_time.get(),
            move |now, _| {
                if *now >= animate_until.get_untracked() {
                    animate_until.set(Duration::ZERO);
                }
            },
        );
        col(4.0)
            .named("level-meter")
            .child(
                row(2.0)
                    .flex_direction(move || {
                        if vertical() {
                            FlexDirection::Row
                        } else {
                            FlexDirection::Column
                        }
                    })
                    .child(each(
                        move || (0..data.with(|p| p.level.len())).collect::<Vec<_>>(),
                        |i| *i,
                        move |channel| {
                            let index = channel.key();
                            let db = move || {
                                data.with(|p| level_meter_db(p.level.get(index).copied().unwrap_or(0.0), p.floor))
                            };
                            let displayed = Signal::new(-60.0_f32);
                            let held = Signal::new((-60.0_f32, Duration::ZERO));
                            let readable = Signal::new((-60.0_f32, Duration::ZERO));
                            let update = move || {
                                let at = clock::current_time();
                                let raw = db();
                                displayed.set(raw);
                                let (peak, since) = held.get_untracked();
                                if raw >= peak || at.saturating_sub(since) >= Duration::from_millis(1_200) {
                                    held.set((raw, at));
                                }
                                let (_, since) = readable.get_untracked();
                                if at.saturating_sub(since) >= Duration::from_millis(500) {
                                    readable.set((raw, at));
                                }
                            };
                            gui::component::on_mounted(move || {
                                let now = clock::current_time();
                                let raw = gui::untrack(db);
                                displayed.set(raw);
                                held.set((raw, now));
                                readable.set((raw, now));
                            });
                            let previous = Signal::new(Duration::ZERO);
                            gui::watch(
                                move || (db(), animation_time.get()),
                                move |(raw, _), _| {
                                    let now = clock::current_time();
                                    let after = now.saturating_sub(previous.get_untracked()).as_secs_f32();
                                    let shown = displayed.get_untracked();
                                    update();
                                    if !gui::environment::reduced_motion() {
                                        displayed.set((shown - 24.0 * after).max(*raw));
                                    }
                                    previous.set(now);
                                },
                            );
                            col(4.0)
                                .role(Role::Meter)
                                .aria_label(move || Some(format!("Channel {}", index.saturating_add(1))))
                                .aria_value_range(move || {
                                    let value = readable.get().0;
                                    gui::ValueRange::default()
                                        .min(f64::from(data.with(|p| level_meter_db(0.0, p.floor))))
                                        .max(0.0)
                                        .now(Some(f64::from(value)))
                                        .text(Some(format!("{value:.1} dB")))
                                })
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .gap(1.0)
                                        .flex_direction(move || {
                                            if vertical() {
                                                FlexDirection::ColumnReverse
                                            } else {
                                                FlexDirection::Row
                                            }
                                        })
                                        .child(each(
                                            move || (0..data.with(|p| p.segments.max(1))).collect::<Vec<_>>(),
                                            |i| *i,
                                            move |bar| {
                                                let index = bar.key();
                                                div()
                                                    .width(move || if vertical() { 8.0 } else { 11.0 })
                                                    .height(move || {
                                                        if vertical() {
                                                            6.0
                                                        } else {
                                                            data.with(|p| if p.compact { 4.0 } else { 8.0 })
                                                        }
                                                    })
                                                    .radius(move || c.get().radius.xs)
                                                    .background(move || {
                                                        let threshold = data.with(|p| {
                                                            let floor = level_meter_db(0.0, p.floor);
                                                            floor
                                                                + (-floor) * f32::from(index.saturating_add(1))
                                                                    / f32::from(p.segments.max(1))
                                                        });
                                                        let t = c.get();
                                                        let shown = displayed.get();
                                                        let peak = held.get().0;
                                                        let step = data.with(|p| {
                                                            -level_meter_db(0.0, p.floor) / f32::from(p.segments.max(1))
                                                        });
                                                        if shown < threshold
                                                            && data.with(|p| p.peak_hold)
                                                            && !gui::environment::reduced_motion()
                                                            && peak >= threshold
                                                            && peak < threshold + step
                                                        {
                                                            t.fg_muted
                                                        } else if shown < threshold {
                                                            t.border
                                                        } else if threshold >= -3.0 {
                                                            t.status.red.fg
                                                        } else if threshold >= -12.0 {
                                                            t.status.amber.fg
                                                        } else {
                                                            t.status.green.fg
                                                        }
                                                    })
                                            },
                                        )),
                                )
                                .child(show(
                                    move || data.with(|p| p.scale),
                                    move || text_bound(move || format!("{:.1} dB", db())),
                                ))
                        },
                    )),
            )
            .child(show(
                move || data.with(|p| p.clip_light),
                move || {
                    action(
                        "level-meter-clip",
                        move || if clip.get() { "Clear clip" } else { "No clip" }.into(),
                        move || !clip.get(),
                        move || clip.set(false),
                    )
                },
            ))
    })
    .into_element()
}
