//! Compare source and upscale pixels through a draggable divider and lens.

use super::generation_parts::StudioImage;
use super::studio_parts::{action, card, character, checked, col, finite, picture_height, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, DragPhase, Key, NamedKey, Role, Signal, text_bound};

/// Upscale job phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpscaleStatus {
    /// Both layers are ready.
    Ready,
    /// Awaiting the result.
    Upscaling,
    /// Upscaling failed.
    Error,
}
/// Configuration for upscale compare.
#[non_exhaustive]
#[derive(Clone)]
pub struct UpscaleCompareProps {
    /// Original image.
    pub before: Value<StudioImage>,
    /// Upscaled result.
    pub after: Value<Option<StudioImage>>,
    /// Override derived scale.
    pub factor: Value<Option<f32>>,
    /// Render-state override.
    pub status: Value<Option<UpscaleStatus>>,
    /// Known progress.
    pub progress: Value<Option<f32>>,
    /// Failure details.
    pub error: Value<String>,
    /// Retry the upscale.
    pub on_retry: Option<Callback<()>>,
    /// Divider percent from the start.
    pub position: Bind<f32>,
    /// Latched lens visibility.
    pub loupe: Bind<bool>,
    /// Initial lens zoom.
    pub loupe_zoom: Value<f32>,
    /// Lens zoom options.
    pub loupe_zoom_levels: Value<Vec<u16>>,
    /// Lens diameter.
    pub loupe_size: Value<f32>,
    /// Original label.
    pub before_label: Value<String>,
    /// Upscale label.
    pub after_label: Value<String>,
    /// Show zoom and lens actions.
    pub toolbar: Value<bool>,
    /// Disable gestures.
    pub disabled: Value<bool>,
    /// Mirror divider gestures.
    pub rtl: Value<bool>,
}

impl Default for UpscaleCompareProps {
    fn default() -> Self {
        Self {
            before: Value::Fixed(StudioImage::default()),
            after: Value::Fixed(None),
            factor: Value::Fixed(None),
            status: Value::Fixed(None),
            progress: Value::Fixed(None),
            error: Value::Fixed(String::new()),
            on_retry: None,
            position: Bind::default_value(50.0),
            loupe: Bind::default_value(false),
            loupe_zoom: Value::Fixed(4.0),
            loupe_zoom_levels: Value::Fixed(vec![2, 4, 8]),
            loupe_size: Value::Fixed(184.0),
            before_label: Value::Fixed("Original".into()),
            after_label: Value::Fixed("Upscaled".into()),
            toolbar: Value::Fixed(true),
            disabled: Value::Fixed(false),
            rtl: Value::Fixed(false),
        }
    }
}

impl UpscaleCompareProps {
    reactive!(before: StudioImage, after: Option<StudioImage>, factor: Option<f32>, status: Option<UpscaleStatus>, progress: Option<f32>, error: String, loupe_zoom: f32, loupe_zoom_levels: Vec<u16>, loupe_size: f32, before_label: String, after_label: String, toolbar: bool, disabled: bool, rtl: bool);
    handler!(on_retry: ());
    binding!(position, f32, position_model, default_position, on_position_change);
    binding!(loupe, bool, loupe_model, default_loupe, on_loupe_change);
}

