//! Render ordered or error-diffused ink from a decoded image.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::dither_progress_placeholder::threshold_for;
use super::dither_video::DitherAlgorithm;
use super::error_diffusion_reveal::{DiffusionKernel, diffuse_monochrome};
use super::line_draw_reveal::{count_length, picture, size, tween, unit};
use super::pixel_image::{EffectImageStatus, EffectRaster, corrected};
use super::threshold_reveal::{RevealRenderer, image_error, photo};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, Color, Div, Interaction, PathBuilder, div};

/// Host image state and common frame options.
#[derive(Clone, PartialEq)]
pub struct EffectImageInput {
    /// Decoded photo supplied by the host.
    pub image: Option<EffectRaster>,
    /// Visible and accessible image description.
    pub alt: String,
    /// Reserved frame width.
    pub width: f32,
    /// Reserved frame height, when explicit.
    pub height: Option<f32>,
    /// Width divided by height.
    pub aspect_ratio: Option<f32>,
    /// Ink override.
    pub ink: Option<Color>,
    /// Paper override.
    pub paper: Option<Color>,
    /// Show the original on hover, focus or press.
    pub reveal: bool,
    /// Decode state if pixels are absent.
    pub status: EffectImageStatus,
    /// Budget for intermediate cells.
    pub max_cells: usize,
    /// Callback when decode state changes.
    pub on_status_change: Option<Callback<EffectImageStatus>>,
    /// Host retry action.
    pub on_retry: Option<Callback<()>>,
}
impl Default for EffectImageInput {
    fn default() -> Self {
        Self {
            image: None,
            alt: String::new(),
            width: 320.0,
            height: None,
            aspect_ratio: None,
            ink: None,
            paper: None,
            reveal: false,
            status: EffectImageStatus::Loading,
            max_cells: 24_000,
            on_status_change: None,
            on_retry: None,
        }
    }
}
impl EffectImageInput {
    /// Use a decoded image with its accessible description.
    #[must_use]
    pub fn decoded(image: Option<EffectRaster>, alt: impl Into<String>) -> Self {
        Self {
            image,
            alt: alt.into(),
            ..Self::default()
        }
    }
    /// Provide state handling for effect image input.
    pub(super) fn state(&self) -> EffectImageStatus {
        if self.status == EffectImageStatus::Error {
            self.status
        } else if self.image.is_some() {
            EffectImageStatus::Ready
        } else {
            self.status
        }
    }
}

/// Live measurements and inputs for a custom image effect.
#[derive(Clone, Copy)]
pub struct EffectImageView {
    /// Current photo and host options.
    pub data: Computed<EffectImageInput>,
}
impl EffectImageView {
    /// Frame width.
    #[must_use]
    pub fn width(self) -> f32 {
        size(self.data.with(|p| p.width), 320.0)
    }
    /// Frame height.
    #[must_use]
    pub fn height(self) -> f32 {
        self.data.with(|p| {
            p.height.filter(|h| h.is_finite() && *h > 0.0).unwrap_or_else(|| {
                self.width()
                    / size(
                        p.aspect_ratio
                            .unwrap_or_else(|| p.image.as_ref().map_or(1.5, EffectRaster::aspect)),
                        1.5,
                    )
            })
        })
    }
}

/// Provide the decoded photo, reveal interaction, error control, and stable frame for an effect.
pub fn effect_image_frame<M>(
    props: impl IntoValue<EffectImageInput, M>,
    effect: impl Fn(EffectImageView) -> Element + Clone + 'static,
) -> Element {
    let props = props.into_value();
    once::component(move || {
        let effect = effect.clone();
        let props = props.clone();
        let live = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        frame_image(
            "effect-image-frame",
            data,
            move || live.now(Clone::clone),
            false,
            effect,
        )
    })
    .into_element()
}

