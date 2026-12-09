//! Inspect a raster selection in five distinct display modes.

use super::studio_parts::{StudioRaster, action, card, checked, col, delay, finite, picture_raster_height, row, step_index};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Role, Signal, text_bound};
use std::time::Duration;

/// Raster mask with 0 for excluded and 255 for fully selected pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaskSource {
    width: u32,
    height: u32,
    alpha: std::sync::Arc<[u8]>,
}
impl MaskSource {
    /// Validate dimensions against the supplied alpha rows.
    pub fn new(width: u32, height: u32, alpha: impl Into<std::sync::Arc<[u8]>>) -> Option<Self> {
        let alpha = alpha.into();
        let length = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?;
        (length > 0 && length == alpha.len()).then_some(Self { width, height, alpha })
    }
    /// Plane size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    /// Alpha rows.
    pub fn alpha(&self) -> &[u8] {
        &self.alpha
    }
    /// Fraction covered by the mask.
    pub fn coverage(&self) -> f64 {
        let sum = self
            .alpha
            .iter()
            .fold(0_u64, |total, a| total.saturating_add(u64::from(*a)));
        let whole = sum.checked_div(255).unwrap_or_default();
        let remainder = sum % 255;
        let numerator = f64::from(u32::try_from(whole).unwrap_or(u32::MAX))
            + f64::from(u8::try_from(remainder).unwrap_or_default()) / 255.0;
        numerator / f64::from(u32::try_from(self.alpha.len()).unwrap_or(u32::MAX).max(1))
    }
}
/// How to draw a selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MaskMode {
    /// Alternating contour.
    #[default]
    Ants,
    /// Color wash.
    Tint,
    /// Hide excluded pixels.
    Isolate,
    /// Solid boundary.
    Outline,
    /// Grayscale coverage.
    Matte,
}
impl MaskMode {
    /// Default switcher order.
    pub const ALL: [Self; 5] = [Self::Ants, Self::Tint, Self::Isolate, Self::Outline, Self::Matte];
    fn label(self) -> &'static str {
        match self {
            Self::Ants => "Ants",
            Self::Tint => "Tint",
            Self::Isolate => "Isolate",
            Self::Outline => "Outline",
            Self::Matte => "Matte",
        }
    }
}
/// Motion preference for the contour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaskMarch {
    /// Animate while hovered or just changed.
    #[default]
    Auto,
    /// Animate whenever visible.
    Always,
    /// Freeze the contour.
    Never,
}
fn composite_mask(
    image: &StudioRaster,
    mask: &MaskSource,
    mode: MaskMode,
    tint: gui::Color,
    opacity: f32,
    phase: usize,
) -> Option<StudioRaster> {
    if image.size() != mask.size() {
        return None;
    }
    let (width, height) = image.size();
    let stride = usize::try_from(width).ok()?;
    let [r, g, b, _] = tint.to_rgba();
    let color = [unit_to_byte(r), unit_to_byte(g), unit_to_byte(b)];
    let mut pixels = image.rgba().to_vec();
    for (at, (px, alpha)) in pixels.chunks_exact_mut(4).zip(mask.alpha()).enumerate() {
        let [r, g, b, a] = px else {
            continue;
        };
        let selected = *alpha >= 128;
        let x = at.checked_rem(stride)?;
        let border = selected
            && (x == 0
                || x.saturating_add(1) == stride
                || [
                    at.checked_sub(stride),
                    at.checked_add(stride),
                    at.checked_sub(1),
                    at.checked_add(1),
                ]
                .into_iter()
                .any(|n| n.and_then(|n| mask.alpha().get(n)).is_none_or(|a| *a < 128)));
        let color = match mode {
            MaskMode::Matte => {
                *a = u8::MAX;
                Some([*alpha; 3])
            }
            MaskMode::Isolate => {
                *a = u8::try_from(u16::from(*a).saturating_mul(u16::from(*alpha)) / 255).unwrap_or(u8::MAX);
                None
            }
            MaskMode::Outline if border => Some(color),
            MaskMode::Ants if border => Some(
                [if (x.saturating_add(at.checked_div(stride)?).saturating_add(phase) / 4) % 2 == 0 {
                    255
                } else {
                    0
                }; 3],
            ),
            MaskMode::Tint => {
                let mix = f32::from(*alpha) / 255.0 * finite(opacity, 0.0, 1.0, 0.45);
                let [cr, cg, cb] = color;
                Some(
                    [(r, cr), (g, cg), (b, cb)]
                        .map(|(old, new)| unit_to_byte((f32::from(*old) * (1.0 - mix) + f32::from(new) * mix) / 255.0)),
                )
            }
            _ => None,
        };
        if let Some([nr, ng, nb]) = color {
            let [r, g, b, _] = px else {
                continue;
            };
            *r = nr;
            *g = ng;
            *b = nb;
        }
    }
    StudioRaster::new(width, height, pixels)
}
/// Provide unit to byte handling for mask march.
pub(super) fn unit_to_byte(value: f32) -> u8 {
    let scaled = (finite(value, 0.0, 1.0, 0.0) * 255.0).round();
    let mut lower = 0_u8;
    let mut upper = u8::MAX;
    while lower < upper {
        let middle = lower.saturating_add(upper.saturating_sub(lower) / 2);
        if f32::from(middle) < scaled {
            lower = middle.saturating_add(1);
        } else {
            upper = middle;
        }
    }
    lower
}
/// Configuration for mask overlay.
#[non_exhaustive]
#[derive(Clone)]
pub struct MaskOverlayProps {
    /// Source pixels.
    pub src: Value<Option<StudioRaster>>,
    /// Image description.
    pub alt: Value<String>,
    /// Width before decoding.
    pub width: Value<u32>,
    /// Height before decoding.
    pub height: Value<u32>,
    /// Placeholder aspect ratio.
    pub aspect_ratio: Value<f32>,
    /// Mask coverage.
    pub mask: Value<Option<MaskSource>>,
    /// Subject label.
    pub mask_label: Value<String>,
    /// Display mode.
    pub mode: Bind<MaskMode>,
    /// Modes offered.
    pub modes: Value<Vec<MaskMode>>,
    /// Show mode controls and information.
    pub controls: Value<bool>,
    /// Tint color.
    pub color: Value<Option<gui::Color>>,
    /// Tint strength.
    pub opacity: Value<f32>,
    /// Outline animation policy.
    pub march: Value<MaskMarch>,
    /// Waiting for an update.
    pub pending: Value<bool>,
    /// Pending status.
    pub pending_label: Value<String>,
    /// Failure.
    pub error: Value<Option<String>>,
    /// Retry the current request.
    pub on_retry: Option<Callback<()>>,
    /// Text when no mask is present.
    pub empty_hint: Value<String>,
    /// Extra content.
    pub footer: Option<Element>,
}