/// Compare source and upscale pixels through a draggable divider and lens.
pub fn upscale_compare(props: UpscaleCompareProps) -> Element {
    component(move || {
        let position = use_model(props.position);
        let loupe = use_model(props.loupe);
        let before = Computed::new(move || read(&props.before));
        let after = Computed::new(move || read(&props.after));
        let status = Computed::new(move || {
            read(&props.status).unwrap_or_else(|| {
                if after.with(Option::is_some) {
                    UpscaleStatus::Ready
                } else {
                    UpscaleStatus::Upscaling
                }
            })
        });
        let factor = Computed::new(move || {
            read(&props.factor).unwrap_or_else(|| {
                after.with(|a| {
                    a.as_ref()
                        .map(|a| {
                            crate::observability::parts::narrow(
                                f64::from(a.width) / f64::from(before.with(|b| b.width.max(1))),
                            )
                        })
                        .unwrap_or(1.0)
                })
            })
        });
        let disabled = Computed::new(move || read(&props.disabled));
        let rtl = Computed::new(move || read(&props.rtl));
        let held = Signal::new(false);
        let open = move || !disabled.get() && (loupe.get().unwrap_or_default() || held.get());
        let halves = move || finite(position.get().unwrap_or(50.0), 0.0, 100.0, 50.0);
        let set = move |v| {
            if !disabled.get() {
                position.set(finite(v, 0.0, 100.0, 50.0));
            }
        };
        let zoom = Signal::new(1.0_f32);
        let lens = Signal::new(gui::untrack(|| finite(read(&props.loupe_zoom), 2.0, 16.0, 4.0)));
        let levels = Computed::new(move || read(&props.loupe_zoom_levels));
        let adjust = move |up| {
            if disabled.get() {
                return;
            }
            if open() {
                let values = levels.get();
                let current = lens.get_untracked();
                let next = if up {
                    values.iter().copied().filter(|level| f32::from(*level) > current).min()
                } else {
                    values.iter().copied().filter(|level| f32::from(*level) < current).max()
                };
                if let Some(next) = next {
                    lens.set(f32::from(next));
                }
            } else {
                zoom.update(|z| *z = finite(*z + if up { 0.25 } else { -0.25 }, 1.0, 5.0, 1.0));
            }
        };
        let width = Signal::new(420.0_f32);
        let c = crate::use_chatcn();
        let lens_size = Computed::new(move || finite(read(&props.loupe_size), 80.0, 280.0, 184.0));
        card()
            .named("upscale-compare")
            .child(
                row(8.0)
                    .child(text_bound(move || {
                        format!(
                            "{} · {} × {}",
                            read(&props.before_label),
                            before.with(|b| b.width),
                            before.with(|b| b.height)
                        )
                    }))
                    .child(text_bound(move || {
                        after.with(|a| {
                            a.as_ref()
                                .map(|i| {
                                    format!(
                                        "{} · {} × {} · {:.1}×",
                                        read(&props.after_label),
                                        i.width,
                                        i.height,
                                        factor.get()
                                    )
                                })
                                .unwrap_or_default()
                        })
                    })),
            )
            .child(
                col(0.0)
                    .named("upscale-compare-divider")
                    .height(260.0)
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .focusable()
                    .disabled(move || disabled.get())
                    .role(Role::Slider)
                    .aria_label("Comparison divider")
                    .aria_value_range(move || {
                        gui::ValueRange::default()
                            .min(0.0)
                            .max(100.0)
                            .now(Some(f64::from(halves())))
                    })
                    .on_measured(move |gui::Placed { bounds, .. }| width.set(bounds.width))
                    .on_click(move |e| {
                        width.set(e.bounds.width);
                        let x = 100.0 * (e.x - e.bounds.x) / e.bounds.width.max(1.0);
                        set(if rtl.get() { x } else { 100.0 - x });
                    })
                    .on_drag(move |e| {
                        if e.phase != DragPhase::Cancel {
                            width.set(e.bounds.width);
                            let x = 100.0 * (e.x - e.bounds.x) / e.bounds.width.max(1.0);
                            set(if rtl.get() { 100.0 - x } else { x });
                        }
                    })
                    .on_key_down(move |e| {
                        if character(e, "l") {
                            if e.modifiers.shift {
                                if !e.repeat {
                                    loupe.set(!loupe.get_untracked().unwrap_or_default());
                                }
                            } else {
                                held.set(true);
                            }
                            return true;
                        }
                        if character(e, "+") {
                            adjust(true);
                            return true;
                        }
                        if character(e, "-") {
                            adjust(false);
                            return true;
                        }
                        if character(e, "0") {
                            zoom.set(1.0);
                            return true;
                        }
                        let step = if e.modifiers.shift { 10.0 } else { 1.0 };
                        let direction = if rtl.get() { -1.0 } else { 1.0 };
                        match e.key {
                            Key::Named(NamedKey::Escape) => {
                                held.set(false);
                                loupe.set(false);
                                true
                            }
                            Key::Named(NamedKey::ArrowLeft) => {
                                set(halves() + step * direction);
                                true
                            }
                            Key::Named(NamedKey::ArrowRight) => {
                                set(halves() - step * direction);
                                true
                            }
                            Key::Named(NamedKey::PageUp) => {
                                set(halves() + 10.0);
                                true
                            }
                            Key::Named(NamedKey::PageDown) => {
                                set(halves() - 10.0);
                                true
                            }
                            Key::Named(NamedKey::Home) => {
                                set(0.0);
                                true
                            }
                            Key::Named(NamedKey::End) => {
                                set(100.0);
                                true
                            }
                            _ => false,
                        }
                    })
                    .on_key_up(move |e| {
                        if character(e, "l") {
                            held.set(false);
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        col(0.0)
                            .position(Position::Absolute)
                            .width(move || pct(100.0 * zoom.get()))
                            .child(picture_height(
                                move || before.with(StudioImage::preview),
                                move || before.with(|b| b.alt.clone()),
                                move || 260.0 * zoom.get(),
                            )),
                    )
                    .child(show(
                        move || after.with(Option::is_some),
                        move || {
                            col(0.0)
                                .position(Position::Absolute)
                                .right(move || if rtl.get() { Length::Auto } else { Length::Px(0.0) })
                                .left(move || if rtl.get() { Length::Px(0.0) } else { Length::Auto })
                                .width(move || pct(halves()))
                                .height(260.0)
                                .overflow(Overflow::Hidden)
                                .child(
                                    col(0.0)
                                        .position(Position::Absolute)
                                        .width(move || width.get() * zoom.get())
                                        .right(move || if rtl.get() { Length::Auto } else { Length::Px(0.0) })
                                        .child(picture_height(
                                            move || after.with(|a| a.as_ref().and_then(StudioImage::preview)),
                                            || "Upscaled output".into(),
                                            move || 260.0 * zoom.get(),
                                        )),
                                )
                        },
                    ))
                    .child(show(
                        move || !disabled.get() && after.with(Option::is_some),
                        move || {
                            gui::div()
                                .position(Position::Absolute)
                                .left(move || pct(if rtl.get() { halves() } else { 100.0 - halves() }))
                                .width(2.0)
                                .height(pct(100.0))
                                .background(move || c.get().fg)
                                .pass_through()
                        },
                    ))
                    .child(show(open, move || {
                        col(0.0)
                            .named("upscale-compare-loupe")
                            .position(Position::Absolute)
                            .top(28.0)
                            .left(move || pct((100.0 - halves()).clamp(0.0, 75.0)))
                            .size(move || lens_size.get())
                            .radius(140.0)
                            .overflow(Overflow::Hidden)
                            .border(2.0)
                            .border_color(move || c.get().accent)
                            .pass_through()
                            .child(
                                col(0.0)
                                    .width(move || lens_size.get() * lens.get())
                                    .height(move || lens_size.get() * lens.get())
                                    .child(picture_height(
                                        move || {
                                            after
                                                .with(|a| a.as_ref().and_then(StudioImage::preview))
                                                .or_else(|| before.with(StudioImage::preview))
                                        },
                                        || "Magnified detail".into(),
                                        move || lens_size.get() * lens.get(),
                                    )),
                            )
                    })),
            )
            .child(show(
                move || read(&props.toolbar),
                move || {
                    row(4.0)
                        .disabled(move || disabled.get())
                        .child(action("upscale-compare-zoom-out", "Zoom out", move || adjust(false)))
                        .child(action("upscale-compare-zoom-in", "Zoom in", move || adjust(true)))
                        .child(
                            action("upscale-compare-lens", "Lens", move || {
                                loupe.set(!loupe.get_untracked().unwrap_or_default())
                            })
                            .aria_pressed(move || checked(open())),
                        )
                        .child(text_bound(move || format!("{:.0}%", 100.0 * zoom.get())))
                },
            ))
            .child(show(
                move || status.get() == UpscaleStatus::Upscaling,
                move || {
                    let progress = props.progress.clone();
                    text_bound(move || {
                        format!(
                            "Upscaling · {:.0}%",
                            100.0 * finite(read(&progress).unwrap_or_default(), 0.0, 1.0, 0.0)
                        )
                    })
                    .role(Role::ProgressIndicator)
                },
            ))
            .child(show(
                move || status.get() == UpscaleStatus::Error,
                move || {
                    let error = props.error.clone();
                    col(4.0)
                        .role(Role::Alert)
                        .child(text_bound(move || read(&error)))
                        .children(props.on_retry.clone().into_iter().map(|f| {
                            action("upscale-compare-retry", "Retry", move || {
                                f.call(());
                            })
                        }))
                },
            ))
    })
    .into_element()
}