/// Provide frame image handling for effect image view.
pub(super) fn frame_image(
    name: &'static str,
    data: Computed<EffectImageInput>,
    live: impl Fn() -> EffectImageInput + Copy + 'static,
    plain: bool,
    effect: impl FnOnce(EffectImageView) -> Element,
) -> Div {
    let interaction = Interaction::new();
    let view = EffectImageView { data };
    let (w, h) = (move || view.width(), move || view.height());
    let state = move || data.with(EffectImageInput::state);
    let can_reveal = move || data.with(|p| p.reveal) && state() == EffectImageStatus::Ready;
    let reveal = move || can_reveal() && (interaction.hovered() || interaction.focused() || interaction.pressed());
    let phase = tween(reveal, || crate::motion::FAST, false);
    let ready = move || state() == EffectImageStatus::Ready;
    let settle = tween(ready, || crate::motion::DISCLOSE, false);
    let original = move || {
        if plain {
            1.0
        } else if reveal() {
            phase()
        } else {
            1.0 - phase()
        }
    };
    let notify = move |state| {
        if let Some(call) = live().on_status_change {
            call.call(state);
        }
    };
    gui::component::on_mounted(move || notify(gui::untrack(state)));
    gui::watch(state, move |state, _| notify(*state));
    picture(name, move || data.with(|p| p.alt.clone()))
        .width(w)
        .height(h)
        .overflow(Overflow::Hidden)
        .interaction(interaction)
        .focusable()
        .tab_stop(can_reveal)
        .aria_busy(move || state() == EffectImageStatus::Loading)
        .background(move || data.with(|p| p.paper.unwrap_or(Color::TRANSPARENT)))
        .child(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(w)
                .height(h)
                .opacity(move || if ready() { settle() } else { 0.0 })
                .aria_hidden(true)
                .child(effect(view)),
        )
        .child(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(w)
                .height(h)
                .child(photo(move || data.with(|p| p.image.clone()), w, h, original)),
        )
        .child(show(
            move || state() == EffectImageStatus::Error,
            move || {
                image_error(
                    "effect-image-frame-error",
                    || "Image unavailable. Try reloading it.".into(),
                    || "Reload image".into(),
                    move || data.with(|p| p.on_retry.is_some()),
                    move || {
                        if let Some(retry) = live().on_retry {
                            retry.call(());
                        }
                    },
                )
            },
        ))
}

/// Dither algorithm for still images.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageDither {
    /// Ordered threshold tile.
    Ordered(DitherAlgorithm),
    /// Floyd–Steinberg diffusion.
    FloydSteinberg,
    /// Atkinson diffusion.
    #[default]
    Atkinson,
    /// Sierra Lite diffusion.
    SierraLite,
}

fn sierra_lite(values: &[f32], cols: u16, rows: u16) -> Vec<bool> {
    let mut pixels = values.to_vec();
    let mut output = Vec::with_capacity(values.len());
    let stride = usize::from(cols);
    for y in 0..rows {
        for x in 0..cols {
            let i = usize::from(y).saturating_mul(stride).saturating_add(usize::from(x));
            let sample = pixels.get(i).copied().unwrap_or(0.0);
            let lit = sample >= 0.5;
            output.push(lit);
            let error = sample - if lit { 1.0 } else { 0.0 };
            let mut add = |at, weight| {
                if let Some(value) = pixels.get_mut(at) {
                    *value += error * weight;
                }
            };
            if x.saturating_add(1) < cols {
                add(i.saturating_add(1), 0.5);
            }
            if y.saturating_add(1) < rows {
                let below = i.saturating_add(stride);
                if x > 0 {
                    add(below.saturating_sub(1), 0.25);
                }
                add(below, 0.25);
            }
        }
    }
    output
}

/// Provide dither paint handling for image dither.
pub(super) fn dither_paint(view: EffectImageView, settings: impl Fn() -> DitherImageProps + 'static) -> Element {
    let c = use_chatcn();
    let g = Computed::new(move || {
        let options = settings();
        let w = view.width();
        let h = view.height();
        let Some(image) = view.data.with(|p| p.image.clone()) else {
            return None;
        };
        let grid = canvas_grid(w, h, size(options.pixel_size, 2.0), options.frame.max_cells);
        let (cols, rows, _, _) = grid;
        let dark = c.get().dark;
        let adjust = |v| {
            corrected(
                v,
                options.contrast,
                options.brightness + 0.5 - unit(options.threshold),
                options.invert != dark,
            )
        };
        let mut values = Vec::with_capacity(usize::from(cols).saturating_mul(usize::from(rows)));
        for y in 0..rows {
            for x in 0..cols {
                values.push(adjust(image.cell(x, y, cols, rows)));
            }
        }
        Some((grid, options.algorithm, options.levels, options.renderer, values))
    });
    let quantized = Computed::new(move || {
        g.with(|g| {
            let (grid, method, levels, renderer, values) = g.as_ref()?;
            let (cols, rows, _, _) = *grid;
            let bits = match method {
                ImageDither::Ordered(algorithm) => {
                    let bands = f32::from((*levels).clamp(2, 8).saturating_sub(1));
                    values
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let n = usize::from(cols);
                            let x = u16::try_from(i.checked_rem(n).unwrap_or(0)).unwrap_or(0);
                            let y = u16::try_from(i.checked_div(n).unwrap_or(0)).unwrap_or(0);
                            unit((v * bands + threshold_for(*algorithm, x, y, 0)).floor() / bands)
                        })
                        .collect::<Vec<_>>()
                }
                _ => {
                    let bits = match method {
                        ImageDither::SierraLite => sierra_lite(values, cols, rows),
                        _ => diffuse_monochrome(
                            values,
                            cols,
                            rows,
                            if *method == ImageDither::Atkinson {
                                DiffusionKernel::Atkinson
                            } else {
                                DiffusionKernel::FloydSteinberg
                            },
                        )
                        .unwrap_or_default(),
                    };
                    bits.into_iter().map(|b| f32::from(u8::from(b))).collect()
                }
            };
            Some((*grid, *renderer, bits))
        })
    });
    canvas(move || {
        quantized.with(|data| {
            let Some(((cols, _, dx, dy), renderer, values)) = data else {
                return Vec::new();
            };
            if *renderer == RevealRenderer::Plain {
                return Vec::new();
            }
            let (ink, paper) = view.data.with(|p| {
                (
                    p.ink.unwrap_or_else(|| c.get().fg),
                    p.paper.unwrap_or(Color::TRANSPARENT),
                )
            });
            values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let n = usize::from(*cols);
                    let x = count_length(i.checked_rem(n).unwrap_or(0)) * dx;
                    let y = count_length(i.checked_div(n).unwrap_or(0)) * dy;
                    PathBuilder::rect(x, y, *dx, *dy).fill(ink.mix_oklab(paper, *v))
                })
                .collect()
        })
    })
    .width(move || view.width())
    .height(move || view.height())
    .aria_hidden(true)
    .into_element()
}

