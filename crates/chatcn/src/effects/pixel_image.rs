//! Downsample and quantize an image into crisp cells.

use super::line_draw_reveal::{count_float, count_length, luma_byte, pixel_count};
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{picture, size, unit};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::{dynamic_view, show};
use gui::{Color, Figure, ImageSource, Interaction, PathBuilder, div, image, text_bound};
use std::rc::Rc;

/// Decoded image data supplied by the host.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectRaster {
    width: u16,
    height: u16,
    rgba: Rc<[u8]>,
}

impl EffectRaster {
    /// Construct from row-major straight-alpha RGBA bytes.
    pub fn new(width: u16, height: u16, rgba: Vec<u8>) -> Option<Self> {
        let expected = usize::from(width).checked_mul(usize::from(height))?.checked_mul(4)?;
        (width > 0 && height > 0 && rgba.len() == expected).then(|| Self {
            width,
            height,
            rgba: rgba.into(),
        })
    }

    /// Construct a grayscale frame from a normalized luminance field.
    pub fn grayscale(width: u16, height: u16, sample: impl Fn(f32, f32) -> f32) -> Option<Self> {
        let count = usize::from(width).checked_mul(usize::from(height))?;
        if count > 32_000_000 || count == 0 {
            return None;
        }
        let mut rgba = Vec::with_capacity(count.checked_mul(4)?);
        for y in 0..height {
            for x in 0..width {
                let gray = luma_byte(unit(sample(
                    f32::from(x) / f32::from(width),
                    f32::from(y) / f32::from(height),
                )));
                rgba.extend([gray, gray, gray, 255]);
            }
        }
        Self::new(width, height, rgba)
    }

    /// Aspect ratio of the decoded frame.
    #[must_use]
    pub fn aspect(&self) -> f32 {
        f32::from(self.width) / f32::from(self.height)
    }

    /// Provide original handling for effect raster.
    pub(super) fn original(&self) -> Option<ImageSource> {
        ImageSource::from_rgba(u32::from(self.width), u32::from(self.height), &self.rgba)
    }

    fn pixel(&self, x: u16, y: u16) -> f32 {
        let offset = usize::from(y)
            .saturating_mul(usize::from(self.width))
            .saturating_add(usize::from(x))
            .saturating_mul(4);
        let Some([r, g, b, a]) = self.rgba.get(offset..offset.saturating_add(4)) else {
            return 0.0;
        };
        let alpha = f32::from(*a) / 255.0;
        let luma = (0.2126 * f32::from(*r) + 0.7152 * f32::from(*g) + 0.0722 * f32::from(*b)) / 255.0;
        (luma - 1.0).mul_add(alpha, 1.0)
    }

    /// Provide at handling for effect raster.
    pub(super) fn at(&self, x: f32, y: f32) -> f32 {
        let x = pixel_count(unit(x) * f32::from(self.width.saturating_sub(1)));
        let y = pixel_count(unit(y) * f32::from(self.height.saturating_sub(1)));
        self.pixel(u16::try_from(x).unwrap_or(0), u16::try_from(y).unwrap_or(0))
    }

