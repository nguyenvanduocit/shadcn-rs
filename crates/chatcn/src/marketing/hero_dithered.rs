//! An editorial image plate with an original-image reveal.
use super::section::{Slot, column, frame, row, section};
use gui::component::{dynamic_view, once::component};
use gui::prelude::*;
use gui::{Element, ImageSource, Interaction, Pixels, div, image, text};
use std::rc::Rc;

/// A figure paired with its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroDitheredStat {
    /// Value displayed with the label.
    pub value: String,
    /// Display label.
    pub label: String,
}

/// The thresholding algorithm for the decorative plate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeroDitherAlgorithm {
    #[default]
    /// Atkinson error diffusion.
    Atkinson,
    /// An eight-by-eight ordered threshold matrix.
    Bayer8,
}

/// Images may be passed as decoded pixels or as a precomputed pair.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct HeroDitheredProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Optional section actions.
    pub actions: Option<Slot>,
    /// Source image.
    pub src: Option<ImageSource>,
    /// Optional prerendered dithered image.
    pub dithered: Option<ImageSource>,
    /// Image pixels used to generate the dithered view.
    pub pixels: Option<Rc<Pixels>>,
    /// Thresholding algorithm for the dithered view.
    pub algorithm: HeroDitherAlgorithm,
    /// Size of a sample cell in source pixels.
    pub pixel_size: Option<u32>,
    /// Accessible description of the image.
    pub alt: String,
    /// Optional image caption.
    pub caption: Option<Slot>,
    /// Width divided by height.
    pub aspect_ratio: Option<f32>,
    /// Whether interaction reveals the original image.
    pub reveal: Option<bool>,
    /// Statistics displayed below the image.
    pub stats: Vec<HeroDitheredStat>,
    /// Whether to show the image immediately.
    pub image_start: bool,
    /// Optional custom media element.
    pub media: Option<Slot>,
}

impl HeroDitheredProps {
    setters!(title: String, description: String, actions: Option<Slot>, src: Option<ImageSource>,
        dithered: Option<ImageSource>, pixels: Option<Rc<Pixels>>, algorithm: HeroDitherAlgorithm,
        pixel_size: Option<u32>, alt: String, caption: Option<Slot>, aspect_ratio: Option<f32>,
        reveal: Option<bool>, stats: Vec<HeroDitheredStat>, image_start: bool, media: Option<Slot>);
}

/// Mount the dithered hero.
#[must_use]
pub fn hero_dithered(props: HeroDitheredProps) -> Element {
    component(move || {
        let p = props;
        let theme = crate::use_chatcn();
        let interaction = Interaction::new();
        let mut plate = frame().named("hero-dithered-plate");
        if let Some(media) = p.media {
            plate = plate.child(media());
        } else if let Some(source) = p.src.or_else(|| p.pixels.as_deref().and_then(original)) {
            let dithered = p.dithered;
            let reveal = p.reveal.unwrap_or(true);
            let ratio = super::section::aspect(p.aspect_ratio.unwrap_or(1.0), 1.0);
            plate = plate
                .interaction(interaction)
                .role(gui::Role::Image)
                .aria_label(Some(p.alt));
            if reveal {
                plate = plate.focusable();
            }
            let show_original =
                move || reveal && (interaction.hovered() || interaction.focused() || interaction.pressed());
            let pixels = p.pixels;
            let algorithm = p.algorithm;
            let cell = p.pixel_size.unwrap_or(2).max(1);
            let fallback = source.clone();
            let colors = move || (theme.get().fg.to_rgba8(), theme.get().bg.to_rgba8());
            let decoration = dynamic_view(colors, move |(ink, paper)| {
                let plate = dithered.clone().or_else(|| {
                    pixels
                        .as_deref()
                        .and_then(|pixels| dither(pixels, algorithm, cell, *ink, *paper))
                });
                image(plate.unwrap_or_else(|| fallback.clone()))
                    .width(pct(100.0))
                    .height(pct(100.0))
            });
            plate = plate.child(
                div()
                    .position(Position::Relative)
                    .width(pct(100.0))
                    .aspect_ratio(ratio)
                    .child(
                        div()
                            .position(Position::Absolute)
                            .inset(0.0)
                            .aria_hidden(true)
                            .child(decoration),
                    )
                    .child(
                        image(source)
                            .position(Position::Absolute)
                            .inset(0.0)
                            .width(pct(100.0))
                            .height(pct(100.0))
                            .opacity(move || if show_original() { 1.0 } else { 0.0 })
                            .transition(Properties::OPACITY)
                            .duration_ms(crate::motion::FAST * 1000.0),
                    ),
            );
        } else {
            plate = plate.child(text("Image unavailable"));
        }
        if let Some(caption) = p.caption {
            plate = plate.child(caption());
        }
        let stats = p.stats.into_iter().map(move |stat| {
            column(4.0)
                .padding_y(8.0)
                .border_top(1.0)
                .border_color(move || theme.get().border)
                .aria_label(Some(format!("{}: {}", stat.label, stat.value)))
                .child(text(stat.value).text_size(22.0))
                .child(text(stat.label).text_color(move || theme.get().fg_muted))
        });
        section(
            &p.title,
            &p.description,
            p.actions.as_ref(),
            column(16.0).child(plate).child(row(20.0).children(stats)),
            true,
            true,
            p.image_start,
        )
    })
    .into_element()
}