/// Inputs to [dither_image].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DitherImageProps {
    /// frame.
    pub frame: EffectImageInput,
    /// algorithm.
    pub algorithm: ImageDither,
    /// pixel size.
    pub pixel_size: f32,
    /// levels.
    pub levels: u8,
    /// contrast.
    pub contrast: f32,
    /// brightness.
    pub brightness: f32,
    /// threshold.
    pub threshold: f32,
    /// invert.
    pub invert: bool,
    /// renderer.
    pub renderer: RevealRenderer,
}

impl Default for DitherImageProps {
    fn default() -> Self {
        Self {
            frame: Default::default(),
            algorithm: Default::default(),
            pixel_size: 2.0,
            levels: 2,
            contrast: 1.1,
            brightness: Default::default(),
            threshold: 0.5,
            invert: Default::default(),
            renderer: Default::default(),
        }
    }
}

impl DitherImageProps {
    /// Set frame.
    #[must_use]
    pub fn frame(mut self, value: EffectImageInput) -> Self {
        self.frame = value;
        self
    }

    /// Set algorithm.
    #[must_use]
    pub fn algorithm(mut self, value: ImageDither) -> Self {
        self.algorithm = value;
        self
    }

    /// Set pixel size.
    #[must_use]
    pub fn pixel_size(mut self, value: f32) -> Self {
        self.pixel_size = value;
        self
    }

    /// Set levels.
    #[must_use]
    pub fn levels(mut self, value: u8) -> Self {
        self.levels = value;
        self
    }

    /// Set contrast.
    #[must_use]
    pub fn contrast(mut self, value: f32) -> Self {
        self.contrast = value;
        self
    }

    /// Set brightness.
    #[must_use]
    pub fn brightness(mut self, value: f32) -> Self {
        self.brightness = value;
        self
    }

    /// Set threshold.
    #[must_use]
    pub fn threshold(mut self, value: f32) -> Self {
        self.threshold = value;
        self
    }

    /// Set invert.
    #[must_use]
    pub fn invert(mut self, value: bool) -> Self {
        self.invert = value;
        self
    }

    /// Set renderer.
    #[must_use]
    pub fn renderer(mut self, value: RevealRenderer) -> Self {
        self.renderer = value;
        self
    }
}

/// Render ordered or error-diffused ink from a decoded image.
pub fn dither_image<M>(props: impl IntoValue<DitherImageProps, M>) -> Element {
    let props: Value<DitherImageProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let frame = Computed::new(move || data.with(|p| p.frame.clone()));
        let renderer = move || data.with(|p| p.renderer);
        frame_image(
            "dither-image",
            frame,
            move || source.now(|p| p.frame.clone()),
            false,
            move |view| {
                div()
                    .position(Position::Relative)
                    .width(move || view.width())
                    .height(move || view.height())
                    .child(show(
                        move || renderer() != RevealRenderer::Plain,
                        move || dither_paint(view, move || data.get()),
                    ))
                    .child(show(
                        move || renderer() == RevealRenderer::Plain,
                        move || {
                            photo(
                                move || view.data.with(|p| p.image.clone()),
                                move || view.width(),
                                move || view.height(),
                                || 1.0,
                            )
                        },
                    ))
                    .into_element()
            },
        )
    })
    .into_element()
}