    /// Provide cell handling for effect raster.
    pub(super) fn cell(&self, x: u16, y: u16, cols: u16, rows: u16) -> f32 {
        let bounds = |i: u16, n: u16, length: u16| {
            let scale = |p: u16| {
                u32::from(p)
                    .saturating_mul(u32::from(length))
                    .checked_div(u32::from(n.max(1)))
                    .unwrap_or(0)
            };
            let left = scale(i);
            let right = scale(i.saturating_add(1))
                .max(left.saturating_add(1))
                .min(u32::from(length));
            u16::try_from(left).unwrap_or(0)..u16::try_from(right).unwrap_or(length)
        };
        let mut sum = 0.0;
        let mut count = 0_u32;
        for yy in bounds(y, rows, self.height) {
            for xx in bounds(x, cols, self.width) {
                sum += self.pixel(xx, yy);
                count = count.saturating_add(1);
            }
        }
        sum / count_float(count.max(1))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct OriginalImage(ImageSource);
impl Eq for OriginalImage {}

/// State of a separately decoded still image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EffectImageStatus {
    /// Waiting for pixels.
    #[default]
    Loading,
    /// Decoded.
    Ready,
    /// Could not obtain pixels.
    Error,
}

/// Provide corrected handling for effect image status.
pub(super) fn corrected(luma: f32, contrast: f32, brightness: f32, invert: bool) -> f32 {
    let luma = unit((luma - 0.5).mul_add(size(contrast, 1.0), 0.5 + brightness));
    if invert { 1.0 - luma } else { luma }
}

/// Provide ordered handling for effect image status.
pub(super) fn ordered(x: u16, y: u16, side: u16) -> f32 {
    let mut n = 1_u16;
    let mut index = 0_u16;
    while n < side.min(8) {
        let (a, b) = (x & n != 0, y & n != 0);
        let q = match (a, b) {
            (false, false) => 0,
            (true, false) => 2,
            (false, true) => 3,
            (true, true) => 1,
        };
        index = index.saturating_mul(4).saturating_add(q);
        n = n.saturating_mul(2);
    }
    (f32::from(index) + 0.5) / f32::from(n.saturating_mul(n))
}

/// Provide grid handling for effect image status.
pub(super) fn grid(width: f32, height: f32, columns: Option<u16>, cell: f32) -> (u16, u16, f32, f32) {
    let n = |value| u16::try_from(pixel_count(value)).unwrap_or(u16::MAX).clamp(1, 512);
    let cols = columns.map_or_else(|| n((width / size(cell, 8.0)).floor()), |n| n.clamp(1, 512));
    let dx = width / f32::from(cols);
    let rows = n((height / dx).round());
    (cols, rows, dx, height / f32::from(rows))
}

/// Provide raster cells handling for effect image status.
pub(super) fn raster_cells(
    raster: &EffectRaster,
    (cols, rows, dx, dy): (u16, u16, f32, f32),
    color: impl Fn(f32, u16, u16) -> Color,
) -> Vec<Figure> {
    let mut output = Vec::with_capacity(usize::from(cols).saturating_mul(usize::from(rows)));
    for y in 0..rows {
        for x in 0..cols {
            let fill = color(raster.cell(x, y, cols, rows), x, y);
            output.push(PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, dx, dy).fill(fill));
        }
    }
    output
}

/// Inputs to [pixel_image].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PixelImageProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// alt.
    pub alt: String,
    /// pixel size.
    pub pixel_size: f32,
    /// columns.
    pub columns: Option<u16>,
    /// levels.
    pub levels: u8,
    /// palette.
    pub palette: Vec<Color>,
    /// dither.
    pub dither: bool,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// contrast.
    pub contrast: f32,
    /// brightness.
    pub brightness: f32,
    /// invert.
    pub invert: bool,
    /// reveal.
    pub reveal: bool,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
    /// status.
    pub status: EffectImageStatus,
}

impl Default for PixelImageProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            alt: Default::default(),
            pixel_size: 8.0,
            columns: Default::default(),
            levels: 6,
            palette: Default::default(),
            dither: Default::default(),
            ink: Default::default(),
            paper: Default::default(),
            contrast: 1.1,
            brightness: Default::default(),
            invert: Default::default(),
            reveal: Default::default(),
            width: 320.0,
            height: 200.0,
            status: Default::default(),
        }
    }
}

impl PixelImageProps {
    /// Set image.
    #[must_use]
    pub fn image(mut self, value: Option<EffectRaster>) -> Self {
        self.image = value;
        self
    }

    /// Set alt.
    #[must_use]
    pub fn alt(mut self, value: String) -> Self {
        self.alt = value;
        self
    }

    /// Set pixel size.
    #[must_use]
    pub fn pixel_size(mut self, value: f32) -> Self {
        self.pixel_size = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: Option<u16>) -> Self {
        self.columns = value;
        self
    }

    /// Set levels.
    #[must_use]
    pub fn levels(mut self, value: u8) -> Self {
        self.levels = value;
        self
    }

    /// Set palette.
    #[must_use]
    pub fn palette(mut self, value: Vec<Color>) -> Self {
        self.palette = value;
        self
    }