fn original(pixels: &Pixels) -> Option<ImageSource> {
    let rgba: Vec<_> = pixels
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|chunk| gui::demultiply(*chunk))
        .collect();
    ImageSource::from_rgba(pixels.width(), pixels.height(), &rgba)
}

fn luminance([r, g, b, a]: [u8; 4], paper: [u8; 4]) -> f32 {
    let luma = |r, g, b| (0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)) / 255.0;
    let [pr, pg, pb, _] = paper;
    let alpha = f32::from(a) / 255.0;
    luma(r, g, b) * alpha + luma(pr, pg, pb) * (1.0 - alpha)
}

fn bayer8(x: u32, y: u32) -> f32 {
    let mut rank = 0_u16;
    for bit in 0..3 {
        let x = u16::try_from((x >> bit) & 1).unwrap_or(0);
        let y = u16::try_from((y >> bit) & 1).unwrap_or(0);
        rank = (rank << 2) | ((x ^ y) << 1) | y;
    }
    (f32::from(rank) + 0.5) / 64.0
}

fn dither(
    pixels: &Pixels,
    algorithm: HeroDitherAlgorithm,
    cell: u32,
    ink: [u8; 4],
    paper: [u8; 4],
) -> Option<ImageSource> {
    let width = pixels.width().div_ceil(cell);
    let height = pixels.height().div_ceil(cell);
    let stride = usize::try_from(width).ok()?;
    let count = stride.checked_mul(usize::try_from(height).ok()?)?;
    let mut luma = Vec::with_capacity(count);
    for y in 0..height {
        for x in 0..width {
            let sx = x
                .saturating_mul(cell)
                .saturating_add(cell / 2)
                .min(pixels.width().saturating_sub(1));
            let sy = y
                .saturating_mul(cell)
                .saturating_add(cell / 2)
                .min(pixels.height().saturating_sub(1));
            luma.push(luminance(pixels.straight(sx, sy)?, paper));
        }
    }
    let (dark, light) = if luminance(ink, paper) < luminance(paper, paper) {
        (ink, paper)
    } else {
        (paper, ink)
    };
    let mut rgba = Vec::with_capacity(count.checked_mul(4)?);
    let index = |x, y| {
        let row = usize::try_from(y).ok()?;
        let column = usize::try_from(x).ok()?;
        row.checked_mul(stride)?.checked_add(column)
    };
    for y in 0..height {
        for x in 0..width {
            let value = *luma.get(index(x, y)?)?;
            let threshold = match algorithm {
                HeroDitherAlgorithm::Atkinson => 0.5,
                HeroDitherAlgorithm::Bayer8 => bayer8(x, y),
            };
            let white = value >= threshold;
            rgba.extend(if white { light } else { dark });
            if algorithm == HeroDitherAlgorithm::Atkinson {
                let error = (value - if white { 1.0 } else { 0.0 }) / 8.0;
                let next = [
                    (x.checked_add(1), y),
                    (x.checked_add(2), y),
                    (x.checked_sub(1), y.saturating_add(1)),
                    (Some(x), y.saturating_add(1)),
                    (x.checked_add(1), y.saturating_add(1)),
                    (Some(x), y.saturating_add(2)),
                ];
                for (nx, ny) in next {
                    if let Some(nx) = nx.filter(|nx| *nx < width)
                        && ny < height
                        && let Some(value) = luma.get_mut(index(nx, ny)?)
                    {
                        *value += error;
                    }
                }
            }
        }
    }
    ImageSource::from_rgba(width, height, &rgba)
}
