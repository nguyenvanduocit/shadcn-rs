//! Render image tone and edges as one accessible character grid.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::ascii_reveal::AsciiRevealMode;
use super::ascii_video::{glyph, text_grid};
use super::dither_image::{EffectImageInput, EffectImageView, frame_image};
use super::line_draw_reveal::pixel_count;
use super::pixel_font::pixel_glyph;
use super::pixel_image::corrected;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::dynamic_view;
use gui::{PathBuilder, div, text_bound};

/// Character grid drawing backend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AsciiImageRenderer {
    /// Use a retained vector drawing above 3,200 cells.
    #[default]
    Auto,
    /// Use the normal text renderer.
    Text,
    /// Draw the fixed glyph matrix in one retained path.
    Canvas,
}

fn glyph_path(text: &str, dx: f32, dy: f32) -> PathBuilder {
    let mut path = PathBuilder::default();
    let sx = dx / 5.0;
    let sy = dy / 7.0;
    for (row, line) in text.split('\n').enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let x = super::line_draw_reveal::count_length(col) * dx;
            let y = super::line_draw_reveal::count_length(row) * dy;
            for (line, bits) in pixel_glyph(ch).into_iter().enumerate() {
                let y = y + super::line_draw_reveal::count_length(line) * sy;
                let mut start = None;
                for dot in 0_u8..=5 {
                    let on = dot < 5 && bits & (16_u8 >> dot) != 0;
                    if on && start.is_none() {
                        start = Some(dot);
                    } else if !on && let Some(a) = start.take() {
                        let a = x + f32::from(a) * sx;
                        let b = x + f32::from(dot) * sx;
                        path = path
                            .move_to(a, y)
                            .line_to(b, y)
                            .line_to(b, y + sy)
                            .line_to(a, y + sy)
                            .close();
                    }
                }
            }
        }
    }
    path
}

fn ascii_art(view: EffectImageView, data: Computed<AsciiImageProps>) -> Element {
    let c = use_chatcn();
    let columns = move || data.with(|p| p.columns.clamp(4, 240));
    let font = move || view.width() / (f32::from(columns()) * 0.6);
    let rows = move || {
        u16::try_from(pixel_count((view.height() / font()).floor()))
            .unwrap_or(120)
            .clamp(1, 180)
    };
    let art = Computed::new(move || {
        data.with(|p| {
            view.data.with(|input| {
                let Some(image) = &input.image else {
                    return String::new();
                };
                let cols = columns();
                let rows = rows();
                let ramp = p.ramp.chars().collect::<Vec<_>>();
                let dark = c.get().dark;
                text_grid(cols, rows, |x, y| {
                    let light = image.cell(x, y, cols, rows);
                    let value = corrected(light, p.contrast, p.brightness, p.invert != !dark);
                    if p.mode == AsciiRevealMode::Shape {
                        let dx = image.cell(x.saturating_add(1).min(cols.saturating_sub(1)), y, cols, rows) - light;
                        let dy = image.cell(x, y.saturating_add(1).min(rows.saturating_sub(1)), cols, rows) - light;
                        if dx.abs() > 0.18 || dy.abs() > 0.18 {
                            return if dx.abs() > dy.abs() { '|' } else { '-' };
                        }
                    }
                    glyph(&ramp, value)
                })
            })
        })
    });
    let native = move || {
        data.with(|p| match p.renderer {
            AsciiImageRenderer::Text => true,
            AsciiImageRenderer::Canvas => false,
            AsciiImageRenderer::Auto => usize::from(columns()).saturating_mul(usize::from(rows())) <= 3_200,
        })
    };
    div()
        .width(move || view.width())
        .height(move || view.height())
        .child(dynamic_view(native, move |native| {
            if *native {
                text_bound(move || art.get())
                    .font_family(move || c.mono())
                    .text_size(font)
                    .line_height(move || LineHeight::Px(font()))
                    .aria_hidden(true)
                    .text_color(move || view.data.with(|p| p.ink.unwrap_or_else(|| c.get().fg)))
                    .into_element()
            } else {
                canvas(move || {
                    let p = glyph_path(&art.get(), font() * 0.6, font());
                    vec![p.fill(view.data.with(|p| p.ink.unwrap_or_else(|| c.get().fg)))]
                })
                .width(move || view.width())
                .height(move || view.height())
                .aria_hidden(true)
                .into_element()
            }
        }))
        .into_element()
}

/// Inputs to [ascii_image].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AsciiImageProps {
    /// frame.
    pub frame: EffectImageInput,
    /// columns.
    pub columns: u16,
    /// mode.
    pub mode: AsciiRevealMode,
    /// ramp.
    pub ramp: String,
    /// renderer.
    pub renderer: AsciiImageRenderer,
    /// contrast.
    pub contrast: f32,
    /// brightness.
    pub brightness: f32,
    /// invert.
    pub invert: bool,
}

impl Default for AsciiImageProps {
    fn default() -> Self {
        Self {
            frame: Default::default(),
            columns: 80,
            mode: Default::default(),
            ramp: " .:-=+*#%@".into(),
            renderer: Default::default(),
            contrast: 1.1,
            brightness: Default::default(),
            invert: Default::default(),
        }
    }
}

impl AsciiImageProps {
    /// Set frame.
    #[must_use]
    pub fn frame(mut self, value: EffectImageInput) -> Self {
        self.frame = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: u16) -> Self {
        self.columns = value;
        self
    }

    /// Set mode.
    #[must_use]
    pub fn mode(mut self, value: AsciiRevealMode) -> Self {
        self.mode = value;
        self
    }

    /// Set ramp.
    #[must_use]
    pub fn ramp(mut self, value: String) -> Self {
        self.ramp = value;
        self
    }

    /// Set renderer.
    #[must_use]
    pub fn renderer(mut self, value: AsciiImageRenderer) -> Self {
        self.renderer = value;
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
}

/// Render image tone and edges as one accessible character grid.
pub fn ascii_image<M>(props: impl IntoValue<AsciiImageProps, M>) -> Element {
    let props: Value<AsciiImageProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let live = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let frame = Computed::new(move || data.with(|p| p.frame.clone()));
        frame_image(
            "ascii-image",
            frame,
            move || live.now(|p| p.frame.clone()),
            false,
            move |view| ascii_art(view, data),
        )
    })
    .into_element()
}