    /// Set dither.
    #[must_use]
    pub fn dither(mut self, value: bool) -> Self {
        self.dither = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set paper.
    #[must_use]
    pub fn paper(mut self, value: Option<Color>) -> Self {
        self.paper = value;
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

    /// Set invert.
    #[must_use]
    pub fn invert(mut self, value: bool) -> Self {
        self.invert = value;
        self
    }

    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: bool) -> Self {
        self.reveal = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set height.
    #[must_use]
    pub fn height(mut self, value: f32) -> Self {
        self.height = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: EffectImageStatus) -> Self {
        self.status = value;
        self
    }
}

/// Downsample and quantize an image into crisp cells.
pub fn pixel_image<M>(props: impl IntoValue<PixelImageProps, M>) -> Element {
    let props: Value<PixelImageProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let interaction = Interaction::new();
        let width = move || size(data.with(|p| p.width), 320.0);
        let height = move || size(data.with(|p| p.height), 200.0);
        let original =
            Computed::new(move || data.with(|p| p.image.as_ref().and_then(EffectRaster::original).map(OriginalImage)));
        let reveal = move || {
            data.with(|p| p.reveal) && (interaction.hovered() || interaction.focused() || interaction.pressed())
        };
        let settings = Computed::new(move || data.with(|p| (p.image.clone(), p.columns, p.pixel_size)));
        let samples = Computed::new(move || {
            let (cols, rows, dx, dy) = settings.with(|(_, columns, cell)| grid(width(), height(), *columns, *cell));
            let samples = settings.with(|(image, _, _)| {
                image
                    .as_ref()
                    .map(|frame| {
                        (0..rows)
                            .flat_map(|y| (0..cols).map(move |x| frame.cell(x, y, cols, rows)))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            });
            (samples, cols, dx, dy)
        });
        picture("pixel-image", move || data.with(|p| p.alt.clone()))
            .interaction(interaction)
            .focusable()
            .tab_stop(move || data.with(|p| p.reveal && p.image.is_some()))
            .width(width)
            .height(height)
            .overflow(Overflow::Hidden)
            .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().card)))
            .aria_busy(move || data.with(|p| p.image.is_none() && p.status == EffectImageStatus::Loading))
            .child(
                canvas(move || {
                    samples.with(|(luma, cols, dx, dy)| {
                        data.with(|p| {
                            let t = c.get();
                            let ink = p.ink.unwrap_or(t.fg);
                            let paper = p.paper.unwrap_or(t.bg);
                            let last = p
                                .palette
                                .len()
                                .checked_sub(1)
                                .filter(|n| *n > 0)
                                .unwrap_or(usize::from(p.levels.clamp(2, 32).saturating_sub(1)));
                            let last_f = count_length(last);
                            luma.iter()
                                .enumerate()
                                .map(|(i, v)| {
                                    let cols = usize::from(*cols);
                                    let x = u16::try_from(i.checked_rem(cols).unwrap_or(0)).unwrap_or(0);
                                    let y = u16::try_from(i.checked_div(cols).unwrap_or(0)).unwrap_or(0);
                                    let l = corrected(*v, p.contrast, p.brightness, p.invert);
                                    let offset = if p.dither { ordered(x, y, 4) - 0.5 } else { 0.0 };
                                    let step = usize::try_from(pixel_count(l.mul_add(last_f, offset).round().max(0.0)))
                                        .unwrap_or(0)
                                        .min(last);
                                    let color = p
                                        .palette
                                        .get(step)
                                        .copied()
                                        .unwrap_or_else(|| ink.mix_oklab(paper, count_length(step) / last_f));
                                    PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, *dx, *dy).fill(color)
                                })
                                .collect()
                        })
                    })
                })
                .width(width)
                .height(height)
                .aria_hidden(true),
            )
            .child(show(
                move || reveal() && original.with(Option::is_some),
                move || {
                    div()
                        .position(Position::Absolute)
                        .top(0.0)
                        .left(0.0)
                        .aria_hidden(true)
                        .animation(crate::motion::fade_in(crate::motion::FAST))
                        .child(dynamic_view(
                            move || original.get(),
                            move |frame| {
                                frame
                                    .as_ref()
                                    .map(|source| image(source.0.clone()).width(width).height(height))
                            },
                        ))
                },
            ))
            .child(show(
                move || data.with(|p| p.image.is_none()),
                move || {
                    div()
                        .position(Position::Absolute)
                        .top(12.0)
                        .left(12.0)
                        .child(text_bound(move || {
                            data.with(|p| {
                                if p.status == EffectImageStatus::Error {
                                    "Image unavailable".into()
                                } else {
                                    "Loading image…".into()
                                }
                            })
                        }))
                },
            ))
    })
    .into_element()
}