impl Default for MaskOverlayProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            width: Value::Fixed(0),
            height: Value::Fixed(0),
            aspect_ratio: Value::Fixed(1.6),
            mask: Value::Fixed(None),
            mask_label: Value::Fixed("Selection".into()),
            mode: Bind::default_value(MaskMode::Ants),
            modes: Value::Fixed(MaskMode::ALL.to_vec()),
            controls: Value::Fixed(true),
            color: Value::Fixed(None),
            opacity: Value::Fixed(0.45),
            march: Value::Fixed(MaskMarch::Auto),
            pending: Value::Fixed(false),
            pending_label: Value::Fixed("Finding the subject".into()),
            error: Value::Fixed(None),
            on_retry: None,
            empty_hint: Value::Fixed("No selection".into()),
            footer: None,
        }
    }
}

impl MaskOverlayProps {
    setters!(footer: Option<Element>);
    reactive!(src: Option<StudioRaster>, alt: String, width: u32, height: u32, aspect_ratio: f32, mask: Option<MaskSource>, mask_label: String, modes: Vec<MaskMode>, controls: bool, color: Option<gui::Color>, opacity: f32, march: MaskMarch, pending: bool, pending_label: String, error: Option<String>, empty_hint: String);
    handler!(on_retry: ());
    binding!(mode, MaskMode, mode_model, default_mode, on_mode_change);
}

/// Inspect a raster selection in five distinct display modes.
pub fn mask_overlay(props: MaskOverlayProps) -> Element {
    component(move || {
        let mode = use_model(props.mode);
        let mask = props.mask;
        let stats = mask.clone();
        let readout = mask.clone();
        let source_size = props.src.clone();
        let src = props.src;
        let c = crate::use_chatcn();
        let pending = props.pending;
        let waiting = pending.clone();
        let delayed = delay(move || read(&pending), Duration::from_millis(300));
        let phase = Signal::new(0_usize);
        let frame = Signal::new(None::<gui::clock::TimerId>);
        let scope = gui::Scope::new();
        let hover = Signal::new(false);
        let changed = Signal::new(None::<Duration>);
        let freshness = mask.clone();
        let _fresh = gui::watch(
            move || read(&freshness),
            move |_, _| changed.set(Some(gui::clock::current_time())),
        );
        let march = props.march;
        let animate_mask = mask.clone();
        let active = move || {
            read(&animate_mask).is_some()
                && mode.get().unwrap_or_default() == MaskMode::Ants
                && !gui::environment::reduced_motion()
                && match read(&march) {
                    MaskMarch::Always => true,
                    MaskMarch::Never => false,
                    MaskMarch::Auto => {
                        hover.get()
                            || changed.get().is_some_and(|time| {
                                gui::clock::current_time().saturating_sub(time) < Duration::from_secs(5)
                            })
                    }
                }
        };
        let active = std::rc::Rc::new(active);
        let refresh = {
            let active = active.clone();
            move || {
                if let Some(timer) = frame.get_untracked() {
                    gui::clock::cancel(timer);
                    frame.set(None);
                }
                if gui::untrack(|| active()) {
                    march_frame(scope, phase, frame, active.clone());
                }
            }
        };
        let refresh_watch = refresh.clone();
        let _clock = gui::watch(
            move || (read(&mask), hover.get(), mode.get(), gui::environment::reduced_motion()),
            move |_, _| refresh_watch(),
        );
        gui::on_mounted(refresh);
        let mask = stats.clone();
        let composited = Computed::new(move || {
            let image = read(&src)?;
            let mask = read(&mask);
            if let Some(mask) = mask {
                composite_mask(
                    &image,
                    &mask,
                    mode.get().unwrap_or_default(),
                    read(&props.color).unwrap_or_else(|| c.get().accent),
                    read(&props.opacity),
                    phase.get(),
                )
                .or(Some(image))
            } else {
                Some(image)
            }
        });
        let tally = Computed::new(move || read(&readout).map_or(0.0, |m| m.coverage()));
        let error = props.error;
        let failed = error.clone();
        let modes = props.modes;
        let key_modes = modes.clone();
        let alt = props.alt;
        let label = props.mask_label;
        let empty = props.empty_hint;
        let dims = Computed::new(move || {
            read(&source_size).map_or_else(|| (read(&props.width), read(&props.height)), |image| image.size())
        });
        let height = move || {
            let (w, h) = dims.get();
            let aspect = if w > 0 && h > 0 {
                crate::observability::parts::narrow(f64::from(w) / f64::from(h))
            } else {
                read(&props.aspect_ratio)
            };
            finite(340.0 / finite(aspect, 0.4, 4.0, 1.6), 120.0, 330.0, 220.0)
        };
        card()
            .named("mask-overlay")
            .child(
                col(0.0)
                    .on_hover(move |on| hover.set(on))
                    .opacity(move || if read(&waiting) { 0.65 } else { 1.0 })
                    .child(picture_raster_height(move || composited.get(), move || read(&alt), height)),
            )
            .child(show(
                move || delayed.get(),
                move || {
                    let label = props.pending_label.clone();
                    text_bound(move || read(&label)).role(Role::Status)
                },
            ))
            .child(show(
                move || read(&error).is_some(),
                move || {
                    let error = failed.clone();
                    col(4.0)
                        .role(Role::Alert)
                        .child(text_bound(move || read(&error).unwrap_or_default()))
                        .children(props.on_retry.clone().into_iter().map(|f| {
                            action("mask-overlay-retry", "Retry", move || {
                                f.call(());
                            })
                        }))
                },
            ))
            .child(show(
                move || read(&props.controls),
                move || {
                    let modes = modes.clone();
                    let keys = key_modes.clone();
                    let label = label.clone();
                    let empty = empty.clone();
                    let stats = stats.clone();
                    col(6.0)
                        .child(
                            row(4.0)
                                .role(Role::Group)
                                .aria_label("Mask mode")
                                .on_key_down(move |e| {
                                    let values = read(&keys);
                                    let i = values
                                        .iter()
                                        .position(|m| Some(*m) == mode.get_untracked())
                                        .unwrap_or(0);
                                    if let Some(m) = step_index(i, values.len(), e).and_then(|i| values.get(i)) {
                                        mode.set(*m);
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .child(each(
                                    move || read(&modes),
                                    |m| *m,
                                    move |item| {
                                        let m = item.key();
                                        action("mask-overlay-mode", m.label(), move || mode.set(m))
                                            .aria_pressed(move || checked(mode.get() == Some(m)))
                                    },
                                )),
                        )
                        .child(
                            text_bound(move || {
                                let (w, h) = dims.get();
                                if read(&stats).is_none() {
                                    read(&empty)
                                } else {
                                    format!("{} · {:.0}% · {w} × {h}", read(&label), tally.get() * 100.0)
                                }
                            })
                            .role(Role::Status),
                        )
                },
            ))
            .children(props.footer)
    })
    .into_element()
}

fn march_frame(
    scope: gui::Scope,
    phase: Signal<usize>,
    timer: Signal<Option<gui::clock::TimerId>>,
    active: std::rc::Rc<dyn Fn() -> bool>,
) {
    if !scope.is_alive() {
        return;
    }
    let id = scope.run(|| {
        gui::clock::after(Duration::from_millis(90), move || {
            timer.set(None);
            if gui::untrack(|| active()) {
                phase.update(|n| *n = n.saturating_add(1) % 8);
                march_frame(scope, phase, timer, active.clone());
            }
        })
    });
    timer.set(Some(id));
}
